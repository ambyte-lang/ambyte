"""Two interpreters for one embedded program: a concrete runtime meter and a static bound.

A program is a Python function of a machine `m`. Every construct that the design
charges is a method of `m`. `Concrete` executes on real data and charges what the
runtime would; `Static` evaluates the same text on abstract values and charges what
a compiler would, by structure: an `if` is its predicate plus the per-dimension
maximum of its arms, a loop is its bound times its body, and so on. Static values
refuse Python truth tests, so a program cannot branch outside `m.if_`.
"""
from __future__ import annotations

import contextlib
from dataclasses import dataclass
from typing import Callable, Dict, Iterator, List, Optional, Sequence, Tuple

import cost as C
import layout as L
import store as S
from cost import Cost


class Obstruction(Exception):
    """A declared failure of the operation; nothing is written."""

    def __init__(self, code: str, detail: str = "") -> None:
        super().__init__(f"{code}: {detail}" if detail else code)
        self.code = code


class CeilingExceeded(Exception):
    """The runtime meter passed a frame ceiling."""


class LinearityError(Exception):
    """An arena handle used after it was consumed (the single-use rule); a build error."""


class Sym:
    """An abstract scalar or id in static evaluation."""

    def __bool__(self) -> bool:
        raise TypeError("a static value has no truth value: branch with m.if_")

    def __repr__(self) -> str:
        return "SYM"


SYM = Sym()


class Never:
    """The value of an arm that fails."""


NEVER = Never()
NONE = object()  # the empty Option, concretely


@dataclass(frozen=True)
class SList:
    item: object
    max: int


class BoundedList(list):  # type: ignore[type-arg]
    """A concrete list that remembers its declared maximum, so an append cannot pass it."""

    def __init__(self, items: List[object], mx: int) -> None:
        super().__init__(items)
        self.max = mx


@dataclass(frozen=True)
class SView:
    ty: object
    bound: int


@dataclass(frozen=True)
class SSpan:
    bound: int


@dataclass(frozen=True)
class SAtom:
    """A static row atom: one typed view per expected kind."""

    kinds: Tuple[Tuple[str, SView], ...]


class Arena:
    """`Arena<T, N>`; the handle is linear: `push` consumes it."""

    def __init__(self, ty: L.Struct, cap: int, items: Optional[List[bytes]] = None) -> None:
        self.ty, self.cap, self.items, self.alive = ty, cap, items if items is not None else [], True

    def use(self) -> None:
        if not self.alive:
            raise LinearityError("arena handle used after push consumed it")


def merge(
    a: object, b: object, fresh: Optional[Callable[[Arena], Arena]] = None,
    _joined: Optional[Dict[object, object]] = None,
) -> object:
    """The static join of two arm results. Two different arena handles of one type and
    capacity join into a fresh handle (`fresh`): the branch's result is the one live handle
    after it. The same pair of handles joins into the same fresh handle wherever it occurs, so
    two fields that alias one arena in both arms still alias after the join; arms that alias
    differently are refused."""
    if _joined is None:
        _joined = {}
    if isinstance(a, Never):
        return b
    if isinstance(b, Never):
        return a
    if isinstance(a, dict) and isinstance(b, dict):
        if a.keys() != b.keys():
            raise TypeError(f"arms build records of different shapes: {sorted(a)} vs {sorted(b)}")
        return {k: merge(a[k], b[k], fresh, _joined) for k in a}
    if isinstance(a, tuple) and isinstance(b, tuple) and len(a) == len(b):
        return tuple(merge(x, y, fresh, _joined) for x, y in zip(a, b))
    if isinstance(a, Arena) and isinstance(b, Arena) and fresh is not None:
        # Each handle of one arm must pair with one handle of the other, or a field that aliases in
        # one arm would get an independent handle after the join.
        pair = _joined.setdefault("pairs", {})  # type: ignore[arg-type]
        for x, y in ((("l", id(a)), id(b)), (("r", id(b)), id(a))):
            if pair.setdefault(x, y) != y:  # type: ignore[union-attr]
                raise TypeError("arms alias arena handles differently")
    if (
        isinstance(a, Arena) and isinstance(b, Arena) and a is not b and fresh is not None
        and a.ty == b.ty and a.cap == b.cap
    ):
        key = (id(a), id(b))
        if key not in _joined:
            _joined[key] = fresh(a)
        return _joined[key]
    if isinstance(a, SList) and isinstance(b, SList):
        return SList(merge(a.item, b.item, fresh, _joined), max(a.max, b.max))
    if isinstance(a, SView) and isinstance(b, SView) and a.ty == b.ty:
        return SView(a.ty, max(a.bound, b.bound))
    if isinstance(a, SSpan) and isinstance(b, SSpan):
        return SSpan(max(a.bound, b.bound))
    if isinstance(a, Arena) and a is b:
        return a
    if isinstance(a, SAtom) and a == b:
        return a
    if isinstance(a, (SList, SView, SSpan, SAtom, Arena)) or isinstance(b, (SList, SView, SSpan, SAtom, Arena)):
        raise TypeError(f"arms return incompatible values {a!r} and {b!r}")
    return SYM


def abstract(v: object) -> object:
    """Forget the data in a value, keeping its static shape."""
    if isinstance(v, dict):
        return {k: abstract(x) for k, x in v.items()}
    if isinstance(v, tuple):
        return tuple(abstract(x) for x in v)
    if isinstance(v, (SList, SView, SSpan, SAtom, Arena, Never)):
        return v
    return SYM


def shape_key(v: object) -> object:
    """A value's static shape with arena identities forgotten: what a loop round must preserve."""
    if isinstance(v, dict):
        return tuple((k, shape_key(x)) for k, x in v.items())
    if isinstance(v, tuple):
        return tuple(shape_key(x) for x in v)
    if isinstance(v, Arena):
        return ("arena", v.ty, v.cap)
    if isinstance(v, SList):
        return ("list", shape_key(v.item), v.max)
    if isinstance(v, (SView, SSpan, SAtom)):
        return v
    return "scalar"


class BoundDrift(TypeError):
    """A loop or phase step returned a state whose static bounds differ from its input's:
    evaluating the body once from the initial state would then not bound every round."""


def _same_shape(start: object, out: object, where: str) -> None:
    if shape_key(start) != shape_key(merge(start, out, lambda a: a)):
        raise BoundDrift(f"{where}: a round changes the state's static bounds")


Acc = Dict[str, Cost]
OPS: Dict[str, Callable[..., object]] = {
    "add": lambda a, b: a + b,
    "mul": lambda a, b: a * b,
    "div": lambda a, b: a // b,
    "mod": lambda a, b: a % b,
    "lt": lambda a, b: a < b,
    "le": lambda a, b: a <= b,
    "eq": lambda a, b: a == b,
    "ne": lambda a, b: a != b,
    "and": lambda a, b: bool(a) and bool(b),
    "or": lambda a, b: bool(a) or bool(b),
    "not": lambda a: not a,
    "min": min,
    "max": max,
    "select": lambda c, a, b: a if c else b,
    "band": lambda a, b: a & b,
    "bor": lambda a, b: a | b,
    "bxor": lambda a, b: a ^ b,
    "bnot": lambda a: ~a & (2**64 - 1),
    "wadd": lambda a, b: (a + b) & (2**64 - 1),
    "wsub": lambda a, b: (a - b) & (2**64 - 1),
    "popcount": lambda a: bin(a).count("1"),
}


class Machine:
    """What both interpreters share: the cost rules, written once."""

    static = False

    def __init__(self) -> None:
        self.acc: Acc = {}
        self.term_name = "other"
        # Sensitivity only: charge identity hashing per byte of a view (Echo) instead of per word.
        self.hash_per_byte = False

    # -- metering --
    def charge(self, steps: int = 0, read: int = 0, built: int = 0) -> None:
        c = self.acc.setdefault(self.term_name, Cost())
        c.steps += steps
        c.read += read
        c.built += built

    def charge_cost(self, c: Cost) -> None:
        self.charge(c.steps, c.read, c.built)

    @contextlib.contextmanager
    def term(self, name: str) -> Iterator[None]:
        old, self.term_name = self.term_name, name
        try:
            yield
        finally:
            self.term_name = old

    def total(self) -> Cost:
        t = Cost()
        for c in self.acc.values():
            t = t.add(c)
        return t

    # -- scalars (reference "Cost rules": 1 step, operand and literal reads included) --
    def op(self, name: str, *args: object) -> object:
        self.charge(1)
        return self._op(name, args)

    def sel(self, c: object, a: object, b: object) -> object:
        return self.op("select", c, a, b)

    def checked(self, name: str, a: object, b: object) -> object:
        """`checkedAdd`/`checkedSub` on U64: an Option, one step (a scalar operation)."""
        self.charge(1)
        return self._checked(name, a, b)

    # -- Option and failure --
    def unwrap(self, opt: object, code: str) -> object:
        """Unwrap an `Option` with `else`: 1 step (reference); the none arm is a v2 Fail (1)."""
        self.charge(1)
        return self._unwrap(opt, code)

    def fail(self, code: str) -> Never:
        self.charge(C.OWN_STEP)
        return self._fail(code)

    def require(self, cond: object, code: str) -> None:
        self.if_(cond, lambda: None, lambda: self.fail(code))

    # -- records and lists (not in the table: v2 shared-read rules, local reads 1 step each) --
    def rec(self, **fields: object) -> Dict[str, object]:
        self.charge(C.LOCAL_READ * len(fields))
        self.charge_cost(C.record_shell(tuple(fields)))
        return dict(fields)

    def get(self, record: Dict[str, object], key: str) -> object:
        self.charge(C.OWN_STEP + C.LOCAL_READ)
        return record[key]

    def lst(self, items: Sequence[object], mx: int) -> object:
        if len(items) > mx:
            raise ValueError("list literal over its declared maximum")
        self.charge(C.LOCAL_READ * len(items))
        self.charge_cost(C.list_shell(len(items)))
        return self._lst(list(items), mx)

    def lst_get(self, lst: object, i: object) -> object:
        """core.list.at: call own 1, operand reads, no allocation (shared_reads.rs)."""
        self.charge(C.OWN_STEP + 2 * C.LOCAL_READ)
        return self._lst_get(lst, i)

    def lst_len(self, lst: object) -> object:
        """core.list.length: a fresh integer (Value::CELL.evaluation)."""
        self.charge(C.OWN_STEP + C.LOCAL_READ)
        self.charge_cost(C.scalar_value())
        return self._lst_len(lst)

    def lst_append(self, lst: object, item: object) -> object:
        """core.list.append: a new shell, sized by the result's length (static: declared max)."""
        self.charge(C.OWN_STEP + 2 * C.LOCAL_READ)
        return self._lst_append(lst, item)

    # -- views (reference "Cost rules": 1 step each unless stated) --
    def field(self, v: object, name: str) -> object:
        """A scalar field read through a view (a Vector's `end` included)."""
        self.charge(1)
        return self._field(v, name)

    def sub(self, v: object, name: str) -> object:
        """View projection of a struct, array, vector or tail field."""
        self.charge(1)
        return self._sub_view(v, name)

    def aget(self, v: object, i: object) -> object:
        """`get(a, i)` on an array view: Option of element `i`."""
        self.charge(1)
        return self._aget(v, i)

    def vget(self, v: object, i: object) -> object:
        """`get(v, i)` on a Vector view: Option of a view of element `i`, none at or past `end`."""
        self.charge(1)
        return self._vget(v, i)

    def span_len(self, s: object) -> object:
        self.charge(1)
        return self._span_len(s)

    def span_byte(self, s: object, i: object) -> object:
        """`loadBits(s, 8 * i, 8)`: Option of one byte."""
        self.charge(1)
        return self._span_byte(s, i)

    def byte_range(self, s: object, a: object, b: object) -> object:
        """Option of a sub-span; keeps the parent's static bound."""
        self.charge(1)
        return self._byte_range(s, a, b)

    def range(self, s: object, a: object, b: object) -> object:
        """Option of a sub-span at bit offsets a..b; `none` unless both are whole bytes (#471)."""
        self.charge(1)
        return self._range(s, a, b)

    def take(self, s: object, start: object, width: int) -> object:
        """Option of `Span<max=width>` of bytes start..start+width-1."""
        self.charge(1)
        return self._take(s, start, width)

    def word_at(self, s: object, i: object) -> object:
        """The U64 at byte 8*i, zero-padded past the end."""
        self.charge(1)
        return self._word_at(s, i)

    def count_byte(self, s: object, b: int) -> object:
        self.charge(L.words(self._bound(s)))
        return self._count_byte(s, b)

    def find_byte(self, s: object, b: int) -> object:
        self.charge(L.words(self._bound(s)))
        return self._find_byte(s, b)

    def view_eq(self, a: object, b: object) -> object:
        """`==` on views or spans: 1 + words of the larger static size."""
        self.charge(1 + L.words(max(self._bound(a), self._bound(b))))
        return self._view_eq(a, b)

    def id_eq(self, a: object, b: object) -> object:
        """`==` on two 32-byte ids (byte strings): 1 + 4 words."""
        self.charge(1 + L.words(32))
        return self._id_eq(a, b)

    # -- builds and arenas --
    def literal_steps(self, ty: object, val: object) -> int:
        """1 per scalar field or element; nested literals by their own rule; words of a view copied in."""
        if isinstance(val, (L.View, SView)):
            return L.words(val.bound)
        if isinstance(ty, (L.Scalar, L.Count)):
            return 1
        if isinstance(ty, L.Array):
            if not isinstance(val, list) or len(val) != ty.n:
                raise ValueError(f"{ty.name} literal needs {ty.n} items")
            return sum(self.literal_steps(ty.elem, x) for x in val)
        if isinstance(ty, L.Vector):
            assert isinstance(val, dict)
            return self.literal_steps(L.Array(ty.elem, ty.n), val["items"]) + 1
        assert isinstance(ty, L.Struct) and isinstance(val, dict)
        return sum(self.literal_steps(f, val[name]) for name, f in ty.fields)

    def build_cost(self, ty: L.Struct, fields: Dict[str, object], tail: Sequence[object]) -> Cost:
        """Struct literal: steps by `literal_steps`, plus words of each tail operand at its static
        size; bytes: the fixed size plus the smaller of the tail's bound and the operands' total."""
        steps = self.literal_steps(ty, fields)
        tail_bound = 0
        for span in tail:
            steps += L.words(self._bound(span))
            tail_bound += self._bound(span)
        nbytes = ty.fixed_bytes() + min(tail_bound, ty.tail_max or 0)
        return Cost(steps=steps, built=nbytes)

    def build(self, ty: L.Struct, fields: Dict[str, object], tail: Sequence[object] = ()) -> object:
        """Build a struct value (bytesof it) and return a view of it."""
        self.charge_cost(self.build_cost(ty, fields, tail))
        return self._build(ty, fields, tail)

    def _build(self, ty: L.Struct, fields: Dict[str, object], tail: Sequence[object]) -> object:
        raise NotImplementedError

    def arena_new(self, ty: L.Struct, cap: int) -> Arena:
        self.charge(1, built=cap * ty.max_bytes())
        return self._new_arena(ty, cap)

    def _new_arena(self, ty: L.Struct, cap: int) -> Arena:
        return Arena(ty, cap)

    def push(self, arena: Arena, fields: Dict[str, object], tail: Sequence[object] = ()) -> Tuple[Arena, object]:
        """`push`: 1, plus the steps to build the literal element; no further bytes."""
        arena.use()
        self.charge(1 + self.build_cost(arena.ty, fields, tail).steps)
        return self._push(arena, fields, tail)

    def arena_get(self, arena: Arena, i: object) -> object:
        arena.use()
        self.charge(1)
        return self._arena_get(arena, i)

    # -- control (not in the table: v2 If own 1 + condition read; plain fold round + 1) --
    def if_(self, cond: object, then: Callable[[], object], other: Callable[[], object]) -> object:
        self.charge(C.OWN_STEP + C.LOCAL_READ)
        return self._if(cond, then, other)

    def loop(self, bound: int, count: object, state: object, body: Callable[[object, object], object]) -> object:
        """`for i in 0..count bounded bound`: each round costs its body plus one step."""
        self.charge(C.LOCAL_READ)
        return self._loop(bound, count, state, body)

    def phased(
        self,
        state: Dict[str, object],
        phases: Dict[int, Tuple[int, Callable[[Dict[str, object]], Dict[str, object]]]],
        done: int,
        total: int,
        code: str,
    ) -> Dict[str, object]:
        """A phased fold (reference "Phased folds") over `state['phase']`.

        Static: sum over phases of max x (call + step body), plus `total + 1` dispatches.
        """
        return self._phased(state, phases, done, total, code)

    # -- interpreter-specific hooks --
    def _op(self, name: str, args: Sequence[object]) -> object:
        raise NotImplementedError

    def _checked(self, name: str, a: object, b: object) -> object:
        raise NotImplementedError

    def _unwrap(self, opt: object, code: str) -> object:
        raise NotImplementedError

    def _fail(self, code: str) -> Never:
        raise NotImplementedError

    def _lst(self, items: List[object], mx: int) -> object:
        raise NotImplementedError

    def _lst_get(self, lst: object, i: object) -> object:
        raise NotImplementedError

    def _lst_len(self, lst: object) -> object:
        raise NotImplementedError

    def _lst_append(self, lst: object, item: object) -> object:
        raise NotImplementedError

    def _field(self, v: object, name: str) -> object:
        raise NotImplementedError

    def _sub_view(self, v: object, name: str) -> object:
        raise NotImplementedError

    def _aget(self, v: object, i: object) -> object:
        raise NotImplementedError

    def _span_len(self, s: object) -> object:
        raise NotImplementedError

    def _span_byte(self, s: object, i: object) -> object:
        raise NotImplementedError

    def _byte_range(self, s: object, a: object, b: object) -> object:
        raise NotImplementedError

    def _range(self, s: object, a: object, b: object) -> object:
        if isinstance(a, int) and isinstance(b, int) and (a % 8 or b % 8):
            return NONE
        return self._byte_range(s, a // 8 if isinstance(a, int) else a, b // 8 if isinstance(b, int) else b)

    def _vget(self, v: object, i: object) -> object:
        raise NotImplementedError

    def _take(self, s: object, start: object, width: int) -> object:
        raise NotImplementedError

    def _word_at(self, s: object, i: object) -> object:
        raise NotImplementedError

    def _count_byte(self, s: object, b: int) -> object:
        raise NotImplementedError

    def _find_byte(self, s: object, b: int) -> object:
        raise NotImplementedError

    def _bound(self, v: object) -> int:
        b = getattr(v, "bound", None)
        if not isinstance(b, int):
            raise TypeError(f"{v!r} has no static bound")
        return b

    def _view_eq(self, a: object, b: object) -> object:
        raise NotImplementedError

    def _id_eq(self, a: object, b: object) -> object:
        raise NotImplementedError

    def _push(self, arena: Arena, fields: Dict[str, object], tail: Sequence[object]) -> Tuple[Arena, object]:
        raise NotImplementedError

    def _arena_get(self, arena: Arena, i: object) -> object:
        raise NotImplementedError

    def _if(self, cond: object, then: Callable[[], object], other: Callable[[], object]) -> object:
        raise NotImplementedError

    def _loop(self, bound: int, count: object, state: object, body: Callable[[object, object], object]) -> object:
        raise NotImplementedError

    def _phased(
        self,
        state: Dict[str, object],
        phases: Dict[int, Tuple[int, Callable[[Dict[str, object]], Dict[str, object]]]],
        done: int,
        total: int,
        code: str,
    ) -> Dict[str, object]:
        raise NotImplementedError


class Concrete(Machine):
    """Executes on real data; enforces every runtime check and the frame ceilings."""

    def __init__(self, ceilings: Optional[Dict[str, int]] = None) -> None:
        super().__init__()
        self.ceilings = dict(C.CEILINGS if ceilings is None else ceilings)
        self.running = Cost()
        self.intents: List[S.Intent] = []
        self.phase_use: Dict[int, int] = {}

    def charge(self, steps: int = 0, read: int = 0, built: int = 0) -> None:
        super().charge(steps, read, built)
        self.running = self.running.add(Cost(steps, read, built))
        for dim in C.DIMS:
            if self.running.get(dim) > self.ceilings[dim]:
                raise CeilingExceeded(f"{dim} {self.running.get(dim)} > {self.ceilings[dim]}")

    def _op(self, name: str, args: Sequence[object]) -> object:
        for a in args:
            if not isinstance(a, (int, bool)):
                raise TypeError(f"{name} on {a!r}")
        out = OPS[name](*args)
        if isinstance(out, int) and not isinstance(out, bool) and not 0 <= out < 2**64:
            raise ArithmeticError(f"model program bug: {name}{tuple(args)} = {out} leaves U64")
        return out

    def _checked(self, name: str, a: object, b: object) -> object:
        assert isinstance(a, int) and isinstance(b, int)
        out = a + b if name == "add" else a - b
        return out if 0 <= out < 2**64 else NONE

    def _unwrap(self, opt: object, code: str) -> object:
        if opt is NONE:
            self.charge(C.OWN_STEP)
            raise Obstruction(code)
        return opt

    def _fail(self, code: str) -> Never:
        raise Obstruction(code)

    def _lst(self, items: List[object], mx: int) -> object:
        return BoundedList(items, mx)

    def _lst_get(self, lst: object, i: object) -> object:
        assert isinstance(lst, list) and isinstance(i, int)
        return lst[i] if 0 <= i < len(lst) else NONE

    def _lst_len(self, lst: object) -> object:
        assert isinstance(lst, list)
        return len(lst)

    def _lst_append(self, lst: object, item: object) -> object:
        assert isinstance(lst, list)
        mx = getattr(lst, "max", None)
        if mx is not None and len(lst) + 1 > mx:
            # Static prices a list at its declared maximum; a longer list would escape the bound.
            raise ValueError(f"append past the list's declared maximum {mx}")
        self.charge_cost(C.list_shell(len(lst) + 1))
        return lst + [item] if mx is None else BoundedList(lst + [item], mx)

    def _field(self, v: object, name: str) -> object:
        assert isinstance(v, L.View)
        if isinstance(v.ty, L.Vector) and name == "end":
            return v.vec_end()
        return v.scalar(name)

    def _vget(self, v: object, i: object) -> object:
        assert isinstance(v, L.View) and isinstance(i, int)
        return v.vec_elem(i) if 0 <= i < v.vec_end() else NONE

    def _take(self, s: object, start: object, width: int) -> object:
        assert isinstance(s, L.Span) and isinstance(start, int)
        if not 0 <= start <= start + width <= len(s):
            return NONE
        return L.Span(s.base, s.start + start, s.start + start + width, width)

    def _word_at(self, s: object, i: object) -> object:
        assert isinstance(s, L.Span) and isinstance(i, int)
        lo = s.start + 8 * i
        chunk = s.base[lo : min(lo + 8, s.end)] if 0 <= i and lo < s.end else b""
        return int.from_bytes(chunk + bytes(8 - len(chunk)), "big")

    def _count_byte(self, s: object, b: int) -> object:
        assert isinstance(s, L.Span)
        return s.data().count(bytes([b]))

    def _find_byte(self, s: object, b: int) -> object:
        assert isinstance(s, L.Span)
        at = s.data().find(bytes([b]))
        return NONE if at < 0 else at

    def _sub_view(self, v: object, name: str) -> object:
        assert isinstance(v, L.View)
        return v.sub(name)

    def _aget(self, v: object, i: object) -> object:
        assert isinstance(v, L.View) and isinstance(v.ty, L.Array) and isinstance(i, int)
        return v.elem(i) if 0 <= i < v.ty.n else NONE

    def _span_len(self, s: object) -> object:
        assert isinstance(s, L.Span)
        return len(s)

    def _span_byte(self, s: object, i: object) -> object:
        assert isinstance(s, L.Span) and isinstance(i, int)
        return s.base[s.start + i] if 0 <= i < len(s) else NONE

    def _byte_range(self, s: object, a: object, b: object) -> object:
        assert isinstance(s, L.Span) and isinstance(a, int) and isinstance(b, int)
        if not 0 <= a <= b <= len(s):
            return NONE
        return L.Span(s.base, s.start + a, s.start + b, s.bound)

    def _view_eq(self, a: object, b: object) -> object:
        if isinstance(a, L.View) and isinstance(b, L.View) and _fixed(a.ty) and _fixed(b.ty):
            # Compare only the bits each view selects, wherever it sits in its atom.
            w = a.ty.bits
            return w == b.ty.bits and L.read_bits(a.base, a.bit, w) == L.read_bits(b.base, b.bit, w)
        return _bytes_of(a) == _bytes_of(b)

    def _id_eq(self, a: object, b: object) -> object:
        assert isinstance(a, bytes) and isinstance(b, bytes)
        return a == b

    def _build(self, ty: L.Struct, fields: Dict[str, object], tail: Sequence[object]) -> object:
        data = b"".join(_bytes_of(t) for t in tail)
        atom = L.encode(ty, _plain(fields), data)
        return L.View(atom, 0, ty, ty.max_bytes())

    def _push(self, arena: Arena, fields: Dict[str, object], tail: Sequence[object]) -> Tuple[Arena, object]:
        data = b"".join(_bytes_of(t) for t in tail)
        if arena.ty.tail_max is not None and len(data) > arena.ty.tail_max:
            raise ArithmeticError("model program bug: tail over its maximum")
        arena.alive = False
        nxt = Arena(arena.ty, arena.cap, arena.items)
        if len(arena.items) >= arena.cap:
            return nxt, NONE
        arena.items.append(L.encode(arena.ty, _plain(fields), data))
        return nxt, len(arena.items) - 1

    def _arena_get(self, arena: Arena, i: object) -> object:
        assert isinstance(i, int)
        if not 0 <= i < len(arena.items):
            return NONE
        return L.View(arena.items[i], 0, arena.ty, arena.ty.max_bytes())

    def _if(self, cond: object, then: Callable[[], object], other: Callable[[], object]) -> object:
        if not isinstance(cond, bool):
            raise TypeError(f"if on {cond!r}")
        return then() if cond else other()

    def _loop(self, bound: int, count: object, state: object, body: Callable[[object, object], object]) -> object:
        assert isinstance(count, int)
        if count > bound:
            self.charge(C.OWN_STEP)
            raise Obstruction("ResourceLimitExceeded", f"loop of {count} over bound {bound}")
        for i in range(count):
            self.charge(C.FOLD_ROUND)
            state = body(i, state)
        return state

    def _phased(
        self,
        state: Dict[str, object],
        phases: Dict[int, Tuple[int, Callable[[Dict[str, object]], Dict[str, object]]]],
        done: int,
        total: int,
        code: str,
    ) -> Dict[str, object]:
        used = {p: 0 for p in phases}
        self.phase_use = used
        rounds = 0
        while True:
            self.charge(1)  # the dispatch: `total + 1` covers one per round and the final stop
            phase = state["phase"]
            if phase == done:
                return state
            if rounds == total:
                raise Obstruction(code, f"{total} rounds without stop")
            assert isinstance(phase, int)
            budget, step = phases[phase]
            if used[phase] >= budget:
                raise Obstruction(code, f"phase {phase} budget {budget} spent")
            rounds += 1
            used[phase] += 1
            self.charge(C.OWN_STEP + C.LOCAL_READ)  # the call of the step function
            state = step(state)


def _plain(fields: Dict[str, object]) -> Dict[str, L.Value]:
    out = _plain_value(fields)
    assert isinstance(out, dict)
    return out


def _plain_value(v: object) -> L.Value:
    """A literal with every view of a fixed layout (array, vector or struct) replaced by the
    value it shows, at any depth: inside arrays, vector items and nested field maps."""
    if isinstance(v, L.View) and _fixed(v.ty):
        return L._decode(v.ty, v.base, v.bit)
    if isinstance(v, dict):
        return {k: _plain_value(x) for k, x in v.items()}
    if isinstance(v, list):
        return [_plain_value(x) for x in v]
    return v  # type: ignore[return-value]


def _fixed(ty: object) -> bool:
    """A layout of fixed size: anything but a struct with a tail."""
    return not (isinstance(ty, L.Struct) and ty.tail_max is not None)


def _bytes_of(v: object) -> bytes:
    if isinstance(v, L.Span):
        return v.data()
    if isinstance(v, L.View):
        if v.bit != 0:
            raise TypeError("only a whole-atom view has bytes in this model")
        return v.base
    if isinstance(v, bytes):
        return v
    raise TypeError(f"no bytes in {v!r}")


def _static_elem(e: object) -> object:
    """An element read statically: a scalar value, or a view of an aggregate ("Access")."""
    return SYM if L.is_scalar(e) else SView(e, (e.bits + 7) // 8)  # type: ignore[arg-type, attr-defined]


def _handles(v: object) -> Iterator[Arena]:
    """Every arena handle inside an arm's result."""
    if isinstance(v, dict):
        for x in v.values():
            yield from _handles(x)
    elif isinstance(v, tuple):
        for x in v:
            yield from _handles(x)
    elif isinstance(v, Arena):
        yield v


class Static(Machine):
    """Evaluates by structure on abstract values; the result is the compiler's bound."""

    static = True

    def __init__(self) -> None:
        super().__init__()
        self.arenas: List[Arena] = []

    # -- static linearity (reference "Linearity" 1, 2 and 5) --
    def _new_arena(self, ty: L.Struct, cap: int) -> Arena:
        a = Arena(ty, cap)
        self.arenas.append(a)
        return a

    def _fresh(self, like: Arena) -> Arena:
        return self._new_arena(like.ty, like.cap)

    def _alive(self) -> List[bool]:
        return [a.alive for a in self.arenas]

    def _restore(self, snap: List[bool]) -> None:
        for a, alive in zip(self.arenas, snap):
            a.alive = alive

    def _arms(self, arms: Sequence[Callable[[], object]]) -> Tuple[List[Acc], object]:
        """Evaluate each arm from the same linearity state; a handle is dead after the branch
        if any arm consumed it, and differing result handles join into a fresh one."""
        before = self._alive()
        accs: List[Acc] = []
        out: object = NEVER
        dead = [False] * len(before)
        for arm in arms:
            self._restore(before)
            acc, value = self._sub_acc(arm)
            for h in _handles(value):
                h.use()  # an arm may return only handles live at its exit
            accs.append(acc)
            dead = [d or not a.alive for d, a in zip(dead, self.arenas)]
            out = merge(out, value, self._fresh)
        self._restore([b and not d for b, d in zip(before, dead)])
        return accs, out

    def _sub_acc(self, fn: Callable[[], object]) -> Tuple[Acc, object]:
        saved = self.acc
        self.acc = {}
        try:
            value = fn()
        finally:
            sub, self.acc = self.acc, saved
        return sub, value

    def _add_acc(self, sub: Acc, times: int = 1) -> None:
        for term, c in sub.items():
            t = self.acc.setdefault(term, Cost())
            t.steps += c.steps * times
            t.read += c.read * times
            t.built += c.built * times

    def _add_max(self, arms: Sequence[Acc]) -> None:
        """Per-dimension maximum of the arms, attributed to the terms of the arm that wins."""
        for dim in C.DIMS:
            best = max(arms, key=lambda a: sum(c.get(dim) for c in a.values()))
            for term, c in best.items():
                t = self.acc.setdefault(term, Cost())
                setattr(t, dim, t.get(dim) + c.get(dim))

    def _op(self, name: str, args: Sequence[object]) -> object:
        return SYM

    def _checked(self, name: str, a: object, b: object) -> object:
        return SYM

    def _unwrap(self, opt: object, code: str) -> object:
        # The none arm is a Fail (1 step); the some arm binds (already charged).
        sub_fail, _ = self._sub_acc(lambda: self.charge(C.OWN_STEP))
        self._add_max([sub_fail, {}])
        return opt

    def _fail(self, code: str) -> Never:
        return NEVER

    def _lst(self, items: List[object], mx: int) -> object:
        item: object = NEVER
        for x in items:
            item = merge(item, abstract(x))
        return SList(item, mx)

    def _lst_get(self, lst: object, i: object) -> object:
        assert isinstance(lst, SList)
        return lst.item

    def _lst_len(self, lst: object) -> object:
        return SYM

    def _lst_append(self, lst: object, item: object) -> object:
        assert isinstance(lst, SList)
        self.charge_cost(C.list_shell(lst.max))
        return SList(merge(lst.item, abstract(item)), lst.max)

    def _field(self, v: object, name: str) -> object:
        return SYM

    def _vget(self, v: object, i: object) -> object:
        assert isinstance(v, SView) and isinstance(v.ty, L.Vector)
        return _static_elem(v.ty.elem)

    def _take(self, s: object, start: object, width: int) -> object:
        assert isinstance(s, SSpan)
        return SSpan(width)

    def _word_at(self, s: object, i: object) -> object:
        return SYM

    def _count_byte(self, s: object, b: int) -> object:
        return SYM

    def _find_byte(self, s: object, b: int) -> object:
        return SYM

    def _sub_view(self, v: object, name: str) -> object:
        assert isinstance(v, SView) and isinstance(v.ty, L.Struct)
        _, fty = v.ty.offset(name)
        if fty is L.TAIL:
            return SSpan(v.ty.tail_max or 0)
        return SView(fty, (fty.bits + 7) // 8)

    def _aget(self, v: object, i: object) -> object:
        assert isinstance(v, SView) and isinstance(v.ty, L.Array)
        return _static_elem(v.ty.elem)

    def _span_len(self, s: object) -> object:
        return SYM

    def _span_byte(self, s: object, i: object) -> object:
        return SYM

    def _byte_range(self, s: object, a: object, b: object) -> object:
        assert isinstance(s, SSpan)
        return s

    def _view_eq(self, a: object, b: object) -> object:
        return SYM

    def _id_eq(self, a: object, b: object) -> object:
        return SYM

    def _build(self, ty: L.Struct, fields: Dict[str, object], tail: Sequence[object]) -> object:
        return SView(ty, ty.max_bytes())

    def _push(self, arena: Arena, fields: Dict[str, object], tail: Sequence[object]) -> Tuple[Arena, object]:
        arena.alive = False  # push consumes the handle on every path the compiler sees
        return self._fresh(arena), SYM

    def _arena_get(self, arena: Arena, i: object) -> object:
        return SView(arena.ty, arena.ty.max_bytes())

    def if_join(self, arms: Sequence[Callable[[], object]]) -> object:
        """Several arms (a `match`): per-dimension maximum, joined values."""
        accs, out = self._arms(arms)
        self._add_max(accs)
        return out

    def _if(self, cond: object, then: Callable[[], object], other: Callable[[], object]) -> object:
        accs, out = self._arms([then, other])
        self._add_max(accs)
        return out

    def _loop(self, bound: int, count: object, state: object, body: Callable[[object, object], object]) -> object:
        start = abstract(state)
        # The body gets its own copy, so a body that updates its state in place cannot change
        # the snapshot the round's output is compared with.
        sub, out = self._sub_acc(lambda: body(SYM, abstract(start)))
        sub.setdefault(self.term_name, Cost()).steps += C.FOLD_ROUND
        self._add_acc(sub, bound)
        self._add_max([{}, {self.term_name: Cost(steps=C.OWN_STEP)}])  # the bound-exceeded Fail arm
        _same_shape(start, abstract(out), "loop")
        return merge(start, abstract(out), self._fresh)

    def _phased(
        self,
        state: Dict[str, object],
        phases: Dict[int, Tuple[int, Callable[[Dict[str, object]], Dict[str, object]]]],
        done: int,
        total: int,
        code: str,
    ) -> Dict[str, object]:
        start = abstract(state)
        out: object = start
        assert isinstance(start, dict)
        before = self._alive()
        dead = [False] * len(before)
        for _, (budget, step) in phases.items():
            self._restore(before)
            sub, res = self._sub_acc(lambda step=step: step(abstract(start)))  # type: ignore[misc]
            sub.setdefault(self.term_name, Cost()).steps += C.OWN_STEP + C.LOCAL_READ  # the call
            self._add_acc(sub, budget)
            _same_shape(start, abstract(res), "phased fold")
            dead = [d or not a.alive for d, a in zip(dead, self.arenas)]
            out = merge(out, abstract(res), self._fresh)
        # As for branch arms (`_arms`): a handle any phase consumed is dead after the fold.
        self._restore([b and not d for b, d in zip(before, dead)])
        self.charge(total + 1)  # reference: "plus `total + 1`" dispatches
        assert isinstance(out, dict)
        return out
