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


def merge(a: object, b: object) -> object:
    """The static join of two arm results."""
    if isinstance(a, Never):
        return b
    if isinstance(b, Never):
        return a
    if isinstance(a, dict) and isinstance(b, dict):
        if a.keys() != b.keys():
            raise TypeError(f"arms build records of different shapes: {sorted(a)} vs {sorted(b)}")
        return {k: merge(a[k], b[k]) for k in a}
    if isinstance(a, tuple) and isinstance(b, tuple) and len(a) == len(b):
        return tuple(merge(x, y) for x, y in zip(a, b))
    if isinstance(a, SList) and isinstance(b, SList):
        return SList(merge(a.item, b.item), max(a.max, b.max))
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

    # -- scalars (Ambyte: "Operation on scalars ... 1 step, 0 bytes"; operands are local reads) --
    def op(self, name: str, *args: object) -> object:
        self.charge(1 + C.LOCAL_READ * len(args))
        return self._op(name, args)

    def sel(self, c: object, a: object, b: object) -> object:
        return self.op("select", c, a, b)

    def checked(self, name: str, a: object, b: object) -> object:
        """`checkedAdd`/`checkedSub` on U64: an Option, one step (Operations table)."""
        self.charge(1 + 2 * C.LOCAL_READ)
        return self._checked(name, a, b)

    # -- Option and failure (v2: Match own 1, scrutinee read, binder 1; Fail own 1) --
    def unwrap(self, opt: object, code: str) -> object:
        self.charge(1 + C.LOCAL_READ + 1)
        return self._unwrap(opt, code)

    def fail(self, code: str) -> Never:
        self.charge(C.OWN_STEP)
        return self._fail(code)

    def require(self, cond: object, code: str) -> None:
        self.if_(cond, lambda: None, lambda: self.fail(code))

    # -- records and lists (v2 shells) --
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

    # -- views (Ambyte "Reading through a view"; cost rows 2-6) --
    def field(self, v: object, name: str) -> object:
        self.charge(1 + C.LOCAL_READ)
        return self._field(v, name)

    def sub(self, v: object, name: str) -> object:
        self.charge(1 + C.LOCAL_READ)
        return self._sub_view(v, name)

    def aget(self, v: object, i: object) -> object:
        self.charge(1 + 2 * C.LOCAL_READ)
        return self._aget(v, i)

    def span_len(self, s: object) -> object:
        self.charge(1 + C.LOCAL_READ)
        return self._span_len(s)

    def span_byte(self, s: object, i: object) -> object:
        self.charge(1 + 2 * C.LOCAL_READ)
        return self._span_byte(s, i)

    def byte_range(self, s: object, a: object, b: object) -> object:
        self.charge(1 + 3 * C.LOCAL_READ)
        return self._byte_range(s, a, b)

    def as_u64(self, s: object) -> object:
        """`s.as<U64>()` (checks of a plain type: its length, 1) then the field read (1)."""
        self.charge(1 + C.LOCAL_READ + 1)
        return self._as_u64(s)

    def view_eq(self, a: object, b: object) -> object:
        """Compare two views: 1 per word of the longer static bound."""
        self.charge(L.words(max(self._bound(a), self._bound(b))) + 2 * C.LOCAL_READ)
        return self._view_eq(a, b)

    def id_eq(self, a: object, b: object) -> object:
        """`==` on two 32-byte ids: 1 per word (4) (Ambyte, "Compare two ... byte strings")."""
        self.charge(L.words(32) + 2 * C.LOCAL_READ)
        return self._id_eq(a, b)

    # -- builds and arenas --
    def build_cost(self, ty: L.Struct, fields: Dict[str, object], tail: Sequence[object]) -> Cost:
        """Build a struct: 1 per scalar field or element; 1 per word of each span copied."""
        steps = 0
        for name, fty in ty.fields:
            n = fty.n if isinstance(fty, L.Array) else 1
            val = fields[name]
            if isinstance(val, (L.View, SView)):
                steps += L.words(val.bound) + C.LOCAL_READ  # "1 per word of each field copied from a view"
                continue
            steps += n * (1 + C.LOCAL_READ)
            if isinstance(val, list) and len(val) != n:
                raise ValueError(f"{ty.name}.{name} needs {n} items")
        tail_bound = 0
        for span in tail:
            steps += L.words(self._bound(span)) + C.LOCAL_READ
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
        return Arena(ty, cap)

    def push(self, arena: Arena, fields: Dict[str, object], tail: Sequence[object] = ()) -> Tuple[Arena, object]:
        arena.use()
        c = self.build_cost(arena.ty, fields, tail)
        self.charge(c.steps + C.LOCAL_READ)  # push: "the steps to build the element and no further bytes"
        return self._push(arena, fields, tail)

    def arena_get(self, arena: Arena, i: object) -> object:
        arena.use()
        self.charge(1 + 2 * C.LOCAL_READ)
        return self._arena_get(arena, i)

    # -- control --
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
        """A phased fold ("Folds with phase budgets") over `state['phase']`."""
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

    def _as_u64(self, s: object) -> object:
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
        return items

    def _lst_get(self, lst: object, i: object) -> object:
        assert isinstance(lst, list) and isinstance(i, int)
        return lst[i] if 0 <= i < len(lst) else NONE

    def _lst_len(self, lst: object) -> object:
        assert isinstance(lst, list)
        return len(lst)

    def _lst_append(self, lst: object, item: object) -> object:
        assert isinstance(lst, list)
        self.charge_cost(C.list_shell(len(lst) + 1))
        return lst + [item]

    def _field(self, v: object, name: str) -> object:
        assert isinstance(v, L.View)
        return v.scalar(name)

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

    def _as_u64(self, s: object) -> object:
        assert isinstance(s, L.Span)
        return int.from_bytes(s.data(), "big") if len(s) == 8 else NONE

    def _view_eq(self, a: object, b: object) -> object:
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
        for _ in range(total):
            self.charge(1)  # dispatch: "plus one step per round ... the final stop round included"
            phase = state["phase"]
            if phase == done:
                return state
            assert isinstance(phase, int)
            budget, step = phases[phase]
            if used[phase] >= budget:
                raise Obstruction(code, f"phase {phase} budget {budget} spent")
            used[phase] += 1
            state = step(state)
        raise Obstruction(code, f"{total} rounds without stop")


def _plain(fields: Dict[str, object]) -> Dict[str, L.Value]:
    out: Dict[str, L.Value] = {}
    for k, v in fields.items():
        if isinstance(v, L.View) and isinstance(v.ty, L.Array):
            out[k] = [v.elem(i) for i in range(v.ty.n)]
        else:
            out[k] = v  # type: ignore[assignment]
    return out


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


class Static(Machine):
    """Evaluates by structure on abstract values; the result is the compiler's bound."""

    static = True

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

    def _sub_view(self, v: object, name: str) -> object:
        assert isinstance(v, SView) and isinstance(v.ty, L.Struct)
        _, fty = v.ty.offset(name)
        if fty is L.TAIL:
            return SSpan(v.ty.tail_max or 0)
        return SView(fty, (fty.bits + 7) // 8)

    def _aget(self, v: object, i: object) -> object:
        return SYM

    def _span_len(self, s: object) -> object:
        return SYM

    def _span_byte(self, s: object, i: object) -> object:
        return SYM

    def _byte_range(self, s: object, a: object, b: object) -> object:
        assert isinstance(s, SSpan)
        return s

    def _as_u64(self, s: object) -> object:
        return SYM

    def _view_eq(self, a: object, b: object) -> object:
        return SYM

    def _id_eq(self, a: object, b: object) -> object:
        return SYM

    def _build(self, ty: L.Struct, fields: Dict[str, object], tail: Sequence[object]) -> object:
        return SView(ty, ty.max_bytes())

    def _push(self, arena: Arena, fields: Dict[str, object], tail: Sequence[object]) -> Tuple[Arena, object]:
        # Linearity is enforced on executed paths by Concrete; a static handle is a token.
        return arena, SYM

    def _arena_get(self, arena: Arena, i: object) -> object:
        return SView(arena.ty, arena.ty.max_bytes())

    def if_join(self, arms: Sequence[Callable[[], object]]) -> object:
        """Several arms (a `match`): per-dimension maximum, joined values."""
        accs, out = [], NEVER  # type: Tuple[List[Acc], object]
        for arm in arms:
            acc, value = self._sub_acc(arm)
            accs.append(acc)
            out = merge(out, value)
        self._add_max(accs)
        return out

    def _if(self, cond: object, then: Callable[[], object], other: Callable[[], object]) -> object:
        a_acc, a = self._sub_acc(then)
        b_acc, b = self._sub_acc(other)
        self._add_max([a_acc, b_acc])
        return merge(a, b)

    def _loop(self, bound: int, count: object, state: object, body: Callable[[object, object], object]) -> object:
        start = abstract(state)
        sub, out = self._sub_acc(lambda: body(SYM, start))
        sub.setdefault(self.term_name, Cost()).steps += C.FOLD_ROUND
        self._add_acc(sub, bound)
        self._add_max([{}, {self.term_name: Cost(steps=C.OWN_STEP)}])  # the bound-exceeded Fail arm
        return merge(start, abstract(out))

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
        for _, (budget, step) in phases.items():
            sub, res = self._sub_acc(lambda step=step: step(dict(start)))  # type: ignore[misc]
            self._add_acc(sub, budget)
            out = merge(out, abstract(res))
        self.charge(total)  # "plus 1 per round", rounds bounded by `total`
        assert isinstance(out, dict)
        return out
