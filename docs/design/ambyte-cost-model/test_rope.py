"""Differential test of ReplaceRange against a bytes reference, and runtime <= static in every dimension.

Deterministic: fixed seeds. AMBYTE_LONG=1 runs ten times as many edits.
Replay one seed: AMBYTE_SEED=<n> python3 -m unittest test_rope
"""
from __future__ import annotations

import os
import random
import unittest
from typing import Dict, List, Tuple

import effects as E
import ropeutil as U
from cost import DIMS, Cost
from rope import Config

LONG = os.environ.get("AMBYTE_LONG") == "1"
SEEDS = [int(os.environ["AMBYTE_SEED"])] if "AMBYTE_SEED" in os.environ else [11, 12, 13, 14]
EDITS_PER_TREE = 25
TREES_PER_SEED = 100 if LONG else 10
PIECES = [b"a", b"b", b"\n", "é".encode(), "€".encode(), b"xy"]


def text(rng: random.Random, n: int) -> bytes:
    out = bytearray()
    while len(out) < n:
        out += rng.choice(PIECES)
    return bytes(out[:n]).decode("utf-8", "ignore").encode()


def edit(rng: random.Random, n: int) -> Tuple[int, int, bytes]:
    a = rng.choice([0, n, rng.randint(0, n), rng.randint(0, n)])
    b = min(n, a + rng.choice([0, 0, 1, 7, 100, 4095, 4096, 4201, 9000, 30000]))
    return a, b, text(rng, rng.choice([0, 1, 2, 8, 100, 4096, 4200, 4201]))


class Differential(unittest.TestCase):
    """The rope's text, length and line count equal the reference; every invariant holds."""

    def run_seed(self, cfg: Config, seed: int, trees: int) -> Dict[str, object]:
        static, _ = U.static_bound(cfg)
        rng = random.Random(seed)
        codes: Dict[str, int] = {}
        ratios: Dict[str, List[float]] = {d: [] for d in DIMS}
        for _ in range(trees):
            size = rng.choice([0, 1, 20, 6000, 70000, 250000])
            ref = text(rng, size)
            shape = rng.choice([(1, 40), (1, 4096)] if size <= 6000 else [(1, 4096), (2000, 4096), (4090, 4096)])
            fill = (8, cfg.fanout) if size > 100000 else (1, cfg.fanout)
            env = U.load(cfg, ref, rng, leaf_sizes=shape, fill=fill)
            for _ in range(EDITS_PER_TREE):
                a, b, r = edit(rng, len(ref))
                o = U.run(env, a, b, r)
                codes[o.code] = codes.get(o.code, 0) + 1
                for d in DIMS:
                    self.assertLessEqual(o.runtime.get(d), static.get(d), f"seed {seed}: {d} runtime over static at edit {a},{b},{len(r)}")
                    ratios[d].append(o.runtime.get(d) / static.get(d))
                if o.code == "Committed":
                    ref = ref[:a] + r + ref[b:]
                    out = o.output or {}
                    self.assertEqual((out["byteLength"], out["lineCount"]), (len(ref), ref.count(b"\n") + 1), f"seed {seed}")
                got, _ = U.read(env)
                self.assertEqual(got, ref, f"seed {seed}: text differs after {o.code} edit {a},{b},{len(r)}")
        return {"codes": codes, "worst": {d: max(v) for d, v in ratios.items()}}

    def test_fanout_16_random_edits(self) -> None:
        total: Dict[str, int] = {}
        for seed in SEEDS:
            res = self.run_seed(Config(), seed, TREES_PER_SEED)
            for k, v in res["codes"].items():  # type: ignore[union-attr]
                total[k] = total.get(k, 0) + v
        print(f"\nfanout 16: {sum(total.values())} edits {total}")
        self.assertGreater(total.get("Committed", 0), 0.5 * sum(total.values()))
        for code in ("NoOp", "Utf8BoundaryInvalid"):
            self.assertGreater(total.get(code, 0), 0, f"no {code} witness")

    def test_fanout_8_random_edits(self) -> None:
        res = self.run_seed(Config(fanout=8), 21, 2 if not LONG else 20)
        self.assertGreater(res["codes"].get("Committed", 0), 0)  # type: ignore[union-attr]


class Extremes(unittest.TestCase):
    """The declared limits are reached, and suffice, at the worst-case edit."""

    cfg = Config()

    def worst(self) -> Tuple[U.Outcome, Dict[str, int]]:
        env, txt, marks = U.shaped(self.cfg, random.Random(3), "both", 14)
        r = bytes(random.Random(4).choice(b"xy\n") for _ in range(4201))
        a, b = marks["left"] + 4095, marks["right"] + 1
        o = U.run(env, a, b, r)
        got, _ = U.read(env)
        self.assertEqual(got, txt[:a] + r + txt[b:])
        return o, dict(E.ClosureStats.last)

    def test_worst_edit_commits_under_its_static_bound(self) -> None:
        static, _ = U.static_bound(self.cfg)
        o, _ = self.worst()
        self.assertEqual(o.code, "Committed")
        self.assertTrue(all(o.runtime.get(d) <= static.get(d) for d in DIMS), f"{o.runtime} vs {static}")

    def test_full_paths_reach_every_closure_limit(self) -> None:
        env, _, marks = U.shaped(self.cfg, random.Random(3), "both")
        U.run(env, marks["left"] + 4095, marks["right"] + 1, b"x")
        got = E.ClosureStats.last
        want = {"occurrences": self.cfg.occurrences, "scans": self.cfg.scans, "Head": 1,
                "Branch": self.cfg.branch_rows, "Leaf": self.cfg.leaf_rows}
        self.assertEqual(got, want)

    def test_scan_budgets_reach_their_maxima(self) -> None:
        env = U.load(self.cfg, b"p" * 4096, random.Random(3), leaf_sizes=(4096, 4096))  # one full leaf
        o = U.run(env, 4096, 4096, b"q" * 4201)  # append: the left piece is the whole leaf
        self.assertEqual(o.code, "Committed")
        self.assertEqual((o.phase_use[0], o.phase_use[2], o.phase_use[3]), (512, 525, 1))

    def test_selector_runtime_never_exceeds_its_static_helper(self) -> None:
        env = U.load(self.cfg, b"abc\n" * 30000, random.Random(9), leaf_sizes=(50, 4096), fill=(8, 16))
        E.ClosureStats.worst_selector = Cost()
        U.run(env, 100, 70000, b"z")
        helper = E.selector_cost(env.spec(), env.kinds, __import__("rope").selector,
                                 {k: __import__("machine").SYM for k in ("lo", "onS", "onE", "start", "end")})
        w = E.ClosureStats.worst_selector
        self.assertTrue(w.steps > 0 and all(w.get(d) <= helper.get(d) for d in DIMS), f"{w} vs {helper}")


if __name__ == "__main__":
    unittest.main()
