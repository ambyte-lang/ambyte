"""Independent encoder for the canonical observation encoding, version 1 (the typed-atom profile).

Written from the version-1 additions in the specification's Appendix A, not from `observation.rs`, to produce
the literals in `tests/atoms/representation.rs::observation_digests_match_the_version_1_vectors`.
Run: `python3 golden_digests_v1.py`.
"""
import hashlib
import struct


def u64(n):
    return struct.pack(">Q", n)


def seq(items):
    return u64(len(items)) + b"".join(items)


def identity(calls, site, rounds):
    return seq([u64(c) for c in calls]) + u64(site) + seq([u64(r) for r in rounds])


def address(warp, node, ty):
    return bytes([warp]) * 32 + bytes([node]) * 32 + bytes([ty]) * 32


def value_bytes(b):
    return b"\x06" + u64(len(b)) + b


def value_address(a):
    return b"\x07" + a


def enc(outcome, effects, reads, charge):
    return b"\xff" + u64(1) + outcome + seq(effects) + seq(reads) + u64(charge)


VECTORS = [
    (
        "value Bytes alpha; read atom(1,2,3); C = 8",
        enc(b"\x00" + value_bytes(b"alpha"), [], [b"\x02" + address(1, 2, 3)], 8),
    ),
    (
        "failure ((), 1, ()) missing; read atom_absent(1,9,3); C = 5",
        enc(b"\x01" + seq([identity([], 1, []) + b"\x03"]), [], [b"\x03" + address(1, 9, 3)], 5),
    ),
    (
        "value address(1,2,3); no reads; C = 0",
        enc(b"\x00" + value_address(address(1, 2, 3)), [], [], 0),
    ),
    (
        "failure ((), 1, ()) too_large; read atom(1,2,3); C = 5",
        enc(b"\x01" + seq([identity([], 1, []) + b"\x06"]), [], [b"\x02" + address(1, 2, 3)], 5),
    ),
]

if __name__ == "__main__":
    for name, encoded in VECTORS:
        print(hashlib.sha256(encoded).hexdigest(), name)
