# Ambyte cost model: rope `ReplaceRange`

Status: an executable **model of a proposal**, not a compiler. It models the cost
rules of [the Ambyte language design](../ambyte-language.md) at `08d758c2`. No
number here is a compiled minimum, and no number has been compared with Echo's
runtime. Agent-written; no human editorial pass.

## Question and answer

Under the proposed rules, does a 16-way rope `ReplaceRange` (replacement up to
4,201 bytes) have a static cost bound under Echo's frame ceilings?

**In this model, yes**, with room to spare. Fan-out 16, height at most 4:

| Dimension | Static bound | Ceiling | Share |
| --- | ---: | ---: | ---: |
| Steps | 416,775 | 1,048,576 | 39.7% |
| Read bytes | 2,105,146 | 67,108,864 | 3.1% |
| Built bytes, counted against the write ceiling | 1,452,174 | 16,777,216 | 8.7% |

The bound is computed by structure from one program text (`rope.py`). The same text
run on real data never exceeded it in any dimension. The largest runtime-to-static
ratio seen is 0.911 in steps, 1.000 in read bytes and 0.808 in built bytes, all from
the constructed worst-case edit.

How the bytes are split (open decision 1): typed atom reads, outgoing-edge reads
and the closure read count as **read bytes**. Everything a program builds counts as
**built bytes**, held against the 16 MiB write ceiling: record and list shells,
struct builds, arena capacity, identity results, and the template bytes of write
intents. This is the conservative assignment, because the write ceiling is the
smaller one.

## Breakdown

| Term | Steps | Read bytes | Built bytes | What multiplies what |
| --- | ---: | ---: | ---: | --- |
| Line-break scan | 249,002 | 0 | 728,944 | 1,571 rounds (phase budgets 512+7+525+7+512+7, plus 1) × about 158 steps per word round, which includes a 7-field state record each round |
| New-node construction | 50,164 | 0 | 393,988 | 4 leaves × (3 tail spans at 1 per word ≈ 1,550 steps); 4 levels × 3 branches × 16 children × the sequence lookup; arenas 4×4,100 + 13×193 bytes |
| Path gather | 39,952 | 0 | 190,900 | 114 occurrences × about 350 steps (24 path slots updated by `select`) |
| Closure read | 35,940 | 2,044,606 | 400 | Echo template: 114 occurrences, 113 edges, 114 scans × selector (about 120 steps), 81 Branch × 193 + 32 Leaf × 4,100 + 1 Head × 24 read bytes; ranges 114 × 17 × 384 bytes |
| Identity hashing | 33,726 | 0 | 36,000 | 13 branches × (71 + 25 words + 16 × 67) + 13 × 16 edge ids × 74 + 4 leaves × (71 + 513) + heads, digest |
| Head and buffer | 4,618 | 60,540 | 1,461 | buffer read, 2 outgoing reads at maxEdgeScans 114 × 256 bytes |
| Writes | 1,641 | 0 | 98,093 | 13 branches + 4 leaves + head ensure-node; 13 × 16 + 2 ensure-edge; replace-edge; replace-atom; 344 bytes each plus the atom |
| Leaf pieces, no-op, head checks, other | 1,732 | 0 | 2,388 | |

The scan is 60% of the steps. It counts line breaks eight bytes at a time with a
SWAR popcount. Each round still pays for its state record (v2 record shell) and
for operand reads at one step each (assumption A1). If operand reads were free,
roughly half of every scalar-heavy term would go.

## Sensitivity

| Fan-out, height | Steps | Read bytes | Built bytes |
| --- | ---: | ---: | ---: |
| 8, 4 | 342,529 | 886,290 | 1,070,430 |
| 16, 3 | 372,640 | 1,548,442 | 1,263,512 |
| 16, 4 | 416,775 | 2,105,146 | 1,452,174 |
| 16, 5 | 464,666 | 2,661,850 | 1,657,860 |
| 32, 3 | 483,707 | 4,079,275 | 2,064,364 |
| 32, 4 | 573,229 | 5,598,251 | 2,535,176 |

Every row fits. The scan term does not depend on fan-out. The terms that grow with
fan-out are the closure rows (every child of a path node is a row), the per-branch
loops and the edge identities.

## Observed runtime (steps, `report.py`)

| Edits | n | Min | Median | Max |
| --- | ---: | ---: | ---: | ---: |
| Small (2-byte replacement, ≤ 3 bytes deleted, 260 KB text) | 100 | 100,571 | 125,730 | 145,507 |
| Worst case (4,201-byte replacement spanning two full paths of a height-4 tree) | 5 | 379,725 | 379,725 | 379,725 |

A small edit is already about a quarter of the static bound. That is principle 1 at
work: reads are charged at declared maxima (the read ratio is always 1.000), and
the closure is charged its template at declared limits.

## Rope design

- **Layout** (as in the design note): `Branch { count: Count<16>, height: Bits<3>,
  cumLength: Array<U64,16>, cumBreaks: Array<U32,16> }` (193 bytes, 2 checks),
  `Leaf { lineBreaks: U32, text: tail Array<U8, max=4096> }` (1 check),
  `Head { byteLength, lineCount, sequence: U64 }`, `Buffer { version: U64, key: Array<U8,32> }`.
- **Child links.** Child `i` is an edge of type `child_i`. One edge type per slot
  keeps the order without edge payloads. It also lets two identical children sit in
  one branch: with a single child edge type they would be a duplicate outgoing edge,
  which Echo's `contentAddress` refuses.
- **One closure read** from the basis head over `root` and `child_0..15`. The
  selector follows the children holding `start` and `end` (at most two path nodes
  per level). Every child of a followed node is a row, because a new branch needs
  the ids of its untouched children, and the closure reports ids only for rows.
- **Splice.** At the leaves, `L[:s] ++ replacement ++ R[e:]` (at most 12,393 bytes)
  is cut into k = ceil(n / 4,088) ≤ 4 leaves. Each cut snaps down to its piece's
  8-byte grid, so a leaf is at most 4,095 bytes and every scanned word lies in one
  chunk. Then, at each level from the leaves up, the new sequence is left siblings,
  then the new nodes, then right siblings (at most 34). It is cut evenly into at
  most 3 branches. A root with one child collapses once. A root that overflows gets
  a new root, or the edit is refused with `ResourceLimitExceeded` above height 4.
- **Fill policy: no minimum fill.** Splits produce nodes that are at least half full.
  Deletions can leave small leaves and thin branches, and nothing merges them. The
  trade-off: a B-tree minimum needs sibling merges, and a merge at a branch needs
  the sibling's child ids. That means expanding more rows per level in the closure
  (about 2× rows) and a second sequence source per level. Without a minimum,
  capacity is not guaranteed: adversarial deletions can fragment a tree until an
  edit hits the height bound. A separate compaction operation would be needed. A
  "rebuild when over height" policy has no static bound, so it was not chosen.
- **Contract** (Jedit `ReplaceRange.edict`): buffer read and canonical-head check
  (`BasisNotCanonical`), range order, UTF-8 replacement, one anchor, head identity
  recomputed (`ContentIdentityMismatch`), head shape against the root
  (`MalformedRope`), `RangeOutOfBounds`, UTF-8 boundary at both ends, no-op, checked
  counters (`ArithmeticOverflow`), then one atomic proposal: ensure every new leaf,
  branch and child edge, the new head and its root and anchor edges, retarget
  `canonicalHead` (expected: basis), and replace the buffer atom guarded by its
  attachment digest. **Deviations:** (1) obstruction precedence follows statement
  order, not today's code table; (2) a no-op is detected only when the replaced
  range lies in one leaf or in two adjacent sibling leaves. A same-length identical
  replacement across three or more leaves commits instead of reporting `NoOp`, since
  the unread middle leaves cannot be compared. (3) The head id is one
  `contentAddress`, not today's `rootedHeadId`/`emptyHeadId`.

## Declared limits and why each suffices

| Limit | Value | Argument | Test at the extreme |
| --- | ---: | --- | --- |
| Closure Head rows | 1 | the start node | `test_full_paths_reach_every_closure_limit` |
| Closure Branch rows | 81 | root + its 16 children + 2 path nodes × 16 children at depths 3 and 4 | same (reached exactly) |
| Closure Leaf rows | 32 | 2 path nodes at depth 4 × 16 children | same |
| Occurrences / edges / scans | 114 / 113 / 114 | 2 + 16 × 7; scans are the head's 2 edges plus 16 per expanded branch (≤ 7) | same |
| Max depth | 5 | head + 4 levels | |
| Leaf arena | 4 | k ≤ ceil(12,393 / 4,088) | worst-case edit builds 4 |
| Branch arena | 13 | ≤ 3 per level × 4 + 1 root | |
| Scan phases W/B per piece | 512/7, 525/7, 512/7; total 1,571 | ⌊bound/8⌋ word rounds and < 8 byte rounds per piece | `test_scan_budgets_reach_their_maxima` (512, 525, 1 used) |
| Gather loop | 114 | the occurrences | |
| Level loop | 4 | the height | |

## Charging rules and adaptations

The interpreters (`machine.py`) charge the design's table. Constructs outside the
table use v2 rules from `fold_work.rs` and `fold_work/shared_reads.rs`: own step 1
for local, field, if, match, fold, call and fail; record shell = 1 + fields cells,
steps cells + 1, bytes 64 + Σ(64 + key length); list shell; fold round + 1; a match
binder costs 1. Effect templates come from `provider_effect_costs.rs`, and identity
costs from `identity.rs`.

- **A1** Operand reads cost one step each (v2 `Local`) on top of an operation's one
  step. The table does not say whether "1" includes them.
- **A2** A constant operand costs one step and no bytes (v2 would build a 64-byte
  cell).
- **A3** The static `if` takes the per-dimension maximum of its arms. A failing arm
  costs its `Fail`.
- **A4** `isUtf8` keeps a v1-style charge: one step per byte of the declared
  maximum (4,201).
- **A5** Static arena linearity is not modelled: the concrete machine refuses the
  reuse of a consumed handle on executed paths.
- **A6** The closure returns rows breadth-first, with children in `edgeTypes`
  order. The program relies on this to find child `i` at `base + i`, and checks the
  parent and slot of each row it uses.
- **E1** Typed atom read: steps = validations(input) + checks(T) + 1. Read bytes =
  max size(T) + 448 (Echo charges 2 × bytesMax + 448; with a view the payload is
  retained once, not copied).
- **E2** Closure: the template's `atom` term becomes, per kind, limit × checks in
  steps and limit × max size in bytes, counted once. A row's atom is a one-cell
  view in `copy(node)`.
- **E3** Closure selector `helper` is charged per **scan** (114), not per recorded
  edge (113). The selector runs on every candidate, and the template charging it
  per output edge looked unsound.
- **E4** All closure template bytes count as read bytes.
- **E5** `contentAddress` = 71 + words(view bound) + 67 per edge at the list's
  declared maximum; 96 + 64 per edge bytes. `contentEdgeId` 70, `slotEdgeId` 69,
  `attachmentValueDigest` 68 + words. No copy-in of the edge list (assumed to pass
  by reference).
- **E6** Typed writes: validations(input) + 1 + checks(T) steps; 344 + bytesof
  (max size) bytes. Writing an arena element is not charged a separate `copy`.
- **E7** One `maxEdgeScans` (114) serves every read in the operation, as Echo's
  single `graphReads.maxEdgeScans` parameter does. The two outgoing reads are
  charged 114 scans each.

## Design feedback

1. **Cost table, scalar row.** It is unclear whether "1 step" includes reading the
   operands (v2 charges every `Local` one step). The difference is about 2× on the
   dominant terms. Suggested wording: "including its operand reads" or "plus one
   step per operand read".
2. **Constants** are not in the table. v2 builds a 64-byte cell per integer literal.
   State that a scalar literal operand costs nothing beyond its operation.
3. **Building a tail from several spans.** There is no concatenation, so a leaf
   built from `L[:s] ++ repl ++ R[e:]` needs a multi-span tail build. This model
   assumes `build` accepts a list of spans for a tail, charged 1 per word of each
   span's static bound, and that bytes are capped at the tail maximum. The note
   should say this or give a `concat` into a tail.
4. **Static bound of a sliced span.** `byteRange` keeps the parent's bound, so each
   of the three spans of a leaf is charged at full width (4,096 + 4,201 + 4,096
   words) although together they hold at most 4,096 bytes. Sound but 3× loose. A
   rule for "spans whose total is bounded by construction" is missing.
5. **No byte search or count primitive.** Line-break counting is 60% of the bound,
   even with SWAR. A `count(span, byte)` charged 1 per word, or a defined `popcount`
   over a span, would cut it to about 1,550 steps.
6. **Unaligned word reads.** `as<U64>()` on an 8-byte span works, but a trailing
   partial word needs a byte loop. A zero-padded `wordAt(span, i)` would remove the
   B phases.
7. **Phased-fold accounting.** It is unclear whether `stop` counts toward `total`
   and whether the per-round charge is the v2 fold round (+1) plus the dispatch
   (+1). The model charges one per round, `total` times. It also does not say that
   the state record is rebuilt each round: that shell is a large hidden term (about
   10 steps and 600 bytes per round here). Suggest: "each round is charged the
   dispatch, the step, and nothing else; `total` includes the stop round."
8. **Phase budgets per piece forced one phase pair per piece** (six phases plus
   Done). A phased fold over a sequence of spans would be a common pattern; an
   iterator construct with a bound per span would be clearer.
9. **Per-kind limits count rows, not occurrences.** Content addressing deduplicates
   identical subtrees, so per-kind row limits are reached only when children are
   distinct. The occurrence limit is what binds in general. The note should say
   which (rows or occurrences) the kind limits count and whether dedup applies.
10. **The closure's row order is not specified.** A program that indexes children
    needs it (A6). Specify breadth-first, with children in `edgeTypes` order then
    target order.
11. **Non-path children must be rows.** A new branch needs the ids of its untouched
    children, and the closure only exposes ids through rows. That forces reading
    16 child atoms per path node (32 leaves at 4,100 bytes each) where only ids are
    needed. A closure option to record edges to unexpanded children without reading
    their atoms would cut most of the read bytes.
12. **Closure selector template.** `helper` is charged per output edge, but the
    selector is consulted per candidate (E3). Echo's template should charge per scan
    or per candidate.
13. **`Count<N>` with a parallel array does not give one encoding per value.**
    Entries past `count` in `cumLength` can be nonzero and still valid, which gives
    two encodings of the same logical node and different ids. `Vector` fixes this
    only for one array. Suggest a `Vector` family with a shared `end`, or a check
    rule "elements past a named `Count` field are zero".
14. **Writing an arena element.** A view cannot leave the operation, but the note
    does not say whether writing an arena element's bytes as an atom is a `copy`
    (1 per word plus bytesof) on top of the typed write's bytesof (E6). As written
    it would double-charge.
15. **Identity intrinsics on lists.** The table covers the atom view only. The
    edge list (up to 16 records) is still a v2 value: say whether the v2
    foreign-call copy-in applies (`shared_foreign_copies`). If it does, add about
    6.4 KB and 81 steps per branch.
16. **Static linearity across arms.** "Each arm can consume the arena at most once"
    needs a join rule. When one arm pushes and the other passes the handle through,
    the result must be the pushed handle in one case and the original in the other.
    This model's static machine treats handles as tokens (A5).
17. **Runtime charge differs from static for every `if`.** Principle 1 ("the static
    bound equals the runtime charge") holds for reads and templates only. The
    runtime charges the arm it runs, and loops charge the rounds they run.
    Observed: 0.12 to 0.91 of the bound. The note should state that principle 1
    means "runtime ≤ static, with equality for sizes", or require the runtime to
    charge the static arm maximum.
18. **Validation cost on read is charged per row at the kind's checks.** That is
    sound here (1-2 steps). The design's statement that a tail "adds nothing beyond
    the length" leaves a tail of non-UTF-8 text unchecked, which is correct for
    bytes but worth saying, because the rope's text invariant is UTF-8 at character
    boundaries only.
19. **Option payload of a view.** `get`, `byteRange` and `as<T>` all return an
    `Option`, and each unwrap is a v2 match (3 steps). Fine, but the table does not
    list the unwrap, which is most of the per-word cost in the scan.
20. **Branches with known small arms.** Mutation testing found that dropping the
    then-arm from the static `if` maximum did not break soundness on 250 random
    edits: the slack elsewhere hides it. Without range analysis (open decision 6),
    the bound carries tens of percent of slack that the tests cannot see.

## Files and how to run

Python 3.9+, standard library only. From this directory:

```sh
python3 report.py                 # static bound, breakdown, sensitivity, runtime distribution (~5 s)
python3 -m unittest               # 45 tests, ~26 s
AMBYTE_LONG=1 python3 -m unittest # 10x the random edits
AMBYTE_SEED=12 python3 -m unittest test_rope   # replay one seed
```

| File | Owns |
| --- | --- |
| `layout.py` | layout types, MSB-first encoding, validity, views and spans |
| `cost.py` | cost vectors, ceilings and every cited constant |
| `machine.py` | the two interpreters (`Concrete`, `Static`) and the shared cost rules |
| `effects.py` | reads, closure, writes and identity intrinsics with their templates |
| `store.py` | the graph store model, content addressing, atomic admission |
| `rope.py` | the rope types, selector and `ReplaceRange`: the one program text |
| `ropeutil.py` | bulk loader, invariant-checking reader, worst-case trees, runners |
| `report.py` | the numbers in this README |

## Test results

`python3 -m unittest`: 45 tests pass in about 26 s. This includes 1,000 random
edits at fan-out 16 (653 committed, 264 `Utf8BoundaryInvalid`, 83 `NoOp`) plus 50
at fan-out 8. Each edit is checked against a bytes reference for text, byte length
and line count; every tree invariant and every content address is re-verified; and
runtime ≤ static is checked in all three dimensions. There are 21 fail-closed tests
and 18 layout tests.

Calibration: halving the static phase budgets makes the worst-case soundness test
fail; disabling the `Count` check makes the layout and read-validation tests fail.
Dropping one `if` arm from the static maximum was not caught (feedback 20).

## Not verified

- No comparison with Echo's meter or with a compiled Ambyte minimum (none exists).
- Hashes model the shape of `content_address_v1`, not its bytes.
- Echo's closure semantics (row dedup, what `expand: false` records, order) are
  assumed (A6, E2, E3).
- Static linearity is not checked (A5).
- The adversarial fragmentation behaviour of the no-minimum policy is not measured.
