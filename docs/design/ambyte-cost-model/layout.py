"""Layout types of the proposed Ambyte design: sizes, MSB-first bit layout, validity and views.

Model of a proposal (docs/design/ambyte-language.md, "Layout types" and "Views"),
not a compiler. Every rule cites the section it models.
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import Dict, List, Optional, Sequence, Tuple, Union


class Malformed(Exception):
    """A bit pattern that is not a valid value of its layout type."""


def words(byte_count: int) -> int:
    """64-bit words, rounded up ("Cost schedule": "Words means 64-bit words, rounded up")."""
    return (byte_count * 8 + 63) // 64


@dataclass(frozen=True)
class Scalar:
    """`Bool`, `U8`..`U64`, `Bits<N>`: every pattern valid ("Scalars")."""

    name: str
    bits: int

    def checks(self) -> int:
        return 0


@dataclass(frozen=True)
class Count:
    """`Count<N>`: 0..N in the fewest bits; checked when N+1 is not a power of two."""

    n: int

    @property
    def bits(self) -> int:
        return max(1, self.n.bit_length())

    @property
    def name(self) -> str:
        return f"Count<{self.n}>"

    def checked(self) -> bool:
        return (self.n + 1) & self.n != 0

    def checks(self) -> int:
        return 1 if self.checked() else 0


@dataclass(frozen=True)
class Array:
    """`Array<T, N>`: N values back to back ("Arrays")."""

    elem: "Layout"
    n: int

    @property
    def bits(self) -> int:
        return self.elem.bits * self.n

    @property
    def name(self) -> str:
        return f"Array<{self.elem.name},{self.n}>"

    def checks(self) -> int:
        return self.n * self.elem.checks()


@dataclass(frozen=True)
class Vector:
    """`Vector<T, N>` = `struct { items: Array<T, N>, end: Count<N> }` (reference, "Offsets").

    Valid when `end <= N`, every element below `end` is valid and every bit of `items`
    at element index `end` or above is zero (reference, "Validity"), so one logical
    value has one encoding.
    """

    elem: "Layout"
    n: int

    @property
    def count(self) -> Count:
        return Count(self.n)

    @property
    def items_bits(self) -> int:
        return self.elem.bits * self.n

    @property
    def bits(self) -> int:
        return self.items_bits + self.count.bits

    @property
    def name(self) -> str:
        return f"Vector<{self.elem.name},{self.n}>"

    def checks(self) -> int:
        """checks(Count<N>) + N * checks(T) + one per 64 bits of capacity (reference, "Check cost")."""
        return self.count.checks() + self.n * self.elem.checks() + (self.items_bits + 63) // 64


@dataclass(frozen=True)
class Struct:
    """A packed nominal struct, optionally ending in `tail Array<U8, max=N>` ("Structs", "Tails")."""

    name: str
    fields: Tuple[Tuple[str, "Layout"], ...]
    tail_max: Optional[int] = None

    def __post_init__(self) -> None:
        if self.tail_max is not None and self.fixed_bits % 8 != 0:
            raise ValueError(f"{self.name}: a tail needs a whole-byte fixed part")

    @property
    def fixed_bits(self) -> int:
        return sum(t.bits for _, t in self.fields)

    @property
    def bits(self) -> int:
        if self.tail_max is not None:
            raise ValueError(f"{self.name} has a tail and no sizeof")
        return self.fixed_bits

    def fixed_bytes(self) -> int:
        return (self.fixed_bits + 7) // 8

    def max_bytes(self) -> int:
        return self.fixed_bytes() + (self.tail_max or 0)

    def padded(self) -> bool:
        return self.fixed_bits % 8 != 0

    def offset(self, field: str) -> Tuple[int, "Layout"]:
        at = 0
        for name, ty in self.fields:
            if name == field:
                return at, ty
            at += ty.bits
        if field == "tail" and self.tail_max is not None:
            return self.fixed_bits, TAIL
        raise KeyError(f"{self.name}.{field}")

    def checks(self) -> int:
        """Field checks only (used when nested); see `atom_checks` for a stored atom."""
        return sum(t.checks() for _, t in self.fields)

    def atom_checks(self) -> int:
        """Steps to validate a byte string as this type: `1 + checks(T)` (reference, "Check cost").

        The one step covers the length and the padding; a tail adds nothing beyond the
        length. (The note's Validity table lists padding as its own step; see README.)
        """
        return 1 + self.checks()


TAIL = Scalar("tail", 0)
Layout = Union[Scalar, Count, Array, Vector, Struct]

BOOL = Scalar("Bool", 1)
U8 = Scalar("U8", 8)
U16 = Scalar("U16", 16)
U32 = Scalar("U32", 32)
U64 = Scalar("U64", 64)


def bits_t(n: int) -> Scalar:
    return Scalar(f"Bits<{n}>", n)


Value = Union[int, bool, bytes, List["Value"], Dict[str, "Value"]]


def _encode_into(ty: Layout, value: Value, acc: List[Tuple[int, int]]) -> None:
    if isinstance(ty, (Scalar, Count)):
        if not isinstance(value, (int, bool)):
            raise TypeError(f"{ty.name} needs an integer")
        v = int(value)
        limit = ty.n if isinstance(ty, Count) else (1 << ty.bits) - 1
        if v < 0 or v > limit:
            raise ValueError(f"{v} does not fit {ty.name}")
        acc.append((v, ty.bits))
    elif isinstance(ty, Array):
        if not isinstance(value, list) or len(value) != ty.n:
            raise ValueError(f"{ty.name} needs {ty.n} items")
        for item in value:
            _encode_into(ty.elem, item, acc)
    elif isinstance(ty, Vector):
        if not isinstance(value, dict):
            raise TypeError(f"{ty.name} needs items and end")
        items, end = value["items"], value["end"]
        if not isinstance(items, list) or not isinstance(end, int) or not 0 <= end <= ty.n or len(items) > ty.n:
            raise ValueError(f"{ty.name}: bad items or end")
        if len(items) < ty.n:
            items = items + [_zero(ty.elem)] * (ty.n - len(items))
        for i, item in enumerate(items):
            if i >= end and item != _zero(ty.elem):
                raise ValueError(f"{ty.name}: element {i} past end is not zero")
            _encode_into(ty.elem, item, acc)
        _encode_into(ty.count, end, acc)
    else:
        if not isinstance(value, dict):
            raise TypeError(f"{ty.name} needs a field map")
        for name, fty in ty.fields:
            _encode_into(fty, value[name], acc)


def _zero(ty: "Layout") -> Value:
    if isinstance(ty, (Scalar, Count)):
        return 0
    if isinstance(ty, Array):
        return [_zero(ty.elem)] * ty.n
    if isinstance(ty, Vector):
        return {"items": [_zero(ty.elem)] * ty.n, "end": 0}
    return {name: _zero(f) for name, f in ty.fields}


def encode(ty: Struct, value: Dict[str, Value], tail: bytes = b"") -> bytes:
    """The one canonical encoding: fields MSB-first, zero pad to a byte, then the tail."""
    acc: List[Tuple[int, int]] = []
    _encode_into(ty, value, acc)
    total, width = 0, 0
    for v, n in acc:
        total = (total << n) | v
        width += n
    pad = (-width) % 8
    fixed = (total << pad).to_bytes((width + pad) // 8, "big") if width else b""
    if ty.tail_max is None:
        if tail:
            raise ValueError(f"{ty.name} has no tail")
        return fixed
    if len(tail) > ty.tail_max:
        raise ValueError(f"{ty.name} tail over {ty.tail_max}")
    return fixed + bytes(tail)


def read_bits(buf: bytes, offset: int, width: int) -> int:
    """The unsigned big-endian integer of bits offset..offset+width-1, bit 0 = MSB of byte 0."""
    if width == 0:
        return 0
    first, last = offset // 8, (offset + width - 1) // 8
    chunk = int.from_bytes(buf[first : last + 1], "big")
    shift = (last + 1) * 8 - (offset + width)
    return (chunk >> shift) & ((1 << width) - 1)


def _decode(ty: Layout, buf: bytes, offset: int) -> Value:
    if isinstance(ty, (Scalar, Count)):
        v = read_bits(buf, offset, ty.bits)
        if isinstance(ty, Count) and v > ty.n:
            raise Malformed(f"{ty.name} holds {v}")
        return v
    if isinstance(ty, Array):
        return [_decode(ty.elem, buf, offset + i * ty.elem.bits) for i in range(ty.n)]
    if isinstance(ty, Vector):
        end = _decode(ty.count, buf, offset + ty.items_bits)
        assert isinstance(end, int)
        w = ty.elem.bits
        if read_bits(buf, offset + end * w, (ty.n - end) * w) != 0:
            raise Malformed(f"{ty.name}: bits past end {end} are not zero")
        return {"items": [_decode(ty.elem, buf, offset + i * w) for i in range(end)], "end": end}
    out: Dict[str, Value] = {}
    at = offset
    for name, fty in ty.fields:
        out[name] = _decode(fty, buf, at)
        at += fty.bits
    return out


def validate(ty: Struct, atom: bytes) -> None:
    """Every read and write check of a stored atom; raises `Malformed` ("Validity")."""
    fixed = ty.fixed_bytes()
    if ty.tail_max is None:
        if len(atom) != fixed:
            raise Malformed(f"{ty.name}: {len(atom)} bytes, need {fixed}")
    elif not fixed <= len(atom) <= ty.max_bytes():
        raise Malformed(f"{ty.name}: {len(atom)} bytes outside {fixed}..{ty.max_bytes()}")
    _decode(ty, atom, 0)
    pad = fixed * 8 - ty.fixed_bits
    if pad and read_bits(atom, ty.fixed_bits, pad) != 0:
        raise Malformed(f"{ty.name}: nonzero padding")


def decode(ty: Struct, atom: bytes) -> Tuple[Dict[str, Value], bytes]:
    validate(ty, atom)
    fields = _decode(ty, atom, 0)
    assert isinstance(fields, dict)
    return fields, atom[ty.fixed_bytes() :]


@dataclass(frozen=True)
class View:
    """A view: base bytes, a bit offset and a type; `bound` is the static bound in bytes ("Views")."""

    base: bytes
    bit: int
    ty: Layout
    bound: int

    def scalar(self, field: str) -> "int | bool":
        assert isinstance(self.ty, Struct)
        at, fty = self.ty.offset(field)
        return scalar_value(fty, read_bits(self.base, self.bit + at, fty.bits))

    def sub(self, field: str) -> "View | Span":
        assert isinstance(self.ty, Struct)
        at, fty = self.ty.offset(field)
        if fty is TAIL:
            # A tail is only ever the last field of a stored atom, so it runs to the end.
            return Span(self.base, (self.bit + at) // 8, len(self.base), self.ty.tail_max or 0)
        return View(self.base, self.bit + at, fty, (fty.bits + 7) // 8)

    def elem(self, i: int) -> "int | bool | View":
        """Element `i`: a value for a scalar element, a view for an aggregate one ("Access")."""
        assert isinstance(self.ty, Array)
        return self._element(self.ty.elem, i)

    def _element(self, e: "Layout", i: int) -> "int | bool | View":
        at = self.bit + i * e.bits
        if is_scalar(e):
            return scalar_value(e, read_bits(self.base, at, e.bits))
        return View(self.base, at, e, (e.bits + 7) // 8)

    def selected(self) -> bytes:
        """The bytes of the value this view selects, canonically padded: a whole atom for a view
        at bit 0 of a tailed struct, else its bits MSB-first with zero padding to a byte."""
        if isinstance(self.ty, Struct) and self.ty.tail_max is not None:
            if self.bit != 0:
                raise TypeError("only a whole-atom view of a tailed struct has bytes in this model")
            return self.base
        w = self.ty.bits
        pad = (-w) % 8
        return (read_bits(self.base, self.bit, w) << pad).to_bytes((w + pad) // 8, "big")

    def vec_end(self) -> int:
        assert isinstance(self.ty, Vector)
        return read_bits(self.base, self.bit + self.ty.items_bits, self.ty.count.bits)

    def vec_elem(self, i: int) -> "int | bool | View":
        """Element `i`: a value for a scalar element, a view for an aggregate one ("Access")."""
        assert isinstance(self.ty, Vector)
        return self._element(self.ty.elem, i)


@dataclass(frozen=True)
class Span:
    """`Span<max=N>`: whole bytes base[start:end], runtime length, static bound `bound`."""

    base: bytes
    start: int
    end: int
    bound: int

    def data(self) -> bytes:
        return self.base[self.start : self.end]

    def __len__(self) -> int:
        return self.end - self.start


def is_scalar(ty: Layout) -> bool:
    """A scalar or count: read as a value, never as a view."""
    return isinstance(ty, (Scalar, Count))


def scalar_value(ty: Layout, raw: int) -> "int | bool":
    """A read scalar: `Bool` reads as a boolean, every other scalar as an integer."""
    return bool(raw) if ty == BOOL else raw


def struct_view(ty: Struct, atom: bytes) -> View:
    return View(atom, 0, ty, ty.max_bytes())


def field_bounds(fields: Sequence[Tuple[str, Layout]]) -> int:
    return sum(t.bits for _, t in fields)
