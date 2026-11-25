"""The rope and its `ReplaceRange`, written once against a machine `m`.

Tree: a persistent tree of F-way `Branch` nodes with cumulative byte lengths and
line-break counts, `Leaf` nodes of 1..leaf_max bytes, all leaves at one depth,
height at most `max_height`, child i linked by an edge of type `child_i`, every node
content-addressed. Policy: no minimum fill (see README, "Rope design").
"""
from __future__ import annotations

from dataclasses import dataclass, field
from typing import Callable, Dict, List, Tuple

import effects as E
import layout as L
import store as S
from machine import Machine

ZERO_ID = bytes(32)
NL_WORD = 0x0A0A0A0A0A0A0A0A
LOW7 = 0x7F7F7F7F7F7F7F7F
W1, B1, W2, B2, W3, B3, DONE = range(7)


def _ceil(a: int, b: int) -> int:
    return -(-a // b)


@dataclass(frozen=True)
class Config:
    fanout: int = 16
    max_height: int = 4
    leaf_max: int = 4096
    repl_max: int = 4201

    @property
    def chunk_target(self) -> int:
        """Ideal chunk size; cuts snap down to a piece's 8-byte grid, so a chunk stays <= leaf_max."""
        return self.leaf_max - 8

    @property
    def leaf_chunks(self) -> int:
        return _ceil(2 * self.leaf_max + self.repl_max, self.chunk_target)

    @property
    def m_max(self) -> int:
        """New nodes one level can produce (leaves at the bottom, branches above)."""
        return max(self.leaf_chunks, self.branch_chunks)

    @property
    def seq_max(self) -> int:
        return 2 * (self.fanout - 1) + max(self.leaf_chunks, _ceil(2 * (self.fanout - 1) + self.leaf_chunks, self.fanout))

    @property
    def branch_chunks(self) -> int:
        return _ceil(2 * (self.fanout - 1) + self.leaf_chunks, self.fanout)

    @property
    def branch_arena(self) -> int:
        return self.max_height * self.branch_chunks + 1

    @property
    def occurrences(self) -> int:
        """Head, root, every child of the root, every child of <= 2 path nodes per lower level."""
        return 2 + self.fanout * (2 * self.max_height - 1)

    @property
    def branch_rows(self) -> int:
        return 1 + self.fanout + 2 * self.fanout * max(0, self.max_height - 2)

    @property
    def leaf_rows(self) -> int:
        return 2 * self.fanout

    @property
    def scans(self) -> int:
        """Outgoing edges of expanded nodes: the head's two, F per expanded branch."""
        return 2 + self.fanout * (2 * self.max_height - 1)


def types(cfg: Config) -> Dict[str, L.Struct]:
    f = cfg.fanout
    return {
        "Head": L.Struct("Head", (("byteLength", L.U64), ("lineCount", L.U64), ("sequence", L.U64))),
        "Branch": L.Struct(
            "Branch",
            (("count", L.Count(f)), ("height", L.bits_t(3)), ("cumLength", L.Array(L.U64, f)), ("cumBreaks", L.Array(L.U32, f))),
        ),
        "Leaf": L.Struct("Leaf", (("lineBreaks", L.U32),), tail_max=cfg.leaf_max),
        "Buffer": L.Struct("Buffer", (("version", L.U64), ("key", L.Array(L.U8, 32)))),
    }


@dataclass
class Env:
    cfg: Config
    store: S.Store
    ty: Dict[str, L.Struct] = field(default_factory=dict)
    atom: Dict[str, bytes] = field(default_factory=dict)
    node: Dict[str, bytes] = field(default_factory=dict)
    edge: Dict[str, bytes] = field(default_factory=dict)

    @property
    def kinds(self) -> E.Kinds:
        return {k: (self.atom[k], self.ty[k]) for k in self.ty}

    @property
    def children(self) -> List[bytes]:
        return [self.edge[f"child_{i}"] for i in range(self.cfg.fanout)]

    def spec(self) -> E.ClosureSpec:
        c = self.cfg
        return E.ClosureSpec(
            edge_types=(self.edge["root"],) + tuple(self.children),
            kinds=(("Head", 1), ("Branch", c.branch_rows), ("Leaf", c.leaf_rows)),
            max_depth=c.max_height + 1,
            max_occurrences=c.occurrences,
            max_edges=c.occurrences - 1,
            max_scans=c.scans,
            guide=GUIDE_T,
        )


GUIDE_T = ("record", (("lo", "word"), ("onS", "bool"), ("onE", "bool"), ("start", "word"), ("end", "word")))


def make_env(cfg: Config) -> Env:
    ty = types(cfg)
    atom = {k: S.atom_type_id(f"jedit.text@3.{k}Atom", t) for k, t in ty.items()}
    node = {k: S.type_id(f"jedit.text@3.{k}") for k in ("Head", "Branch", "Leaf", "Buffer", "Anchor")}
    names = ["root", "anchor", "canonicalHead"] + [f"child_{i}" for i in range(cfg.fanout)]
    edge = {n: S.type_id(f"jedit.text@3.{n}") for n in names}
    store = S.Store(layouts={atom[k]: t for k, t in ty.items()})
    return Env(cfg, store, ty, atom, node, edge)


# ---------------------------------------------------------------- the selector
def selector(m: Machine, cand: Dict[str, object]) -> Dict[str, object]:
    """Follow the root; at a branch, read the parent's cumulative lengths and follow the
    children holding `start` or `end`. Every child of a followed node is a row."""
    g = m.get(cand, "guide")
    slot = m.get(cand, "slot")
    start, end = m.get(g, "start"), m.get(g, "end")  # type: ignore[arg-type]

    def bad() -> Dict[str, object]:
        return m.rec(expand=False, wellFormed=False, guide=m.rec(lo=0, onS=False, onE=False, start=start, end=end))

    def head(_: object) -> object:
        isroot = m.op("eq", slot, 0)
        return m.rec(expand=isroot, wellFormed=isroot, guide=m.rec(lo=0, onS=True, onE=True, start=start, end=end))

    def branch(v: object) -> object:
        i = m.op("wsub", slot, 1)
        cnt = m.field(v, "count")
        ok = m.op("and", m.op("ne", slot, 0), m.op("lt", i, cnt))

        def follow() -> object:
            cum = m.sub(v, "cumLength")
            hi = m.unwrap(m.aget(cum, i), "MalformedRope")
            lo_rel = m.if_(m.op("eq", i, 0), lambda: 0, lambda: m.unwrap(m.aget(cum, m.op("wsub", i, 1)), "MalformedRope"))
            last = m.op("eq", i, m.op("wsub", cnt, 1))
            lo = m.get(g, "lo")  # type: ignore[arg-type]

            def holds(p_abs: object, on: object) -> object:
                p = m.op("wsub", p_abs, lo)
                inside = m.op("and", m.op("le", lo_rel, p), m.op("or", m.op("lt", p, hi), last))
                return m.op("and", on, inside)

            on_s = holds(start, m.get(g, "onS"))  # type: ignore[arg-type]
            on_e = holds(end, m.get(g, "onE"))  # type: ignore[arg-type]
            guide = m.rec(lo=m.op("add", lo, lo_rel), onS=on_s, onE=on_e, start=start, end=end)
            return m.rec(expand=m.op("or", on_s, on_e), wellFormed=True, guide=guide)

        return m.if_(ok, follow, bad)

    out = E.match_atom(m, m.get(cand, "parent"), {"Head": head, "Branch": branch, "Leaf": lambda _: bad()})
    assert isinstance(out, dict)
    return out


# ---------------------------------------------------------------- helpers
def pick(m: Machine, rec: Dict[str, object], prefix: str, depth: object, top: int) -> object:
    """`rec[prefix + depth]` for a runtime depth 0..top: a chain of `select`s."""
    v = m.get(rec, f"{prefix}0")
    for k in range(1, top + 1):
        v = m.sel(m.op("eq", depth, k), m.get(rec, f"{prefix}{k}"), v)
    return v


def node_total(m: Machine, atom: object) -> object:
    """(length, breaks) of a row: a branch's last cumulative entries, a leaf's tail and count."""
    def branch(v: object) -> object:
        last = m.op("wsub", m.field(v, "count"), 1)
        return m.rec(
            len=m.unwrap(m.aget(m.sub(v, "cumLength"), last), "MalformedRope"),
            brk=m.unwrap(m.aget(m.sub(v, "cumBreaks"), last), "MalformedRope"),
        )

    def leaf(v: object) -> object:
        return m.rec(len=m.span_len(m.sub(v, "tail")), brk=m.field(v, "lineBreaks"))

    return E.match_atom(m, atom, {"Branch": branch, "Leaf": leaf})


def child_span(m: Machine, v: object, slot: object) -> object:
    """(length, breaks) of child `slot` from its parent's cumulative arrays."""
    def at(arr: str) -> Tuple[object, object]:
        a = m.sub(v, arr)
        hi = m.unwrap(m.aget(a, slot), "MalformedRope")
        lo = m.if_(m.op("eq", slot, 0), lambda: 0, lambda: m.unwrap(m.aget(a, m.op("wsub", slot, 1)), "MalformedRope"))
        return hi, lo

    lh, ll = at("cumLength")
    bh, bl = at("cumBreaks")
    return m.rec(
        len=m.unwrap(m.checked("sub", lh, ll), "MalformedRope"),
        brk=m.unwrap(m.checked("sub", bh, bl), "MalformedRope"),
    )


def zero_ref(m: Machine) -> Dict[str, object]:
    return m.rec(id=ZERO_ID, len=0, brk=0)


def m_pick(m: Machine, mrec: Dict[str, object], j: object, slots: int) -> object:
    out: Callable[[], object] = lambda: zero_ref(m)
    for t in reversed(range(slots)):
        out = (lambda t=t, rest=out: m.if_(m.op("eq", j, t), lambda: m.get(mrec, f"m{t}"), rest))  # type: ignore[misc]
    return out()


# ---------------------------------------------------------------- the operation
def replace_range(m: Machine, env: Env, inp: Dict[str, object]) -> Dict[str, object]:
    cfg, st = env.cfg, env.store
    H, F = cfg.max_height, cfg.fanout
    warp, basis = m.get(inp, "warpId"), m.get(inp, "basisHeadId")
    start, end, buffer_id = m.get(inp, "startByte"), m.get(inp, "endByte"), m.get(inp, "bufferId")

    with m.term("head/buffer"):
        buf = E.read_atom(m, st, buffer_id, "Buffer", env.kinds, warp)
        canon = E.outgoing(m, st, buffer_id, env.edge["canonicalHead"], 1, cfg.scans)
        current = m.if_(
            m.op("eq", m.lst_len(canon), 1),
            lambda: m.get(m.unwrap(m.lst_get(canon, 0), "FactMalformed"), "to"),  # type: ignore[arg-type]
            lambda: ZERO_ID,
        )
        m.require(m.id_eq(current, basis), "BasisNotCanonical")
        m.require(m.op("le", start, end), "RangeOrderInvalid")
        repl = E.input_span(m, m.get(inp, "replacement"), cfg.repl_max)
        m.require(E.is_utf8(m, repl), "ReplacementNotUtf8")
        anchors = E.outgoing(m, st, basis, env.edge["anchor"], 1, cfg.scans)
        m.require(m.op("eq", m.lst_len(anchors), 1), "ContentIdentityMismatch")
        anchor = m.get(m.unwrap(m.lst_get(anchors, 0), "FactMalformed"), "to")  # type: ignore[arg-type]

    with m.term("closure read"):
        occs = E.closure(m, st, basis, env.spec(), env.kinds, selector, m.rec(lo=0, onS=True, onE=True, start=start, end=end))

    with m.term("plan: head checks"):
        nocc = m.lst_len(occs)
        head_occ = m.unwrap(m.lst_get(occs, 0), "FactMalformed")
        hv = E.match_atom(m, m.get(head_occ, "atom"), {"Head": lambda v: v}, "FactMalformed")  # type: ignore[arg-type]
        rooted = m.op("lt", 1, nocc)

        def root_info() -> object:
            o = m.unwrap(m.lst_get(occs, 1), "MalformedRope")
            m.require(m.op("eq", m.get(o, "slot"), 0), "MalformedRope")  # type: ignore[arg-type]
            tot = node_total(m, m.get(o, "atom"))  # type: ignore[arg-type]
            height = E.match_atom(m, m.get(o, "atom"), {"Branch": lambda v: m.field(v, "height"), "Leaf": lambda _: 0})  # type: ignore[arg-type]
            return m.rec(id=m.get(o, "nodeId"), len=m.get(tot, "len"), brk=m.get(tot, "brk"), height=height)  # type: ignore[arg-type]

        root = m.if_(rooted, root_info, lambda: m.rec(id=ZERO_ID, len=0, brk=0, height=0))
        hedges = m.lst([], 2)
        hedges = m.if_(rooted, lambda: m.lst_append(hedges, m.rec(edgeType=env.edge["root"], to=m.get(root, "id"))), lambda: hedges)  # type: ignore[arg-type]
        hedges = m.lst_append(hedges, m.rec(edgeType=env.edge["anchor"], to=anchor))
        with m.term("identity hashing"):
            hid = E.content_address(m, warp, env.node["Head"], env.atom["Head"], hv, hedges, 2)
        m.require(m.id_eq(hid, basis), "ContentIdentityMismatch")
        old_len, old_lines = m.field(hv, "byteLength"), m.field(hv, "lineCount")
        lines_ok = m.op("eq", old_lines, m.op("add", m.get(root, "brk"), 1))  # type: ignore[arg-type]
        m.require(m.op("and", m.op("eq", old_len, m.get(root, "len")), lines_ok), "MalformedRope")  # type: ignore[arg-type]
        m.require(m.op("le", end, old_len), "RangeOutOfBounds")
        h = m.get(root, "height")  # type: ignore[arg-type]
        m.require(m.op("le", h, H), "ResourceLimitExceeded")

    with m.term("plan: path gather"):
        keys = [f"{p}{k}" for p in ("L", "R", "BL", "BR") for k in range(H + 2)]
        paths0 = m.rec(**{k: 0 for k in keys})

        def gather(i: object, s: object) -> object:
            assert isinstance(s, dict)
            o = m.unwrap(m.lst_get(occs, i), "MalformedRope")
            d, g, par, slot = (m.get(o, k) for k in ("depth", "guide", "parent", "slot"))  # type: ignore[arg-type]
            on_s, on_e = m.get(g, "onS"), m.get(g, "onE")  # type: ignore[arg-type]
            first = m.op("eq", slot, 1)
            new: Dict[str, object] = {"L0": m.get(s, "L0"), "R0": m.get(s, "R0")}
            for k in range(1, H + 2):
                at = m.op("eq", d, k)
                new[f"L{k}"] = m.sel(m.op("and", at, on_s), i, m.get(s, f"L{k}"))
                new[f"R{k}"] = m.sel(m.op("and", at, on_e), i, m.get(s, f"R{k}"))
            for k in range(H + 2):
                for side in ("L", "R"):
                    hit = m.op("and", first, m.op("eq", par, m.get(s, f"{side}{k}")))
                    new[f"B{side}{k}"] = m.sel(hit, i, m.get(s, f"B{side}{k}"))
            return m.rec(**new)

        paths = m.loop(cfg.occurrences, nocc, paths0, gather)
        assert isinstance(paths, dict)

    with m.term("plan: leaf pieces"):
        dleaf = m.op("add", h, 1)

        def leaf_info(side: str) -> object:
            def present() -> object:
                idx = pick(m, paths, side, dleaf, H + 1)
                o = m.unwrap(m.lst_get(occs, idx), "MalformedRope")
                v = E.match_atom(m, m.get(o, "atom"), {"Leaf": lambda v: v})  # type: ignore[arg-type]
                text = m.sub(v, "tail")
                return m.rec(text=text, lo=m.get(m.get(o, "guide"), "lo"), len=m.span_len(text), occ=idx,  # type: ignore[arg-type]
                             parent=m.get(o, "parent"), slot=m.get(o, "slot"))  # type: ignore[arg-type]

            return m.if_(rooted, present, lambda: m.rec(text=E.empty_span(m, cfg.leaf_max), lo=0, len=0, occ=0, parent=0, slot=0))

        lf, rt = leaf_info("L"), leaf_info("R")
        assert isinstance(lf, dict) and isinstance(rt, dict)
        text_l, text_r = m.get(lf, "text"), m.get(rt, "text")
        len_l, len_r = m.get(lf, "len"), m.get(rt, "len")
        s_l = m.unwrap(m.checked("sub", start, m.get(lf, "lo")), "MalformedRope")
        e_r = m.unwrap(m.checked("sub", end, m.get(rt, "lo")), "MalformedRope")
        m.require(m.op("and", m.op("le", s_l, len_l), m.op("le", e_r, len_r)), "MalformedRope")

        def boundary(text: object, at: object, n: object) -> object:
            def inner() -> object:
                b = m.unwrap(m.span_byte(text, at), "MalformedRope")
                return m.op("ne", m.op("band", b, 0xC0), 0x80)

            return m.if_(m.op("lt", at, n), inner, lambda: True)

        m.require(m.op("and", boundary(text_l, s_l, len_l), boundary(text_r, e_r, len_r)), "Utf8BoundaryInvalid")

        rlen = m.span_len(repl)

        def same() -> object:
            old = m.unwrap(m.byte_range(text_l, s_l, e_r), "MalformedRope")
            return m.view_eq(old, repl)

        def adjacent() -> object:
            k = m.op("wsub", len_l, s_l)
            a = m.unwrap(m.byte_range(text_l, s_l, len_l), "MalformedRope")
            b = m.unwrap(m.byte_range(text_r, 0, e_r), "MalformedRope")
            ra = m.unwrap(m.byte_range(repl, 0, k), "MalformedRope")
            rb = m.unwrap(m.byte_range(repl, k, rlen), "MalformedRope")
            return m.op("and", m.view_eq(a, ra), m.view_eq(b, rb))

        is_adjacent = m.op("and", m.op("eq", m.get(lf, "parent"), m.get(rt, "parent")),
                           m.op("eq", m.get(rt, "slot"), m.op("add", m.get(lf, "slot"), 1)))
        noop = m.if_(
            m.op("eq", m.op("wsub", end, start), rlen),
            lambda: m.if_(m.op("eq", m.get(lf, "occ"), m.get(rt, "occ")), same,
                          lambda: m.if_(is_adjacent, adjacent, lambda: False)),
            lambda: False,
        )
        m.require(m.op("not", noop), "NoOp")

        p1 = m.unwrap(m.byte_range(text_l, 0, s_l), "MalformedRope")
        p3 = m.unwrap(m.byte_range(text_r, e_r, len_r), "MalformedRope")
        l3 = m.op("wsub", len_r, e_r)
        ps2, ps3 = s_l, m.op("add", s_l, rlen)
        n = m.op("add", ps3, l3)
        pieces = [(p1, 0, s_l), (repl, ps2, rlen), (p3, ps3, l3)]
        kmax = cfg.leaf_chunks
        k = m.op("div", m.op("add", n, cfg.chunk_target - 1), cfg.chunk_target)
        kd = m.op("max", k, 1)

        def snap(x: object) -> object:
            ps = m.sel(m.op("lt", x, ps2), 0, m.sel(m.op("lt", x, ps3), ps2, ps3))
            return m.op("add", ps, m.op("mul", m.op("div", m.op("wsub", x, ps), 8), 8))

        cuts: List[object] = [0]
        for j in range(1, kmax):
            cuts.append(m.sel(m.op("lt", j, k), snap(m.op("div", m.op("mul", j, n), kd)), n))
        cuts.append(n)

    with m.term("plan: line-break scan"):
        counts = scan_breaks(m, pieces, cuts, kmax)

    with m.term("new-node construction"):
        leaves = m.arena_new(env.ty["Leaf"], kmax)
        mrec: Dict[str, object] = {f"m{t}": zero_ref(m) for t in range(cfg.m_max)}
        for j in range(kmax):
            def make(j: int = j, leaves: object = leaves) -> object:
                tail = []
                for p, ps, pl in pieces:
                    pe = m.op("add", ps, pl)
                    a = m.op("wsub", m.op("min", m.op("max", cuts[j], ps), pe), ps)
                    b = m.op("wsub", m.op("min", m.op("max", cuts[j + 1], ps), pe), ps)
                    tail.append(m.unwrap(m.byte_range(p, a, b), "MalformedRope"))
                arena, idx = m.push(leaves, {"lineBreaks": counts[j]}, tail)  # type: ignore[arg-type]
                v = m.unwrap(m.arena_get(arena, m.unwrap(idx, "ResourceLimitExceeded")), "ResourceLimitExceeded")
                with m.term("identity hashing"):
                    lid = E.content_address(m, warp, env.node["Leaf"], env.atom["Leaf"], v, m.lst([], 0), 0)
                with m.term("writes"):
                    E.ensure_node(m, env.ty["Leaf"], lid, env.node["Leaf"], env.atom["Leaf"], v)
                return (arena, m.rec(id=lid, len=m.op("wsub", cuts[j + 1], cuts[j]), brk=counts[j]))

            arena_out = m.if_(m.op("lt", j, k), make, lambda leaves=leaves, j=j: (leaves, m.get(mrec, f"m{j}")))
            assert isinstance(arena_out, tuple)
            leaves, mrec[f"m{j}"] = arena_out

        level0 = {"arena": m.arena_new(env.ty["Branch"], cfg.branch_arena), "M": m.rec(**mrec), "mc": k, "mh": 0}

        def level(i: object, s: object) -> object:
            return rebuild_level(m, env, occs, paths, h, i, s, warp)

        top = m.loop(H, h, level0, level)
        assert isinstance(top, dict)

        def new_root() -> object:
            m.require(m.op("lt", m.get(top, "mh"), H), "ResourceLimitExceeded")
            seq = lambda idx: m_pick(m, m.get(top, "M"), idx, cfg.m_max)  # type: ignore[arg-type]
            _, ref = build_branch(m, env, seq, 0, m.get(top, "mc"), m.op("add", m.get(top, "mh"), 1), m.get(top, "arena"), warp)
            return m.rec(rooted=True, ref=ref, height=m.op("add", m.get(top, "mh"), 1))

        mc = m.get(top, "mc")
        final = m.if_(
            m.op("le", mc, 1),
            lambda: m.rec(rooted=m.op("eq", mc, 1), ref=m.get(m.get(top, "M"), "m0"), height=m.get(top, "mh")),  # type: ignore[arg-type]
            new_root,
        )
        assert isinstance(final, dict)

    with m.term("head/buffer"):
        ref = m.get(final, "ref")
        is_rooted = m.get(final, "rooted")
        byte_length = m.get(ref, "len")  # type: ignore[arg-type]
        line_count = m.unwrap(m.checked("add", m.get(ref, "brk"), 1), "ArithmeticOverflow")  # type: ignore[arg-type]
        sequence = m.unwrap(m.checked("add", m.field(hv, "sequence"), 1), "ArithmeticOverflow")
        head_v = m.build(env.ty["Head"], {"byteLength": byte_length, "lineCount": line_count, "sequence": sequence})
        root_id = m.get(ref, "id")  # type: ignore[arg-type]
        nedges = m.lst([], 2)
        nedges = m.if_(is_rooted, lambda: m.lst_append(nedges, m.rec(edgeType=env.edge["root"], to=root_id)), lambda: nedges)
        nedges = m.lst_append(nedges, m.rec(edgeType=env.edge["anchor"], to=anchor))
        with m.term("identity hashing"):
            new_head = E.content_address(m, warp, env.node["Head"], env.atom["Head"], head_v, nedges, 2)
        with m.term("writes"):
            E.ensure_node(m, env.ty["Head"], new_head, env.node["Head"], env.atom["Head"], head_v)

        def root_edge() -> None:
            with m.term("identity hashing"):
                eid = E.edge_id(m, warp, new_head, env.edge["root"], root_id)
            with m.term("writes"):
                E.ensure_edge(m, eid, env.edge["root"], new_head, root_id)

        m.if_(is_rooted, root_edge, lambda: None)
        with m.term("identity hashing"):
            aid = E.edge_id(m, warp, new_head, env.edge["anchor"], anchor)
            slot = E.slot_edge_id(m, warp, buffer_id, env.edge["canonicalHead"])
            digest = E.attachment_digest(m, env.atom["Buffer"], buf)
        version = m.unwrap(m.checked("add", m.field(buf, "version"), 1), "ArithmeticOverflow")
        bumped = m.build(env.ty["Buffer"], {"version": version, "key": m.sub(buf, "key")})
        with m.term("writes"):
            E.ensure_edge(m, aid, env.edge["anchor"], new_head, anchor)
            E.replace_edge(m, slot, basis, new_head)
            E.replace_atom(m, env.ty["Buffer"], buffer_id, bumped, digest)
        return m.rec(headId=new_head, byteLength=byte_length, lineCount=line_count, sequence=sequence)


def scan_breaks(m: Machine, pieces: List[Tuple[object, object, object]], cuts: List[object], kmax: int) -> List[object]:
    """Count line breaks per chunk in one phased fold: 8-byte words, then the last < 8 bytes.

    Cuts lie on each piece's 8-byte grid, so every word lies inside one chunk.
    """
    entry: object = DONE
    entries: List[object] = []
    for idx in reversed(range(3)):
        _, _, pl = pieces[idx]
        entry = m.sel(m.op("le", 8, pl), 2 * idx, m.sel(m.op("lt", 0, pl), 2 * idx + 1, entry))
        entries.insert(0, entry)
    nexts = entries[1:] + [DONE]

    def tally(s: Dict[str, object], g: object, cnt: object) -> Dict[str, object]:
        j: object = 0
        for c in cuts[1:kmax]:
            j = m.op("add", j, m.sel(m.op("le", c, g), 1, 0))
        out = {}
        for t in range(kmax):
            out[f"c{t}"] = m.op("add", m.get(s, f"c{t}"), m.sel(m.op("eq", j, t), cnt, 0))
        return out

    def word_step(idx: int) -> Callable[[Dict[str, object]], Dict[str, object]]:
        p, ps, pl = pieces[idx]

        def step(s: Dict[str, object]) -> Dict[str, object]:
            pos = m.get(s, "pos")
            w = m.unwrap(m.as_u64(m.unwrap(m.byte_range(p, pos, m.op("add", pos, 8)), "MalformedRope")), "MalformedRope")
            x = m.op("bxor", w, NL_WORD)
            t = m.op("bor", m.op("wadd", m.op("band", x, LOW7), LOW7), x)
            cnt = m.op("popcount", m.op("bnot", m.op("bor", t, LOW7)))
            npos = m.op("add", pos, 8)
            more = m.op("lt", npos, pl)
            phase = m.sel(m.op("le", m.op("add", npos, 8), pl), 2 * idx, m.sel(more, 2 * idx + 1, nexts[idx]))
            return m.rec(phase=phase, pos=m.sel(more, npos, 0), **tally(s, m.op("add", ps, pos), cnt))

        return step

    def byte_step(idx: int) -> Callable[[Dict[str, object]], Dict[str, object]]:
        p, ps, pl = pieces[idx]

        def step(s: Dict[str, object]) -> Dict[str, object]:
            pos = m.get(s, "pos")
            b = m.unwrap(m.span_byte(p, pos), "MalformedRope")
            cnt = m.sel(m.op("eq", b, 10), 1, 0)
            npos = m.op("add", pos, 1)
            more = m.op("lt", npos, pl)
            return m.rec(phase=m.sel(more, 2 * idx + 1, nexts[idx]), pos=m.sel(more, npos, 0), **tally(s, m.op("add", ps, pos), cnt))

        return step

    bounds = [p.bound for p, _, _ in pieces]  # type: ignore[attr-defined]
    phases = {}
    for idx in range(3):
        phases[2 * idx] = (bounds[idx] // 8, word_step(idx))
        phases[2 * idx + 1] = (7, byte_step(idx))
    total = sum(b for b, _ in phases.values()) + 1
    init = m.rec(phase=entries[0], pos=0, **{f"c{t}": 0 for t in range(kmax)})
    out = m.phased(init, phases, DONE, total, "ResourceLimitExceeded")
    return [m.get(out, f"c{t}") for t in range(kmax)]


def build_branch(
    m: Machine, env: Env, seq: Callable[[object], object], lo: object, hi: object, height: object, arena: object, warp: object
) -> Tuple[object, object]:
    """One new branch over sequence elements lo..hi-1 (at most F): build, hash, write node and edges."""
    F = env.cfg.fanout
    cum: object = 0
    cbr: object = 0
    cum_l, cum_b, refs, valid = [], [], [], []
    edges = m.lst([], F)
    for t in range(F):
        idx = m.op("add", lo, t)
        ok = m.op("lt", idx, hi)
        e = m.if_(ok, lambda idx=idx: seq(idx), lambda: zero_ref(m))
        cum = m.op("add", cum, m.get(e, "len"))  # type: ignore[arg-type]
        cbr = m.op("add", cbr, m.get(e, "brk"))  # type: ignore[arg-type]
        cum_l.append(m.sel(ok, cum, 0))
        cum_b.append(m.sel(ok, cbr, 0))
        et = env.children[t]
        edges = m.if_(ok, lambda e=e, et=et, edges=edges: m.lst_append(edges, m.rec(edgeType=et, to=m.get(e, "id"))), lambda edges=edges: edges)  # type: ignore[arg-type]
        refs.append(e)
        valid.append(ok)
    count = m.op("wsub", hi, lo)
    arena2, idx = m.push(arena, {"count": count, "height": height, "cumLength": cum_l, "cumBreaks": cum_b})  # type: ignore[arg-type]
    v = m.unwrap(m.arena_get(arena2, m.unwrap(idx, "ResourceLimitExceeded")), "ResourceLimitExceeded")
    with m.term("identity hashing"):
        bid = E.content_address(m, warp, env.node["Branch"], env.atom["Branch"], v, edges, F)
    with m.term("writes"):
        E.ensure_node(m, env.ty["Branch"], bid, env.node["Branch"], env.atom["Branch"], v)
    for t in range(F):
        def write(t: int = t) -> None:
            to = m.get(refs[t], "id")  # type: ignore[arg-type]
            with m.term("identity hashing"):
                eid = E.edge_id(m, warp, bid, env.children[t], to)
            with m.term("writes"):
                E.ensure_edge(m, eid, env.children[t], bid, to)

        m.if_(valid[t], write, lambda: None)
    return arena2, m.rec(id=bid, len=cum, brk=cbr)


def rebuild_level(
    m: Machine, env: Env, occs: object, paths: Dict[str, object], h: object, i: object, s: object, warp: object
) -> object:
    """Replace the nodes from the left to the right path at depth d = h - i with new nodes over
    left siblings ++ M ++ right siblings, chunked evenly into at most `branch_chunks` nodes."""
    cfg = env.cfg
    H, F = cfg.max_height, cfg.fanout
    assert isinstance(s, dict)
    d = m.op("wsub", h, i)
    cd = m.op("add", d, 1)

    def occ(side: str, depth: object) -> Tuple[object, Dict[str, object]]:
        idx = pick(m, paths, side, depth, H + 1)
        o = m.unwrap(m.lst_get(occs, idx), "MalformedRope")
        assert isinstance(o, dict)
        return idx, o

    pl_i, pl = occ("L", d)
    pr_i, pr = occ("R", d)
    _, cl = occ("L", cd)
    _, cr = occ("R", cd)
    v_l = E.match_atom(m, m.get(pl, "atom"), {"Branch": lambda v: v})
    v_r = E.match_atom(m, m.get(pr, "atom"), {"Branch": lambda v: v})
    i_l = m.op("wsub", m.get(cl, "slot"), 1)
    i_r = m.op("wsub", m.get(cr, "slot"), 1)
    linked = m.op("and", m.op("eq", m.get(cl, "parent"), pl_i), m.op("eq", m.get(cr, "parent"), pr_i))
    m.require(linked, "MalformedRope")
    for v, c, slot in ((v_l, cl, i_l), (v_r, cr, i_r)):
        want, got = child_span(m, v, slot), node_total(m, m.get(c, "atom"))
        assert isinstance(want, dict) and isinstance(got, dict)
        agree = m.op("and", m.op("eq", m.get(want, "len"), m.get(got, "len")), m.op("eq", m.get(want, "brk"), m.get(got, "brk")))
        m.require(agree, "MalformedRope")
    pre = i_l
    post = m.unwrap(m.checked("sub", m.op("wsub", m.field(v_r, "count"), i_r), 1), "MalformedRope")
    mc, mrec = m.get(s, "mc"), m.get(s, "M")
    nseq = m.op("add", m.op("add", pre, mc), post)
    base_l, base_r = pick(m, paths, "BL", d, H + 1), pick(m, paths, "BR", d, H + 1)

    def child_ref(v: object, base: object, parent: object, slot: object) -> object:
        o = m.unwrap(m.lst_get(occs, m.op("add", base, slot)), "MalformedRope")
        ok = m.op("and", m.op("eq", m.get(o, "parent"), parent), m.op("eq", m.get(o, "slot"), m.op("add", slot, 1)))  # type: ignore[arg-type]
        m.require(ok, "MalformedRope")
        sp = child_span(m, v, slot)
        return m.rec(id=m.get(o, "nodeId"), len=m.get(sp, "len"), brk=m.get(sp, "brk"))  # type: ignore[arg-type]

    def seq(idx: object) -> object:
        right = lambda: child_ref(v_r, base_r, pr_i, m.op("add", m.op("add", i_r, 1), m.op("wsub", idx, m.op("add", pre, mc))))
        middle = lambda: m_pick(m, mrec, m.op("wsub", idx, pre), cfg.m_max)  # type: ignore[arg-type]
        return m.if_(m.op("lt", idx, pre), lambda: child_ref(v_l, base_l, pl_i, idx),
                     lambda: m.if_(m.op("lt", idx, m.op("add", pre, mc)), middle, right))

    height = m.op("wsub", m.op("add", h, 1), d)

    def collapse() -> object:
        refs = {f"m{t}": zero_ref(m) for t in range(cfg.m_max)}
        refs["m0"] = seq(0)
        return m.rec(arena=m.get(s, "arena"), M=m.rec(**refs), mc=1, mh=m.op("wsub", height, 1))

    def chunks() -> object:
        kb = m.op("div", m.op("add", nseq, F - 1), F)
        kd = m.op("max", kb, 1)
        arena = m.get(s, "arena")
        refs: Dict[str, object] = {}
        for j in range(cfg.m_max):
            if j >= cfg.branch_chunks:
                refs[f"m{j}"] = zero_ref(m)
                continue
            lo = m.op("div", m.op("mul", j, nseq), kd)
            hi = m.op("div", m.op("mul", j + 1, nseq), kd)
            out = m.if_(m.op("lt", j, kb), lambda lo=lo, hi=hi, arena=arena: build_branch(m, env, seq, lo, hi, height, arena, warp),
                        lambda arena=arena: (arena, zero_ref(m)))
            assert isinstance(out, tuple)
            arena, refs[f"m{j}"] = out
        return m.rec(arena=arena, M=m.rec(**refs), mc=kb, mh=height)

    return m.if_(m.op("and", m.op("eq", d, 1), m.op("eq", nseq, 1)), collapse, chunks)
