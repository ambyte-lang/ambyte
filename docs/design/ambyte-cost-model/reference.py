"""The test oracle: the expected outcome of a ReplaceRange, from plain bytes and the tree's shape.

Independent of `rope.py`'s edit logic, not of all its inputs: it takes the sizing values from
`rope.Config` (chunk target, fan-out, maximum height) and reads the tree through
`ropeutil.read_tree`, which decodes leaves and their paths with the environment `rope.make_env`
builds. It applies the contract and the fill policy as the README states them.
Deliberate departures from today's contract are encoded here, each named.
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import List, Optional

from rope import Config
from ropeutil import LeafAt


@dataclass(frozen=True)
class Expected:
    code: str  # "Committed" or the obstruction
    height: Optional[int] = None  # the new tree's height when committed (0 also for empty)
    departure: str = ""  # set when a departure from today's contract decides the outcome


def _boundary(text: bytes, x: int) -> bool:
    return x == len(text) or text[x] & 0xC0 != 0x80


def _leaf_at(leaves: List[LeafAt], p: int, size: int) -> LeafAt:
    """The leaf the selector follows for offset p: the one holding byte p; the last at the end."""
    if p == size:
        return leaves[-1]
    return next(x for x in leaves if x.start <= p < x.start + x.length)


def _ceil(a: int, b: int) -> int:
    return -(-a // b)


def predict(cfg: Config, text: bytes, leaves: List[LeafAt], height: int, a: int, b: int, r: bytes) -> Expected:
    """Obstructions in the program's statement order (departure D1), then the fill policy."""
    if a > b:
        return Expected("RangeOrderInvalid")
    try:
        r.decode("utf-8")
    except UnicodeDecodeError:
        return Expected("ReplacementNotUtf8")
    if b > len(text):
        return Expected("RangeOutOfBounds")
    if not (_boundary(text, a) and _boundary(text, b)):
        return Expected("Utf8BoundaryInvalid")
    if not leaves:
        return Expected("NoOp") if r == b"" else Expected("Committed", 0 if _ceil(len(r), cfg.chunk_target) <= 1 else 1)
    left, right = _leaf_at(leaves, a, len(text)), _leaf_at(leaves, b, len(text))
    siblings = left.path[-1][0] == right.path[-1][0] and right.path[-1][1] == left.path[-1][1] + 1 if left.path else False
    departure = ""
    if text[a:b] == r:
        if left is right or siblings:
            return Expected("NoOp")
        departure = "D2: identical bytes over leaves that are neither one leaf nor two adjacent siblings commit"
    return _shape(cfg, leaves, height, left, right, a, b, r, departure)


def _shape(cfg: Config, leaves: List[LeafAt], h: int, left: LeafAt, right: LeafAt, a: int, b: int, r: bytes,
           departure: str) -> Expected:
    """The no-minimum-fill policy, level by level from the leaves up."""
    n = (a - left.start) + len(r) + (right.start + right.length - b)
    mc, mh = _ceil(n, cfg.chunk_target), 0
    for d in range(h, 0, -1):
        _, slot_l, _ = left.path[d - 1]
        _, slot_r, count_r = right.path[d - 1]
        nseq = slot_l + mc + (count_r - slot_r - 1)
        level_height = h + 1 - d
        if d == 1 and nseq == 1:
            mc, mh = 1, level_height - 1
        else:
            mc, mh = _ceil(nseq, cfg.fanout), level_height
    if mc <= 1:
        return Expected("Committed", mh if mc == 1 else 0, departure)
    if mh >= cfg.max_height:
        return Expected("ResourceLimitExceeded", None, departure)
    return Expected("Committed", mh + 1, departure)
