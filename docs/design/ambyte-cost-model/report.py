"""Print the static bound of ReplaceRange, its breakdown, sensitivities and observed runtime.

Model of a proposal: no number here is a compiled minimum.
Run: python3 report.py
"""
from __future__ import annotations

import random
import statistics
from typing import Dict, List

import effects as E
import machine
import rope
import ropeutil as U
from cost import CEILINGS, DIMS, Cost
from rope import Config

# Sensitivity only, not in the note: closure rows, occurrences, edges and candidates as small
# layout structs (bytes each) in place of v2 records. Echo's per-row, per-scan and per-range
# working-set constants are kept.
LAYOUT_ROW = 32 + 1 + 8  # nodeId, kind, a view handle
LAYOUT_GUIDE = 8 + 8 + 8 + 1  # lo, start, end, two flags
LAYOUT_OCC = 1 + 1 + 2 + 2 + LAYOUT_GUIDE  # depth, slot, parent, node, guide
LAYOUT_EDGE = 32 + 2 + 2 + 1  # edgeId, from, node, slot
LAYOUT_CAND = LAYOUT_GUIDE + 8 + 1 + 2 * LAYOUT_ROW  # guide, depth, slot, parent, child


def closure_terms(cfg: Config) -> Dict[str, Cost]:
    env = rope.make_env(cfg)
    helper = E.selector_cost(env.spec(), env.kinds, rope.selector, {k: machine.SYM for k in ("lo", "onS", "onE", "start", "end")})
    return E.closure_terms(env.spec(), env.kinds, helper)


def layout_closure_read(cfg: Config) -> int:
    """Closure read bytes if the result were layout-typed (sensitivity, not in the note)."""
    spec = rope.make_env(cfg).spec()
    t = closure_terms(cfg)
    rows = sum(limit for _, limit, _ in spec.kinds)
    keep = ("atoms", "scans", "ranges", "selector")
    out = sum(c.read for k, c in t.items() if k.startswith(keep))
    out += 256 + LAYOUT_GUIDE + rows * (448 + LAYOUT_ROW) + spec.max_occurrences * LAYOUT_OCC
    out += spec.max_edges * (LAYOUT_EDGE + 2 * LAYOUT_GUIDE + 2 * LAYOUT_ROW + LAYOUT_CAND)
    return out


def bound_section(cfg: Config) -> Cost:
    total, acc = U.static_bound(cfg)
    print("Static bound, fanout 16, height 4 (model of a proposal)")
    for d in DIMS:
        print(f"  {d:6} {total.get(d):>12,} / {CEILINGS[d]:>12,}  ({100 * total.get(d) / CEILINGS[d]:.1f}%)")
    print("\nBreakdown (steps, read bytes, built bytes)")
    for term, c in sorted(acc.items(), key=lambda kv: -kv[1].steps):
        print(f"  {term:28} {c.steps:>9,} {c.read:>11,} {c.built:>11,}")
    print("\nClosure read, by term (steps, read bytes)")
    for term, c in closure_terms(cfg).items():
        print(f"  {term:76} {c.steps:>7,} {c.read:>11,}")
    print(f"  layout-typed result (sensitivity, not in the note): read bytes {layout_closure_read(cfg):,}")
    return total


def sensitivity_section(cfg: Config) -> None:
    print("\nSensitivity (steps, read, built)")
    for f in (8, 16, 32):
        for hgt in (3, 4, 5):
            t, _ = U.static_bound(Config(fanout=f, max_height=hgt))
            print(f"  F={f:2} H={hgt}: {t.steps:>9,} {t.read:>11,} {t.built:>11,}")
    t, acc = U.static_bound(cfg, hash_per_byte=True)
    print(f"  identity hashing per byte (Echo today): steps {t.steps:,}; hashing term {acc['identity hashing'].steps:,}")


def runtime_section(cfg: Config, total: Cost) -> None:
    print("\nObserved runtime (steps), and the largest runtime/static ratio per dimension")
    rng = random.Random(1)
    groups: Dict[str, List[Cost]] = {"small": [], "random": [], "worst": []}
    for _ in range(4):
        env = U.load(cfg, b"line of text\n" * 20000, rng, leaf_sizes=(2000, 4096), fill=(8, 16))
        for _ in range(25):
            a = rng.randint(0, 200000)
            o = U.run(env, a, a + rng.randint(0, 3), b"xy")
            if o.code == "Committed":
                groups["small"].append(o.runtime)
        for _ in range(25):
            n = len(U.read(env)[0])
            a = rng.randint(0, n)
            o = U.run(env, a, min(n, a + rng.choice([0, 100, 4096, 30000])), b"z\n" * rng.randint(0, 2100))
            if o.code == "Committed":
                groups["random"].append(o.runtime)
    for seed in range(5):
        env, _, mk = U.shaped(cfg, random.Random(seed), "both", 14)
        r = bytes(random.Random(seed + 9).choice(b"xy\n") for _ in range(4201))
        o = U.run(env, mk["left"] + 4095, mk["right"] + 1, r)
        assert o.code == "Committed", o.code
        groups["worst"].append(o.runtime)
    for name, runs in groups.items():
        steps = [c.steps for c in runs]
        ratios = ", ".join(f"{d} {max(c.get(d) for c in runs) / total.get(d):.3f}" for d in DIMS)
        print(f"  {name:6} n={len(runs):3}: min {min(steps):,} median {statistics.median(steps):,.0f} max {max(steps):,}; ratios {ratios}")


def main() -> None:
    cfg = Config()
    total = bound_section(cfg)
    sensitivity_section(cfg)
    runtime_section(cfg, total)


if __name__ == "__main__":
    main()
