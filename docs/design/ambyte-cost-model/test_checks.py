"""Every runtime check fails closed, with the obstruction the contract names."""
from __future__ import annotations

import random
import unittest
from typing import Dict

import effects as E
import layout as L
import ropeutil as U
import store as S
from typing import Callable

from machine import NONE, SYM, BoundDrift, SSpan, CeilingExceeded, Concrete, LinearityError, Machine, Obstruction, Static
from rope import Config, replace_range, selector

CFG = Config()


def small() -> U.Env:
    return U.load(CFG, b"hello\nw\xc3\xa9rld\n" * 600, random.Random(5), leaf_sizes=(500, 900))


class PhasedFold(unittest.TestCase):
    def fold(self, budget: int, total: int) -> Dict[str, int]:
        m = Concrete()
        runs = {"n": 0}

        def step(s: Dict[str, object]) -> Dict[str, object]:
            runs["n"] += 1
            return {"phase": 0 if runs["n"] < 3 else 1}

        try:
            m.phased({"phase": 0}, {0: (budget, step)}, 1, total, "Exhausted")
        except Obstruction as o:
            if o.code != "Exhausted":
                raise
            return {"runs": runs["n"], "failed": True}
        return {"runs": runs["n"], "failed": False}

    def test_a_spent_phase_budget_fails_and_does_not_run_the_step(self) -> None:
        self.assertEqual(self.fold(budget=2, total=10), {"runs": 2, "failed": True})

    def test_total_rounds_without_stop_fail(self) -> None:
        self.assertEqual(self.fold(budget=9, total=2), {"runs": 2, "failed": True})

    def test_stop_does_not_count_toward_total(self) -> None:
        self.assertEqual(self.fold(budget=3, total=3), {"runs": 3, "failed": False})

    def test_static_cost_is_budget_times_call_and_step_plus_total_plus_one(self) -> None:
        # reference "Cost rules": sum over phases of max x the step's steps (the call
        # included: v2 Call 1 + argument read 1), plus `total + 1`
        def step(m: Machine) -> Callable[[Dict[str, object]], Dict[str, object]]:
            return lambda s: m.rec(phase=m.sel(m.op("lt", m.get(s, "n"), 3), 0, 1), n=m.op("add", m.get(s, "n"), 1))

        st = Static()
        st.phased(st.rec(phase=0, n=0), {0: (5, step(st))}, 1, 7, "Exhausted")
        body = Static()
        step(body)({"phase": SYM, "n": SYM})
        init = Static()
        init.rec(phase=0, n=0)
        con = Concrete()
        con.phased(con.rec(phase=0, n=0), {0: (5, step(con))}, 1, 7, "Exhausted")
        want = init.total().steps + 5 * (2 + body.total().steps) + 7 + 1
        self.assertEqual(st.total().steps, want)
        self.assertLessEqual(con.total().steps, want)


class Closure(unittest.TestCase):
    def test_a_kind_over_its_row_limit_fails_with_the_node_bound(self) -> None:
        env = small()
        spec = env.spec()
        tight = E.ClosureSpec(spec.edge_types, (("Head", 1, False), ("Branch", 81, False), ("Leaf", 1, True)), spec.max_depth,
                              spec.max_occurrences, spec.max_edges, spec.max_scans, spec.guide)
        guide = {"lo": 0, "onS": True, "onE": True, "start": 0, "end": 0}
        with self.assertRaises(Obstruction) as caught:
            E.closure(Concrete(), env.store, U.canonical(env), tight, env.kinds, selector, guide)
        self.assertEqual(caught.exception.code, "ResourceLimitExceeded")
        self.assertIn("nodeBound: Leaf", str(caught.exception))

    def test_a_malformed_branch_atom_on_read_is_malformed_rope(self) -> None:
        env = small()
        nid = next(k for k, n in env.store.nodes.items() if n.atom_type == env.atom["Branch"])
        node = env.store.nodes[nid]
        env.store.nodes[nid] = S.Node(node.node_type, node.atom_type, node.atom[:-1] + bytes([0xF8]))  # end = 31
        self.assertEqual(U.run(env, 0, 1, b"x").code, "MalformedRope")

    def test_an_atom_of_no_expected_kind_is_malformed_rope(self) -> None:
        env = small()
        nid = next(k for k, n in env.store.nodes.items() if n.atom_type == env.atom["Leaf"])
        node = env.store.nodes[nid]
        env.store.nodes[nid] = S.Node(node.node_type, env.atom["Buffer"], node.atom)
        self.assertEqual(U.run(env, 0, len(b"hello\nw\xc3\xa9rld\n" * 600), b"x").code, "MalformedRope")


class Atoms(unittest.TestCase):
    def test_a_malformed_buffer_atom_on_read_is_fact_malformed(self) -> None:
        env = small()
        node = env.store.nodes[U.BUFFER]
        env.store.nodes[U.BUFFER] = S.Node(node.node_type, node.atom_type, node.atom[:-1])
        self.assertEqual(U.run(env, 0, 0, b"x").code, "FactMalformed")

    def test_admission_refuses_a_non_canonical_branch_write(self) -> None:
        env = small()
        bad = bytes(193) + bytes([17 << 3])  # end: Count<16> = 17
        intent = S.Intent("ensureNode", {"id": b"\x01" * 32, "nodeType": env.node["Branch"], "atomType": env.atom["Branch"], "atom": bad})
        with self.assertRaises(S.AdmissionRefused):
            S.admit(env.store, [intent])

    def test_admission_refuses_nonzero_padding_on_write(self) -> None:
        env = U.load(Config(fanout=8), b"abc", random.Random(1))
        bad = bytearray(L.encode(env.ty["Branch"], {"height": 1, "children": {"items": [{"cumLength": 3, "cumBreaks": 0}], "end": 1}}))
        bad[-1] |= 1
        with self.assertRaises(L.Malformed):
            env.store.check_write(env.atom["Branch"], bytes(bad))


class Contract(unittest.TestCase):
    def test_end_past_the_text_is_range_out_of_bounds(self) -> None:
        env = small()
        self.assertEqual(U.run(env, 0, 10**6, b"").code, "RangeOutOfBounds")

    def test_start_after_end_is_range_order_invalid(self) -> None:
        self.assertEqual(U.run(small(), 5, 4, b"").code, "RangeOrderInvalid")

    def test_a_non_utf8_replacement_is_refused(self) -> None:
        self.assertEqual(U.run(small(), 0, 0, b"\xff").code, "ReplacementNotUtf8")

    def test_an_edit_inside_a_character_is_refused(self) -> None:
        self.assertEqual(U.run(small(), 8, 8, b"x").code, "Utf8BoundaryInvalid")  # inside "\xc3\xa9"

    def test_identical_bytes_are_a_no_op(self) -> None:
        self.assertEqual(U.run(small(), 0, 5, b"hello").code, "NoOp")

    def test_identical_bytes_across_two_sibling_leaves_are_a_no_op(self) -> None:
        txt = b"abcdefghij" * 100
        env = U.load(CFG, txt, random.Random(1), leaf_sizes=(500, 500))  # two leaves, one parent
        self.assertEqual(U.run(env, 495, 505, txt[495:505]).code, "NoOp")

    def test_identical_bytes_across_three_leaves_commit_departure_d2(self) -> None:
        txt = b"abcdefghij" * 100
        env = U.load(CFG, txt, random.Random(1), leaf_sizes=(100, 100))
        self.assertEqual(U.run(env, 95, 205, txt[95:205]).code, "Committed")
        self.assertEqual(U.read(env)[0], txt)

    def test_a_basis_that_is_not_canonical_is_refused(self) -> None:
        env = small()
        old = U.canonical(env)
        self.assertEqual(U.run(env, 0, 0, b"x").code, "Committed")
        self.assertEqual(U.run(env, 0, 0, b"y", basis=old).code, "BasisNotCanonical")

    def test_a_basis_made_stale_before_admission_is_refused_atomically(self) -> None:
        env = small()
        m = Concrete()
        replace_range(m, env, U.inputs(env, 0, 0, b"x"))
        self.assertEqual(U.run(env, 1, 1, b"z").code, "Committed")
        before = (dict(env.store.nodes), dict(env.store.edges))
        with self.assertRaises(S.AdmissionRefused):
            S.admit(env.store, m.intents)
        self.assertEqual((env.store.nodes, env.store.edges), before)

    def test_a_head_whose_atom_does_not_hash_to_its_id_is_a_content_identity_mismatch(self) -> None:
        env = small()
        head = U.canonical(env)
        node = env.store.nodes[head]
        fields, _ = L.decode(env.ty["Head"], node.atom)
        fields["sequence"] = 9
        env.store.nodes[head] = S.Node(node.node_type, node.atom_type, L.encode(env.ty["Head"], fields))
        self.assertEqual(U.run(env, 0, 0, b"x").code, "ContentIdentityMismatch")

    def test_a_second_anchor_edge_exceeds_the_edge_bound(self) -> None:
        env = small()
        head = U.canonical(env)
        e = S.Edge(S.content_edge_id(U.WARP, head, env.edge["anchor"], U.BUFFER), head, env.edge["anchor"], U.BUFFER)
        env.store.edges[e.edge_id] = e
        self.assertEqual(U.run(env, 0, 0, b"x").code, "ResourceLimitExceeded")  # two anchors: the edge bound

    def test_a_split_past_the_height_bound_is_a_resource_limit(self) -> None:
        env, _, marks = U.shaped(CFG, random.Random(2), "one")
        self.assertEqual(U.run(env, marks["one"] + 9, marks["one"] + 9, b"x" * 4201).code, "ResourceLimitExceeded")


class Meter(unittest.TestCase):
    def test_the_runtime_meter_refuses_past_a_ceiling(self) -> None:
        env = small()
        with self.assertRaises(CeilingExceeded):
            replace_range(Concrete(ceilings={"steps": 10_000, "read": 2**40, "built": 2**40}), env, U.inputs(env, 0, 0, b"x"))

    def test_an_arena_handle_is_single_use(self) -> None:
        m = Concrete()
        a = m.arena_new(L.Struct("T", (("x", L.U8),)), 2)
        m.push(a, {"x": 1})
        with self.assertRaises(LinearityError):
            m.push(a, {"x": 2})


class SpanReads(unittest.TestCase):
    """`wordAt`, `take`, `countByte`, `findByte`: results and charges on both machines."""

    span = L.Span(b"ab\ncd\nefghij", 0, 12, 4096)

    def test_word_at_zero_pads_past_the_end(self) -> None:
        self.assertEqual(Concrete().word_at(self.span, 1), int.from_bytes(b"ghij" + bytes(4), "big"))

    def test_take_gives_its_width_as_the_bound_and_none_outside(self) -> None:
        m = Concrete()
        got = m.take(self.span, 3, 4)
        assert isinstance(got, L.Span)
        self.assertEqual((got.data(), got.bound, m.take(self.span, 9, 4) is NONE), (b"cd\ne", 4, True))

    def test_count_and_find_byte_charge_words_of_the_static_bound(self) -> None:
        m, st = Concrete(), Static()
        res = (m.count_byte(self.span, 10), m.find_byte(self.span, 10), m.find_byte(self.span, 0) is NONE)
        st.count_byte(SSpan(4096), 10)
        st.find_byte(SSpan(4096), 10)
        self.assertEqual((res, m.total().steps, st.total().steps), ((2, 2, True), 3 * 512, 2 * 512))


class BitRange(unittest.TestCase):
    """`range` takes bit offsets but yields whole-byte spans only (#471)."""

    span = L.Span(b"xxab\ncd\nefgh", 2, 12, 4096)

    def test_each_misaligned_endpoint_alone_gives_none(self) -> None:
        m = Concrete()
        self.assertEqual((m.range(self.span, 1, 16) is NONE, m.range(self.span, 0, 15) is NONE, m.range(self.span, 4, 4) is NONE), (True, True, True))

    def test_an_aligned_empty_range_at_the_end_is_some(self) -> None:
        got = Concrete().range(self.span, 80, 80)
        assert isinstance(got, L.Span)
        self.assertEqual((got.data(), got.bound), (b"", 4096))

    def test_past_the_end_or_reversed_gives_none(self) -> None:
        m = Concrete()
        self.assertEqual((m.range(self.span, 0, 88) is NONE, m.range(self.span, 16, 8) is NONE), (True, True))

    def test_range_on_a_slice_equals_byte_range_in_bytes_and_bound(self) -> None:
        m = Concrete()
        sub = m.byte_range(self.span, 1, 9)
        a, b = m.range(sub, 16, 48), m.byte_range(sub, 2, 6)
        assert isinstance(a, L.Span) and isinstance(b, L.Span)
        self.assertEqual((a.data(), a.bound), (b.data(), b.bound))
        self.assertEqual(a.data(), b"cd\ne")

    def test_range_charges_one_step_on_both_machines(self) -> None:
        m, st = Concrete(), Static()
        m.range(self.span, 0, 8)
        st.range(SSpan(4096), 0, 8)
        self.assertEqual((m.total().steps, st.total().steps), (1, 1))


class StaticShortcuts(unittest.TestCase):
    """The static machine evaluates a loop body once; a body that grows a static bound is refused."""

    def test_a_loop_round_that_grows_a_list_bound_is_refused(self) -> None:
        m = Static()
        with self.assertRaises(BoundDrift):
            m.loop(3, SYM, {"xs": m.lst([], 1)}, lambda i, s: {"xs": m.lst([SYM, SYM], 2)})

    def test_a_loop_round_that_keeps_its_bounds_is_accepted(self) -> None:
        m = Static()
        m.loop(3, SYM, {"xs": m.lst([], 2)}, lambda i, s: {"xs": m.lst([SYM], 2)})


class StaticLinearity(unittest.TestCase):
    """The static machine rejects reuse of a consumed arena handle on any path (reference "Linearity")."""

    T = L.Struct("T", (("x", L.U8),))

    def test_use_after_push_is_rejected(self) -> None:
        m = Static()
        a = m.arena_new(self.T, 2)
        m.push(a, {"x": 1})
        with self.assertRaises(LinearityError):
            m.arena_get(a, 0)

    def test_a_handle_consumed_in_one_arm_is_dead_after_the_branch(self) -> None:
        m = Static()
        a = m.arena_new(self.T, 2)
        m.if_(SYM, lambda: m.push(a, {"x": 1}), lambda: (a, SYM))
        with self.assertRaises(LinearityError):
            m.arena_get(a, 0)

    def test_the_branch_result_is_the_live_handle(self) -> None:
        m = Static()
        a = m.arena_new(self.T, 2)
        joined, _ = m.if_(SYM, lambda: m.push(a, {"x": 1}), lambda: (a, SYM))  # type: ignore[misc]
        self.assertIsNotNone(m.arena_get(joined, 0))

    def test_each_arm_starts_from_the_same_handles(self) -> None:
        m = Static()
        a = m.arena_new(self.T, 2)
        m.if_(SYM, lambda: m.push(a, {"x": 1}), lambda: m.push(a, {"x": 2}))  # both arms may push

    def test_the_rope_program_passes_the_static_linearity_check(self) -> None:
        self.assertGreater(U.static_bound(CFG)[0].steps, 0)




class ConcreteLists(unittest.TestCase):
    def test_append_past_the_declared_maximum_is_refused(self) -> None:
        m = Concrete()
        with self.assertRaises(ValueError):
            m._lst_append(m._lst([1], 1), 2)
        self.assertEqual(m._lst_append(m._lst([], 1), 5), [5])


class ConcreteWords(unittest.TestCase):
    def test_word_at_reads_the_subspan_with_zero_padding(self) -> None:
        s = L.Span(bytes(range(1, 21)), 2, 13, 11)  # bytes 3..13, eleven of them
        m = Concrete()
        self.assertEqual(m._word_at(s, 0), int.from_bytes(bytes(range(3, 11)), "big"))
        self.assertEqual(m._word_at(s, 1), int.from_bytes(bytes([11, 12, 13]) + bytes(5), "big"))
        self.assertEqual(m._word_at(s, 2), 0)


class ArenaJoins(unittest.TestCase):
    TY = L.Struct("Item", (("v", L.U64),))

    def test_a_join_keeps_two_fields_that_alias_one_arena_aliased(self) -> None:
        from machine import Arena, merge
        a, b = Arena(self.TY, 2), Arena(self.TY, 2)
        out = merge({"left": a, "right": a}, {"left": b, "right": b}, lambda x: Arena(x.ty, x.cap))
        self.assertIs(out["left"], out["right"])  # type: ignore[index]

    def test_a_round_may_not_change_an_arena_capacity(self) -> None:
        from machine import Arena, _same_shape
        with self.assertRaises(TypeError):
            _same_shape(Arena(self.TY, 1), Arena(self.TY, 2), "loop")


class PhasedLinearity(unittest.TestCase):
    def test_an_arena_one_phase_consumed_stays_dead_after_the_fold(self) -> None:
        st = Static()
        arena = st.arena_new(L.Struct("Item", (("v", L.U64),)), 4)

        def pushes(s: Dict[str, object]) -> Dict[str, object]:
            new, _ = st.push(s["a"], {"v": 1})  # type: ignore[arg-type]
            return {"phase": s["phase"], "a": new}

        def forwards(s: Dict[str, object]) -> Dict[str, object]:
            return s

        st.phased({"phase": 0, "a": arena}, {0: (2, pushes), 1: (2, forwards)}, 2, 4, "Exhausted")
        with self.assertRaises(LinearityError):
            st.arena_get(arena, 0)


class ConcreteViews(unittest.TestCase):
    PAIR = L.Struct("Pair", (("a", L.U32), ("b", L.U32)))

    def test_equal_fields_of_different_atoms_are_equal(self) -> None:
        x = L.struct_view(self.PAIR, L.encode(self.PAIR, {"a": 7, "b": 1}))
        y = L.struct_view(self.PAIR, L.encode(self.PAIR, {"a": 7, "b": 2}))
        m = Concrete()
        self.assertTrue(m._view_eq(x.sub("a"), y.sub("a")))
        self.assertFalse(m._view_eq(x.sub("b"), y.sub("b")))

    def test_a_struct_view_in_a_literal_becomes_its_fields(self) -> None:
        from machine import _plain
        outer = L.Struct("Outer", (("p", self.PAIR),))
        x = L.struct_view(outer, L.encode(outer, {"p": {"a": 3, "b": 4}}))
        self.assertEqual(L.encode(outer, _plain({"p": x.sub("p")})), x.base)  # type: ignore[arg-type]



class ArenaAliasShapes(unittest.TestCase):
    TY = L.Struct("Item", (("v", L.U64),))

    def test_arms_that_alias_differently_are_refused(self) -> None:
        from machine import Arena, merge
        a, b, c = (Arena(self.TY, 2) for _ in range(3))
        with self.assertRaises(TypeError):
            merge({"left": a, "right": a}, {"left": b, "right": c}, lambda x: Arena(x.ty, x.cap))

    def test_independent_handles_still_join(self) -> None:
        from machine import Arena, merge
        a, b, c, d = (Arena(self.TY, 2) for _ in range(4))
        out = merge({"left": a, "right": b}, {"left": c, "right": d}, lambda x: Arena(x.ty, x.cap))
        self.assertIsNot(out["left"], out["right"])  # type: ignore[index]

if __name__ == "__main__":
    unittest.main()
