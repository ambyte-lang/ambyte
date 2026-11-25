"""Every runtime check fails closed, with the obstruction the contract names."""
from __future__ import annotations

import random
import unittest
from typing import Dict

import effects as E
import layout as L
import ropeutil as U
import store as S
from machine import CeilingExceeded, Concrete, LinearityError, Obstruction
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
            return {"runs": runs["n"], "failed": o.code == "Exhausted"}
        return {"runs": runs["n"], "failed": False}

    def test_a_spent_phase_budget_fails_and_does_not_run_the_step(self) -> None:
        self.assertEqual(self.fold(budget=2, total=10), {"runs": 2, "failed": True})

    def test_total_rounds_without_stop_fail(self) -> None:
        self.assertEqual(self.fold(budget=9, total=3), {"runs": 3, "failed": True})

    def test_enough_budget_stops_cleanly(self) -> None:
        self.assertEqual(self.fold(budget=3, total=4), {"runs": 3, "failed": False})


class Closure(unittest.TestCase):
    def test_a_kind_over_its_row_limit_fails_with_the_node_bound(self) -> None:
        env = small()
        spec = env.spec()
        tight = E.ClosureSpec(spec.edge_types, (("Head", 1), ("Branch", 81), ("Leaf", 1)), spec.max_depth,
                              spec.max_occurrences, spec.max_edges, spec.max_scans, spec.guide)
        guide = {"lo": 0, "onS": True, "onE": True, "start": 0, "end": 0}
        with self.assertRaises(Obstruction) as caught:
            E.closure(Concrete(), env.store, U.canonical(env), tight, env.kinds, selector, guide)
        self.assertIn("nodeBound: Leaf", str(caught.exception))

    def test_a_malformed_branch_atom_on_read_is_malformed_rope(self) -> None:
        env = small()
        nid = next(k for k, n in env.store.nodes.items() if n.atom_type == env.atom["Branch"])
        node = env.store.nodes[nid]
        env.store.nodes[nid] = S.Node(node.node_type, node.atom_type, bytes([0xFF]) + node.atom[1:])  # count 31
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
        bad = bytes([17 << 3]) + bytes(192)  # Count<16> = 17
        intent = S.Intent("ensureNode", {"id": b"\x01" * 32, "nodeType": env.node["Branch"], "atomType": env.atom["Branch"], "atom": bad})
        with self.assertRaises(S.AdmissionRefused):
            S.admit(env.store, [intent])

    def test_admission_refuses_nonzero_padding_on_write(self) -> None:
        env = U.load(Config(fanout=8), b"abc", random.Random(1))
        bad = bytearray(L.encode(env.ty["Branch"], {"count": 1, "height": 1, "cumLength": [3] + [0] * 7, "cumBreaks": [0] * 8}))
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


if __name__ == "__main__":
    unittest.main()
