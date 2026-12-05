"""An in-memory model of Echo's graph store: typed nodes, payload-free edges, content addresses.

The hashes are SHA-256 over domain-separated fields. They model the shape of Echo's
content_address_v1 (warp, node type, attachment digest over atom type, length and
bytes, sorted outgoing edges), not its exact bytes.
"""
from __future__ import annotations

import hashlib
from dataclasses import dataclass, field
from typing import AbstractSet, Dict, List, Optional, Sequence, Tuple

import layout as L
from layout import Malformed, Struct, validate


def h(*parts: bytes) -> bytes:
    d = hashlib.sha256()
    for p in parts:
        d.update(len(p).to_bytes(4, "big"))
        d.update(p)
    return d.digest()


def type_id(name: str) -> bytes:
    return h(b"type", name.encode())


def _shape(t: object) -> object:
    """The full structure of a layout, nested types and bounds included, without any names."""
    if isinstance(t, L.Struct):
        return ("struct", tuple(_shape(ft) for _, ft in t.fields), t.tail_max)
    if isinstance(t, L.Count):
        return ("count", t.n)
    if isinstance(t, L.Array):
        return ("array", _shape(t.elem), t.n)
    if isinstance(t, L.Vector):
        return ("vector", _shape(t.elem), t.n)
    if isinstance(t, L.Scalar):
        return ("scalar", t.name, t.bits)
    raise TypeError(f"not a layout: {t!r}")


def atom_type_id(coordinate: str, ty: Struct) -> bytes:
    """Coordinate plus a digest of the layout ("Binding a type to an atom"). The digest covers
    nested field types and their bounds, so two layouts that validate different bytes never share
    an identifier; field and struct names are excluded."""
    return h(b"atom-type", coordinate.encode(), repr(_shape(ty)).encode())


def attachment_digest(atom_type: bytes, atom: bytes) -> bytes:
    return h(b"attachment", atom_type, len(atom).to_bytes(8, "big"), atom)


def content_address(
    warp: bytes, node_type: bytes, atom_type: bytes, atom: bytes, edges: Sequence[Tuple[bytes, bytes]]
) -> bytes:
    if len(set(edges)) != len(edges):
        raise ValueError("duplicate outgoing edge")  # Echo: Error::DuplicateOutgoingEdge
    parts = [b"node", warp, node_type, attachment_digest(atom_type, atom)]
    for edge_type, to in sorted(edges):
        parts += [edge_type, to]
    return h(*parts)


def content_edge_id(warp: bytes, frm: bytes, edge_type: bytes, to: bytes) -> bytes:
    return h(b"edge", warp, frm, edge_type, to)


def slot_edge_id(warp: bytes, frm: bytes, edge_type: bytes) -> bytes:
    return h(b"slot", warp, frm, edge_type)


@dataclass(frozen=True)
class Node:
    node_type: bytes
    atom_type: bytes
    atom: bytes


@dataclass(frozen=True)
class Edge:
    edge_id: bytes
    frm: bytes
    edge_type: bytes
    to: bytes


@dataclass
class Store:
    """Nodes by id, edges by id. `layouts` maps typed atom type ids to their structs."""

    layouts: Dict[bytes, Struct]
    nodes: Dict[bytes, Node] = field(default_factory=dict)
    edges: Dict[bytes, Edge] = field(default_factory=dict)

    def outgoing(self, frm: bytes) -> List[Edge]:
        """Outgoing edges in (edge type, target) order, the order the closure scans them."""
        return sorted((e for e in self.edges.values() if e.frm == frm), key=lambda e: (e.edge_type, e.to))

    def check_write(self, atom_type: bytes, atom: bytes) -> None:
        """Admission validates a typed atom on write ("Checked on write and on read")."""
        ty = self.layouts.get(atom_type)
        if ty is not None:
            validate(ty, atom)

    def put_node(self, node_id: bytes, node: Node) -> None:
        self.check_write(node.atom_type, node.atom)
        old = self.nodes.get(node_id)
        if old is not None and old != node:
            raise AdmissionRefused("ensureNode: an existing node differs")
        self.nodes[node_id] = node

    def put_edge(self, edge: Edge) -> None:
        old = self.edges.get(edge.edge_id)
        if old is not None and old != edge:
            raise AdmissionRefused("ensureEdge: an existing edge differs")
        self.edges[edge.edge_id] = edge


class AdmissionRefused(Exception):
    """An intent that admission refuses; nothing of the proposal is applied."""


@dataclass
class Intent:
    kind: str
    args: Dict[str, object]


def admit(store: Store, intents: List[Intent]) -> None:
    """Apply a proposal atomically: validate everything against a copy, then commit."""
    nodes = dict(store.nodes)
    edges = dict(store.edges)
    trial = Store(store.layouts, nodes, edges)
    try:
        _apply(trial, intents)
    except Malformed as e:
        raise AdmissionRefused(f"typed atom refused on write: {e}") from e
    store.nodes, store.edges = nodes, edges


def _apply(trial: Store, intents: List[Intent]) -> None:
    for intent in intents:
        a = intent.args
        if intent.kind == "ensureNode":
            trial.put_node(_b(a["id"]), Node(_b(a["nodeType"]), _b(a["atomType"]), _b(a["atom"])))
        elif intent.kind == "ensureEdge":
            trial.put_edge(Edge(_b(a["edgeId"]), _b(a["from"]), _b(a["edgeType"]), _b(a["to"])))
        elif intent.kind == "replaceEdge":
            old = trial.edges.get(_b(a["edgeId"]))
            if old is None or old.to != a["expectedTo"]:
                raise AdmissionRefused("replaceEdge: stale expected target")
            trial.edges[old.edge_id] = Edge(old.edge_id, old.frm, old.edge_type, _b(a["to"]))
        elif intent.kind == "replaceAtom":
            node = trial.nodes.get(_b(a["id"]))
            if node is None or attachment_digest(node.atom_type, node.atom) != a["expectedDigest"]:
                raise AdmissionRefused("replaceAtom: stale expected atom digest")
            trial.check_write(node.atom_type, _b(a["atom"]))
            trial.nodes[_b(a["id"])] = Node(node.node_type, node.atom_type, _b(a["atom"]))
        else:
            raise AdmissionRefused(f"unknown intent {intent.kind}")


def _b(value: object) -> bytes:
    if not isinstance(value, bytes):
        raise AdmissionRefused(f"expected bytes, got {type(value).__name__}")
    return value


def read_typed(
    store: Store, node_id: bytes, kinds: Dict[str, Tuple[bytes, Struct]], skip: AbstractSet[str] = frozenset()
) -> Optional[Tuple[str, bytes]]:
    """The kind and bytes of a node's atom, validated on read unless its kind is in `skip`
    (identifier-only rows: the kind comes from the atom type; the bytes are not checked)."""
    node = store.nodes.get(node_id)
    if node is None:
        return None
    for name, (tid, ty) in kinds.items():
        if node.atom_type == tid:
            if name not in skip:
                validate(ty, node.atom)
            return name, node.atom
    raise Malformed("atom of no expected kind")
