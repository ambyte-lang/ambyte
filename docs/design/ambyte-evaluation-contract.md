---
title: Ambyte evaluation contract
subtitle: What every conforming evaluator must produce identically
summary: A draft of the observable behaviour an Ambyte evaluator must preserve under any schedule, with the rules that make it deterministic and nine witness programs that test it.
type: reference
audience: the project owner, and anyone implementing or reviewing an Ambyte evaluator or host
visibility: private
status: adopted record; normative text lives in docs/SPEC_ambyte-core-semantics-v0.md
authors: [James Ross, Claude Opus 5.5]
created: 2026-11-27T00:00:00-08:00
updated: 2026-11-28T00:00:00-08:00
related: [../SPEC_ambyte-core-semantics-v0.md, ./ambyte-language.md, flyingrobots/echo#1027]
---

# Ambyte evaluation contract

This document records how the evaluation rules were chosen: the recommendations, the alternatives, and the owner's rulings of 2026-11-27. The normative rules now live in [Ambyte Core Semantics v0](../SPEC_ambyte-core-semantics-v0.md), which keeps these rule identifiers; where the two differ, the specification decides. The Rust oracle in `crates/ambyte-oracle` implements the rules for its modelled subset. Node creation, rule D5, graph traversal and witness W9 are not modelled.

## Contents

- [Executive summary](#executive-summary)
- [The law](#the-law)
- [Three layers](#three-layers)
- [The computation graph](#the-computation-graph)
- [Failures](#failures)
- [Cost](#cost)
- [Composition between operations](#composition-between-operations)
- [Witness programs](#witness-programs)
- [What this contract does not settle](#what-this-contract-does-not-settle)
- [Appendix A: Prior art](#appendix-a-prior-art)

## Executive summary

An Ambyte operation is a bounded computation over one explicit basis, with declared data, control and effect dependencies, which produces one proposal for the host to settle atomically. This contract defines what must be identical across every permitted way of running it. Table 1 lists the recommendations.

| Area | Recommendation |
| --- | --- |
| The law | Every permitted schedule gives the same observation: value or failures, proposed effects, read dependencies, charge and observation digest |
| Execution strategy | Free. An interpreter, a compiled plan, a parallel frontier or a materialised graph are all conforming if they obey the law |
| Inner graph | Optional. Materialising it is a debug and replay mode bound by the law |
| Dependencies | Three kinds: data, control and effect. A guard is a control dependency |
| Failures | Identified occurrences. Every enabled step runs to a final state, so the set does not depend on timing |
| Unused fallible bindings | Strict: an unused binding that fails still fails the operation (owner decision) |
| Operator grouping | Preserved exactly as written. No reassociation, because checked arithmetic is not associative |
| Cost | A versioned tariff over the semantic steps the admitted plan executes. Worker count, fusion, caching and speculation never change it; the static bound covers it |
| Optimisation | Valid only if it preserves every part of the observation at the artifact boundary, including the charge |
| Between operations | Conflict keys must cover mutable reads as well as writes; admission is decided in ingress order |
| Stale basis | Validated when an intent is selected, refused explicitly, never silently rebased |

_Table 1. The recommendations in this contract. The first row is the core; the others are what the first row needs in order to hold._

The next step is to run the nine [witness programs](#witness-programs) through a small reference evaluator, so that disagreements surface as failing cases rather than in prose.

## The law

The contract rests on one law: for the same compiled artefact, basis, invocation, authority context and semantic versions, every permitted schedule produces the same observation. Listing 1 states it.

```text
Obs(Eval_σ1(P, B, I)) = Obs(Eval_σ2(P, B, I))   for every permitted schedule σ1, σ2

P  the compiled program artefact, with its semantic versions
B  the basis: the fixed state of the world the evaluation reads
I  the invocation: arguments and authority context
σ  a schedule: any order and width consistent with the dependency graph
```

_Listing 1. The central law. If it holds, the number of workers and the order they pick work in are implementation choices; if it does not, the scheduler is part of the program's meaning._

An observation has five parts. Table 2 lists them.

| Part | Contents |
| --- | --- |
| Outcome | The returned value, or the set of failure occurrences |
| Proposal | Every staged effect occurrence, with a stable identity, in canonical order. Duplicates are preserved, never merged; the host refuses two effects on one target, as echo#1027's duplicate-target rule specifies |
| Read dependencies | The semantic reads the evaluation made, including absence checks and adjacency |
| Charge | The canonical resource charge under the tariff |
| Observation digest | A digest over a canonical encoding of the outcome, proposal, read dependencies and charge only. It does not identify which plan, invocation or basis ran. Contextual evaluation evidence (this digest with the plan, invocation, basis and pinned-context digests) is an obligation at the host integration boundary, owned by Echo. Adopted by the owner on 2026-11-27 |

_Table 2. The five parts of an observation. Two evaluators that return the same value but different charges or different digests are not equivalent._

The law is what a reference evaluator, a compiled frontier, a debugger and a replay tool are all checked against.

## Three layers

The design separates three layers that constrain one another but are chosen independently. Table 3 defines them.

| Layer | Establishes | Examples |
| --- | --- | --- |
| Language semantics | Which computations occur, what they depend on, what failures mean, what effects they propose | This contract's graph and failure rules |
| Resource semantics | What logical work costs, how bounds are computed, what an admitted operation may consume | The tariff; the static bound |
| Execution strategy | How a host carries the first two out | A tree-walking interpreter; a compiled plan with ready counters; a materialised nested graph |

_Table 3. The three layers. Changing the execution strategy never changes the first two._

Rewriting is the language semantics: it defines what a step is and what it produces. It says nothing about how a host must run it, so the existing interpreter, a compiled frontier and a materialised graph are all candidate implementations.

This layering also preserves existing work. A tariff that prices primitives, such as reading a bounded field, keeps its prices under any execution strategy. The cost schedule in the data-model design is therefore not obsolete; its rules need reconciling with this contract, not replacing.

## The computation graph

An operation's meaning is a graph of steps with three kinds of dependency. This section defines the graph, what is active in it, and how operands are joined.

### Kinds of dependency

Value flow alone does not capture every ordering a program needs. Table 4 lists the three kinds of edge.

| Kind | Meaning | Example |
| --- | --- | --- |
| Data | The step consumes another step's value | `x = i + 2` depends on `i` |
| Control | The step may run only if a guard passed | `require index < length` before `buffer[index]` |
| Effect | The step must follow another effect, by declared order | Two writes the program requires in sequence |

_Table 4. The three kinds of dependency. A guard does not return a value the read consumes, so without control edges a protected read could run before its guard._

A `require` adds a control edge from itself to every later step in its region. Speculating past a guard is permitted only as an optimisation that leaves every part of the observation unchanged, including the charge.

### The active computation

A step is active when every control dependency on its path passed and it lies in the selected arm of every enclosing branch. Table 5 gives the rules.

| Rule | Statement |
| --- | --- |
| A1 | A step in an unselected branch arm is inactive. Its failures do not count and it is not charged. |
| A2 | A step after a failed guard in the same region is inactive. |
| A3 | A step whose data input failed is inactive. It is not a failure of its own. |
| A4 | Every other step is active, whether or not anything uses its value. Decided by the owner on 2026-11-27; see [Unused bindings](#unused-bindings). |
| A5 | Every active step runs to a final state: a value or a failure. No evaluator may cancel an active step because a sibling failed. |
| A6 | Whether a step is active is decided by the program, the basis, the invocation and the control dependencies alone, never by whether a worker has started it. A serial evaluator that stops before reaching an independent sibling has not avoided cancelling it. |

_Table 5. Rules for which steps are active. A5 is what makes the failure set independent of timing._

The active computation is determined by the program, the basis and the invocation alone, because whether a guard passes or a branch is selected is itself determined by them.

### Unused bindings

Rule A4 is a choice, and the alternatives have different consequences. Table 6 compares them.

| Option | An unused binding that fails | Dead-code elimination | Matches today |
| --- | --- | --- | --- |
| Strict | Fails the operation | Legal only for steps that cannot fail | Yes: every `let` is evaluated |
| Demand-driven | Does not fail the operation | Legal for everything | No |

_Table 6. Strict and demand-driven treatment of unused bindings. Strict is recommended because it matches current behaviour and keeps a failing check from silently disappearing._

Strict is decided: the owner accepted it on 2026-11-27. The compiler warns about an unused fallible binding. Strictness is a chosen policy consistent with the law, not a consequence of it: a different deterministic language could choose demand-driven evaluation.

### Joining operands

An operator applied to several operands is a join of their steps. Joins preserve the program's grouping exactly. Listing 2 shows why.

```text
checked I8 arithmetic:
(127 + 1) + (-1)    → fails: 127 + 1 overflows
127 + (1 + (-1))    → 127
```

_Listing 2. Checked addition is not associative. A parallel evaluator that regroups a sum can change whether the program fails, so no reassociation is permitted unless an operator's law has been shown to allow it._

The general "braid collapsed under a law" from the checkpoint is reserved for operators whose collapse law has been established. Ordinary arithmetic is a fixed-shape join.

The graph is therefore exactly the program's syntax with its dependencies made explicit: no step is added, removed or reshaped.

## Failures

A failure is an occurrence with an identity, not a bare error code. This section defines occurrences and the outcome they produce.

### Occurrence identity

Two failures at one source site in two loop iterations, or in two calls of one function, are distinct occurrences. Table 7 gives the identity.

| Component | Example |
| --- | --- |
| Source site | The `require` on line 12 of a module, or the effect binding on line 30 |
| Call path | The chain of call sites from the operation's body to the site |
| Iteration coordinates | The index of each enclosing loop or fold round |

_Table 7. The components of a failure occurrence's identity. A compiler that shares two identical computations must still report both occurrences and charge both._

The coordinates also give a total order: by call path and source position, then by iteration index.

### The outcome

The outcome is either a value or the set of every failure occurrence among active steps. Table 8 gives the rules.

| Rule | Statement |
| --- | --- |
| F1 | If no active step failed, the outcome is the operation's value. |
| F2 | Otherwise the outcome is every failure occurrence among active steps, ordered by identity. |
| F3 | The first occurrence in that order is the primary failure, for callers that want only one. |
| F4 | The outcome has a size bound, known at compile time from the number of failure sites and loop bounds. |
| F5 | A sound static bound excludes budget exhaustion for an admitted invocation. If the charge would exceed the bound, that is an invariant violation (a broken bound, assumption or implementation), reported alone and never merged into the failure set. |

_Table 8. Rules for the outcome. F5 exists because a resource failure can occur at a timing-dependent point; reporting it alone keeps the observation deterministic._

These rules make the independent parts of a program behave applicatively, collecting every failure, while a guard behaves monadically and stops what follows it. A language can have both, and this is the rule by which they compose.

## Cost

Cost has several distinct quantities, and conflating them causes most of the confusion in earlier drafts. This section separates them.

### Quantities

Table 9 lists the quantities and what each is for.

| Quantity | Purpose |
| --- | --- |
| Static bound | Decides whether an invocation may be admitted |
| Semantic charge | The resource use the tariff assigns to the active computation |
| Work | The sum of every active step's tariff |
| Depth | The most expensive dependency path through the graph |
| Antichain width | The largest set of mutually independent steps in the graph |
| Storage bound | The most bytes that can be retained at once, including values waiting at a join |
| Physical performance | Elapsed time, real memory and worker concurrency; measured, never part of the contract |

_Table 9. Cost quantities. Only the first two are part of the observation; the rest describe structure or are measured._

Width in particular has three meanings that need not coincide: the largest antichain of the graph, the largest frontier under some level assignment, and the most steps a particular run executed at once. The contract uses only the first.

### Rules

Table 10 gives the cost rules.

| Rule | Statement |
| --- | --- |
| C1 | The tariff is versioned. Each primitive has a price, which may depend on the static sizes of its operands but never on their run-time sizes. |
| C2 | A primitive is a fixed vocabulary. A step's price comes from its primitive, so an implementation cannot make work cheaper by putting more of it inside one step. |
| C3 | The semantic charge is the tariff applied to the semantic steps executed under the admitted plan's evaluation rules: the selected paths, including the independent work the failure rules require to complete. Worker count, physical scheduling, instruction fusion, caching and speculative execution do not change it. |
| C4 | The static bound covers the semantic charge for every basis and invocation the admission facts allow. It need not equal it: a branch is bounded by its larger arm. |
| C5 | The compiler, the lowerer and the verifier compute the same static bound. |
| C6 | Physical performance is outside the contract. An evaluation takes no parent time but may take real time. |
| C7 | The expected relationship is `C_semantic ≤ U_static ≤ B_delegated`. Exceeding a sound admitted bound signals a defect, never an ordinary result of choosing more workers. |

_Table 10. Cost rules. C3 replaces "the runtime charges what it happens to execute", which would make the charge depend on worker timing._

Table 10b names the charged events that C3 applies the tariff to. The owner adopted these definitions on 2026-11-27.

| Event | Charged when |
| --- | --- |
| Primitive step | It runs to a value or a failure. A failing step is charged like a succeeding one |
| Branch selection | A branch whose condition was available selects an arm, once per branch |
| Loop round | Each executed round |
| Call overhead | Once per call, separate from the callee body, whose steps are charged as their own events |
| Inactive or blocked step | Never: an unselected arm, a step after a failed guard, or a dependent of a failed input incurs no execution charge |

_Table 10b. Charged events. The static bound counts the same events at their admitted maximum multiplicities (the larger arm, every round); the prices stay in the versioned tariff._

An alternative to C3 is to charge the full static bound as a reservation. That is simpler and wastes budget on every branch. The owner accepted C3 on 2026-11-27. Like strictness, it is a chosen policy consistent with the law.

### Optimisation

An optimisation is valid only if it preserves every part of the observation at the relevant artifact boundary. Two kinds of change are distinguished. Table 10a gives them.

| Change | Rule |
| --- | --- |
| A compiler transformation that changes the metered plan | Produces a newly identified artifact with a newly checked bound. It must preserve the source behaviour the language requires. |
| An evaluator running an already admitted plan more efficiently | Preserves that plan's semantic charge, failure occurrences and observation digest exactly. |

_Table 10a. Compiler changes and evaluator changes. A host with a better optimiser may run a plan faster, but never charges a different amount for it._

So an evaluator may compute two identical expressions once, but must still report both failure occurrences and charge both. Even `let unused = 1 + 2` cannot be dropped by an evaluator, because the addition is in the plan's charge; a compiler that drops it produces a different plan.

## Composition between operations

Several operations evaluated in one tick need rules of their own: the law above covers one evaluation, not their combination. This section gives the conditions under which compiled conflict keys are sound and admission is deterministic.

### Key soundness

Disjoint keys must imply independence, and that is a theorem to prove, not a consequence of assigning keys. Listing 3 states the condition.

```text
no a ∈ K_A, b ∈ K_B overlap   ⟹   W_A ∩ (R_B ∪ W_B) = ∅   ∧   W_B ∩ R_A = ∅

K  the conflict keys computed from the invocation's arguments; two keys overlap when
   either covers the other by path components (Table 11a), so {buf} and {buf/head} overlap
R  the semantic reads of mutable state, including absence checks and adjacency
W  the writes
```

_Listing 3. The key-soundness condition. Keys must cover mutable reads, not only writes, or two operations can both pass a shared check against the same basis and together break an invariant._

Table 11 gives what the compiler must prove and what the host must still check.

| Party | Obligation |
| --- | --- |
| Compiler | Every mutable read and write of the operation lies inside the ownership domain named by its keys |
| Compiler | Reads of immutable content-addressed state need no key |
| Host | Validate the invocation against the proof's preconditions: types, ownership domain, capability |
| Host | Route by key and acquire all of an intent's keys or none, in one global order |

_Table 11. Division of the key obligations. The runtime check shrinks to validating preconditions and routing; it does not disappear._

Keys and slots are structured paths of components, as Table 11a defines. The owner adopted this resource model on 2026-11-27.

| Rule | Statement |
| --- | --- |
| Coverage | A key covers a slot when the slot's components begin with all of the key's: `["buffer", 1]` covers `["buffer", 1, "head"]` but not `["buffer", 10]` |
| Overlap | Two keys overlap when either covers the other; an ancestor conflicts with a descendant whichever arrives first |

_Table 11a. The reference resource model for keys. It is the oracle's declared model and does not establish that compiler keys cover real Echo reads, ranges, aliases or structural dependencies._

An operation whose written place depends on what it reads cannot compute its keys from arguments. It must declare a coarser key that covers every possibility, or run alone.

### Deterministic admission

A lock manager prevents deadlock but does not decide who wins. Table 12 gives the rules that do.

| Rule | Statement |
| --- | --- |
| D1 | The intents eligible for a tick are the recorded ingress up to that tick's boundary. The candidate set and the basis are frozen before any candidate is evaluated; an intent arriving later belongs to a later tick. Replay uses the same recorded sequence. |
| D2 | Eligible intents are considered in ingress order. |
| D3 | An intent is selected if all its keys are free and its named basis is still current. |
| D4 | Shared tick capacity, such as the limit on patch operations, is allocated in ingress order after all selected evaluations finish. An intent that does not fit is deferred, and the decision never depends on which evaluation finished first. |
| D5 | Two operations that create the same new content-addressed node in one tick conflict, as the revised echo#1027 design specifies. Exempting identical creations is a separate proposal. |
| D6 | Every candidate evaluated for a tick uses the same frozen parent S. The selected proposals compose and settle atomically into one successor S′, and every selected invocation keeps S as its basis: accepting one never makes another stale within the tick. An internal folding draft is never a parent for freshness checks and never visible to evaluations. Staleness begins only when the parent advances. Adopted by the owner on 2026-11-27. |
| D7 | Candidates are considered in ingress order, and each is checked for exact-basis validity before it reserves keys or competes for capacity. A stale invocation receives its terminal stale outcome rather than waiting behind contention. Adopted by the owner on 2026-11-27. |
| D8 | Within one proposal, two effects on one target are both preserved; the host validates the whole proposal and refuses it terminally, before capacity, as echo#1027's duplicate-target rule specifies. Two separate valid proposals that touch one target are a composition conflict, handled by keys, not this refusal. Adopted by the owner on 2026-11-27. |

_Table 12. Rules for deterministic admission. D4 matters even when keys are disjoint: two independent intents can together exceed one tick's capacity._

Unsuccessful results come from three layers, and they must not be mixed. Table 12a lists them.

| Layer | Examples | Effect on the observation |
| --- | --- | --- |
| Language evaluation | A declared failure; a failed guard | The failure set, by rules F1 to F5 |
| Host admission or composition | A stale basis; a footprint conflict; insufficient tick capacity | An explicit host outcome; the evaluation's own observation is unchanged |
| Evaluator infrastructure | A worker crash; process exhaustion; a host timeout | The attempt is void. Whatever language failures had finished first must never be reported as the authoritative failure set |

_Table 12a. The three layers of unsuccessful result. Keeping them apart is what stops a crash from turning a partial failure set into an answer._

### Waiting and the basis

An intent that waits a tick can change meaning, because the world it names may have moved. Table 13 gives the rules.

| Rule | Statement |
| --- | --- |
| W1 | An intent names its basis. For the first profile, validity is exact-basis, as in the revised echo#1027 design: an invocation whose basis differs from the commit parent is refused. Dependency-scoped validity, such as versioning per key domain, is a later profile with its own specification and witnesses. |
| W2 | If the basis is no longer current, the intent is refused with an explicit stale-basis outcome. It is never silently rebased. |
| W3 | An intent is either pending or terminal. A terminal refusal never later becomes a success. Resubmission is a new intent against a new basis. An evaluation already performed keeps its observation and charge; a new invocation does not erase it or inherit its evidence. |

_Table 13. Rules for waiting. Under W2, a second edit to the same buffer that waits behind the first will usually be refused, because the first edit moved the buffer's head._

W2 means lanes save wasted evaluation but do not make a conflicting edit succeed. Rebasing an edit onto a newer basis is a transformation the application would have to define.

## Witness programs

Nine small programs test the contract. Each has an expected observation under the recommendations above; a reference evaluator that disagrees with one has exposed a disagreement between authors. Table 14 lists them.

| # | Program | Expected observation | Tests |
| --- | --- | --- | --- |
| W1 | `a = fail(A); b = fail(B)`, run in both orders | Failures {A, B}, in source order, either way | A5, F2 |
| W2 | `unused = fail(A); result = 1` | Failure {A}. Demand-driven evaluation would give value 1; it is tested only as the rejected alternative | A4 |
| W3 | `require i < len; v = buf[i]`, with `i = len` | Failure {the guard}; the read never runs and is not charged | Control edges, A2 |
| W4 | `if c then fail(A) else 1`, with `c` false | Value 1; nothing charged for the unselected arm | A1, C3 |
| W5 | A loop of 3 rounds whose body fails on rounds 0 and 2 | Two occurrences, same site, iterations 0 and 2 | Occurrence identity |
| W6 | Operations A and B each read slots X and Y and write one of them, keyed only by what they write | The key function is rejected by the compiler, or both operations must hold a key covering X and Y | Key soundness |
| W7 | Two independent intents A and B, both against basis S, whose proposals each use 80 of a tick's 128 patch operations | A, earlier by ingress order, commits and the world moves to S′. B is refused as stale against S′. A new invocation B′ against S′ then commits | D4, W1, W3 |
| W8 | Two edits to one buffer, both naming basis S | The first commits; the second is refused as stale when it is next considered | W1, W2 |
| W9 | One typed field read, costed by the model, the compiler and Echo's meter | The same charge from all three | C5, end to end |

_Table 14. Witness programs and their expected observations. Every expected result is now fixed, since both owner decisions are made._

A reference evaluator that passes W1 to W8 is small enough to write in a day. It should run each witness under several permitted schedules and compare the whole observation. Expected outcomes and charges are specified independently of the tariff code, so the evaluator cannot agree with itself. W9 needs the compiler and Echo and belongs to the first delivery slice of the data-model design; passing W1 to W8 does not substitute for it.

## What this contract does not settle

Several questions remain open after this contract. Table 15 lists them.

| Question | Why it is open |
| --- | --- |
| Whether any operator has a collapse law that permits regrouping | Needs an operator-by-operator argument |
| Whether identical content-addressed creations should stop conflicting | A change to echo#1027's composition rule; it needs its own specification of result, validation, charge and attribution |
| What contextual evidence the host promises | The observation digest binds only the observation; binding it to plan, invocation, basis and context is owed at the host boundary by Echo, and inner-step replay is undecided |
| Whether an evaluation may span several parent ticks | Deferred: the first profile is one bounded evaluation, one basis, one settlement |
| How canonical bytes treat the unused capacity of a fixed buffer | A data-model question; the design requires zero fill, which this contract assumes |

_Table 15. Questions this contract leaves open. None of them blocks the reference evaluator._

## Appendix A: Prior art

Most of this contract applies known results, which is a point in its favour. Table 16 lists the sources and what each contributes.

| Source | Contribution |
| --- | --- |
| Dennis's static dataflow work at MIT | Concurrent execution of noninterfering program parts as functional transformations of values |
| Cilk and OpenCilk | Work and span over a computation graph that is independent of processor count |
| Calvin deterministic database scheduling | Declare the footprint up front, order deterministically, never validate after the fact |
| Solana declared account lists | Transactions name the accounts they touch so independent ones run in parallel |
| Applicative and monadic composition | Independent steps collect every failure; a sequenced guard short-circuits |
| AION Paper II | A tick as a batch of independent rewrites committed atomically |

_Table 16. Prior art for this contract. What is new is the combination: bounded evaluation over typed graph state, compiler-proved access declarations, and atomic settlement with replayable evidence._

The contract's own contribution is the law and the rules that let an implementation be checked against it.
