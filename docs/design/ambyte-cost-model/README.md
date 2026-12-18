# Ambyte cost model: rope `ReplaceRange`

Status: an executable **model of a proposal**, not a compiler. It models the cost
rules of [the Ambyte language design](../ambyte-language.md) and
[the draft reference](../ambyte-language-reference.md) at commit `df03c8df`
(branch `design/ambyte-language`). Where the two differ, it follows the note's
intent and uses the reference's precise rule; each difference is listed under
[Note and reference disagree](#note-and-reference-disagree). No number here is a
compiled minimum, and no number has been compared with Echo's runtime.
Agent-written; no human editorial pass.

## Question and answer

Under the proposed rules, does a 16-way rope `ReplaceRange` (replacement up to
4,201 bytes) have a static cost bound under Echo's frame ceilings?

**In this model, yes.** Fan-out 16, height at most 4:

| Dimension | Static bound | Ceiling | Share |
| --- | ---: | ---: | ---: |
| Steps | 147,284 | 1,048,576 | 14.0% |
| Read bytes | 1,983,123 | 67,108,864 | 3.0% |
| Built bytes, counted against the write ceiling | 894,692 | 16,777,216 | 5.3% |

One program text (`rope.py`) is evaluated two ways: statically, by structure, for
the bound; and concretely, on an in-memory store, with a meter. No run exceeded
the bound in any dimension. Typed atom, outgoing-edge and closure reads count as
read bytes; everything the program builds counts as built bytes, against the
smaller write ceiling (open decision 1, the cautious assignment).

## What changed since the previous model (`08d758c2` rules)

| Term | Old steps | New steps | Cause |
| --- | ---: | ---: | --- |
| Line-break count | 249,002 | 6,212 | `countByte` per span (3 spans per new leaf at 512 + 526 + 512 words) replaces the SWAR phased fold and its per-round state record |
| New-node construction | 50,164 | 34,058 | operand and literal reads are inside each operation's step; unwrap is 1 step, not 3; the vector branch literal is 34 steps |
| Path gather | 39,952 | 23,080 | operand reads inside the step (`select` was 4 steps, now 1) |
| Closure read | 35,940 | 31,924 | leaf rows identifier-only (-32); a branch validates in 26 steps, not 2 (+1,944); cheaper selector |
| Identity hashing | 33,726 | 35,686 | non-view arguments keep the foreign-call copy-in: a 16-edge list is 82 steps and 6,368 bytes per branch hash, an id 2 steps and 96 bytes; minus operand reads |
| Leaf reads (new) | 0 | 8,331 | identifier-only leaf rows mean the two path leaves are read as typed atoms; each is checked with `isUtf8` (4,098 steps) |
| Head and buffer | 4,618 | 4,586 | operand reads |
| Writes | 1,641 | 1,953 | 13 branch writes validate 26 steps, not 2 |
| Splice, cuts, head checks, other | 1,732 | 1,454 | cut snapping to character boundaries added; operand reads removed |
| **Total steps** | **416,775** | **147,284** | |

Read bytes 2,105,146 → 1,983,123: identifier-only leaf rows remove
32 × 4,100 = 131,200; the two typed leaf reads add 2 × (4,100 + 448) = 9,096; the
194-byte branch adds 81. Built bytes 1,452,174 → 894,692: the scan's state records
(728,944) are gone; identity copy-in adds 171,240.

## Breakdown

| Term | Steps | Read bytes | Built bytes |
| --- | ---: | ---: | ---: |
| Identity hashing | 35,686 | 0 | 207,240 |
| New-node construction | 34,058 | 0 | 394,001 |
| Closure read | 31,924 | 1,913,487 | 400 |
| Path gather | 23,080 | 0 | 190,900 |
| Leaf reads | 8,331 | 9,096 | 1,202 |
| Line-break count | 6,212 | 0 | 0 |
| Head and buffer | 4,586 | 60,540 | 1,461 |
| Writes | 1,953 | 0 | 98,106 |
| Splice and cuts | 1,307 | 0 | 0 |
| Head checks, other | 147 | 0 | 1,382 |

New-node construction is dominated by the leaf arena (4 × 4,100 bytes), the branch
arena (13 × 194), 13 branch literals with 16 sequence lookups each, and the leaf
tail builds (1,550 steps each). Path gather is 114 rounds of a 24-slot `select`
update; its bytes are the v2 record shell rebuilt every round.

### Where the read bytes go

| Part of the closure read | Read bytes | Why |
| --- | ---: | --- |
| Ranges | 744,192 | Echo's template charges 384 bytes per occurrence per edge type: 114 × 17 × 384. The 17 edge types are `root` plus one `child_i` per slot |
| Edge list and candidates | 690,995 | per recorded edge (113): the edge record, two guide records, two row records and the candidate record, each a v2 record shell at its declared maximum |
| Occurrence list | 224,580 | 114 occurrences × (guide record + occurrence record) |
| Row list | 130,644 | 114 rows × (448 + row record) |
| Selector | 77,178 | 114 scans × the selector's built bytes |
| Scans | 29,184 | 114 × 256 |
| Atoms | 15,738 | 1 Head × 24 + 81 Branch × 194; leaf rows are identifier-only |
| Fixed | 976 | |
| **Closure total** | **1,913,487** | |

Outside the closure: two outgoing-edge reads at 114 scans × 256 bytes each (60,540
with their lists) and two leaf reads (9,096).

The note says that child atoms read only for their identifiers are most of the
read bytes. That is not so. Under the old rules all atom bytes were 146,857 of
2,105,146 (7%); identifier-only rows save 131,200 (6.2%). The read bytes are
dominated by the result's list shells at the declared maxima (rows 114,
occurrences 114, edges 113: 1,046,219 bytes together) and by the per-edge-type
range term (744,192).

**Sensitivity, not in the note:** if the closure result were layout-typed (rows,
occurrences, edges and candidates as small structs, 41, 31, 37 and 116 bytes, with
Echo's per-row, per-scan and per-range constants kept), the closure read would be
958,058 bytes, half of today's. The ranges term would then be 78% of it.

## Sensitivity

| Fan-out | Height 3 | Height 4 | Height 5 |
| --- | --- | --- | --- |
| 8 | 72,463 / 602,147 / 327,848 | 88,856 / 829,827 / 432,036 | 106,289 / 1,057,507 / 544,736 |
| 16 | 114,355 / 1,426,387 / 667,624 | 147,284 / 1,983,123 / 894,692 | 182,245 / 2,539,859 / 1,138,784 |
| 32 | 205,627 / 3,825,971 / 1,592,936 | 274,700 / 5,344,947 / 2,139,492 | 347,789 / 6,863,923 / 2,720,096 |

Each cell is steps / read bytes / built bytes. Every cell fits all three ceilings.

**Identity hashing per byte.** The note charges an identity intrinsic one step per
word of the view; Echo's `identity.rs` charges one per atom byte. Per byte, the
hashing term is 52,308 steps and the bound 163,906 steps (15.6%).

## Observed runtime (`report.py`)

| Edits | n | Min steps | Median | Max | Largest runtime/static: steps, read, built |
| --- | ---: | ---: | ---: | ---: | --- |
| Small (2-byte replacement, ≤ 3 bytes deleted, 260 KB text) | 100 | 60,019 | 61,856 | 63,242 | 0.429, 1.000, 0.166 |
| Random (0 to 4,200-byte replacement, up to 30,000 bytes deleted) | 100 | 57,303 | 64,435 | 70,857 | 0.481, 1.000, 0.209 |
| Worst case (4,201 bytes over two full paths of a height-4 tree) | 5 | 120,547 | 120,547 | 120,547 | 0.818, 1.000, 0.630 |

The read ratio is always 1.000: reads are charged at declared maxima. A branch is
charged for the arm that runs and a loop for the rounds that run, so steps and
built bytes stay below the bound.

## Rope design

- **Layout** (the note's "The rope under this design"): `Entry { cumLength: U64,
  cumBreaks: U32 }`; `Branch { height: U8, children: Vector<Entry, 16> }`, 1,549
  bits = 194 bytes, validation `1 + checks` = 1 + (1 for `Count<16>` + 24 words of
  capacity) = 26 steps; `Leaf { lineBreaks: U32, text: tail Array<U8, max=4096> }`,
  validation 1 step; `Head { byteLength, lineCount, sequence: U64 }`; `Buffer {
  version: U64, key: Array<U8, 32> }`. A `Vector` stores one encoding per value:
  every bit past `end` must be zero.
- **Child links.** Child `i` is an edge of type `child_i`. One edge type per slot
  keeps the order without edge payloads and lets two identical children sit in one
  branch (one edge type would make them a duplicate outgoing edge, which Echo's
  `contentAddress` refuses). It costs 17 edge types in the closure's range term.
- **One closure read** from the basis head over `root` and `child_0..15`, with
  `kinds: { Head: 1, Branch: 81, Leaf: ids 32 }`. The selector follows the children
  holding `start` and `end`. Every child of a followed node is a row, because a new
  branch needs the identifiers of its untouched children.
- **Two typed leaf reads** of the path leaves, each checked with `isUtf8`.
- **Splice.** `L[:s] ++ replacement ++ R[e:]` (at most 12,393 bytes) is cut into
  k = ceil(n / 4,093) ≤ 4 leaves. Each interior cut starts at j × n / k and moves
  back to the nearest character boundary, at most 3 bytes, so a leaf is at most
  4,093 + 3 = 4,096 bytes and is valid UTF-8 on its own. Each new leaf is built from
  up to three spans, and its `lineBreaks` is the sum of `countByte` over them. At
  each level from the leaves up, the new sequence is the left path node's left
  siblings, the new nodes, and the right path node's right siblings (at most 34),
  cut evenly into at most 3 branches. A root with one child collapses once. A root
  that overflows gets a new root, or the edit is refused with
  `ResourceLimitExceeded` above height 4.
- **Contract** (Jedit `ReplaceRange.edict`): buffer read and canonical-head check
  (`BasisNotCanonical`), range order, UTF-8 replacement, one anchor, head identity
  recomputed (`ContentIdentityMismatch`), height bound, head counts against the
  root (`MalformedRope`), `RangeOutOfBounds`, UTF-8 boundary at both ends, no-op,
  checked counters (`ArithmeticOverflow`), then one atomic proposal: ensure every
  new leaf, branch and child edge, the new head and its root and anchor edges,
  retarget `canonicalHead` (expected: basis), and replace the buffer atom guarded by
  its attachment digest. A stored leaf the operation reads that is not valid UTF-8,
  or does not match its parent's entry, is `MalformedRope`.

### Departures from today's contract

| | Departure | Removable cheaply? |
| --- | --- | --- |
| D1 | Obstructions are reported in statement order, not today's code table | yes, by reordering statements, but today's order was not re-checked for this revision |
| D2 | `NoOp` is detected only when the replaced range lies in one leaf or in two adjacent sibling leaves. An identical replacement whose range touches three or more leaves, or two consecutive leaves with different parents, commits a new head with the same text | no: the unread middle leaves cannot be compared |
| D3 | The head id is one `contentAddress`, not today's `rootedHeadId` / `emptyHeadId` | not attempted |
| D4 | A head with a second anchor edge fails with `ResourceLimitExceeded` (the outgoing read's edge bound of 1), not with today's code for that case, which was not re-verified here | yes, by reading with a bound of 2 and mapping two edges to the intended code, once that code is confirmed |

`reference.py` encodes D1 and D2 explicitly; the tests check both
(`test_identical_bytes_across_three_leaves_commit_departure_d2`). No departure was
removed in this revision.

### Fill policy: what it guarantees and what it does not

The policy has no minimum fill.

Guaranteed after every committed edit: every leaf holds 1 to 4,096 bytes of valid
UTF-8; all leaves are at one depth; height is at most 4; every cumulative entry and
every content address is correct. A node made by a split holds at least half of
its maximum; a leaf made by a split holds at least about 2,044 bytes. An edit
whose range crosses subtrees re-chunks the siblings along its path, so such edits
merge as a side effect.

Not guaranteed: capacity at any document size. An edit is refused with
`ResourceLimitExceeded` when every node on its path is full and the root would
overflow at height 4, whatever the document's length. This state is reachable
through the operation's own edits from a tree it built:
`test_own_edits_reach_a_small_document_that_refuses_an_insert` (fan-out 4, height
3) keeps the first leaf at two bytes and inserts 4,201 bytes before it 39 times,
which fills the left path; it then cuts every leaf to two bytes. The result is an
80-byte document of 40 leaves that refuses a 4,201-byte insert. A deletion that
ends at a leaf boundary also re-chunks the following leaf and can add a leaf, so
on a full path a deletion can be refused too (reasoned from the code, not tested).

This revision did item (i) of the review (reachability), not item (ii) (a policy
that restores a guarantee). A compaction operation, or greedy repacking along the
edited path, remains open (open decision 21).

## Declared limits and why each suffices

| Limit | Value | Argument | Test at the extreme |
| --- | ---: | --- | --- |
| Closure Head rows | 1 | the start node | `test_full_paths_reach_every_closure_limit` |
| Closure Branch rows | 81 | root + its 16 children + 2 path nodes × 16 children at depths 3 and 4 | same (reached exactly) |
| Closure Leaf rows (ids) | 32 | 2 path nodes at depth 4 × 16 children | same |
| Occurrences / edges / scans | 114 / 113 / 114 | 2 + 16 × 7; scans are the head's 2 edges plus 16 per expanded branch (≤ 7) | same |
| Max depth | 5 | head + 4 levels | |
| Leaf arena | 4 | k ≤ ceil(12,393 / 4,093) | the worst-case edit builds 4 |
| Branch arena | 13 | ≤ 3 per level × 4 + 1 root | |
| Gather loop | 114 | the occurrences | |
| Level loop | 4 | the height | |

## Charging rules and assumptions

`machine.py` charges the reference's Cost rules table. Constructs the table does
not list keep the v2 shared-read rules (`fold_work.rs`, `fold_work/shared_reads.rs`):
own step 1 for local, field, `if`, `match`, call and fail; record shell =
1 + fields cells, steps cells + 1, bytes 64 + Σ(64 + key length); list shell; plain
fold round + 1; a variant `match` 3 steps. Effect templates come from Echo's
`provider_effect_costs.rs`, identity costs from `identity.rs`.

| | Assumption | Stated now? |
| --- | --- | --- |
| A1 | Operand and literal reads are inside the step of every table row, not only the scalar row | the reference says so for scalar operations only |
| A2 | A literal operand of a v2 construct (record field) costs one local read and no cell | no |
| A3 | A struct literal is 1 step per scalar field, nested literals by their own rule, `words` per view or tail operand; a `Vector` field is its items plus 1 for `end` | partly: the reference does not define a vector literal |
| A4 | `isUtf8` keeps a v1-style charge: one step per byte of the span's static bound | no |
| A5 | Unwrapping is 1 step; the `else` arm that fails adds the v2 `Fail` step | the 1 step yes; the failing arm no |
| A6 | Closure rows are breadth-first with children in `edgeTypes` order; per-kind limits count distinct nodes | yes |
| A7 | An identifier-only row carries id and kind, is not validated, and is charged no atom checks or bytes | yes |
| A8 | Phased fold: Σ budget × (call 2 + step body), plus `total + 1`; `stop` does not count toward `total` | yes |
| A9 | Identity intrinsics: base + words of the view; every non-view argument (ids, the edge list at its declared maximum) pays the foreign-call copy-in | yes |
| E1 | Typed atom read: input validations + 1 + checks(T) steps; max size + 448 read bytes (Echo's base) | the shape yes; Echo's 448 is this model's choice |
| E2 | Closure: per kind, limit × (1 + checks) steps and limit × max size bytes; everything else is Echo's template | yes |
| E3 | The closure selector is charged per scan (114), not per recorded edge (113) | no: Echo's template charges per edge |
| E4 | All closure template bytes are read bytes | open decision 1 |
| E5 | Writing an arena element is not a separate `copy` | yes |
| E6 | One `maxEdgeScans` (114) serves every read in the operation, as Echo's single `graphReads.maxEdgeScans` does | no |

### When the static evaluator's shortcuts are sound

The static machine evaluates a loop body once, from the abstract initial state,
and multiplies; it evaluates each phase of a phased fold once, from the initial
state. That is sound when the state's types fix every bound: no round may return a
state whose static bounds (list maxima, span and view bounds) differ from the
state it received. The static machine now checks this and refuses a body that
changes a bound (`BoundDrift`, `test_a_loop_round_that_grows_a_list_bound_is_refused`).
The body and each phase step receive a copy of the initial state, so a body that
updates its state in place cannot hide the change (`LoopShapeSnapshot`).

The static machine also checks arena linearity: `push` consumes the handle, a
handle consumed in either arm of an `if` is dead after it, and arms that return
different handles join into one fresh handle (`StaticLinearity` tests). An arm may
return only handles still live at its exit; returning a handle it consumed is a
`LinearityError` (`ConsumedHandlesAtAJoin`). The rope
program passes. The rules that forbid an arena as a `select` operand or a list
element are not checked.

## Note and reference disagree

| Topic | Note | Reference | Model |
| --- | --- | --- | --- |
| `as<T>()` | the checks of `T` | `1 + checks(T)` | reference |
| Typed atom read and write, closure per kind | checks of the type (× limit) | `1 + checks(T)` (× limit) | reference |
| Padding | Validity table: whole-byte padding is its own step | padding is inside the `1` of `1 + checks(T)` | reference (26 for this `Branch` either way, since the note's table has no length step) |
| `Vector` check | 1 step plus one per 64 bits | `checks(Count<N>)` plus elements plus one per 64 bits; 0 for the count when N + 1 is a power of two | reference |
| Comparison | 1 per word of the longer bound | `1 + words` of the larger | reference |
| `push` | the steps to build the element | 1 plus the steps to build | reference |
| Phased fold | table: "plus 1 per round"; text: one per round and one for the final `stop` | `total + 1` | reference |
| Struct literal bytes | `bytesof` the value | fixed size plus the smaller of the tail's bound and the operands' total | reference |
| `copy(v)` bytes | `bytesof` | `max(v)` | not used |
| `Leaf.lineBreaks` | `U64` in Tails (an 18-byte atom for ten bytes), `U32` in the rope section | not stated | `U32` (a 14-byte atom) |
| Read bytes of identifier-only rows | "most of the read bytes" | | false: 6.2% (above) |

## Design feedback still open

1. **Operand reads for every row (A1).** Say that every row's cost includes reading
   its operands, not only the scalar row.
2. **Vector literals (A3).** Neither document says how a `Vector` value is built,
   or how a literal guarantees zeros past `end`. The rope builds 16 entries and
   selects 0 for unused ones. A vector literal from a list of at most N elements,
   zero-filled, would make validity hold by construction.
3. **The closure result's shape dominates its read bytes.** The row, occurrence
   and edge lists at their declared maxima, as v2 record shells, are 1,046,219
   bytes; a layout-typed result would halve the closure read (sensitivity above).
4. **The range term scales with edge types.** 744,192 bytes come from
   114 occurrences × 17 edge types × 384. One edge type per child slot is what
   makes it 17. Ordered edges, or a slot field on one child edge type, would cut it
   to 2 edge types. Either is a runtime change.
5. **Correct the note's claim** about identifier-only rows (6.2%, not "most").
6. **Identity hashing unit.** The note charges per word; Echo charges per byte
   (+16,622 steps here). Decide which, and change the other.
7. **Identity copy-in of the edge list.** A 16-edge list costs 82 steps and 6,368
   built bytes per branch hash under the foreign-call rule. Passing the edge list
   as a layout array view would make it words, like the atom.
8. **One `maxEdgeScans` per operation (E6).** Unstated anywhere. The buffer and
   head reads need 1 and 2 scans but are charged 114 each (58,368 read bytes). A
   per-read scan bound would remove that.
9. **`isUtf8` under the new schedule (A4).** Unpriced. At one step per byte it is
   8,196 steps for the two leaves and 4,203 for the replacement; per word it would
   be about 1,550.
10. **Failing `else` arms (A5).** The table prices the unwrap; say what the failing
    arm costs.
11. **Phased folds.** The reference's rule is sound and simple. Two points remain:
    `total` never tightens the step term (the bound is Σ max × step whatever
    `total` is), so `total` below Σ max only shortens the dispatch term; and the
    state is a v2 record rebuilt every round, a large hidden cost (it was 728,944
    built bytes in the old scan). A layout-typed state would fix the second.
12. **Closure selector template (E3).** Echo charges the selector per recorded
    edge, but it runs per candidate.
13. **Static `if` slack.** Branches take the per-dimension maximum; without range
    analysis (open decision 6) the bound carries slack (the worst case runs at
    0.818 of the step bound).
14. **Fill policy (open decision 21).** No minimum fill means no capacity
    guarantee: an 80-byte document can refuse an insert (above). A compaction
    operation, or repacking along the edited path, is needed if Jedit wants one.

### Static and concrete agree on values

`test_mismatches.py` holds the reproducers from the review of #371 (issue #470).
Both machines read a `Bool` field as a boolean, a scalar array or vector element
as a value and an aggregate element as a view (reference, "Access"). A literal
may hold views at any depth. Typed effects and identity intrinsics serialize
the value a projected view selects, not its backing atom. Concrete outgoing and
closure reads keep their declared maximum, so an append cannot pass the bound
that the static machine prices. CI runs every `test_*.py` file here in its "Executable cost model of the language design" step.

## Files and how to run

Python 3.9+, standard library only. From this directory:

```sh
python3 report.py                 # bound, breakdown, closure terms, sensitivity, runtime (~3 s)
python3 -m unittest               # 101 tests
AMBYTE_LONG=1 python3 -m unittest # 4x the fan-out 16 edits, 10x the fan-out 8 edits (~1 min)
AMBYTE_SEED=12 python3 -m unittest test_rope   # replay one seed
```

| File | Owns |
| --- | --- |
| `layout.py` | layout types (`Vector` included), MSB-first encoding, validity, views and spans |
| `cost.py` | cost vectors, ceilings, v2 value sizes and every cited constant |
| `machine.py` | the two interpreters (`Concrete`, `Static`), the shared cost rules, static linearity and bound checks |
| `effects.py` | reads, closure (with its named terms), writes and identity intrinsics |
| `store.py` | the graph store model, content addressing, atomic admission |
| `rope.py` | the rope types, selector and `ReplaceRange`: the one program text |
| `ropeutil.py` | bulk loader, invariant-checking reader, worst-case trees, runners |
| `reference.py` | the test oracle: the expected outcome and new height of every edit |
| `report.py` | the numbers in this README |

## Test results

`python3 -m unittest`: 101 tests pass.

- **Differential.** 2,500 random edits at fan-out 16 (1,442 committed, 683
  `Utf8BoundaryInvalid`, 186 `NoOp`, 76 `RangeOutOfBounds`, 67
  `ReplacementNotUtf8`, 46 `RangeOrderInvalid`) and 50 at fan-out 8. For every edit
  the reference predicts the outcome; the rope's outcome must equal it; a committed
  edit must give the reference text and the predicted height. After every edit the
  reader re-checks every invariant, including that every leaf is valid UTF-8 on its
  own, and every content address. Runtime ≤ static is checked in every dimension.
  `AMBYTE_LONG=1`: 10,000 edits at fan-out 16 also pass.
- **Commits at the edges.** Root splits at heights 1, 2 and 3; deleting a whole
  document; replacing a 250,000-byte document with 4,201 bytes; 4,201 bytes into an
  empty document; a deletion across thousands of leaves.
- **UTF-8 cuts.** 2-, 3- and 4-byte characters, with the cut at every offset inside
  a character.
- **Fail closed**, **layout**, **span reads**, **phased-fold accounting**, **static
  linearity and bound drift**, **fragmentation** (above).

### Mutation check

Each mutant was applied to a scratch copy and the whole suite run.

| Mutant | Tests that fail |
| --- | --- |
| Refuse any range over 9,000 bytes | 6: random edits, whole-document delete and replace, many leaves, out-of-bounds, selector helper |
| Refuse every new root above leaf level | 2 tests (4 failures with subtests): root splits at heights 1-3, fragmentation |
| Cuts not moved to character boundaries | 4 tests (11 failures with subtests): UTF-8 cuts, root splits, both random-edit tests |
| `NoOp` across adjacent sibling leaves missed | 1: `test_identical_bytes_across_two_sibling_leaves_are_a_no_op` (survived until that test was added) |
| Static `if` drops the then-arm from its maximum | 4: both random-edit tests, worst case, selector helper |
| Root collapse never happens | 4: both random-edit tests, whole-document replace, many leaves |

## Not verified

- No comparison with Echo's meter or with a compiled Ambyte minimum (none exists).
- The reference oracle shares `rope.Config` and the tree decoding of `rope.make_env`
  with the program it checks, so an error in either reaches both sides.
- Hashes model the shape of `content_address_v1`, not its bytes.
- Echo's closure semantics (identifier-only rows, row order, deduplication) are
  assumed from the note (A6, A7, E2, E3).
- Today's obstruction order and second-anchor code (D1, D4) were not re-read for
  this revision.
- Refusal of a deletion on a full path is reasoned, not tested.
