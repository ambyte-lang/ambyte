---
title: Ambyte evaluation-contract oracle (Rust)
summary: A small Rust reference evaluator for the draft Ambyte evaluation contract, its witnesses and results, and the contract ambiguities it had to resolve.
type: reference
audience: the project owner, and anyone reviewing the draft evaluation contract or a future Ambyte evaluator
visibility: private
authors: [James Ross, Claude Opus 5.5, Claude Fable 5.2]
created: 2026-11-27T12:30:00-08:00
updated: 2026-11-29T15:00:00-08:00
related: [../../docs/SPEC_ambyte-core-semantics-v0.md, ../../docs/design/ambyte-language.md, flyingrobots/echo#1027]
---

# Ambyte evaluation-contract oracle (Rust)

This crate is a reference evaluator ("oracle") for the draft Ambyte evaluation contract (`ambyte-evaluation-contract.md`, 2026-11-27 bundle), not the Ambyte implementation. It ports a Python prototype to Rust as a hexagonal crate with its own small plan representation and no dependency on the compiler crates. Witnesses W1 to W8, the owner's 2026-11-27 rulings and the prototype's extra cases pass under eight schedules, the prototype's own 300-plan corpus agrees with the Python oracle under 14 schedules, and five deliberate defects are each caught by named witnesses.

## Contents

- [Claim](#claim)
- [Ports](#ports)
- [Tariff](#tariff)
- [Witnesses](#witnesses)
- [Results](#results)
- [Defect detection](#defect-detection)
- [Size](#size)
- [Ambiguity log](#ambiguity-log)
- [Not modelled](#not-modelled)
- [Review witnesses](#review-witnesses)
- [Typed atoms and read pricing (W9 Stage A)](#typed-atoms-and-read-pricing-w9-stage-a)

## Claim

The claim is deliberately narrow, and every result below is read against it. Listing 1 states it.

```text
The witnesses and generated programs agreed across the tested schedules under the implemented semantics.
This does not prove the law in general. A charge-to-bound ratio of 1.000 means some case reached its
bound, not that the bound is sound in general.
```

_Listing 1. The claim this crate supports. Agreement on finitely many plans and schedules is evidence for the law, not a proof of it._

Strict unused bindings (A4) and semantic-work charging (C3) are implemented as decided; the demand-driven alternative exists only as a test-only defect. Validity is the exact-basis profile (W1 to W3); the prototype's per-key-domain versioning was not ported. W9, which needs the compiler and Echo, is outstanding; its oracle side is described in [Typed atoms and read pricing (W9 Stage A)](#typed-atoms-and-read-pricing-w9-stage-a).

## Ports

The core owns evaluation, the meter, the dependency recorder, the failure collection and the proposal builder; adapters answer only primitive questions. Figure 1 shows the boundary.

```mermaid
flowchart LR
    Host[Host harness] -->|"evaluate(plan, invocation, AdmittedContext, basis, intrinsics, schedule)"| Core
    Ctx[AdmittedContext: grant, versions, tariff, bound] --> Core
    subgraph Core[Core]
        Meter[Meter]
        Deps[Dependency recorder]
        Fails[Failure collection]
        Prop[Proposal builder]
    end
    Core -->|"read_slot(rendered key)"| Basis[(Basis port: one pinned snapshot)]
    Core -->|"apply(intrinsic, a, b)"| Intr[Intrinsics port]
    Core -->|owned Observation| Host
    Host -->|settle| Store[(In-memory store)]
```

<details>
<summary>Caption: Figure 1. The hexagonal boundary of the oracle</summary>

1. The host harness drives one evaluation with immutable admission data; it is not called back.
2. The core renders every slot key and walks every region itself, so an adapter cannot choose what is read.
3. `Basis` answers one slot read from one pinned snapshot, including absence; the core records the dependency.
4. `Intrinsics` computes an identified operation; the core charges it from the pinned tariff.
5. The observation returns as owned data; only the harness touches the store.

</details>

Conforming adapters given the same pinned inputs produce the same canonical observation. Purity alone does not establish that, and the traits do not enforce purity; the in-memory adapters in `harness.rs` are the ones tested here.

The observation's fifth part is an observation digest: SHA-256 over a canonical encoding of the outcome, effects, reads and charge only. It does not identify which plan, invocation, basis or context ran. Contextual evaluation evidence (the digest together with plan, invocation, basis and pinned-context digests) is an obligation at the host integration boundary, owned by Echo; this crate builds no receipt.

## Tariff

The tariff prices named charged events, adopted by the owner on 2026-11-27 (ruling #9). Table 1 is `ambyte-oracle-tariff/1`, the prototype's tariff without its node primitives.

| Charged event | Price | When it is charged |
| --- | --- | --- |
| `const` | 1 | The step runs |
| `arith.I8` | 2 | The step runs, including when it overflows |
| `arith.U64` | 3 | The step runs, including when it overflows |
| `cmp` | 2 | The step runs |
| `fail` | 1 | The step runs (it always fails) |
| `require` | 1 | The guard runs, passing or failing |
| `branch` | 2 | Branch selection: once per branch whose condition was available |
| `loop.round` | 1 | Once per executed round |
| `call` | 4 | Call overhead, once per call, separate from the callee body |
| `read.slot` | 5 | The read runs, including when the slot is absent or wrongly typed |
| `has` | 4 | The absence check runs |
| `write` | 6 | The write is staged |

_Table 1. The tariff. Inactive arms and blocked dependents incur nothing; the static bound counts the same events at their admitted maximum multiplicities (larger arm, all rounds)._

The published `ambyte-tariff/2` of the typed-atom profile carries these twelve prices unchanged and adds the typed atom read, priced by the payload bytes it delivers ([Typed atoms and read pricing](#typed-atoms-and-read-pricing-w9-stage-a)).

The prices are arbitrary but fixed and live in the versioned table, so a test can state a charge without calling the tariff.

`ambyte-tariff/3` (`Tariff::ambyte_v3`, [decision](../../docs/design/ambyte-tariff-3-decision.md)) has no table: every event costs `5 + t` for the `t` logical bytes it touches, its value operands plus its value result. A read touches what it delivers (a missing read costs 5), a guard and a branch selection their Bool condition (6), a round and a call overhead nothing (5), and a write the payload it stages. Its static bound takes each binding's maximum size from the step that binds it. A parameter, or text read from a slot, has no maximum, so admission refuses such a plan with `BoundError::Unsized` instead of pricing it. A fold whose accumulator could grow is refused the same way. `src/tests/tariff3.rs` checks each event's charge and bound against hand sums.

The effect profile (plan 3, primitives 3, observation encoding 2; `Profile::Effects`) pins `ambyte-tariff/3` and adds what Echo's `link` program needs: records (`Value::Record`, `Op::RecordLit`), field projections (`Op::Project`), list length and index (`Op::ListLen`, `Op::ListAt`, an index past the end fails as `Missing`), outgoing-edge scans (`Op::ScanEdges`, answered by the basis port's `scan_edges`; a missing source fails as `Missing` and costs 5) and record writes (`Ty::Record`), which is how `ensureEdge` is modelled. The typed-atom profile refuses all of these, including a record nested in a list constant or in an invocation argument (a violation, `NotInProfile(EffectOp)`, before any step). The effect profile otherwise extends the typed-atom profile unchanged: ordering `Bytes` or addresses fails as `OperandType` under both, and its operations keep their `atom_reads` declarations, rule P7's coverage evidence and the duplicate-sequence refusal in settlement. Its static bound carries a `Shape` for each binding, so a projection or an index is bounded by the part it delivers; `AdmittedContext::admit_with_input_sizes` gives the parameters' shapes. `src/tests/tariff3_link.rs` runs `link` as a plan, one step per source event: its bound is 2,674, and it charges 2,247 with one edge, 2,418 with none and 1,621 when the source is missing.

## Witnesses

Each witness runs under eight schedules (source, reverse, middle, alternating, three seeded, and one that asks to stop after the first failure); the test requires one observation, equal to a literal expectation. Table 2 lists them; occurrences are written (call path, site, iterations, code).

| Witness | Expected outcome | Proposal and reads | Charge |
| --- | --- | --- | --- |
| W1 `a = fail(A); b = fail(B)` | Failures ([], L1, [], A), ([], L2, [], B) | none | 1 + 1 = 2 |
| W2 strict | Failure ([], L1, [], A) | none | 1 + 1 = 2 |
| W3 `i = len = 3` | Failure ([], L2, [], require) | none; `buf/3` not read | 2 + 1 = 3 |
| W3 `i = 1` | Value 11 | reads `buf/1` | 2 + 1 + 5 = 8 |
| W4 `c = false` | Value 1 | none | 1 + 2 + 1 = 4 |
| W5 loop of 3 | Failures ([], L5, [0], E), ([], L5, [2], E) | none | 3 × 7 = 21 |
| W5b two calls | Failures ([L2], L1, [], E), ([L3], L1, [], E) | none | 1 + 2 × 5 = 11 |
| Listing 2 left | Failure ([], L4, [], overflow) | none | 3 + 2 = 5 |
| Listing 2 right | Value 127 | none | 3 + 4 = 7 |
| F5, W1 with bound 1 | Violation: charge 2 exceeds bound 1 | none | 2 |
| W6 bump X on X = 4, Y = 5 | Value 5 | L9 writes X = 5; reads X, Y | 27 |
| W7 fill 80 | Value unit | 80 writes L3 [i] → `a/i`, in iteration order | 80 × 8 = 640 |
| W8 edit | Value 8 | L4 `buf/head` = 8, L5 `buf/text` = "one"; reads `buf/head` | 21 |
| Double write | Value 2 | L3 X = 1 and L4 X = 2, both kept | 14 |

_Table 2. Single-evaluation expectations. The proposal is every effect occurrence in identity order, duplicates preserved, never a set._

Table 3 gives the tick-level expectations, under exact-basis validity with capacity 128.

| Witness | Expected sequence |
| --- | --- |
| W6 write-only keys | Rejected: A and B each touch a slot outside their keys, and disjoint keys interfere |
| W6 covering keys | Accepted; tick 1 A commits, B deferred on keys; tick 2 B refused stale; B′ against S′ fails its guard at L8; X = 5, Y = 5 |
| W7, both completion orders | (i) at S both evaluated, A committed, B deferred for capacity; (ii) parent is S′, B refused stale; (iii) B′ against S′ commits |
| W8 | Tick 1 edit 0 commits, edit 1 deferred on keys; tick 2 edit 1 refused stale; tick 3 nothing |
| N1 two fitting proposals | Both evaluated against S, both commit in one transition to S′, neither refused stale; identical under reversed completion |
| N2 stale before contention | With a fresh edit holding `buf`, the stale edit is refused stale in the same tick, not deferred on keys |
| N3 separate writes to X | Two valid one-write proposals: the second is deferred on keys, a composition conflict, not a duplicate refusal |
| Double write | Refused as a duplicate effect target `X` within one proposal; nothing settled |
| Key paths (#14) | `buffer/1` covers `buffer/1/head`, not `buffer/10`; overlap is symmetric |
| Ancestor and descendant keys | Keys `buf` and `buf/head` conflict in either ingress order |
| Result layers | An infrastructure fault voids the attempt and leaves the intent pending; a capacity-deferred evaluation keeps its observation and charge of 640 |

_Table 3. Composition expectations. Each event of a sequence has its own assertion._

Two prototype expectations were corrected: W7's B now ends refused stale and is resubmitted as an explicit B′, and proposals are compared as ordered occurrence lists, not sets. Two prototype tests were not ported. The mid-tick arrival test is enforced by `run_tick`'s signature: it borrows the candidates as `&[Intent]` for the whole call and takes the store as `&mut MemoryStore`, so no caller can append a candidate or move the parent while the tick evaluates. The region-edges test asserted structure rather than behaviour.

## Results

All 221 tests pass (2026-12-01, after the translator read the eleven-field package with its bound fields, ambyte-lang/ambyte#376; 151 on 2026-11-30 after the typed-atom vectors of the specification's Table 15; 150 earlier on 2026-11-30 after the read-capability witness; 149 on 2026-11-29 after the review fixes on the design branch; the 144-test suite after `ambyte-tariff/2` was run 10 times, and the 64-test suite before the rulings 10 times in parallel, since the stable toolchain has no shuffle). Table 4 summarises them.

| Group | Tests | Result |
| --- | --- | --- |
| Witnesses W1 to W5 and single-evaluation extras | 14 | Pass |
| W6 to W8, rulings N1 to N3 and #14, duplicates, result layers | 22 | Pass |
| Python corpus | 1 | Pass |
| Defect detection and the no-fault baseline | 7 | Pass |
| Everything under `src/tests/review/`, which includes the 24 review witnesses of 2026-11-29 described in [Review witnesses](#review-witnesses) | 43 | Pass |
| Typed atoms, read pricing under `ambyte-tariff/2` and the package translator | 134 | Pass |

_Table 4. Test results from `cargo test -p ambyte-oracle` (2026-12-01). Each test is assigned by its module path, so every test is in exactly one row: `tests::witnesses`, `tests::composition`, `tests::corpus`, `tests::faults`, `tests::review`, and `tests::atoms` plus `package::cbor`. Count with `cargo test -p ambyte-oracle -- --list`, keeping the lines that end in `: test`._

The corpus is the Python prototype's own: `src/tests/fixtures/export_corpus.py` ran its generator once (seed 20261127) into `python-corpus-20261127.json`, with the Python strict observation beside each plan. Rust runs exactly those 300 plans under 14 schedules: every plan gave one observation, 171 a value and 129 failures, no charge exceeded its bound, the failure count never exceeded the F4 bound, and the outcome kind, failure occurrences and charge equalled the Python oracle's for all 300, as did every successful value (an integer, or none for a plan without a result). The worst charge-to-bound ratio was 1.000. The fixture was re-exported on 2026-12-05 from the 2026-11-29 prototype bundle to carry those values; the plans and the other observation fields are byte-identical to the earlier export. Reads and proposals are still not compared with Python: Python's proposal is a set.

RED evidence, corrected from the first commit's message (which said every witness failed): against the stub evaluator, 31 failed, 2 passed, 33 total; the two passing tests, `w6_covering_keys_are_accepted` and `infrastructure_fault_voids_the_attempt`, did not exercise the evaluator core. For the rulings, the behavioural RED was 8 failed, 32 passed, 40 total: `n2_stale_candidate_is_refused_before_key_contention`, `ancestor_and_descendant_keys_conflict_either_way`, and the six fault-suite tests that include them. `n1_two_fitting_proposals_settle_in_one_transition`, `n3_separate_writes_to_one_target_are_a_key_conflict` and `keys_cover_by_path_components` passed on arrival: they pin behaviour the first commit already had.

## Defect detection

Five defects are test-only faults, constant `false` outside `cfg(test)`. Table 5 lists the named witnesses each makes fail.

| Defect | Failing witnesses |
| --- | --- |
| Cancel siblings after the first failure | W1, W2 strict, W5, W5b, Listing 2 left, F5, corpus |
| Honour a stop and charge what physically ran | W1, W5, W5b, F5, corpus |
| Regroup `(a + b) + c` as `a + (b + c)` | Listing 2 left, W6 bump, W6 together, W6 serialise |
| Allocate capacity by completion order | W7 with reversed completion, at event (i)'s decision assertion |
| Demand-driven evaluation (the rejected A4 option) | W1, W2 strict, W5b, F5, corpus |

_Table 5. Defect results. Each test asserts the exact list, so a witness that stops detecting a defect fails the suite._

The capacity mutant is caught by one assertion: in `w7_capacity_in_ingress_order_when_finishing_reversed`, event (i)'s check that the decisions are A committed and B deferred for capacity; under the mutant B commits and A is deferred. The test `capacity_by_completion_is_caught_by_w7_event_one_decisions` asserts that this is the failing assertion.

## Size

The crate exceeds the ~2,000-line target. Table 6 splits the count.

| Part | Lines |
| --- | --- |
| Library (`src/*.rs`, `src/evaluator/`, `src/harness/`, `src/package/`) | 4,606 |
| Tests (`src/tests/*.rs`, `src/tests/review/`, `src/tests/atoms/`) | 7,758, of which the review witnesses are 1,869 and the typed-atom tests 3,806 |
| Fixtures | 31 (corpus exporter), 98 and 56 (digest vectors), one 153 KB JSON line and the 21 KB retained package |

_Table 6. Line counts after `cargo fmt`, with comments and doc comments, measured at commit `43ecb4c1` (ambyte-lang/ambyte#396); the figures are that commit's and are not kept current. Measured in `crates/ambyte-oracle` with `cat src/*.rs src/evaluator/*.rs src/harness/*.rs src/package/*.rs | wc -l` for the library and `cat src/tests/*.rs src/tests/review/*.rs src/tests/atoms/*.rs | wc -l` for the tests (review and typed-atom parts by their directory alone)._

The library is about twice the target after W9 Stage A, and the tests are larger again. The causes are the standard rustfmt layout at width 100, which spreads builder and assertion code across lines; the documented public API that `missing_docs` requires; and the added rulings. One library file exceeds 500 lines: `harness.rs`, at 622 after rule P7's settlement (commit `43ecb4c1`), and the code was not compressed to meet the target.

## Ambiguity log

The prototype listed 14 ambiguities; this port added six. Table 7 gives each with its resolution and status after the owner's 2026-11-27 rulings.

| # | Problem | Resolution here | Status |
| --- | --- | --- | --- |
| 1 | Order of a top-level failure against one inside a call | Position vector (call sites, then site) lexicographically, then iterations | Wording |
| 2 | Site-major or round-major order | Site-major, as written | Wording |
| 3 | Does a guard in an `if` arm guard steps after the `if` | No; the arm's result becomes unavailable, wherever in the arm it was bound. The same holds for a callee body and a loop round (2026-11-29: the oracle let a result bound before the guard through) | Wording |
| 4 | No word for a structured step whose arm failed | "Blocked": inactive, uncharged, not an occurrence | Wording |
| 5 | Does an effect after a failed effect run | No, it is blocked | Wording |
| 6 | Are proposal and reads reported with failures | Yes; a failed evaluation is never settled | Wording |
| 7 | A proposal "as a set" | Every occurrence with identity, duplicates kept, host refuses two effects on one target | Resolved by the contract |
| 8 | What "reported alone" leaves of an F5 observation | Violation outcome, no proposal or reads. A broken bound keeps the charge of the complete run; a violation that stops a run part-way reports 0, because the charge reached then depends on the schedule (changed 2026-11-29) | Wording |
| 9 | Charged events | Branch selection, executed rounds, call overhead and failing steps are charged; inactive and blocked steps are not | Adopted 2026-11-27 |
| 10 | What demand-driven evaluation keeps | Moot: strict is decided; the alternative is a test-only defect | Resolved |
| 11 | Basis grain | Exact basis; per-key versioning not ported | Resolved by the contract |
| 12 | When W8's second edit is refused | Deferred on keys in tick 1, refused stale in tick 2 | Wording |
| 13 | Which intents are evaluated; what capacity deferral keeps | Only selected intents; a deferred intent stays pending and is next refused stale | Wording |
| 14 | How a key covers a slot | Path components; a key covers its descendants; overlap is symmetric | Adopted 2026-11-27 |
| N1 | Several intents settling in one tick | One frozen parent S, one atomic successor S′; no candidate is made stale within the tick | Adopted 2026-11-27 |
| N2 | Key deferral or staleness first | Staleness first, before keys or capacity | Adopted 2026-11-27 (reversed this port's first choice) |
| N3 | Duplicate targets | Within one proposal: both kept, terminal host refusal before capacity; distinct from two proposals that conflict | Adopted 2026-11-27 |
| N4 | Are reads occurrences or dependencies | A deduplicated, sorted set of dependencies | Wording |
| N5 | An ungranted capability or a basis other than the named one | Violation reported alone, charge 0 | Wording |
| N6 | Evidence contents | Renamed observation digest; contextual evidence is owed at the host boundary, by Echo | Adopted 2026-11-27 |

_Table 7. Ambiguities and resolutions. No behaviour-changing choice remains owed; the rows marked "Wording" still need contract text._

The key model of #14 is this oracle's declared resource model. It does not establish that compiler keys cover real Echo reads, ranges, aliases or structural dependencies.

## Not modelled

Some parts of the contract are outside this oracle, and its results say nothing about them. Table 8 lists them.

| Part | Status |
| --- | --- |
| Node creation and D5 (identical content-addressed creations conflict) | Not modelled |
| Closure or graph traversal reads | Not modelled; the plan representation has none |
| W9, one field read costed by model, compiler and Echo | Outstanding. The oracle side exists (typed-atom profile, the published `ambyte-tariff/2`, witnesses, translator); no compiler bound and no Echo run has been compared with it |
| A node attachment that is not an atom (Echo's `echo.atom-required/v1`) | Modelled only as a case of the memory basis: the read fails with `wrong_type`. Its content is not modelled; the translator keeps the authored coordinate |
| Host settlement of a typed-atom plan | Rule P7: an atom dependency is covered when the operation's `atom_reads` declares its (warp, node). When every atom dependency of a successful observation is declared, the declarations satisfy the atom portion of the coverage check: no atom dependency of the observation causes `RefusedOutsideKeys`; the candidate passes the coverage check only if its slot dependencies and proposed writes also pass the slot-key check, and its disposition is then decided by the remaining checks of settlement (D8, capacity, the unit's outcome), as for any other candidate. If settlement reaches the coverage check, an uncovered atom dependency of a successful observation causes `RefusedOutsideKeys`, before D8 and capacity. A failed observation keeps the disposition settlement gives it (an undeclared oversized read, if settlement reaches the language-failure check, is `Failed` with evidence), with its uncovered atom dependencies recorded in `TickReport::uncovered`. `key_soundness` (L3) refuses typed-atom operations as `NotFirstProfile`. The store holds no atoms: tests evaluate against a snapshot |

_Table 8. Unmodelled parts. Each needs its own witnesses before the oracle can speak to it._

These gaps are the next work for anyone extending the oracle.

## Review witnesses

The 2026-11-29 review of the specification added 24 tests in `src/tests/review/`. They come in three groups. Four of them found three defects that are now fixed. `f4_bound_counts_a_comparison_that_can_fail`: the static failure bound counted no failure for a comparison, but a comparison of operands of different types fails with `operand_type`, so one failure could exceed a bound of zero. `violation_observation_does_not_depend_on_the_schedule`: a violation that stopped a run part-way reported the charge reached, which differed between schedules, so one plan had two observations and two digests. `failed_guard_makes_the_region_result_unavailable` and `failed_guard_in_a_round_stops_the_accumulator`: a region whose result was bound before a guard that then failed still had a result, against ambiguity 3, so an `if`, a call or a fold round yielded a value and the steps that used it ran and were charged. The corpus has no such plan: all 300 observations are the same with and without the fix.

The first group strengthens rule records whose named tests a wrong evaluator would pass. Each mutant in Table 9 was applied to the library by hand, the suite was run, and the mutant was reverted; none is a test-only fault.

| Mutant | Original 40 tests | Review witness that fails |
| --- | --- | --- |
| An inactive guard counts as passed (half of A2) | All pass, corpus included | `a2_inactive_guard_deactivates_what_follows` |
| Capacity is checked before duplicate targets (D8) | All pass | `duplicate_target_is_refused_before_capacity` |
| The digest omits the charge, or covers the outcome only (N6) | All pass | `digest_binds_each_part_separately`, `observation_digests_match_the_appendix_vectors` |
| A read of an absent slot records a slot dependency | All pass | `missing_read_records_an_absence_dependency` |
| Capacity allocation stops at the first candidate that does not fit | All pass | `gap_capacity_skips_a_candidate_that_does_not_fit` |
| Occurrences ordered by round before site | Only the corpus fails; W5 and W5b pass | `order_is_by_site_before_round` |
| Occurrences ordered by call path, then by site | Only the corpus fails; W5 and W5b pass | `order_places_a_call_body_at_its_call_site` |
| A call with a failed argument still runs its callee | Only the corpus fails | `call_with_a_failed_argument_runs_no_callee_step` |
| An `if` always takes its `else` arm | W5 and the corpus fail; W4 passes | `a1_then_arm_runs_when_the_condition_is_true` |

_Table 9. Mutants and the tests that catch them. "Only the corpus fails" includes the fault-suite tests that run the corpus._

The second group checks two things directly. `observation_digests_match_the_appendix_vectors` compares eight digests with literals computed by `src/tests/fixtures/golden_digests.py`, an encoder written from the specification's Appendix A that shares no code with `observation.rs`. `l1_holds_under_every_schedule_of_the_small_plans` enumerates every schedule of 22 small cases, 15,815 runs in total, and requires one observation per case. The other suites sample 8 or 14 schedules.

The third group, the `gap_` tests, pins behaviour the specification leaves open. Each asserts what the oracle does today, so a ruling that changes the behaviour must change the test. Table 10 lists them.

| Test | Open question |
| --- | --- |
| `gap_capacity_skips_a_candidate_that_does_not_fit` | Whether D4 skips a candidate that does not fit or stops at it |
| `gap_a_key_value_can_add_path_components` | How a value is rendered into a slot path |

_Table 10. Pinned gaps. Four earlier gaps were settled by owner rulings on 2026-11-29 and are now rule tests: `a_violation_aborts_the_whole_settlement` (decision 5, replaced by Echo design decision O10), `commit_without_effects_advances_the_parent` (O11), `host_refuses_a_proposal_outside_its_keys`, and the canonical-slot tests in `tests/review/conformance.rs`. The specification's Section 7.4 lists what is still open._

## Typed atoms and read pricing (W9 Stage A)

These witnesses are the acceptance target a runtime must pass: a runtime conforms on this slice when, for the same plan, input and stored atoms, it reports the outcome, failure occurrences, read dependencies and charge that the witnesses in `src/tests/atoms/witnesses.rs` state. Nothing here says any runtime does. No Echo run and no compiler bound has been compared with these values, and W9 is not passed. The prices are those of the published `ambyte-tariff/2` ([decision record](../../docs/design/ambyte-tariff-2-decision.md)). This section was written by an agent on 2026-11-29 and has not been reviewed by a human.

Stage A follows the owner's [W9 read pricing decision](../../docs/design/ambyte-w9-read-pricing-decision.md). It adds four things to the oracle.

**A second profile.** `Bytes` values, typed addresses and the typed atom read are a new version of the plan format (2), the primitive semantics (2) and the observation encoding (1), pinned together by three entries of the context's semantic versions (`src/profile.rs`). The first profile rejects every one of these constructs, and a typed-atom observation has its own digest domain, so the 74 earlier tests and the Appendix A vectors are unchanged. A typed address is three 32-byte identities (warp, node, atom type), ordered in that sequence, and a read dependency carries the whole address. The specification records the profile after its Table 2 and in Appendix A.1.

**The published tariff `ambyte-tariff/2`.** `Tariff::ambyte_v2` is the one constructor; its identifier is exactly `ambyte-tariff/2`. It carries the twelve prices of `ambyte-oracle-tariff/1` (Table 1) unchanged and prices a typed atom read at lookup fee `a = 5` and `b = 1` per delivered payload byte, in tariff units. Table 11 gives the read rule. `ambyte-oracle-tariff/1` is unchanged and prices no atom read, so a typed-atom plan is not admissible under it. The parameterised `Tariff::draft_v2` exists only under `cfg(test)`, for discriminating tests that say they are not the published tariff. A test fails if the published tariff leaves any primitive unpriced.

| Read event | Charge | Bound |
| --- | --- | --- |
| Successful read of `n` payload bytes, declared maximum `M` | `5 + n` | `5 + M` |
| Missing: no node or no attachment. Failure `missing`, dependency `atom_absent(address)` | 5 | `5 + M` |
| An attachment that is not an atom, or an atom of another type. Failure `wrong_type`, dependency `atom(address)` | 5 | `5 + M` |
| An atom of the right type longer than `M`. Failure `too_large`, dependency `atom(address)` | 5 | `5 + M` |
| Read made inactive by a failed guard or input | 0 | `5 + M` |
| An adapter delivers more than `M` bytes | Violation `AdapterExceededBound`, reported alone with no reads and a charge of 0 | Not applicable |

_Table 11. The read price of `ambyte-tariff/2`. A read checks in order: missing, not an atom, wrong type, too large. A read that delivers nothing makes the sites that depend on it inactive. `too_large` is failure tag `06` of observation encoding 1 only._

**Fourteen witnesses and three mutants.** The witnesses are the vectors of the W9 decision's Table 4 and the cases of the tariff 2 record's Table 4, under the published prices. Each expected charge and bound is summed by hand from the event inventory in a comment. Table 12 lists them for the guarded read (a read, `actual == expected`, a guard), whose bound is `(5 + M) + 2 + 1`. Under these prices the empty-value charge, 8, equals the charge of the flat reading of tariff 1; the one-byte and five-byte witnesses tell the two apart.

| Witness | Outcome and dependency | Charge | Bound |
| --- | --- | --- | --- |
| `M` = 8, `n` = 1 | Value; atom | 9 | 16 |
| `M` = 8, `n` = 5 | Value; atom | 13 | 16 |
| `M` = 16, `n` = 5 | Value; atom | 13 | 24 |
| Empty value | Value; atom | 8 | 16 |
| Missing atom | Failure `missing` at the read; atom absent | 5 | 16 |
| Atom of another type | Failure `wrong_type` at the read; atom | 5 | 16 |
| `n` = `M` = 8 | Value; atom | 16 | 16 |
| Right type, 9 bytes, `M` = 8 | Failure `too_large` at the read; atom | 5 | 16 |
| Another type, 9 bytes, `M` = 8 | Failure `wrong_type` at the read; atom | 5 | 16 |
| An attachment that is not an atom | Failure `wrong_type` at the read; atom | 5 | 16 |
| Two reads of one atom | Value; one atom dependency | 23 | 29 |
| Read, then a failed guard | Failure `require` at the guard; atom | 13 | 16 |
| Identical payloads at two addresses | Value; the atom at the address read | 13 | 16 |
| An adapter that delivers 9 bytes, `M` = 8 | Violation `AdapterExceededBound`; no reads | 0 | 16 |

_Table 12. The read-pricing witnesses under `ambyte-tariff/2`. Each runs under the eight schedules and compares outcome, proposal, reads, charge and bound separately._

A tick witness settles two candidates: one whose read meets a stored value over its maximum, and a constant plan. The oversize read settles as a terminal language failure, so O10 does not abort the tick and the other candidate commits.

Three test-only faults calibrate them, and each is caught by a named assertion. The adapter-breach witness is outside the mutant suite, because its adapter ignores the address the core asks for. Charging the declared maximum instead of the delivered bytes fails the seven witnesses that have slack, each in the charge field alone: the outcome, reads and bound still match, the mutant's charge never passes the bound, and the digest is recomputed from the mutated charge. Reading a neighbouring address fails the identical-payload witness in the reads field alone. Reporting a missing atom with the wrong code fails only the absent-address witness, in the outcome field alone.

**A translator from the retained package.** `package::translate` reads Echo's retained `node-atom-read` package with its own decoder for the canonical CBOR subset the package uses. The oracle still depends on no compiler or Echo crate; a small decoder was chosen over a dependency so that the oracle stays an independent implementation. The translator handles the constructs of that one program and returns an error for anything else. Map keys must be in canonical order (`CborError::KeyOrder`), the lowering configuration must be `echo.operation-lowering-configuration/v1`, a read step's `obstructionFailures` must name exactly its four obstruction arms, and an artifact binding may not take a name the translator generates for a parameter or predicate (`Refusal::NameCollision`). A local operand must name the binding of an earlier read step; the name of a guard step or of an earlier requirement's generated predicate is refused, because a target IR requirement binds no local. It takes the expected package digest from the caller, because it reads only the envelope, the target IR, the core types and the target configuration. Table 13 records the package.

| Item | Value |
| --- | --- |
| Fixture | `src/tests/fixtures/node-atom-read/single-executable-operation-package.hex`, the eleven-field package copied unchanged from Echo `crates/warp-core/tests/fixtures/edict-node-read/` at Echo `dd8e2af1` (flyingrobots/echo#1052), built by Echo's lowerer and verifier with the target IR of compiler commit `fe87531d` |
| Package digest (`echo.operation-package/v1`, Echo's pin) | `8daf204e17c3dfd695043d009f15222aea2b3063164f867b9b5a22003ad7e4ed` |
| SHA-256 of the 10,572 package bytes | `a38f1b6694a577d71ce7ff89903a8a014fd8670ab2367bc1f75b93a4d72c0e84` |
| SHA-256 of the hex file | `48bbbb2b8b5336e806866b64fbac6e3cf237fe1343844bca1e7c33786544529a` |
| Superseded ten-field package, kept only as a refusal fixture | `src/tests/fixtures/node-atom-read/ten-field-package.hex` (SHA-256 of the bytes `afd93170…`, the file Echo keeps as `ten-field-package.hex`) |
| Compiler commit that produced it, from Echo's fixture README | `2405a550e93e1e97fff640caa44bbd0f65ffff3c` |
| Echo ordered-publication commit, from the same README | `2b76c5deb4fe2ebb8c354f5de9ff98f6f41dccf7` |
| Oracle baseline | `68d1eac0` |

_Table 13. The retained package and its pins. The test `fixture_is_the_pinned_package` recomputes both digests of the bytes._

The translated plan has three sites, each tied to the artifact's own occurrence: the read `replaceRange.step.0` with declared maximum 1,048,576, and the comparison and the guard of `replaceRange.require.0`. Under `ambyte-tariff/2` its bound is `(5 + 1,048,576) + 2 + 1 = 1,048,584`; a five-byte value equal to the expected value costs 13, a one-byte value 9, an empty value 8, and a read that delivers nothing 5. The package's `max_steps` is the author's ceiling on Echo's step meter, not the delegated budget `B`. The translation also keeps what the oracle has no event for: the two field projections of the input, which become parameters, the application basis expression, the authored failure coordinates, and the declared ceilings (`max_steps` 1,048,576). Those ceilings are limits the author declared.

**The carried bound is data.** The package carries a claimed bound twice, as the top-level `semantic_bound` and as the target IR intent's `semanticBound` (Echo rulings C008 and C015). The translator checks each field's structure (exactly `units`, an unsigned integer, and `tariff`, which must be `ambyte-tariff/2`) and keeps both in `Translation::claimed_bound`; it never reads them to translate or to bound the plan. `Translation::bound_report` computes the oracle's own `U` from the plan under a tariff and lists each carried field that differs from it, without adopting the claim. The retained package claims 1,048,584 in both fields and the oracle computes 1,048,584. Refusals carry a structured `Refusal`: a package without both fields, such as the superseded ten-field package, is `FieldSet` with the missing and extra fields and both counts; a bound under another tariff is `UnsupportedTariff`; a bound part of the wrong kind is `MalformedBound`. The envelope, the package and program kinds and the configuration's shape, including the `graphReads` declaration record, are checked before the graph rule: a malformed declaration (`graphReads: []`, for one) is `MalformedGraphReads`; a valid graph-read package that carries either field is `GraphReadCarriesBound` with the fields (amendment A1, C015 rule 4 step 2); one that carries neither is `GraphReads`, outside the one translated program.

### Open decisions

Each item below belongs to the owner. The oracle's present behaviour is stated so that a ruling can change it deliberately. The [tariff 2 decision record](../../docs/design/ambyte-tariff-2-decision.md) decided the earlier rows on the coefficients, the other prices of tariff 2, a stored value longer than `M`, the dependency of a wrong-type read, the not-an-atom case, and whether the input's field projections and the application basis selection are charged events (they are not).

| Decision | What the oracle does now |
| --- | --- |
| Ordering comparisons of `Bytes` | Rejected as a violation; only equality is defined |
| Whether the laws of the specification's Section 5 extend to the typed-atom profile | Not claimed; the L1 proof text is untouched |
| Distinct codes for "not an atom" and "wrong type" | One code, `wrong_type`; a package that authors different coordinates for them needs a distinct code |

_Table 14. Open decisions after `ambyte-tariff/2`._

The repository has no fuzzing infrastructure, so the hand-written decoder has no fuzz target. Its tests cover each rejection, lengths beyond the input, and a sweep of prefixes and single-byte changes at every seventh offset of the real package.
