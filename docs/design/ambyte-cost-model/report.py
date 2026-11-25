"""Print the static bound of ReplaceRange, its breakdown, sensitivity and observed runtime.

Model of a proposal: no number here is a compiled minimum.
Run: python3 report.py
"""
from __future__ import annotations

import random
import statistics
from typing import List

import ropeutil as U
from cost import CEILINGS, DIMS
from rope import Config


def main() -> None:
    cfg = Config()
    total, acc = U.static_bound(cfg)
    print("Static bound, fanout 16, height 4 (model of a proposal)")
    for d in DIMS:
        print(f"  {d:6} {total.get(d):>12,} / {CEILINGS[d]:>12,}  ({100 * total.get(d) / CEILINGS[d]:.1f}%)")
    print("\nBreakdown (steps, read bytes, built bytes)")
    for term, c in sorted(acc.items(), key=lambda kv: -kv[1].steps):
        print(f"  {term:28} {c.steps:>9,} {c.read:>11,} {c.built:>11,}")
    print("\nSensitivity")
    for f, hgt in ((8, 4), (16, 3), (16, 4), (16, 5), (32, 4), (32, 3)):
        t, _ = U.static_bound(Config(fanout=f, max_height=hgt))
        print(f"  F={f:2} H={hgt}: steps {t.steps:>9,} read {t.read:>11,} built {t.built:>11,}")
    print("\nObserved runtime / static (steps)")
    rng = random.Random(1)
    small: List[float] = []
    for _ in range(4):
        env = U.load(cfg, b"line of text\n" * 20000, rng, leaf_sizes=(2000, 4096), fill=(8, 16))
        for _ in range(25):
            a = rng.randint(0, 200000)
            o = U.run(env, a, a + rng.randint(0, 3), b"xy")
            if o.code == "Committed":
                small.append(o.runtime.steps)
    print(f"  small edits n={len(small)}: min {min(small):,.0f} median {statistics.median(small):,.0f} max {max(small):,.0f}")
    worst: List[float] = []
    for seed in range(5):
        env, _, mk = U.shaped(cfg, random.Random(seed), "both", 14)
        r = bytes(random.Random(seed + 9).choice(b"xy\n") for _ in range(4201))
        o = U.run(env, mk["left"] + 4095, mk["right"] + 1, r)
        assert o.code == "Committed", o.code
        worst.append(o.runtime.steps)
        last = o
    print(f"  worst-case edits n={len(worst)}: min {min(worst):,.0f} median {statistics.median(worst):,.0f} max {max(worst):,.0f}")
    print("  worst ratio per dim: " + ", ".join(f"{d} {last.runtime.get(d) / total.get(d):.3f}" for d in DIMS))


if __name__ == "__main__":
    main()
