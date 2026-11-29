"""Independent encoder for the canonical observation encoding (specification Appendix A, V_obs = 0).

Written from the appendix text, not from `observation.rs`, to produce the literals in
`tests/review/law.rs::observation_digests_match_the_appendix_vectors`. Run: `python3 golden_digests.py`.
"""
import hashlib
import struct


def u64(n):
    return struct.pack(">Q", n)


def string(s):
    b = s.encode("utf-8")
    return u64(len(b)) + b


def seq(items, f):
    return u64(len(items)) + b"".join(f(i) for i in items)


def identity(i):
    calls, site, rounds = i
    return seq(calls, u64) + u64(site) + seq(rounds, u64)


TYPES = {"I8": 0, "U64": 1, "Bool": 2, "Str": 3}


def value(v):
    kind, x = v
    if kind == "Unit":
        return b"\x00"
    if kind == "I8":
        return b"\x01" + struct.pack(">b", x)
    if kind == "U64":
        return b"\x02" + u64(x)
    if kind == "Bool":
        return b"\x03" + (b"\x01" if x else b"\x00")
    if kind == "Str":
        return b"\x04" + string(x)
    if kind == "List":
        return b"\x05" + seq(x, value)
    raise ValueError(kind)


CODES = {"require": 1, "overflow": 2, "missing": 3, "wrong_type": 4, "operand_type": 5}


def occurrence(o):
    ident, code = o
    if isinstance(code, tuple):  # ("declared", c)
        return identity(ident) + b"\x00" + string(code[1])
    return identity(ident) + bytes([CODES[code]])


def effect(e):
    ident, target, ty, v = e
    return identity(ident) + string(target) + bytes([TYPES[ty]]) + value(v)


def read(r):
    kind, slot = r
    return (b"\x00" if kind == "slot" else b"\x01") + string(slot)


def outcome(o):
    kind, x = o
    if kind == "value":
        return b"\x00" + value(x)
    return b"\x01" + seq(x, occurrence)


def digest(out, proposal, reads, charge):
    data = outcome(out) + seq(proposal, effect) + seq(reads, read) + u64(charge)
    return hashlib.sha256(data).hexdigest()


VECTORS = {
    "w4": (("value", ("U64", 1)), [], [], 4),
    "w1": (("failures", [(([], 1, []), ("declared", "A")), (([], 2, []), ("declared", "B"))]), [], [], 2),
    "w5": (("failures", [(([], 5, [0]), ("declared", "E")), (([], 5, [2]), ("declared", "E"))]), [], [], 21),
    "w5b": (("failures", [(([2], 1, []), ("declared", "E")), (([3], 1, []), ("declared", "E"))]), [], [], 11),
    "w8": (
        ("value", ("U64", 8)),
        [(([], 4, []), "buf/head", "U64", ("U64", 8)), (([], 5, []), "buf/text", "Str", ("Str", "one"))],
        [("slot", "buf/head")],
        21,
    ),
    "listing2-right": (("value", ("I8", 127)), [], [], 7),
    "missing-read": (("failures", [(([], 1, []), "missing")]), [], [("absent", "nope")], 5),
    "collected-loop": (("value", ("List", [("U64", 1), ("U64", 1)])), [], [], 4),
}

if __name__ == "__main__":
    for name, v in VECTORS.items():
        print(f"{name:16} {digest(*v)}")
