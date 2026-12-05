"""Differential test of ReplaceRange against a predicting reference, and runtime <= static.

For every edit the reference (`reference.py`) predicts the outcome: Committed with the new
tree height, or the specific obstruction. The rope's outcome must equal it; a committed edit
must produce the reference text, and every tree invariant (every leaf valid UTF-8 on its
own included) is re-checked after every edit.

Deterministic: fixed seeds. AMBYTE_LONG=1 runs four times as many fan-out 16 edits
and ten times as many fan-out 8 edits.
Replay one seed: AMBYTE_SEED=<n> python3 -m unittest test_rope
"""
from __future__ import annotations

import os
import random
import unittest
from typing import Dict, List, Tuple

import effects as E
import ropeutil as U
from cost import CEILINGS, DIMS, Cost
from reference import predict
from rope import Config

LONG = os.environ.get("AMBYTE_LONG") == "1"
SEEDS = [int(os.environ["AMBYTE_SEED"])] if "AMBYTE_SEED" in os.environ else [11, 12, 13, 14]
EDITS_PER_TREE = 25
TREES_PER_SEED = 100 if LONG else 25
PIECES = [b"a", b"b", b"\n", "é".encode(), "€".encode(), "😀".encode(), b"xy"]


def text(rng: random.Random, n: int) -> bytes:
    out = bytearray()
    while len(out) < n:
        out += rng.choice(PIECES)
    return bytes(out[:n]).decode("utf-8", "ignore").encode()


def edit(rng: random.Random, n: int) -> Tuple[int, int, bytes]:
    a = rng.choice([0, n, rng.randint(0, n), rng.randint(0, n)])
    b = min(n, a + rng.choice([0, 0, 1, 7, 100, 4095, 4096, 4201, 9000, 30000, n]))
    if rng.random() < 0.03:
        a, b = b, a  # range order
    if rng.random() < 0.03:
        b = n + rng.randint(1, 9)  # out of bounds
    r = text(rng, rng.choice([0, 1, 2, 8, 100, 4096, 4200, 4201]))
    if rng.random() < 0.03 and r:
        r = r[:-1] + b"\xff"  # not UTF-8
    return a, b, r


def checked_edit(tc: unittest.TestCase, env: U.Env, cfg: Config, ref: bytes, a: int, b: int, r: bytes, tag: str) -> Tuple[bytes, U.Outcome]:
    """Run one edit; assert the outcome the reference predicts; return the new reference text."""
    _, stats, leaves = U.read_tree(env)
    want = predict(cfg, ref, leaves, stats["height"], a, b, r)
    o = U.run(env, a, b, r)
    tc.assertEqual(o.code, want.code, f"{tag}: edit ({a}, {b}, {len(r)} bytes) {want.departure}")
    if o.code == "Committed":
        ref = ref[:a] + r + ref[b:]
        out = o.output or {}
        tc.assertEqual((out["byteLength"], out["lineCount"]), (len(ref), ref.count(b"\n") + 1), tag)
    got, after = U.read(env)
    tc.assertEqual(got, ref, f"{tag}: text differs after {o.code} edit ({a}, {b}, {len(r)} bytes)")
    if o.code == "Committed":
        tc.assertEqual(after["height"], want.height, f"{tag}: new height")
    return ref, o


class Differential(unittest.TestCase):
    """Outcome, text, length, line count and height equal the reference; every invariant holds."""

    def run_seed(self, cfg: Config, seed: int, trees: int) -> Dict[str, object]:
        static, _ = U.static_bound(cfg)
        rng = random.Random(seed)
        codes: Dict[str, int] = {}
        for t in range(trees):
            size = rng.choice([0, 1, 20, 6000, 70000, 250000])
            ref = text(rng, size)
            shape = rng.choice([(1, 40), (1, 4096)] if size <= 6000 else [(1, 4096), (2000, 4096), (4090, 4096)])
            dense = size > 100000 or (cfg.fanout < 16 and size > 6000)  # keeps height <= 4
            fill = (max(1, cfg.fanout // 2), cfg.fanout) if dense else (1, cfg.fanout)
            env = U.load(cfg, ref, rng, leaf_sizes=shape, fill=fill)
            for e in range(EDITS_PER_TREE):
                a, b, r = edit(rng, len(ref))
                tag = f"AMBYTE_SEED={seed} tree {t} edit {e}"
                ref, o = checked_edit(self, env, cfg, ref, a, b, r, tag)
                codes[o.code] = codes.get(o.code, 0) + 1
                for d in DIMS:
                    self.assertLessEqual(o.runtime.get(d), static.get(d), f"{tag}: {d} runtime over static")
        return {"codes": codes}

    def test_fanout_16_random_edits(self) -> None:
        total: Dict[str, int] = {}
        for seed in SEEDS:
            res = self.run_seed(Config(), seed, TREES_PER_SEED)
            for k, v in res["codes"].items():  # type: ignore[union-attr]
                total[k] = total.get(k, 0) + v
        print(f"\nfanout 16: {sum(total.values())} edits {total}")
        self.assertGreater(total.get("Committed", 0), 0.4 * sum(total.values()))
        for code in ("NoOp", "Utf8BoundaryInvalid", "RangeOrderInvalid", "RangeOutOfBounds", "ReplacementNotUtf8"):
            self.assertGreater(total.get(code, 0), 0, f"no {code} witness")

    def test_fanout_8_random_edits(self) -> None:
        res = self.run_seed(Config(fanout=8), 21, 2 if not LONG else 20)
        self.assertGreater(res["codes"].get("Committed", 0), 0)  # type: ignore[union-attr]


class Commits(unittest.TestCase):
    """Edits at the edges of the policy commit, with the predicted shape."""

    cfg = Config()

    def test_a_full_path_splits_into_a_new_root_at_heights_1_2_and_3(self) -> None:
        for h in (1, 2, 3):
            with self.subTest(height=h):
                env, txt, marks = U.shaped(self.cfg, random.Random(2), "one", height=h)
                r = text(random.Random(h), 4201)
                _, o = checked_edit(self, env, self.cfg, txt, marks["one"] + 9, marks["one"] + 9, r, f"height {h}")
                self.assertEqual((o.code, U.read(env)[1]["height"]), ("Committed", h + 1))

    def test_deleting_the_whole_document_leaves_an_empty_rope(self) -> None:
        txt = text(random.Random(5), 70000)
        env = U.load(self.cfg, txt, random.Random(6), leaf_sizes=(1, 4096))
        _, o = checked_edit(self, env, self.cfg, txt, 0, len(txt), b"", "full delete")
        self.assertEqual((o.code, U.read(env)), ("Committed", (b"", {"leaves": 0, "branches": 0, "height": 0, "min_leaf": 1 << 30})))

    def test_replacing_the_whole_document_with_a_maximal_replacement(self) -> None:
        txt = text(random.Random(7), 250000)
        env = U.load(self.cfg, txt, random.Random(8), leaf_sizes=(1, 4096), fill=(8, 16))
        r = text(random.Random(9), 4201)
        ref, o = checked_edit(self, env, self.cfg, txt, 0, len(txt), r, "full replace")
        self.assertEqual((o.code, ref), ("Committed", r))

    def test_a_maximal_insert_into_an_empty_document(self) -> None:
        env = U.load(self.cfg, b"", random.Random(1))
        r = text(random.Random(10), 4201)
        _, o = checked_edit(self, env, self.cfg, b"", 0, 0, r, "empty insert")
        self.assertEqual((o.code, U.read(env)[1]["leaves"]), ("Committed", 2))

    def test_an_edit_spanning_thousands_of_leaves(self) -> None:
        txt = bytes(random.Random(11).choice(b"ab\n") for _ in range(20000))
        env = U.load(self.cfg, txt, random.Random(12), leaf_sizes=(1, 8), fill=(8, 16))
        before = U.read(env)[1]["leaves"]
        _, o = checked_edit(self, env, self.cfg, txt, 3001, 15002, text(random.Random(13), 100), "many leaves")
        self.assertEqual(o.code, "Committed", f"{before} leaves before")
        self.assertGreater(before - U.read(env)[1]["leaves"], 1000)


class Utf8Cuts(unittest.TestCase):
    """Every new leaf is valid UTF-8 on its own: cuts move back to character boundaries."""

    cfg = Config()

    def test_cuts_through_2_3_and_4_byte_characters_at_every_offset(self) -> None:
        for ch in ("é", "€", "😀"):
            w = len(ch.encode())
            for shift in range(w):
                with self.subTest(width=w, shift=shift):
                    txt = (ch * 4096).encode()[: 4096 - 4096 % w]
                    env = U.load(self.cfg, txt, random.Random(1), leaf_sizes=(4096, 4096))
                    r = b"x" * shift + (ch * 1400).encode()[: 4201 - shift - (4201 - shift) % w]
                    _, o = checked_edit(self, env, self.cfg, txt, 2 * w, 2 * w, r, f"width {w} shift {shift}")
                    self.assertEqual(o.code, "Committed")


class Extremes(unittest.TestCase):
    """The declared limits are reached, and suffice, at the worst-case edit."""

    cfg = Config()

    def worst(self) -> U.Outcome:
        env, txt, marks = U.shaped(self.cfg, random.Random(3), "both", 14)
        r = bytes(random.Random(4).choice(b"xy\n") for _ in range(4201))
        a, b = marks["left"] + 4095, marks["right"] + 1
        _, o = checked_edit(self, env, self.cfg, txt, a, b, r, "worst")
        return o

    def test_worst_edit_commits_under_its_static_bound(self) -> None:
        static, _ = U.static_bound(self.cfg)
        o = self.worst()
        self.assertEqual(o.code, "Committed")
        self.assertTrue(all(o.runtime.get(d) <= static.get(d) for d in DIMS), f"{o.runtime} vs {static}")

    def test_static_bound_fits_the_ceilings(self) -> None:
        # The README's answer: the default bound, and every cell of its sensitivity grid, fits all three ceilings.
        configs = [self.cfg] + [Config(fanout=f, max_height=h) for f in (8, 16, 32) for h in (3, 4, 5)]
        for cfg in configs:
            static, _ = U.static_bound(cfg)
            for d in DIMS:
                self.assertLessEqual(static.get(d), CEILINGS[d], f"{cfg}: {d}")

    def test_full_paths_reach_every_closure_limit(self) -> None:
        env, _, marks = U.shaped(self.cfg, random.Random(3), "both")
        U.run(env, marks["left"] + 4095, marks["right"] + 1, b"x")
        want = {"occurrences": self.cfg.occurrences, "scans": self.cfg.scans, "Head": 1,
                "Branch": self.cfg.branch_rows, "Leaf": self.cfg.leaf_rows}
        self.assertEqual(E.ClosureStats.last, want)

    def test_selector_runtime_never_exceeds_its_static_helper(self) -> None:
        env = U.load(self.cfg, b"abc\n" * 30000, random.Random(9), leaf_sizes=(50, 4096), fill=(8, 16))
        E.ClosureStats.worst_selector = Cost()
        U.run(env, 100, 70000, b"z")
        import machine
        import rope
        helper = E.selector_cost(env.spec(), env.kinds, rope.selector, {k: machine.SYM for k in ("lo", "onS", "onE", "start", "end")})
        w = E.ClosureStats.worst_selector
        self.assertTrue(w.steps > 0 and all(w.get(d) <= helper.get(d) for d in DIMS), f"{w} vs {helper}")


class Fragmentation(unittest.TestCase):
    """M5 (i): a fragmented tree that refuses an insert is reachable through this operation's
    own edits, from a tree this operation built."""

    def test_own_edits_reach_a_small_document_that_refuses_an_insert(self) -> None:
        # Adversary: keep the first leaf at two bytes and insert 4,201 bytes before it. Each
        # insert adds one leaf on the left path, so the left path fills like a counter until
        # the height bound refuses. Then every leaf is cut to two bytes. A cut deletes strictly
        # inside one leaf: a range ending at a leaf's end also takes in the next leaf, and the
        # policy then re-chunks (merges) them.
        cfg = Config(fanout=4, max_height=3)
        env = U.load(cfg, b"", random.Random(1))
        ref, rounds = b"", 0
        while True:
            _, _, leaves = U.read_tree(env)
            if leaves and leaves[0].length > 2:
                ref, _ = checked_edit(self, env, cfg, ref, 1, leaves[0].length - 1, b"", f"trim {rounds}")
            ref, o = checked_edit(self, env, cfg, ref, 0, 0, b"a" * 4201, f"insert {rounds}")
            if o.code != "Committed":
                break
            rounds += 1
        self.assertEqual(o.code, "ResourceLimitExceeded")
        _, _, leaves = U.read_tree(env)
        for leaf in (x for x in reversed(leaves) if x.length > 2):
            ref, o = checked_edit(self, env, cfg, ref, leaf.start + 1, leaf.start + leaf.length - 1, b"", "shrink")
            self.assertEqual(o.code, "Committed")
        ref, o = checked_edit(self, env, cfg, ref, 0, 0, b"a" * 4201, "final insert")
        print(f"\nfragmentation (F=4, H=3): after {rounds} inserts, {len(leaves)} two-byte leaves; a 4,201-byte "
              f"insert into the {len(ref)}-byte document is {o.code}")
        self.assertEqual((o.code, len(ref)), ("ResourceLimitExceeded", 2 * len(leaves)))


class SmallLeaves(unittest.TestCase):
    def test_a_leaf_too_small_for_distinct_cuts_is_refused(self) -> None:
        # Cuts snap back up to 3 bytes; with a chunk target below 8 two cuts can meet and leave an
        # empty leaf (leaf_max 4 to 6 committed a 4-byte character into a broken tree).
        for leaf_max in range(4, 11):
            with self.assertRaises(ValueError):
                Config(leaf_max=leaf_max, repl_max=4)

    def test_the_smallest_accepted_leaf_takes_four_byte_characters(self) -> None:
        cfg = Config(leaf_max=11, repl_max=64)
        env = U.load(cfg, b"a", random.Random(1), leaf_sizes=(1, 1))
        o = U.run(env, 0, 1, "\U0001F600".encode() * 16)
        self.assertEqual(o.code, "Committed")
        self.assertEqual(U.read(env)[0], "\U0001F600".encode() * 16)

if __name__ == "__main__":
    unittest.main()
