"""Effects and identity intrinsics: Echo's cost templates, adapted to typed atoms.

Each function computes its charge once, from declared maxima only, and charges it
on either machine (principle 1: "the runtime charges the declared maximum"). Only
the value differs: real data on `Concrete`, abstract shapes on `Static`.
Adaptations of Echo's templates are numbered E1.. and listed in README.md.
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import Callable, Dict, List, Sequence, Tuple

import cost as C
import layout as L
import store as S
from cost import ID, Cost, shape
from machine import NEVER, SYM, Concrete, Machine, Obstruction, SAtom, SList, SSpan, SView, Static

Kinds = Dict[str, Tuple[bytes, L.Struct]]

NODE_ROW = ("record", (("nodeId", ID), ("nodeType", ID), ("atomType", ID), ("atom", "view")))
EDGE_ROW = ("record", (("edgeId", ID), ("from", "word"), ("node", "word"), ("slot", "word")))


def _v(ty: C.PType) -> int:
    return shape(ty)[2]


def _cs(ty: C.PType) -> int:
    return shape(ty)[0]


def _cb(ty: C.PType) -> int:
    return shape(ty)[1]


def match_atom(m: Machine, atom: object, arms: Dict[str, Callable[[object], object]], code: str = "MalformedRope") -> object:
    """`match row.atom { Kind(v) => ... }`: v2 match (own 1, scrutinee, binder 1) plus the arm."""
    m.charge(1 + C.LOCAL_READ + 1)
    if isinstance(m, Static):
        assert isinstance(atom, SAtom)
        return m.if_join([_arm(m, arms, k, v, code) for k, v in atom.kinds])
    kind, view = atom  # type: ignore[misc]
    if kind not in arms:
        return m.fail(code)
    return arms[kind](view)


def _arm(m: Machine, arms: Dict[str, Callable[[object], object]], kind: str, view: object, code: str) -> Callable[[], object]:
    if kind in arms:
        return lambda: arms[kind](view)
    return lambda: m.fail(code)


def read_atom(m: Machine, store: S.Store, node_id: object, kind: str, kinds: Kinds, warp: object) -> object:
    """node-atom-read, typed: checks(T) + base steps; the type's maximum + 448 read bytes (E1)."""
    tid, ty = kinds[kind]
    inp = ("record", (("nodeId", ID), ("typeId", ID), ("warpId", ID)))
    m.charge(steps=_v(inp) + ty.atom_checks() + 1, read=ty.max_bytes() + C.ATOM_READ_BYTES)
    if isinstance(m, Static):
        return SView(ty, ty.max_bytes())
    assert isinstance(node_id, bytes)
    node = store.nodes.get(node_id)
    if node is None:
        raise Obstruction("FactMissing", "atom read: node missing")
    if node.atom_type != tid:
        raise Obstruction("FactMalformed", "atom read: wrong atom type")
    try:
        L.validate(ty, node.atom)
    except L.Malformed as e:
        raise Obstruction("FactMalformed", f"atom read: {e}") from e
    return L.struct_view(ty, node.atom)


OUT_ITEM = ("record", (("edgeType", ID), ("to", ID)))


def outgoing(m: Machine, store: S.Store, node_id: object, edge_type: bytes, mx: int, max_scans: int) -> object:
    """outgoing-edge-read, as Echo's template (no atoms involved)."""
    out_t = ("list", OUT_ITEM, mx)
    inp = ("record", (("edgeType", ID), ("nodeId", ID), ("warpId", ID)))
    m.charge(
        steps=_v(inp) + max_scans + _cs(out_t) + _v(out_t) + 1,
        read=max_scans * C.OUTGOING_SCAN_BYTES + _cb(out_t) + C.OUTGOING_BYTES,
    )
    if isinstance(m, Static):
        return SList({"edgeType": SYM, "to": SYM}, mx)
    assert isinstance(node_id, bytes)
    if node_id not in store.nodes:
        raise Obstruction("FactMissing", "outgoing: source missing")
    edges = store.outgoing(node_id)
    if len(edges) > max_scans:
        raise Obstruction("ResourceLimitExceeded", "outgoing: scan bound")
    hits = [{"edgeType": e.edge_type, "to": e.to} for e in edges if e.edge_type == edge_type]
    if len(hits) > mx:
        raise Obstruction("ResourceLimitExceeded", "outgoing: edge bound")
    return hits


@dataclass(frozen=True)
class ClosureSpec:
    edge_types: Tuple[bytes, ...]
    kinds: Tuple[Tuple[str, int], ...]  # (kind, row limit)
    max_depth: int
    max_occurrences: int
    max_edges: int
    max_scans: int
    guide: C.PType


def closure_cost(spec: ClosureSpec, kinds: Kinds, helper: Cost) -> Cost:
    """Echo's closure template with per-kind atom terms (Ambyte "Closure read") (E2-E4)."""
    g, node, edge = spec.guide, NODE_ROW, EDGE_ROW
    occ = ("record", (("depth", "word"), ("edge", "word"), ("guide", g), ("node", "word")))
    cand = ("record", (("guide", g), ("depth", "word"), ("slot", "word"), ("parent", node), ("child", node)))
    nodes = sum(limit for _, limit in spec.kinds)
    inp = ("record", (("edgeTypes", ("list", ID, len(spec.edge_types))), ("guide", g), ("maxDepth", "word"), ("nodeId", ID), ("warpId", ID)))
    out = ("record", (("nodes", ("list", node, nodes)), ("edges", ("list", edge, spec.max_edges)), ("occurrences", ("list", occ, spec.max_occurrences))))
    occs, edges, scans = spec.max_occurrences, spec.max_edges, spec.max_scans
    ranges = occs * len(spec.edge_types)
    kind_steps = sum(limit * kinds[k][1].atom_checks() for k, limit in spec.kinds)
    kind_bytes = sum(limit * kinds[k][1].max_bytes() for k, limit in spec.kinds)
    steps = (
        _v(inp) + _v(out) + scans + _v(g) + _cs(g)
        + kind_steps + nodes * (_cs(node) + 2)
        + occs * (1 + _cs(g) + _cs(occ))
        + edges * (_cs(edge) + 2 * _cs(g) + 2 * _cs(node) + _cs(cand) + _v(cand) + 2)
        + scans * helper.steps
        + ranges
    )
    read = (
        scans * C.CLOSURE_SCAN_BYTES + _cb(g)
        + kind_bytes + nodes * (C.CLOSURE_NODE_BYTES + _cb(node))
        + occs * (_cb(g) + _cb(occ))
        + edges * (_cb(edge) + 2 * _cb(g) + 2 * _cb(node) + _cb(cand))
        + scans * (helper.built + helper.read)
        + C.CLOSURE_FIXED_BYTES + ranges * C.CLOSURE_RANGE_BYTES
    )
    return Cost(steps=steps, read=read)


Selector = Callable[[Machine, Dict[str, object]], Dict[str, object]]


def static_atom(spec: ClosureSpec, kinds: Kinds) -> SAtom:
    return SAtom(tuple((k, SView(kinds[k][1], kinds[k][1].max_bytes())) for k, _ in spec.kinds))


def selector_cost(spec: ClosureSpec, kinds: Kinds, selector: Selector, guide: object) -> Cost:
    """The selector's static cost on one candidate: the template's `helper` measure."""
    s = Static()
    atom = static_atom(spec, kinds)
    cand = {"guide": guide, "depth": SYM, "slot": SYM, "parent": atom, "child": atom}
    selector(s, cand)
    return s.total()


class ClosureStats:
    """The worst concrete selector cost seen, so tests can hold it under the static helper."""

    worst_selector = Cost()
    last: Dict[str, int] = {}


def closure(
    m: Machine, store: S.Store, start: object, spec: ClosureSpec, kinds: Kinds,
    selector: Selector, guide: Dict[str, object],
) -> object:
    """One closure read: rows in breadth-first order, children in `edge_types` order (A6)."""
    helper = selector_cost(spec, kinds, selector, {k: SYM for k in guide})
    m.charge_cost(closure_cost(spec, kinds, helper))
    if isinstance(m, Static):
        item = {"nodeId": SYM, "atom": static_atom(spec, kinds), "depth": SYM, "slot": SYM, "parent": SYM, "guide": {k: SYM for k in guide}}
        return SList(item, spec.max_occurrences)
    assert isinstance(start, bytes)
    limits = dict(spec.kinds)
    seen: Dict[str, set] = {k: set() for k in limits}
    expected = {k: kinds[k] for k in limits}

    def row(node_id: bytes) -> Tuple[str, L.View]:
        try:
            found = S.read_typed(store, node_id, expected)
        except L.Malformed as e:
            raise Obstruction("MalformedRope", f"closure storageMalformed: {e}") from e
        if found is None:
            raise Obstruction("MalformedRope", "closure: a target node is missing")
        kind, atom = found
        seen[kind].add(node_id)
        if len(seen[kind]) > limits[kind]:
            raise Obstruction("ResourceLimitExceeded", f"closure nodeBound: {kind} over {limits[kind]}")
        return kind, L.struct_view(kinds[kind][1], atom)

    if start not in store.nodes:
        raise Obstruction("FactMissing", "closure: start missing")
    occs: List[Dict[str, object]] = [{"nodeId": start, "atom": row(start), "depth": 0, "slot": 0, "parent": 0, "guide": dict(guide)}]
    expand = [True]
    scans = 0
    i = 0
    while i < len(occs):
        o = occs[i]
        if expand[i]:
            out = store.outgoing(o["nodeId"])  # type: ignore[arg-type]
            scans += len(out)
            if scans > spec.max_scans:
                raise Obstruction("ResourceLimitExceeded", "closure scanBound")
            for slot, et in enumerate(spec.edge_types):
                for e in (e for e in out if e.edge_type == et):
                    depth = int(o["depth"]) + 1  # type: ignore[arg-type]
                    if depth > spec.max_depth:
                        raise Obstruction("ResourceLimitExceeded", "closure depthBound")
                    child = row(e.to)
                    probe = Concrete(ceilings={d: 2**62 for d in C.DIMS})
                    dec = selector(probe, {"guide": o["guide"], "depth": depth, "slot": slot, "parent": o["atom"], "child": child})
                    w = ClosureStats.worst_selector
                    ClosureStats.worst_selector = Cost(*(max(w.get(d), probe.total().get(d)) for d in C.DIMS))
                    if not dec["wellFormed"]:
                        raise Obstruction("MalformedRope", "closure storageMalformed: selector")
                    occs.append({"nodeId": e.to, "atom": child, "depth": depth, "slot": slot, "parent": i, "guide": dec["guide"]})
                    expand.append(bool(dec["expand"]))
                    if len(occs) > spec.max_occurrences or len(occs) - 1 > spec.max_edges:
                        raise Obstruction("ResourceLimitExceeded", "closure nodeBound: occurrences")
        i += 1
    ClosureStats.last = {"occurrences": len(occs), "scans": scans, **{k: len(v) for k, v in seen.items()}}
    return occs


# ---- writes (Echo: validations(input) + 1 steps, 64 + 280 bytes; typed: + checks, + bytesof) ----
NODE_WRITE = ("record", (("atomBytes", "view"), ("atomType", ID), ("nodeId", ID), ("nodeType", ID), ("warpId", ID)))
EDGE_WRITE = ("record", (("edgeId", ID), ("edgeType", ID), ("fromId", ID), ("toId", ID), ("warpId", ID)))
EDGE_REPLACE = ("record", (("edgeId", ID), ("expectedToId", ID), ("toId", ID), ("warpId", ID)))
ATOM_REPLACE = ("record", (("atomBytes", "view"), ("atomType", ID), ("expectedAtomDigest", ID), ("nodeId", ID), ("warpId", ID)))


def _intent(m: Machine, kind: str, **args: object) -> None:
    if isinstance(m, Concrete):
        m.intents.append(S.Intent(kind, {k: _raw(v) for k, v in args.items()}))  # type: ignore[attr-defined]


def _raw(v: object) -> object:
    if isinstance(v, L.View):
        return v.base
    if isinstance(v, L.Span):
        return v.data()
    return v


def ensure_node(m: Machine, ty: L.Struct, node_id: object, node_type: bytes, atom_type: bytes, atom: object) -> None:
    m.charge(steps=_v(NODE_WRITE) + 1 + ty.atom_checks(), built=C.WRITE_BASE_BYTES + ty.max_bytes())
    _intent(m, "ensureNode", id=node_id, nodeType=node_type, atomType=atom_type, atom=atom)


def ensure_edge(m: Machine, edge_id: object, edge_type: object, frm: object, to: object) -> None:
    m.charge(steps=_v(EDGE_WRITE) + 1, built=C.WRITE_BASE_BYTES)
    _intent(m, "ensureEdge", edgeId=edge_id, edgeType=edge_type, **{"from": frm}, to=to)


def replace_edge(m: Machine, edge_id: object, expected: object, to: object) -> None:
    m.charge(steps=_v(EDGE_REPLACE) + 1, built=C.WRITE_BASE_BYTES)
    _intent(m, "replaceEdge", edgeId=edge_id, expectedTo=expected, to=to)


def replace_atom(m: Machine, ty: L.Struct, node_id: object, atom: object, expected_digest: object) -> None:
    m.charge(steps=_v(ATOM_REPLACE) + 1 + ty.atom_checks(), built=C.WRITE_BASE_BYTES + ty.max_bytes())
    _intent(m, "replaceAtom", id=node_id, atom=atom, expectedDigest=expected_digest)


# ---- identity intrinsics (identity.rs), on views: 1 step per word of the view's bound (E5) ----
def content_address(m: Machine, warp: object, node_type: bytes, atom_type: bytes, atom: object, edges: object, edges_max: int) -> object:
    bound = atom.bound  # type: ignore[attr-defined]
    m.charge(
        steps=C.CONTENT_ADDRESS_STEPS + L.words(bound) + C.CONTENT_ADDRESS_EDGE_STEPS * edges_max + 5 * C.LOCAL_READ,
        built=C.CONTENT_ADDRESS_BYTES + C.CONTENT_ADDRESS_EDGE_BYTES * edges_max,
    )
    if isinstance(m, Static):
        return SYM
    assert isinstance(edges, list) and isinstance(warp, bytes)
    pairs = [(e["edgeType"], e["to"]) for e in edges]
    try:
        return S.content_address(warp, node_type, atom_type, _raw(atom), pairs)  # type: ignore[arg-type]
    except ValueError as e:
        raise Obstruction("MalformedRope", str(e)) from e


def edge_id(m: Machine, warp: object, frm: object, edge_type: object, to: object) -> object:
    m.charge(steps=C.CONTENT_EDGE_ID_STEPS + 4 * C.LOCAL_READ, built=C.IDENTITY_BYTES)
    if isinstance(m, Static):
        return SYM
    return S.content_edge_id(warp, frm, edge_type, to)  # type: ignore[arg-type]


def slot_edge_id(m: Machine, warp: object, frm: object, edge_type: bytes) -> object:
    m.charge(steps=C.SLOT_EDGE_ID_STEPS + 3 * C.LOCAL_READ, built=C.IDENTITY_BYTES)
    if isinstance(m, Static):
        return SYM
    return S.slot_edge_id(warp, frm, edge_type)  # type: ignore[arg-type]


def attachment_digest(m: Machine, atom_type: bytes, atom: object) -> object:
    m.charge(steps=C.ATTACHMENT_DIGEST_STEPS + L.words(atom.bound) + 2 * C.LOCAL_READ, built=C.IDENTITY_BYTES)  # type: ignore[attr-defined]
    if isinstance(m, Static):
        return SYM
    return S.attachment_digest(atom_type, _raw(atom))  # type: ignore[arg-type]


def is_utf8(m: Machine, span: object) -> object:
    """v1 `isUtf8` keeps its charge: one step per byte of the declared maximum (A4)."""
    m.charge(steps=1 + C.LOCAL_READ + span.bound, built=C.CELL_BYTES)  # type: ignore[attr-defined]
    if isinstance(m, Static):
        return SYM
    try:
        _raw(span).decode("utf-8")  # type: ignore[union-attr]
        return True
    except UnicodeDecodeError:
        return False


def input_span(m: Machine, data: object, bound: int) -> object:
    """A view of an input `Bytes` field (Interactions: "Only into its Bytes fields")."""
    m.charge(1 + C.LOCAL_READ)
    if isinstance(m, Static):
        return SSpan(bound)
    assert isinstance(data, bytes)
    if len(data) > bound:
        raise Obstruction("ResourceLimitExceeded", "input bytes over their declared bound")
    return L.Span(data, 0, len(data), bound)


def empty_span(m: Machine, bound: int) -> object:
    m.charge(1)
    if isinstance(m, Static):
        return SSpan(bound)
    return L.Span(b"", 0, 0, bound)

