"""Plain-Python harness for the rope: a bulk loader, an invariant-checking reader, and runners.

Nothing here is the program under test. It builds stores and checks them without the rope's edit
logic, but it shares inputs with the program: `rope.Config` and the node, atom and edge types of
`rope.make_env`, so an error in either reaches both sides.
"""
from __future__ import annotations

import random
from dataclasses import dataclass
from typing import Dict, List, Optional, Tuple

import layout as L
import store as S
from cost import Cost
from machine import Concrete, Obstruction, Static
from rope import Config, Env, make_env, replace_range

WARP = S.h(b"warp")
BUFFER = S.h(b"buffer-node")
ANCHOR = S.h(b"anchor-node")


def _write(env: Env, kind: str, fields: Dict[str, L.Value], tail: bytes, edges: List[Tuple[bytes, bytes]]) -> bytes:
    atom = L.encode(env.ty[kind], fields, tail)
    nid = S.content_address(WARP, env.node[kind], env.atom[kind], atom, edges)
    env.store.put_node(nid, S.Node(env.node[kind], env.atom[kind], atom))
    for et, to in edges:
        env.store.put_edge(S.Edge(S.content_edge_id(WARP, nid, et, to), nid, et, to))
    return nid


def _branch(env: Env, kids: List[Tuple[bytes, int, int]], height: int) -> Tuple[bytes, int, int]:
    items: List[L.Value] = []
    a, b = 0, 0
    for _, ln, br in kids:
        a, b = a + ln, b + br
        items.append({"cumLength": a, "cumBreaks": b})
    edges = [(env.children[i], kid[0]) for i, kid in enumerate(kids)]
    nid = _write(env, "Branch", {"height": height, "children": {"items": items, "end": len(kids)}}, b"", edges)
    return nid, a, b


def _head(env: Env, root: Optional[Tuple[bytes, int, int]], sequence: int) -> bytes:
    ln, br = (root[1], root[2]) if root else (0, 0)
    edges = [(env.edge["anchor"], ANCHOR)] + ([(env.edge["root"], root[0])] if root else [])
    return _write(env, "Head", {"byteLength": ln, "lineCount": br + 1, "sequence": sequence}, b"", edges)


def load(cfg: Config, text: bytes, rng: random.Random, *, leaf_sizes: Tuple[int, int] = (1, 4096), fill: Tuple[int, int] = (1, 16)) -> Env:
    """A store holding `text` as a rope of random shape: leaf sizes and branch fills drawn from ranges."""
    env = make_env(cfg)
    st = env.store
    st.nodes[ANCHOR] = S.Node(env.node["Anchor"], S.type_id("untyped"), b"anchor")
    level: List[Tuple[bytes, int, int]] = []
    at = 0
    while at < len(text):
        n = min(rng.randint(*leaf_sizes), cfg.leaf_max, len(text) - at)
        while at + n < len(text) and text[at + n] & 0xC0 == 0x80:
            n -= 1  # every leaf is valid UTF-8 on its own: cut at a character boundary
        if n == 0:
            n = next(i for i in range(1, 5) if at + i == len(text) or text[at + i] & 0xC0 != 0x80)
        chunk = text[at : at + n]
        level.append((_write(env, "Leaf", {"lineBreaks": chunk.count(b"\n")}, chunk, []), n, chunk.count(b"\n")))
        at += n
    height = 0
    while len(level) > 1:
        height += 1
        nxt = []
        i = 0
        while i < len(level):
            k = min(rng.randint(fill[0], min(fill[1], cfg.fanout)), len(level) - i)
            nxt.append(_branch(env, level[i : i + k], height))
            i += k
        level = nxt
    if height > cfg.max_height:
        raise ValueError(f"text needs height {height} > {cfg.max_height}")
    head = _head(env, level[0] if level else None, 0)
    st.nodes[BUFFER] = S.Node(env.node["Buffer"], env.atom["Buffer"], L.encode(env.ty["Buffer"], {"version": 0, "key": [7] * 32}))
    slot = S.slot_edge_id(WARP, BUFFER, env.edge["canonicalHead"])
    st.edges[slot] = S.Edge(slot, BUFFER, env.edge["canonicalHead"], head)
    return env


def canonical(env: Env) -> bytes:
    slot = S.slot_edge_id(WARP, BUFFER, env.edge["canonicalHead"])
    return env.store.edges[slot].to


class Broken(AssertionError):
    pass


@dataclass(frozen=True)
class LeafAt:
    """A leaf of the canonical tree: its text offset and length, and its ancestors from the
    root down as (node id, slot of the next node on the path, child count)."""

    start: int
    length: int
    path: Tuple[Tuple[bytes, int, int], ...]


def read(env: Env) -> Tuple[bytes, Dict[str, int]]:
    """The text under the canonical head; checks every invariant and every content address."""
    text, stats, _ = read_tree(env)
    return text, stats


def read_tree(env: Env) -> Tuple[bytes, Dict[str, int], List[LeafAt]]:
    """`read`, plus every leaf with its path (the reference model's view of the tree)."""
    st, cfg = env.store, env.cfg
    head_id = canonical(env)
    hn = st.nodes[head_id]
    hf, _ = L.decode(env.ty["Head"], hn.atom)
    out = st.outgoing(head_id)
    roots = [e.to for e in out if e.edge_type == env.edge["root"]]
    _addr(env, head_id, hn, out)
    stats = {"leaves": 0, "branches": 0, "height": 0, "min_leaf": 1 << 30}
    leaves: List[LeafAt] = []
    if not roots:
        if hf["byteLength"] != 0 or hf["lineCount"] != 1:
            raise Broken("empty head with nonzero counts")
        return b"", stats, leaves
    text, br, height = _walk(env, roots[0], stats, (), leaves)
    if height > cfg.max_height:
        raise Broken(f"height {height}")
    stats["height"] = height
    if hf["byteLength"] != len(text) or hf["lineCount"] != br + 1 or br != text.count(b"\n"):
        raise Broken("head counts disagree with the text")
    return text, stats, leaves


def _addr(env: Env, nid: bytes, node: S.Node, out: List[S.Edge]) -> None:
    for e in out:
        if e.edge_id != S.content_edge_id(WARP, nid, e.edge_type, e.to):
            raise Broken("edge id is not its content address")
    if S.content_address(WARP, node.node_type, node.atom_type, node.atom, [(e.edge_type, e.to) for e in out]) != nid:
        raise Broken("node id is not its content address")


def _walk(env: Env, nid: bytes, stats: Dict[str, int], path: Tuple[Tuple[bytes, int, int], ...],
          leaves: List[LeafAt], at: int = 0) -> Tuple[bytes, int, int]:
    st, cfg = env.store, env.cfg
    node = st.nodes[nid]
    out = st.outgoing(nid)
    _addr(env, nid, node, out)
    if node.atom_type == env.atom["Leaf"]:
        f, tail = L.decode(env.ty["Leaf"], node.atom)
        if not 1 <= len(tail) <= cfg.leaf_max or out:
            raise Broken(f"leaf of {len(tail)} bytes or with edges")
        if f["lineBreaks"] != tail.count(b"\n"):
            raise Broken("leaf lineBreaks wrong")
        try:
            tail.decode("utf-8")
        except UnicodeDecodeError as e:
            raise Broken(f"leaf of {len(tail)} bytes is not valid UTF-8 on its own: {e}") from e
        stats["leaves"] += 1
        stats["min_leaf"] = min(stats["min_leaf"], len(tail))
        leaves.append(LeafAt(at, len(tail), path))
        return tail, int(f["lineBreaks"]), 0  # type: ignore[arg-type]
    f, _ = L.decode(env.ty["Branch"], node.atom)
    vec = f["children"]
    assert isinstance(vec, dict)
    count = int(vec["end"])  # type: ignore[arg-type]
    if not 1 <= count <= cfg.fanout:
        raise Broken(f"branch count {count}")
    kids = {e.edge_type: e.to for e in out}
    if sorted(kids) != sorted(env.children[:count]) or len(out) != count:
        raise Broken("child edges are not slots 0..count-1")
    stats["branches"] += 1
    text, br, heights = b"", 0, set()
    items = vec["items"]
    assert isinstance(items, list)
    for i in range(count):
        t, b, hgt = _walk(env, kids[env.children[i]], stats, path + ((nid, i, count),), leaves, at + len(text))
        text, br = text + t, br + b
        heights.add(hgt)
        if items[i]["cumLength"] != len(text) or items[i]["cumBreaks"] != br:  # type: ignore[index]
            raise Broken("cumulative fields wrong")
    if len(heights) != 1 or f["height"] != heights.pop() + 1:
        raise Broken("leaves not at one depth or height field wrong")
    return text, br, int(f["height"])  # type: ignore[arg-type]


@dataclass
class Outcome:
    code: str  # "Committed" or an obstruction code
    runtime: Cost
    output: Optional[Dict[str, object]]
    breakdown: Dict[str, Cost]
    phase_use: Dict[int, int]


def inputs(env: Env, start: int, end: int, repl: bytes, basis: Optional[bytes] = None) -> Dict[str, object]:
    return {"warpId": WARP, "bufferId": BUFFER, "basisHeadId": canonical(env) if basis is None else basis,
            "startByte": start, "endByte": end, "replacement": repl}


def run(env: Env, start: int, end: int, repl: bytes, basis: Optional[bytes] = None, admit: bool = True) -> Outcome:
    m = Concrete()
    try:
        out = replace_range(m, env, inputs(env, start, end, repl, basis))
    except Obstruction as o:
        return Outcome(o.code, m.total(), None, m.acc, m.phase_use)
    if admit:
        S.admit(env.store, m.intents)
    return Outcome("Committed", m.total(), out, m.acc, m.phase_use)


def static_bound(cfg: Config, *, hash_per_byte: bool = False) -> Tuple[Cost, Dict[str, Cost]]:
    env = make_env(cfg)
    m = Static()
    m.hash_per_byte = hash_per_byte
    from machine import SSpan, SYM

    inp = {"warpId": SYM, "bufferId": SYM, "basisHeadId": SYM, "startByte": SYM, "endByte": SYM, "replacement": SSpan(cfg.repl_max)}
    replace_range(m, env, inp)
    return m.total(), m.acc


def shaped(cfg: Config, rng: random.Random, root_kind: str, root_children: int = 0, height: int = 0) -> Tuple[Env, bytes, Dict[str, int]]:
    """A tree of the maximum height whose path nodes are full and whose other nodes are chains.

    `root_kind` "both": the root's middle two children start a left path (full nodes, path at the
    last child) and a right path (path at the first child), ending in full leaves; an edit from the
    left leaf to the right leaf reads every row the closure limits allow. "one": a single full path
    whose every node has F children, so a large insert into its leaf splits every level.
    `root_children` (default F) leaves the root room to absorb a split.
    Returns the env, the text and the start offsets of the path leaves ("left", "right").
    """
    env = make_env(cfg)
    env.store.nodes[ANCHOR] = S.Node(env.node["Anchor"], S.type_id("untyped"), b"anchor")
    f = cfg.fanout
    pieces: List[bytes] = []
    marks: Dict[str, int] = {}

    def leaf(kind: str) -> Tuple[bytes, int, int]:
        if kind == "chain":
            chunk = str(len(pieces)).encode()  # distinct, so rows are not deduplicated
        else:
            chunk = bytes(rng.choice(b"abc\n") for _ in range(cfg.leaf_max))
            marks[kind] = sum(len(p) for p in pieces)
        pieces.append(chunk)
        return _write(env, "Leaf", {"lineBreaks": chunk.count(b"\n")}, chunk, []), len(chunk), chunk.count(b"\n")

    def node(height: int, kind: str) -> Tuple[bytes, int, int]:
        if height == 0:
            return leaf(kind)
        if kind == "chain":
            kids = [node(height - 1, "chain")]
        elif kind == "both":
            n = root_children or f
            kids = [node(height - 1, "left" if i == n // 2 - 1 else "right" if i == n // 2 else "chain") for i in range(n)]
        elif kind == "left":
            kids = [node(height - 1, "left" if i == f - 1 else "chain") for i in range(f)]
        elif kind == "right":
            kids = [node(height - 1, "right" if i == 0 else "chain") for i in range(f)]
        else:
            kids = [node(height - 1, "one" if i == 0 else "chain") for i in range(f)]
        return _branch(env, kids, height)

    root = node(height or cfg.max_height, root_kind)
    head = _head(env, root, 0)
    st = env.store
    st.nodes[BUFFER] = S.Node(env.node["Buffer"], env.atom["Buffer"], L.encode(env.ty["Buffer"], {"version": 0, "key": [7] * 32}))
    slot = S.slot_edge_id(WARP, BUFFER, env.edge["canonicalHead"])
    st.edges[slot] = S.Edge(slot, BUFFER, env.edge["canonicalHead"], head)
    return env, b"".join(pieces), marks
