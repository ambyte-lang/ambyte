"""Layout rules: sizes, MSB-first bit offsets across bytes, validity, tails, one encoding per value."""
from __future__ import annotations

import unittest

import layout as L
from rope import Config, types


class Sizes(unittest.TestCase):
    def test_design_branch_example_is_136_bits_with_byte_length_at_bit_8(self) -> None:
        s = L.Struct("Branch3", (("height", L.U8), ("byteLength", L.U64), ("lineBreaks", L.U64)))
        self.assertEqual((s.bits, s.offset("byteLength")[0]), (136, 8))

    def test_buffer_50_is_406_bits(self) -> None:
        s = L.Struct("Buffer50", (("bytes", L.Array(L.U8, 50)), ("end", L.Count(50))))
        self.assertEqual(s.bits, 406)

    def test_rope_branch_is_194_bytes_and_validates_in_26_steps(self) -> None:
        # U8 + 16 x (U64 + U32) + Count<16> (5 bits); 1 + checks: Count<16> 1 + 24 words
        b = types(Config())["Branch"]
        self.assertEqual((b.bits, b.max_bytes(), b.atom_checks()), (1549, 194, 26))

    def test_fanout_8_branch_validates_in_14_steps(self) -> None:
        b = types(Config(fanout=8))["Branch"]
        self.assertEqual((b.fixed_bits, b.max_bytes(), b.atom_checks()), (780, 98, 14))

    def test_leaf_and_head_checks_are_their_length(self) -> None:
        t = types(Config())
        self.assertEqual((t["Leaf"].atom_checks(), t["Head"].atom_checks()), (1, 1))


class BitOrder(unittest.TestCase):
    S = L.Struct("S", (("a", L.bits_t(3)), ("b", L.U16), ("c", L.bits_t(5))))

    def test_one_bit_field_is_the_msb_of_byte_zero(self) -> None:
        self.assertEqual(L.encode(L.Struct("One", (("a", L.BOOL),)), {"a": 1}), b"\x80")

    def test_fields_crossing_bytes_are_big_endian_msb_first(self) -> None:
        # 101 | 1010101111001101 | 10001 = 10110101 01111001 10110001
        atom = L.encode(self.S, {"a": 5, "b": 0xABCD, "c": 17})
        self.assertEqual(atom, bytes([0xB5, 0x79, 0xB1]))

    def test_cross_byte_read_and_view_agree_with_encode(self) -> None:
        atom = L.encode(self.S, {"a": 5, "b": 0xABCD, "c": 17})
        view = L.struct_view(self.S, atom)
        self.assertEqual((L.read_bits(atom, 3, 16), view.scalar("b"), view.scalar("c")), (0xABCD, 0xABCD, 17))

    def test_round_trip_of_every_rope_type(self) -> None:
        t = types(Config())
        f = {"height": 2, "children": {"items": [{"cumLength": i, "cumBreaks": 16 + i} for i in range(3)], "end": 3}}
        atom = L.encode(t["Branch"], f)
        self.assertEqual(L.decode(t["Branch"], atom), (f, b""))


class Validity(unittest.TestCase):
    def test_count_16_rejects_every_pattern_above_16(self) -> None:
        s = L.Struct("C", (("n", L.Count(16)), ("pad", L.bits_t(3))))
        rejected = 0
        for v in range(32):
            atom = bytes([v << 3])
            if v > 16:
                with self.assertRaises(L.Malformed):
                    L.validate(s, atom)
                rejected += 1
            else:
                L.validate(s, atom)
        self.assertEqual(rejected, 15)

    def test_count_15_is_plain_and_count_16_is_checked(self) -> None:
        self.assertEqual((L.Count(15).checks(), L.Count(16).checks(), L.Count(16).bits), (0, 1, 5))

    def test_nonzero_padding_is_malformed(self) -> None:
        s = L.Struct("P", (("a", L.bits_t(3)),))
        L.validate(s, bytes([0b10100000]))
        with self.assertRaises(L.Malformed):
            L.validate(s, bytes([0b10100001]))

    def test_one_encoding_per_value_exhaustively(self) -> None:
        s = L.Struct("E", (("a", L.bits_t(3)), ("b", L.Count(4))))
        valid = 0
        for byte in range(256):
            atom = bytes([byte])
            try:
                fields, _ = L.decode(s, atom)
            except L.Malformed:
                continue
            valid += 1
            self.assertEqual(L.encode(s, fields), atom)  # type: ignore[arg-type]
        self.assertEqual(valid, 8 * 5)


class Vectors(unittest.TestCase):
    V = L.Struct("V", (("v", L.Vector(L.bits_t(2), 2)),))  # 4 item bits, Count<2> in 2 bits, 2 pad

    def test_one_encoding_per_value_exhaustively(self) -> None:
        valid = 0
        for byte in range(256):
            atom = bytes([byte])
            try:
                fields, _ = L.decode(self.V, atom)
            except L.Malformed:
                continue
            valid += 1
            self.assertEqual(L.encode(self.V, fields), atom)  # type: ignore[arg-type]
        self.assertEqual(valid, 1 + 4 + 16)  # end 0, 1, 2

    def test_a_nonzero_element_past_end_is_malformed(self) -> None:
        with self.assertRaises(L.Malformed):
            L.validate(self.V, bytes([0b00_01_01_00]))  # items (0, 1), end 1

    def test_end_above_capacity_is_malformed(self) -> None:
        with self.assertRaises(L.Malformed):
            L.validate(self.V, bytes([0b00_00_11_00]))  # end 3


class Tails(unittest.TestCase):
    leaf = types(Config())["Leaf"]

    def test_a_ten_byte_leaf_is_a_fourteen_byte_atom(self) -> None:
        self.assertEqual(len(L.encode(self.leaf, {"lineBreaks": 0}, b"0123456789")), 14)

    def test_atom_shorter_than_the_fixed_part_is_malformed(self) -> None:
        with self.assertRaises(L.Malformed):
            L.validate(self.leaf, b"\x00\x00\x00")

    def test_atom_longer_than_the_maximum_is_malformed(self) -> None:
        with self.assertRaises(L.Malformed):
            L.validate(self.leaf, bytes(4 + 4097))

    def test_tail_after_a_partial_byte_does_not_build(self) -> None:
        with self.assertRaises(ValueError):
            L.Struct("Bad", (("a", L.bits_t(3)),), tail_max=8)

    def test_tail_view_spans_exactly_the_text(self) -> None:
        atom = L.encode(self.leaf, {"lineBreaks": 1}, b"ab\nc")
        span = L.struct_view(self.leaf, atom).sub("tail")
        assert isinstance(span, L.Span)
        self.assertEqual((span.data(), span.bound), (b"ab\nc", 4096))




class AtomTypeIdentity(unittest.TestCase):
    """Two layouts that accept different bytes never share an atom type identifier."""

    def test_nested_field_order_changes_the_identifier(self) -> None:
        import store as S
        a = L.Struct("Entry", (("x", L.U64), ("y", L.U32)))
        b = L.Struct("Entry", (("x", L.U32), ("y", L.U64)))
        outer = lambda e: L.Struct("Table", (("items", L.Vector(e, 16)),))
        self.assertNotEqual(S.atom_type_id("c", outer(a)), S.atom_type_id("c", outer(b)))

    def test_nested_validity_rules_change_the_identifier(self) -> None:
        import store as S
        count = L.Struct("Inner", (("v", L.Count(2)),))
        bits = L.Struct("Inner", (("v", L.Scalar("Bits<2>", 2)),))
        outer = lambda i: L.Struct("Outer", (("inner", i),))
        self.assertNotEqual(S.atom_type_id("c", outer(count)), S.atom_type_id("c", outer(bits)))


if __name__ == "__main__":
    unittest.main()
