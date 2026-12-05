"""Reproducers from the review threads of ambyte-lang/ambyte#371, filed as #470.

Each test is one thread's reproducer: a program `Static` accepts must run on `Concrete`
without exceeding the static bound, and a program `Concrete` refuses must not pass `Static`.
"""
from __future__ import annotations

import random
import unittest
from typing import Dict

import effects as E
import layout as L
import ropeutil as U
import store as S
from machine import SYM, BoundDrift, Concrete, LinearityError, SSpan, SView, Static, _plain
from rope import Config, selector


class Utf8Cuts(unittest.TestCase):
    """r4735795679: duplicate snapped cuts left an empty leaf (settled on main by 06b6f083)."""

    def test_a_leaf_max_that_lets_cuts_meet_is_refused(self) -> None:
        for leaf_max in (4, 5, 6):
            with self.assertRaises(ValueError):
                Config(leaf_max=leaf_max, repl_max=4)


class ConsumedHandlesAtAJoin(unittest.TestCase):
    """r4750152825: an arm that returns a handle it consumed must not join into a live one."""

    T = L.Struct("T", (("x", L.U8),))

    def test_returning_a_consumed_handle_from_each_arm_is_refused(self) -> None:
        m = Static()
        a, b = m.arena_new(self.T, 2), m.arena_new(self.T, 2)

        def arm(h: object) -> object:
            m.push(h, {"x": 1})  # type: ignore[arg-type]
            return h  # the consumed handle, not the replacement

        with self.assertRaises(LinearityError):
            out = m.if_(SYM, lambda: arm(a), lambda: arm(b))
            m.arena_get(out, 0)  # type: ignore[arg-type]


def _one_edge_store() -> S.Store:
    st = S.Store(layouts={})
    src, dst, et = b"s" * 32, b"d" * 32, b"e" * 32
    for n in (src, dst):
        st.nodes[n] = S.Node(b"n" * 32, b"a" * 32, b"")
    st.edges[b"x" * 32] = S.Edge(b"x" * 32, src, et, dst)
    return st


class ConcreteReadMaxima(unittest.TestCase):
    """r4750152833: a concrete read result keeps its declared maximum."""

    def test_appending_past_an_outgoing_reads_maximum_is_refused(self) -> None:
        m = Concrete()
        rows = E.outgoing(m, _one_edge_store(), b"s" * 32, b"e" * 32, 1, 4)
        with self.assertRaises(ValueError):
            m.lst_append(rows, {"edgeType": b"e" * 32, "to": b"z" * 32})

    def test_appending_past_a_closure_reads_maximum_is_refused(self) -> None:
        env = U.load(Config(), b"hello\nworld\n" * 600, random.Random(5), leaf_sizes=(500, 900))
        spec = env.spec()
        guide = {"lo": 0, "onS": True, "onE": True, "start": 0, "end": 0}
        rows = E.closure(Concrete(), env.store, U.canonical(env), spec, env.kinds, selector, guide)
        m = Concrete(ceilings={d: 2**62 for d in ("steps", "read", "built")})
        assert isinstance(rows, list)
        while len(rows) < spec.max_occurrences:
            rows = m.lst_append(rows, rows[0])
        with self.assertRaises(ValueError):
            m.lst_append(rows, rows[0])


INNER = L.Struct("Inner", (("a", L.U8),))
OUTER = L.Struct("Outer", (("prefix", L.U8), ("inner", INNER)))


class ProjectedViews(unittest.TestCase):
    """r4753728232: a projected view serializes as the value it selects, not its backing atom."""

    def view(self) -> object:
        return L.struct_view(OUTER, L.encode(OUTER, {"prefix": 9, "inner": {"a": 7}})).sub("inner")

    def test_attachment_digest_hashes_only_the_selected_value(self) -> None:
        tid = b"t" * 32
        got = E.attachment_digest(Concrete(), tid, self.view())
        self.assertEqual(got, S.attachment_digest(tid, L.encode(INNER, {"a": 7})))

    def test_ensure_node_proposes_only_the_selected_value(self) -> None:
        m = Concrete()
        E.ensure_node(m, INNER, b"i" * 32, b"n" * 32, b"t" * 32, self.view())
        self.assertEqual(m.intents[0].args["atom"], L.encode(INNER, {"a": 7}))


class BoolFields(unittest.TestCase):
    """r4753728248: a Bool field reads as a boolean, so it can drive a branch."""

    def test_a_bool_field_drives_an_if(self) -> None:
        flags = L.Struct("Flags", (("ready", L.BOOL),))
        m = Concrete()
        v = m.build(flags, {"ready": True})
        self.assertEqual(m.if_(m.field(v, "ready"), lambda: "yes", lambda: "no"), "yes")


ENTRY = L.Struct("Entry", (("x", L.U8),))


class AggregateArrayElements(unittest.TestCase):
    """r4778267890: an aggregate array element is a view on both machines."""

    TABLE = L.Struct("Table", (("entries", L.Array(ENTRY, 1)),))

    def program(self, m: object, table: object) -> object:
        return m.field(m.unwrap(m.aget(m.sub(table, "entries"), 0), "Missing"), "x")  # type: ignore[attr-defined]

    def test_a_struct_element_is_a_view_concretely(self) -> None:
        m = Concrete()
        self.assertEqual(self.program(m, m.build(self.TABLE, {"entries": [{"x": 7}]})), 7)

    def test_a_struct_element_is_a_view_statically(self) -> None:
        m = Static()
        got = m.aget(m.sub(SView(self.TABLE, self.TABLE.max_bytes()), "entries"), 0)
        self.assertEqual(got, SView(ENTRY, 1))


class ScalarVectorElements(unittest.TestCase):
    """r4778738269: a scalar vector element is a value on both machines."""

    HOLDER = L.Struct("Holder", (("items", L.Vector(L.U64, 2)),))

    def test_a_scalar_element_is_a_value_concretely(self) -> None:
        m = Concrete()
        v = m.build(self.HOLDER, {"items": {"items": [7, 0], "end": 1}})
        elem = m.unwrap(m.vget(m.sub(v, "items"), 0), "Missing")
        self.assertEqual(m.op("add", elem, 1), 8)

    def test_a_scalar_element_is_a_value_statically(self) -> None:
        m = Static()
        got = m.vget(m.sub(SView(self.HOLDER, self.HOLDER.max_bytes()), "items"), 0)
        self.assertIs(got, SYM)


class NestedViewsInLiterals(unittest.TestCase):
    """r4779310798: views nested inside array or field-map literals are normalized."""

    BOX = L.Struct("Box", (("entries", L.Array(ENTRY, 1)),))

    def test_a_view_inside_an_array_literal_builds(self) -> None:
        m = Concrete()
        entry = m.build(ENTRY, {"x": 7})
        box = m.build(self.BOX, {"entries": [entry]})
        self.assertEqual(box.base, L.encode(self.BOX, {"entries": [{"x": 7}]}))  # type: ignore[attr-defined]

    def test_plain_recurses_into_field_maps(self) -> None:
        entry = L.struct_view(ENTRY, L.encode(ENTRY, {"x": 7}))
        self.assertEqual(_plain({"w": {"e": entry}}), {"w": {"e": {"x": 7}}})


class LoopShapeSnapshot(unittest.TestCase):
    """r4798270441: a body that mutates its state in place cannot hide bound growth."""

    def test_in_place_growth_of_a_span_bound_is_refused(self) -> None:
        m = Static()

        def body(i: object, s: Dict[str, object]) -> Dict[str, object]:
            m.count_byte(s["span"], 10)
            s["span"] = SSpan(64)
            return s

        with self.assertRaises(BoundDrift):
            m.loop(3, SYM, {"span": SSpan(1)}, body)

    def test_in_place_growth_in_a_phase_step_is_refused(self) -> None:
        m = Static()

        def step(s: Dict[str, object]) -> Dict[str, object]:
            s["w"]["span"] = SSpan(64)  # type: ignore[index]
            return s

        with self.assertRaises(BoundDrift):
            m.phased({"phase": 0, "w": {"span": SSpan(1)}}, {0: (2, step)}, 1, 2, "Exhausted")


if __name__ == "__main__":
    unittest.main()
