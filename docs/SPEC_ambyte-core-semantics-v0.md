---
title: "Ambyte Core Semantics v0"
subtitle: "Evaluation, resource accounting and host conformance"
status: "draft"
owners:
  - "@flyingrobots"
created: "2026-11-28"
updated: "2026-11-28"
header-includes:
  - "\\usepackage{stmaryrd}"
related:
  - "./design/ambyte-evaluation-contract.md"
  - "./design/ambyte-language-reference.md"
  - "../crates/ambyte-oracle/README.md"
---

# Ambyte Core Semantics v0

This specification defines what a conforming Ambyte evaluator and host must do for one admitted operation, and for a set of operations settled in one tick. It is normative for the subset in [Scope](#1-scope-and-versions). Tests show conformance; they are not a second specification. Each rule has a stable identifier. Where this document and the [evaluation contract](./design/ambyte-evaluation-contract.md) differ, this document decides. The contract stays the record of how each rule was chosen.

Two people who implement an evaluator from this document independently should be able to find exactly where their results differ, and which rule decides between them.

The PDF edition is generated from this file and is never edited by hand. To build it:

```sh
pandoc docs/SPEC_ambyte-core-semantics-v0.md -o ambyte-core-semantics-v0.pdf \
  --pdf-engine=tectonic --toc -V geometry:margin=2.2cm -V fontsize=10pt -V colorlinks=true
```

## Contents

1. [Scope and versions](#1-scope-and-versions)
2. [Objects](#2-objects)
3. [Configurations and transitions](#3-configurations-and-transitions)
4. [The observation](#4-the-observation)
5. [Laws and proof obligations](#5-laws-and-proof-obligations)
6. [The host boundary](#6-the-host-boundary)
7. [Conformance and claim status](#7-conformance-and-claim-status)

## 1. Scope and versions

### 1.1 What this edition covers

Table 1 gives the subset. Anything outside it is unspecified by this edition. A conforming implementation must reject an unspecified construct; it must not guess.

| Covered | Not covered: future extensions |
| --- | --- |
| Constants, checked integer arithmetic, comparisons | Node creation and content-addressed creation (contract rule D5) |
| Declared failures and `require` guards | Graph traversal: closure, adjacency, selectors |
| `if` branches; bounded loops with an optional fold | Typed structs, `Bits<N>`, arrays and views from the language reference |
| Calls of non-recursive functions | Evaluations that span more than one parent tick |
| Typed reads and absence checks of mutable slots | Dependency-scoped basis validity (any profile after the first) |
| Staged writes, with effect edges | Operator collapse laws that allow regrouping |
| Single-tick admission and settlement under the first host profile | The compiler-to-plan correspondence (witness W9) |

_Table 1. The subset this edition specifies._

### 1.2 Versioned parts

An observation has a meaning only relative to the versions in Table 2. An implementation must pin all of them, and two observations are comparable only when every version matches.

| Symbol | Part | This edition |
| --- | --- | --- |
| $V_{\text{plan}}$ | Admitted plan format | The oracle IR (`crates/ambyte-oracle/src/ir.rs`). A compiler artifact format is owed by W9 |
| $V_{\text{prim}}$ | Primitive and intrinsic semantics | Section 3.4 |
| $V_{\text{tariff}}$ | Tariff | `ambyte-oracle-tariff/1` (Table 6; oracle `Tariff::oracle_v1`) |
| $V_{\text{occ}}$ | Failure occurrence identity | Section 2.6 |
| $V_{\text{obs}}$ | Canonical observation encoding | Section 4.2 |
| $V_{\text{host}}$ | Host profile | Echo first profile: exact basis, one tick (Section 6) |

_Table 2. The versioned parts of the semantics._

### 1.3 Three kinds of fact

This document keeps three facts apart: a rule is **adopted** (this is the meaning); an implementation **supports** it; there is **evidence** that it conforms. Section 7 records each one separately.

## 2. Objects

### 2.1 Values and types

Types are $\tau ::= \mathsf{I8} \mid \mathsf{U64} \mid \mathsf{Bool} \mid \mathsf{Str} \mid \mathsf{Unit} \mid \mathsf{List}(\tau)$. A value $v$ is an element of the set its type denotes. $\mathsf{I8}$ and $\mathsf{U64}$ arithmetic is **checked**: a result outside the type's range is a failure, never a wrapped value.

### 2.2 Plans

A plan $P$ is a tuple $(\mathit{params}, R_0)$, where $R_0$ is the body region. A **region** $R$ is a finite sequence of steps $s_1 \ldots s_k$ in source order, with an optional result name. A **step** $s = (\ell, x, o)$ has a source site $\ell$, a bound name $x$ (none for `require`), and an operation $o$:

$$
\begin{aligned}
o ::=\;& \mathsf{const}\,v \mid \mathsf{arith}_{\oplus,\tau}(a,b) \mid \mathsf{cmp}_{\bowtie}(a,b) \mid \mathsf{fail}\,c \mid \mathsf{require}\,a \\
\mid\;& \mathsf{if}\,a\,R_1\,R_2 \mid \mathsf{loop}_n\,i\,R\,[\mathit{acc}\leftarrow a] \mid \mathsf{call}\,f\,\vec a \\
\mid\;& \mathsf{read}_\tau\,k \mid \mathsf{has}\,k \mid \mathsf{write}_\tau\,k\,a\,[\mathsf{after}\,\vec e]
\end{aligned}
$$

Here $a, b, e$ are names bound earlier in scope, $n$ is a static round count, and $k$ is a **key expression**: a sequence of literal components and names. A plan is **well formed** when every name is bound before it is used, loop counts are static, the call graph is acyclic, and every type matches. Admission accepts only well-formed plans.

### 2.3 Dependencies

Each step $s$ has three sets of predecessors:

- **Data** $\mathrm{D}(s)$: the steps that bind the names $s$ consumes.
- **Control** $\mathrm{C}(s)$: every `require` earlier in the same region, or in an enclosing region before the region that contains $s$, and the `if` whose arm contains $s$.
- **Effect** $\mathrm{E}(s)$: the writes named in `after`.

The dependency relation $\prec$ is the transitive closure of $\mathrm{D} \cup \mathrm{C} \cup \mathrm{E}$. A well-formed plan makes $\prec$ a strict partial order, because names are bound before use and the call graph is acyclic.

### 2.4 Instances

Loops and calls make one step run several times. A **step instance** is $\iota = (\pi, \ell)$, where $\pi$ is the **coordinate path**: the sequence of call sites and loop round indices from $R_0$ down to the step. For a plan $P$ and an invocation, the instance set $\mathcal{I}(P)$ is finite: loop counts are static and calls do not recurse. Dependencies carry over to instances. Within one instance of a loop body or call, they follow Section 2.3; the result of a loop round or a call depends on its body's instances.

### 2.5 Contexts

- An **invocation** $I = (\vec v, \mathit{id}_I)$ gives argument values and an invocation identity.
- A **frozen basis** $S$ is a finite partial map from slots to typed values. A **slot** is a path of components $\langle c_1, \ldots, c_m\rangle$. $S$ does not change while an evaluation runs.
- An **admitted context** $\Gamma = (\mathit{caps}, U, B)$ gives the granted capabilities, the compiler's static bound $U$, and the delegated budget $B$, with $U \le B$ checked at admission.

### 2.6 Failure occurrences

A failure occurrence is $\phi = (\pi, \ell, \mathit{code})$, where $\mathit{code} \in \{\mathsf{declared}(c), \mathsf{require}, \mathsf{overflow}, \mathsf{missing}, \mathsf{wrong\_type}, \mathsf{operand\_type}\}$. Occurrences are totally ordered by $(\pi, \ell)$ lexicographically. Path elements compare call sites by source position and loop rounds by index. Each instance has at most one failure, so identity also determines order.

### 2.7 Instance states

Every instance is in exactly one state in Table 3. These five words have these meanings and no other in this document.

| State | Meaning |
| --- | --- |
| $\mathsf{blocked}$ | Some predecessor is not final yet |
| $\mathsf{ready}$ | Every predecessor is final, and the instance is active (Section 3.2) |
| $\mathsf{done}(v)$ | Final: it produced value $v$ |
| $\mathsf{failed}(\phi)$ | Final: it produced failure occurrence $\phi$ |
| $\mathsf{inactive}$ | Final: it never runs, is never charged and contributes no failure |

_Table 3. Instance states. "Completed" means final: done, failed or inactive._

## 3. Configurations and transitions

### 3.1 Configurations

A configuration is

$$
\sigma = (\mathit{st},\; \Phi,\; \mathcal{R},\; \mathcal{W},\; c)
$$

where $\mathit{st}$ maps each instance to its state, $\Phi$ is the set of failure occurrences so far, $\mathcal{R}$ is the multiset of read dependencies, $\mathcal{W}$ is the list of staged effects with their instance identities, and $c \in \mathbb{N}$ is the accumulated semantic charge. The initial configuration $\sigma_0$ has every instance $\mathsf{blocked}$, apart from instances with no predecessors, and everything else empty.

### 3.2 Activity

Activity is decided **only** from final predecessor states. It never depends on what a worker has started (rule A6). An instance $\iota$ whose predecessors are all final becomes $\mathsf{inactive}$ if any of these holds:

- **A1** It lies in the unselected arm of an `if` whose condition is $\mathsf{done}(b)$.
- **A2** One of its control predecessors is a `require` that is $\mathsf{failed}$ or $\mathsf{inactive}$.
- **A3** One of its data or effect predecessors is $\mathsf{failed}$ or $\mathsf{inactive}$, or a control predecessor `if` is.

Otherwise it becomes $\mathsf{ready}$ (**A4**). A4 holds whether or not any step uses the instance's value: this is the strict policy for unused bindings. Every $\mathsf{ready}$ instance eventually takes a step to a final state (**A5**). No rule makes a ready instance inactive because a sibling failed.

### 3.3 The step judgment

$$
\Gamma;\,P;\,I;\,S \;\vdash\; \sigma \xrightarrow{\;\iota,\,\delta\;} \sigma'
$$

reads: under context $\Gamma$, plan $P$, invocation $I$ and basis $S$, firing instance $\iota$ moves $\sigma$ to $\sigma'$ with charge $\delta$. There are two kinds of transition.

**Settle.** If $\iota$ is $\mathsf{blocked}$ and all its predecessors are final, Section 3.2 sets its state to $\mathsf{ready}$ or $\mathsf{inactive}$, with $\delta = 0$.

**Fire.** If $\iota$ is $\mathsf{ready}$, the rule for its operation (Section 3.4) gives an outcome $r \in \{\mathsf{done}(v), \mathsf{failed}(\phi)\}$, possibly a read $\rho$ or an effect $w$, and a charge $\delta = T(\iota)$ from the tariff. Then

$$
\sigma' = (\mathit{st}[\iota \mapsto r],\; \Phi \cup \{\phi \mid r = \mathsf{failed}(\phi)\},\; \mathcal{R} \uplus \rho,\; \mathcal{W} \cdot w,\; c + \delta).
$$

$\mathcal{W}$ is a list only for convenience. Its observable form is sorted by instance identity (Section 4), so firing order does not change the observation.

### 3.4 Operation rules

Write $\llbracket a \rrbracket$ for the value of the final instance that binds $a$ in scope. Every rule below is a function of $\llbracket\cdot\rrbracket$, $I$, $S$ and $\Gamma$ only (**determinism**).

| Rule | Operation | Result | Plain English |
| --- | --- | --- | --- |
| E-Const | $\mathsf{const}\,v$ | $\mathsf{done}(v)$ | A constant is its value |
| E-Arith | $\mathsf{arith}_{\oplus,\tau}(a,b)$ | $\mathsf{done}(\llbracket a\rrbracket \oplus \llbracket b\rrbracket)$ if the result is in range for $\tau$, else $\mathsf{failed}(\pi,\ell,\mathsf{overflow})$ | Checked arithmetic: overflow is a failure |
| E-Cmp | $\mathsf{cmp}_\bowtie(a,b)$ | $\mathsf{done}(\llbracket a\rrbracket \bowtie \llbracket b\rrbracket)$; operands of different types give $\mathsf{operand\_type}$ | Comparison |
| E-Fail | $\mathsf{fail}\,c$ | $\mathsf{failed}(\pi,\ell,\mathsf{declared}(c))$ | A declared failure |
| E-Req | $\mathsf{require}\,a$ | $\mathsf{done}(())$ if $\llbracket a\rrbracket = \mathsf{true}$, else $\mathsf{failed}(\pi,\ell,\mathsf{require})$ | A failed guard deactivates what follows (A2) |
| E-If | $\mathsf{if}\,a\,R_1\,R_2$ | Selects $R_1$ if $\llbracket a\rrbracket$ is true, otherwise $R_2$. The other arm is inactive (A1). When the selected arm is final, the result is its result, or that arm's failure | One branch event is charged |
| E-Loop | $\mathsf{loop}_n\,i\,R$ | Round $j$ is the instance family $R[\pi \cdot j]$ with $i = j$. With a fold, round $j$ reads $\mathit{acc}$ from round $j-1$ (round 0 reads $a$), so rounds form a data chain | One round event per active round |
| E-Call | $\mathsf{call}\,f\,\vec a$ | The body of $f$ is the instance family under $\pi \cdot \ell$, with parameters bound to $\llbracket\vec a\rrbracket$ | One call event; body steps are charged separately |
| E-Read | $\mathsf{read}_\tau\,k$ | With slot $q = \llbracket k \rrbracket$: $\mathsf{done}(S(q))$ if $S(q)$ has type $\tau$; $\mathsf{missing}$ if $q \notin \mathrm{dom}\,S$; $\mathsf{wrong\_type}$ otherwise. Records $\rho = \{\mathsf{slot}(q)\}$ | A read is recorded even when it fails |
| E-Has | $\mathsf{has}\,k$ | $\mathsf{done}(q \in \mathrm{dom}\,S)$. Records $\mathsf{slot}(q)$ if present, $\mathsf{absent}(q)$ otherwise | Absence is a dependency |
| E-Write | $\mathsf{write}_\tau\,k\,a$ | $\mathsf{done}(())$ and stages $w = (\iota, q, \llbracket a\rrbracket)$ | Staged only; $S$ is never changed |

_Table 4. Operation rules. $\llbracket k \rrbracket$ renders a key expression to a slot by putting the values of its names in place._

A read and a write never use a capability that $\Gamma$ does not grant. If one would, that is a violation (Section 4.3), not a failure.

### 3.5 Schedules and runs

A **schedule** chooses one enabled transition at each point. A **run** is a maximal sequence $\sigma_0 \to \sigma_1 \to \cdots \to \sigma_m$ that follows a schedule. A schedule is **complete** when its run ends only at a configuration where every instance is final. A run that stops while some instance is $\mathsf{ready}$ or $\mathsf{blocked}$ is not an execution of this semantics. A serial evaluator that returns at the first failure is incomplete (A6).

The legality of a schedule depends only on which transitions are enabled. It never mentions the observation.

### 3.6 Tariff and charge

The tariff $T$ assigns each fired instance a price from its primitive and the **static** sizes of its operands (**C1**, **C2**). Table 5 gives the charged events (contract Table 10b).

| Event | Charged |
| --- | --- |
| Primitive step | Once, when it fires, whether it succeeds or fails |
| Branch selection | Once per active `if` |
| Loop round | Once per active round |
| Call overhead | Once per active call, separate from the body |
| Settle, inactive or blocked | Never |

_Table 5. Charged events._

The **semantic charge** of a complete run is $C = \sum \delta$ over its transitions (**C3**). Worker count, fusion, caching and speculation are outside the run and cannot change $C$.

Table 6 gives the tariff `ambyte-oracle-tariff/1`, in steps, as the oracle implements it.

| Primitive | Price | Primitive | Price |
| --- | --- | --- | --- |
| Const | 1 | Branch selection | 2 |
| Arith I8 | 2 | Loop round | 1 |
| Arith U64 | 3 | Call overhead | 4 |
| Cmp | 2 | Read | 5 |
| Fail | 1 | Has | 4 |
| Require | 1 | Write | 6 |

_Table 6. Tariff `ambyte-oracle-tariff/1`. The prices are placeholders until W9 reconciles them with Echo's meter. This edition fixes the tariff's structure, not its numbers. A plan that uses a primitive with no price is not admissible._

## 4. The observation

### 4.1 Definition

For a complete run ending in $\sigma_m = (\mathit{st}, \Phi, \mathcal{R}, \mathcal{W}, C)$:

$$
\mathrm{Obs}(\sigma_m) = (\mathit{outcome},\; \mathit{proposal},\; \mathit{reads},\; C,\; \mathit{digest})
$$

- **F1, F2** $\mathit{outcome}$ is $\mathsf{value}(\llbracket R_0.\mathit{result}\rrbracket)$ if $\Phi = \emptyset$, and otherwise $\mathsf{failures}(\Phi)$ in occurrence order.
- **F3** The primary failure is the least element of $\Phi$.
- **F4** $|\Phi| \le |\mathcal{I}(P)|$, which the compiler knows.
- $\mathit{proposal}$ is $\mathcal{W}$ sorted by instance identity. If two effects target the same slot, **both are kept**. Merging is forbidden, and the host refuses such a proposal (D8).
- $\mathit{reads}$ is $\mathcal{R}$ as a set, in canonical order.
- $\mathit{digest} = H(\mathrm{enc}(\mathit{outcome}, \mathit{proposal}, \mathit{reads}, C))$ (contract ruling N6).

### 4.2 Canonical encoding

$\mathrm{enc}$ is the oracle's canonical byte encoding, version $V_{\text{obs}} = 0$, and $H$ is SHA-256. The digest binds the observation **only**. It does not identify the plan, invocation or basis. Contextual evaluation evidence binds this digest to $P$, $I$, $S$ and the pinned versions. That evidence is a host obligation (Section 6.4), not part of $\mathrm{Obs}$.

### 4.3 Violations

A violation is not an outcome. It means the semantics' assumptions were broken, so it replaces the observation and is reported alone:

- **F5** $C > U$: the admitted bound was wrong.
- Charge overflow.
- Use of a capability that $\Gamma$ does not grant.
- A read from a basis other than $S$.

### 4.4 Three layers of unsuccessful result

| Layer | Source | Effect |
| --- | --- | --- |
| Language | Rules F1 to F3 | Part of $\mathrm{Obs}$ |
| Host | Stale basis, key conflict, capacity, duplicate target (Section 6) | A host outcome; $\mathrm{Obs}$ is unchanged |
| Infrastructure | Crash, timeout, exhaustion | The attempt is void. A partial $\Phi$ is never reported as authoritative |

_Table 7. The three layers. They are never merged._

## 5. Laws and proof obligations

Each law below is a separate obligation. One does not imply another.

### L1. Schedule invariance

$$
\forall\, s_1, s_2 \in \mathrm{Complete}(P,\Gamma,I,S):\quad \mathrm{Obs}(\mathrm{Run}_{s_1}) = \mathrm{Obs}(\mathrm{Run}_{s_2})
$$

Proof sketch, to be written in full:

1. **Termination.** $\mathcal{I}(P)$ is finite, and each transition makes one instance final or moves it from blocked to ready. So every run is finite.
2. **Determinism of a step.** By Section 3.4, the result of firing $\iota$ depends only on its predecessors' final states, and those are fixed once they are final.
3. **Activity is schedule-free.** By Section 3.2, the final state of each instance is a function of its predecessors' final states. By induction on $\prec$, every complete run gives every instance the same final state.
4. **Commutation.** Two enabled transitions on different instances touch different entries of $\mathit{st}$ and combine into $\Phi$, $\mathcal{R}$, $\mathcal{W}$ and $c$ by commutative operations. Those are set union, multiset union, sorting by identity, and addition.
5. **Conclusion.** From 3, the same instances fire with the same results. From 4, the accumulated components are equal, so the observation is equal.

The hypothesis is completeness. Equality of observations is **not** part of the definition of a legal schedule.

### L2. Cost soundness

$$
C_{\text{semantic}} \;\le\; U_{\text{compiler}} \;\le\; B_{\text{delegated}}
$$

$U$ is computed by counting the events in Table 5 at their admitted maximum multiplicities: the larger arm of each `if`, every round, every call body. The obligation is that, for every basis and invocation the admission facts allow, the fired events form a sub-multiset of the counted ones. The compiler, the lowerer and the verifier must compute the same $U$ (**C5**). Only the abstract bound calculator is in scope for this edition. Whether the real compiler computes it is owed by W9.

### L3. Conflict-key soundness

For operations $A$ and $B$ with keys $K_A, K_B$, reads $R_A, R_B$ and writes $W_A, W_B$ of mutable state:

$$
\neg\,\mathrm{Overlap}(K_A, K_B) \;\Longrightarrow\; W_A \cap (R_B \cup W_B) = \emptyset \;\wedge\; W_B \cap R_A = \emptyset
$$

Here a key $k$ **covers** a slot $q$ when $k$ is a component prefix of $q$, and $\mathrm{Overlap}(k_1,k_2)$ holds when either covers the other (contract ruling #14). The compiler's obligation is that every slot in $R_A \cup W_A$ is covered by some key in $K_A$. L3 follows from that coverage, together with the fact that overlap is symmetric and closed under prefixes. The `buf` versus `buf/head` counterexample shows why the proof must use component prefixes and not string prefixes.

### L4. Atomic host refinement

Settling the selected proposals of one tick produces exactly one successor $S' = S \oplus \bigcup_{A \in \mathit{sel}} \mathit{proposal}_A$. A tick that is refused or interrupted leaves $S$ unchanged. This is a host property. L1 does not imply it.

## 6. The host boundary

### 6.1 The evaluator's contract

One admitted plan runs against one fixed $(\Gamma, I, S)$ and produces one $\mathrm{Obs}$, or one violation.

### 6.2 The host's contract (first profile)

A tick takes a frozen candidate set $Q = \langle q_1, \ldots, q_n\rangle$, in ingress order, and one parent $S$.

| Rule | Statement | General or first profile |
| --- | --- | --- |
| D1 | $Q$ and $S$ are frozen before any candidate is evaluated. An intent that arrives later belongs to a later tick | General |
| D6 (N1) | Every candidate is evaluated against $S$. The selected proposals compose into one $S'$. Selecting one candidate never makes another stale within the tick. Staleness begins only when the parent advances | General |
| D2, D7 (N2) | Candidates are considered in ingress order. For each, the stale check comes first: a basis other than $S$ gives a terminal stale refusal, before keys or capacity are considered | Exact basis: first profile |
| D8 (N3) | A proposal with two effects on one target is refused terminally, before capacity. Two different proposals that touch one target are a key conflict, which D3 handles | General |
| D3 | A fresh candidate is selected if its keys overlap no key already held in this tick. Otherwise it is deferred | General |
| D4 | Tick capacity is allocated in ingress order, after every evaluation has finished, never in completion order. A candidate that does not fit is deferred | General |
| W1 to W3 | An intent is pending or terminal. A terminal refusal never becomes a success later. Resubmitting creates a new intent against a new basis, and it inherits no evidence | General |

_Table 8. Host rules. "First profile" marks a rule that a later profile may replace._

### 6.3 Not modelled

D5, which makes two identical content-addressed creations conflict, needs node creation, and this edition has no node creation (Table 1).

### 6.4 Contextual evidence

The host binds each $\mathrm{Obs}$ digest to the digests of $P$, $I$, $S$ and the pinned versions. This edition names the obligation and does not define its format. It belongs to Echo.

## 7. Conformance and claim status

### 7.1 Status vocabulary

| Status | Meaning |
| --- | --- |
| Adopted | This is the chosen meaning |
| Tested | Named executions satisfy the property |
| Proved for the model | A written argument establishes it under stated assumptions |
| Mechanically checked | A proof checker has checked the theorem and its dependencies |
| Conformance established for a scope | Named evidence connects an implementation to the model within that scope |

_Table 9. Claim status. "Tests pass" never becomes "proved" by repetition._

### 7.2 Rule records

All witnesses are tests in `crates/ambyte-oracle/src/tests/`. The oracle is at commit `e407c14b`.

| Rule | Status | Evidence |
| --- | --- | --- |
| A1 | Adopted, tested | `w4_unselected_arm_is_inactive` |
| A2 | Adopted, tested | `w3_failed_guard_stops_the_read`, `w3_passing_guard_reads_the_element` |
| A4 (strict) | Adopted 2026-11-27, tested | `w2_strict_unused_failure_fails`; mutant `demand_driven_evaluation_is_detected` |
| A5, A6 | Adopted, tested | `w1_both_failures_in_source_order`; mutant `cancelling_siblings_after_a_failure_is_detected` |
| Occurrence identity | Adopted, tested | `w5_loop_failures_are_two_occurrences`, `w5b_two_calls_are_two_occurrences` |
| Grouping preserved | Adopted, tested | `listing2_left_grouped_sum_overflows`, `listing2_right_grouped_sum_is_127`; mutant `regrouping_a_checked_sum_is_detected` |
| C3 | Adopted 2026-11-27, tested | mutant `charging_what_physically_ran_is_detected` |
| F5 | Adopted, tested | `f5_charge_above_bound_is_reported_alone` |
| Duplicate effects kept | Adopted, tested | `duplicate_effects_are_preserved_in_the_proposal` |
| Infrastructure layer | Adopted, tested | `infrastructure_fault_voids_the_attempt` |
| Digest (N6) | Adopted 2026-11-27, tested | `digest_distinguishes_observations` |
| L1 | Tested; proof sketched (Section 5) | `law_over_python_corpus`, `corpus_law`, `every_schedule_agrees_with_python_and_stays_within_the_bound`: 300 programs under 14 schedules |
| L2 | Tested for the oracle's bound only | the same corpus tests; `f5_charge_above_bound_is_reported_alone` |
| L3 / key overlap (#14) | Adopted 2026-11-27, tested | `ancestor_and_descendant_keys_conflict_either_way`, `keys_cover_by_path_components`, `w6_write_only_keys_are_rejected`, `w6_covering_keys_are_accepted` |
| D4 | Adopted, tested | `w7_capacity_in_ingress_order_when_finishing_in_order`, `…_reversed`, `capacity_by_completion_is_caught_by_w7_event_one_decisions` |
| D6 (N1) | Adopted 2026-11-27, tested | `n1_two_fitting_proposals_settle_in_one_transition` |
| D7 (N2) | Adopted 2026-11-27, tested | `n2_stale_candidate_is_refused_before_key_contention` |
| D8 (N3) | Adopted 2026-11-27, tested | `n3_separate_writes_to_one_target_are_a_key_conflict`, `duplicate_target_is_refused_at_settlement` |
| W1 to W3 | Adopted, tested | `w8_second_edit_is_refused_stale_when_next_considered` |
| L4 | Adopted, tested in the harness only | `n1_two_fitting_proposals_settle_in_one_transition` |
| D5, traversal, creation | Not modelled | none |
| W9 | Not started | none: compiler and Echo conformance is not established for any scope |

_Table 10. Rule records. Nothing in this edition is proved in full or mechanically checked._

### 7.3 Next obligations

1. **W9**: one compiler-produced typed-read operation, run through a named Echo entry point. The witness compares the whole observation and $C_{\text{oracle}} = C_{\text{Echo}} \le U_{\text{compiler}} \le B$.
2. Write the L1 proof in full. Then mechanise L1 for the finite dependency model, for example in Lean.
3. Write the L2 and L3 proofs for the abstract bound calculator and the key model.
