---
title: Ambyte evaluation-contract oracle (Rust)
summary: A small Rust reference evaluator for the draft Ambyte evaluation contract, its witnesses and results, and the contract ambiguities it had to resolve.
type: reference
audience: the project owner, and anyone reviewing the draft evaluation contract or a future Ambyte evaluator
visibility: private
authors: [James Ross, Claude Opus 5.5]
created: 2026-11-27T12:30:00-08:00
related: [../../docs/design/ambyte-language.md, flyingrobots/echo#1027]
---

# Ambyte evaluation-contract oracle (Rust)

This crate is a reference evaluator ("oracle") for the draft Ambyte evaluation contract (`ambyte-evaluation-contract.md`, 2026-11-27 bundle), not the Ambyte implementation. It ports a Python prototype to Rust as a hexagonal crate with its own small plan representation and no dependency on the compiler crates. Witnesses W1 to W8 and the prototype's extra cases pass under eight schedules, the prototype's own 300-plan corpus agrees with the Python oracle under 14 schedules, and five deliberate defects are each caught by named witnesses.

## Contents

- [Claim](#claim)
- [Ports](#ports)
- [Tariff](#tariff)
- [Witnesses](#witnesses)
- [Results](#results)
- [Defect detection](#defect-detection)
- [Ambiguity log](#ambiguity-log)

## Claim

The claim is deliberately narrow, and every result below is read against it. Listing 1 states it.

```text
The witnesses and generated programs agreed across the tested schedules under the implemented semantics.
This does not prove the law in general. A charge-to-bound ratio of 1.000 means some case reached its
bound, not that the bound is sound in general.
```

_Listing 1. The claim this crate supports. Agreement on finitely many plans and schedules is evidence for the law, not a proof of it._

Strict unused bindings (A4) and semantic-work charging (C3) are implemented as decided; the demand-driven alternative exists only as a test-only defect. Validity is the exact-basis profile (W1 to W3); the prototype's per-key-domain versioning was not ported. W9, which needs the compiler and Echo, is outstanding.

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

## Tariff

Every step that runs is charged its primitive's price, including one that ends in failure; inactive steps and joins are free. Table 1 is `ambyte-oracle-tariff/1`, the prototype's tariff without its node primitives.

| Primitive | Price | Primitive | Price |
| --- | --- | --- | --- |
| `const` | 1 | `branch` | 2 |
| `arith.I8` | 2 | `loop.round` (per round) | 1 |
| `arith.U64` | 3 | `call` | 4 |
| `cmp` | 2 | `read.slot` | 5 |
| `fail` | 1 | `has` | 4 |
| `require` | 1 | `write` | 6 |

_Table 1. The tariff. Prices depend only on static types (C1); every expected charge in the tests is summed by hand from this table._

The prices are arbitrary but fixed, so a test can state a charge without calling the tariff.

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
| Double write (new) | Value 2 | L3 X = 1 and L4 X = 2, both kept | 14 |

_Table 2. Single-evaluation expectations. The proposal is every effect occurrence in identity order, duplicates preserved, never a set._

Table 3 gives the tick-level expectations, under exact-basis validity with capacity 128.

| Witness | Expected sequence |
| --- | --- |
| W6 write-only keys | Rejected: A and B each touch a slot outside their keys, and disjoint keys interfere |
| W6 covering keys | Accepted; tick 1 A commits, B deferred on keys; tick 2 B refused stale; B′ against S′ fails its guard at L8; X = 5, Y = 5 |
| W7, both completion orders | (i) at S both evaluated, A committed, B deferred for capacity; (ii) parent is S′, B refused stale; (iii) B′ against S′ commits |
| W8 | Tick 1 edit 0 commits, edit 1 deferred on keys; tick 2 edit 1 refused stale; tick 3 nothing |
| Double write | Refused as a duplicate effect target `X`; nothing settled |
| Result layers | An infrastructure fault voids the attempt and leaves the intent pending; a capacity-deferred evaluation keeps its observation and charge of 640 |

_Table 3. Composition expectations. Each event of a sequence has its own assertion._

Two prototype expectations were corrected. W7's B now ends refused stale and is resubmitted as an explicit B′, because the prototype's per-key versioning was not approved; and proposals are compared as ordered occurrence lists, not sets.

## Results

All 34 tests pass, in 10 repeated parallel runs (the stable toolchain has no shuffle). Table 4 summarises them.

| Group | Tests | Result |
| --- | --- | --- |
| Witnesses W1 to W5 and single-evaluation extras | 13 | Pass |
| W6 to W8, duplicates, result layers | 14 | Pass |
| Python corpus | 1 | Pass |
| Defect detection and the no-fault baseline | 6 | Pass |

_Table 4. Test results from `cargo test -p ambyte-oracle`._

The corpus is the Python prototype's own: `src/tests/fixtures/export_corpus.py` ran its generator once (seed 20261127) into `python-corpus-20261127.json`, with the Python strict observation beside each plan. Rust runs exactly those 300 plans under 14 schedules: every plan gave one observation, 171 a value and 129 failures, no charge exceeded its bound, the failure count never exceeded the F4 bound, and the outcome, failure occurrences and charge equalled the Python oracle's for all 300. The worst charge-to-bound ratio was 1.000. Reads and proposals were not compared with Python, whose proposal is a set.

## Defect detection

Five defects are test-only faults, constant `false` outside `cfg(test)`. Table 5 lists the named witnesses each makes fail.

| Defect | Failing witnesses |
| --- | --- |
| Cancel siblings after the first failure | W1, W2 strict, W5, W5b, Listing 2 left, F5, corpus |
| Honour a stop and charge what physically ran | W1, W5, W5b, F5, corpus |
| Regroup `(a + b) + c` as `a + (b + c)` | Listing 2 left, W6 bump, W6 together, W6 serialise |
| Allocate capacity by completion order | W7 with reversed completion |
| Demand-driven evaluation (the rejected A4 option) | W1, W2 strict, W5b, F5, corpus |

_Table 5. Defect results. Capacity by completion order is caught only by the one witness that varies completion order._

Every defect is caught, and each test asserts the exact list, so a witness that stops detecting it fails the suite.

## Ambiguity log

The prototype listed 14 ambiguities; this port adds six. Table 6 gives each with the resolution adopted here, split by whether only wording is owed or a behaviour-changing choice is still owed to the owner.

| # | Problem | Resolution here | Owed |
| --- | --- | --- | --- |
| 1 | Order of a top-level failure against one inside a call | Position vector (call sites, then site) lexicographically, then iterations | Wording |
| 2 | Site-major or round-major order | Site-major, as written | Wording |
| 3 | Does a guard in an `if` arm guard steps after the `if` | No; the arm's result becomes unavailable | Wording |
| 4 | No word for a structured step whose arm failed | "Blocked": inactive, uncharged, not an occurrence | Wording |
| 5 | Does an effect after a failed effect run | No, it is blocked | Wording |
| 6 | Are proposal and reads reported with failures | Yes; a failed evaluation is never settled | Wording |
| 7 | A proposal "as a set" | Superseded by the contract correction: every occurrence with identity, duplicates kept, host refuses two effects on one target | Resolved |
| 8 | What "reported alone" leaves of an F5 observation | Violation outcome, no proposal or reads, charge reached | Wording |
| 9 | Are branch, round and call priced; is a failing step charged | Priced; failing steps charged | Owner: tariff vocabulary |
| 10 | What demand-driven evaluation keeps | Moot: strict is decided; the alternative is a test-only defect | Resolved |
| 11 | Basis grain | Superseded: exact basis; per-key versioning not ported | Resolved |
| 12 | When W8's second edit is refused | Deferred on keys in tick 1, refused stale in tick 2 | Wording |
| 13 | Which intents are evaluated; what capacity deferral keeps | Only selected intents; a deferred intent stays pending and is next refused stale | Wording |
| 14 | How a key covers a slot | A key covers the slot equal to it or prefixed by it and `/` | Owner: key definition |
| N1 | Several intents settling in one tick | They form one commit whose parent is S, so disjoint intents that fit all commit | Owner |
| N2 | Key deferral or staleness first | Key deferral first, then staleness | Owner |
| N3 | Layer and finality of a duplicate-target refusal | Host layer, terminal, checked before capacity | Owner |
| N4 | Are reads occurrences or dependencies | A deduplicated, sorted set of dependencies | Wording |
| N5 | An ungranted capability or a basis other than the named one | Violation reported alone, charge 0 | Wording |
| N6 | Evidence contents | SHA-256 over the encoded other four parts only; context and invocation not bound | Owner: open in Table 15 |

_Table 6. Ambiguities and resolutions. Items 9, 14 and N1 to N3 change behaviour and need an owner decision; the rest need only wording._

Not implemented: node creation and D5, closure or graph traversal (the plan representation has none), and W9. The remaining owner decisions are the six rows marked "Owner".
