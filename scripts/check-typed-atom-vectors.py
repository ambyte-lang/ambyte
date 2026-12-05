#!/usr/bin/env python3
"""Check the typed-atom observation vectors of the Ambyte specification, Appendix A.1.

Each vector is built here from the written rules of Appendix A (Table 12) and its version-1
additions (Table 14), using only the Python standard library. Nothing is imported from, or
copied out of, the reference oracle. The script then checks that the specification lists every
vector with the same bytes, length and SHA-256 digest.

Run from the repository root: `python3 scripts/check-typed-atom-vectors.py`.
Exit status 0 means every vector is present and correct.
"""
import hashlib
import pathlib
import re
import struct
import sys

SPEC = pathlib.Path(__file__).resolve().parent.parent / "docs" / "SPEC_ambyte-core-semantics-v0.md"


def u64(n):
    # Table 12: u64(n) is 8 bytes, unsigned, big-endian.
    return struct.pack(">Q", n)


def seq(items):
    # Table 12: seq is u64(m), then each item's encoding in order.
    return u64(len(items)) + b"".join(items)


def identity(calls, site, rounds):
    # Table 12: seq of call sites as u64, u64(site), seq of rounds as u64.
    return seq([u64(c) for c in calls]) + u64(site) + seq([u64(r) for r in rounds])


def typed_address(warp, node, atom_type):
    # Table 14: 96 bytes, the 32 bytes of the warp, of the node, then of the atom type.
    assert len(warp) == len(node) == len(atom_type) == 32
    return warp + node + atom_type


def value_bytes(payload):
    # Table 14: 06, u64 of the length, the bytes.
    return b"\x06" + u64(len(payload)) + payload


CODE = {"missing": b"\x03", "wrong_type": b"\x04", "too_large": b"\x06"}  # Tables 12 and 14


def occurrence(ident, code):
    # Table 12: identity, then the code.
    return ident + CODE[code]


def read_atom(address):
    return b"\x02" + address  # Table 14: atom(a)


def read_atom_absent(address):
    return b"\x03" + address  # Table 14: atom_absent(a)


def enc1(outcome, effects, reads, charge):
    # A.1: enc1 = FF || u64(1) || enc; Table 12: enc = outcome || seq(effects) || seq(reads) || u64(C).
    return b"\xff" + u64(1) + outcome + seq(effects) + seq(reads) + u64(charge)


WARP = bytes([0x01]) * 32
NODE = bytes([0x02]) * 32
GONE = bytes([0x09]) * 32
ATOM_TYPE = bytes([0x03]) * 32
A = typed_address(WARP, NODE, ATOM_TYPE)
A_GONE = typed_address(WARP, GONE, ATOM_TYPE)
READ_SITE = identity([], 1, [])  # the read is the first site of the body, outside any call or loop

VECTORS = {
    # Outcome value(Bytes "alpha"); read atom(A); C = (5 + 5) + 2 + 1 = 13 (Table 6b).
    "T1": enc1(b"\x00" + value_bytes(b"alpha"), [], [read_atom(A)], 13),
    # Outcome value(Bytes ""); read atom(A); C = 5 + 2 + 1 = 8 (Table 6b).
    "T2": enc1(b"\x00" + value_bytes(b""), [], [read_atom(A)], 8),
    # Outcome failures [((), 1, ()) missing]; read atom_absent(A_GONE); C = 5 (Table 6b).
    "T3": enc1(b"\x01" + seq([occurrence(READ_SITE, "missing")]), [], [read_atom_absent(A_GONE)], 5),
    # Outcome failures [((), 1, ()) wrong_type]; read atom(A); C = 5 (Table 6b).
    "T4": enc1(b"\x01" + seq([occurrence(READ_SITE, "wrong_type")]), [], [read_atom(A)], 5),
    # Outcome failures [((), 1, ()) too_large]; read atom(A); C = 5 (Table 6b).
    "T5": enc1(b"\x01" + seq([occurrence(READ_SITE, "too_large")]), [], [read_atom(A)], 5),
}


def section_a1(text):
    start = text.find("### A.1 ")
    if start < 0:
        return ""
    end = text.find("\n## ", start)
    return text[start:] if end < 0 else text[start:end]


def main():
    section = section_a1(SPEC.read_text(encoding="utf-8"))
    rows = {
        m.group(1): (int(m.group(2)), m.group(3) + m.group(4))
        for m in re.finditer(r"^\| (T\d+) \|.*\| (\d+) \| `([0-9a-f]{32})` `([0-9a-f]{32})` \|$", section, re.M)
    }
    listed = {m.group(1): m.group(2) for m in re.finditer(r"^(T\d+) ([0-9a-f]+)$", section, re.M)}
    errors = []
    for name, encoded in VECTORS.items():
        digest = hashlib.sha256(encoded).hexdigest()
        print(f"{name} {len(encoded):4d} {digest}")
        if name not in rows:
            errors.append(f"{name}: no row in the vector table of Appendix A.1")
        elif rows[name] != (len(encoded), digest):
            errors.append(f"{name}: table has {rows[name]}, the rules give {(len(encoded), digest)}")
        if name not in listed:
            errors.append(f"{name}: no byte listing in Appendix A.1")
        elif listed[name] != encoded.hex():
            errors.append(f"{name}: listed bytes differ from the bytes the rules give")
    for name in sorted(set(rows) | set(listed)):
        if name not in VECTORS:
            errors.append(f"{name}: listed in Appendix A.1 but not built by this script")
    for error in errors:
        print("error:", error, file=sys.stderr)
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
