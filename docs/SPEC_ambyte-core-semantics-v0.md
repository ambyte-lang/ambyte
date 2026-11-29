---
title: "Ambyte Core Semantics v0"
subtitle: "Evaluation, resource accounting and host conformance"
status: "draft"
owners:
  - "@flyingrobots"
created: "2026-11-28"
updated: "2026-11-29"
header-includes:
  - "\\usepackage{stmaryrd}"
  - "\\DeclareRobustCommand{\\_}{\\ifmmode\\mbox{\\textunderscore}\\else\\textunderscore\\allowbreak\\fi}"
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
8. [Appendix A: Canonical encoding](#appendix-a-canonical-encoding)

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
| -- | ---- | -------- |
| $V_{\text{plan}}$ | Admitted plan format | The oracle IR (`crates/ambyte-oracle/src/ir.rs`). A compiler artifact format is owed by W9 |
| $V_{\text{prim}}$ | Primitive and intrinsic semantics | Sections 2.1 and 3.4 |
| $V_{\text{tariff}}$ | Tariff | `ambyte-oracle-tariff/1` (Table 6; oracle `Tariff::oracle_v1`) |
| $V_{\text{occ}}$ | Failure occurrence identity | Section 2.6 |
| $V_{\text{obs}}$ | Canonical observation encoding | Appendix A, version 0 |
| $V_{\text{host}}$ | Host profile | Echo first profile: exact basis, one tick (Section 6) |

_Table 2. The versioned parts of the semantics._

### 1.3 Three kinds of fact

This document keeps three facts apart: a rule is **adopted** (this is the meaning); an implementation **supports** it; there is **evidence** that it conforms. Section 7 records each one separately.

## 2. Objects

### 2.1 Values and types

Types are $\tau ::= \mathsf{I8} \mid \mathsf{U64} \mid \mathsf{Bool} \mid \mathsf{Str} \mid \mathsf{Unit} \mid \mathsf{List}(\tau)$. A value $v$ is an element of the set its type denotes. The **scalar** types are $\mathsf{I8}$, $\mathsf{U64}$, $\mathsf{Bool}$ and $\mathsf{Str}$: slots, arguments, comparisons, reads and writes use scalars only. $\mathsf{Unit}$ is the value of a region with no result name, and $\mathsf{List}(\tau)$ is the value of a loop without a fold.

Arithmetic is $\oplus \in \{+, -, \times\}$ on $\mathsf{I8}$ and $\mathsf{U64}$, and it is **checked**: a result outside the type's range is a failure, never a wrapped value. Comparison is $\bowtie\; \in \{<, \le, =, \ne\}$ on two scalars of one type. Integers compare by value, $\mathsf{false} < \mathsf{true}$, and strings compare by their UTF-8 bytes.

### 2.2 Plans

A plan $P$ is a tuple $(\mathit{params}, R_0)$, where $R_0$ is the body region, together with the functions it calls. A **region** $R$ is a finite sequence of steps $s_1 \ldots s_k$ in source order, with an optional result name. A **step** $s = (\ell, x, o)$ has a source site $\ell$, a bound name $x$ (none for `require`), and an operation $o$:

$$
\begin{aligned}
o ::=\;& \mathsf{const}\,v \mid \mathsf{arith}_{\oplus,\tau}(a,b) \mid \mathsf{cmp}_{\bowtie}(a,b) \mid \mathsf{fail}\,c \mid \mathsf{require}\,a \\
\mid\;& \mathsf{if}\,a\,R_1\,R_2 \mid \mathsf{loop}_n\,i\,R\,[\mathit{acc}\leftarrow a] \mid \mathsf{call}\,f\,\vec a \\
\mid\;& \mathsf{read}_\tau\,k \mid \mathsf{has}\,k \mid \mathsf{write}_\tau\,k\,a\,[\mathsf{after}\,\vec e]
\end{aligned}
$$

Here $a, b, e$ are names, $n$ is a static round count, and $k$ is a **key expression**: a sequence of literal texts and names. The steps `if`, `loop` and `call` are **structured**; the others are **primitive**.

**Scope.** A name bound by a step is in scope for the later steps of its region and for the regions nested in those steps. A later step may bind the same name again; a use refers to the nearest earlier binding. A loop body also sees the index $i$, a $\mathsf{U64}$, and with a fold the accumulator $\mathit{acc}$. A function body sees only its parameters. A name bound inside an arm, a loop body or a function body is not visible outside it: the enclosing `if`, loop or call binds its own name to the value of the region. A region's result name is any name in scope at the end of the region.

A plan is **well formed** when:

1. every name is in scope where it is used, and a call passes as many arguments as its function has parameters;
2. loop counts are static and the call graph is acyclic;
3. every site is unique within the plan body or function body that contains it, nested regions included;
4. every name in an `after` list is bound by a `write`;
5. every type that can be checked statically matches: the operands of $\mathsf{arith}_{\oplus,\tau}$ have type $\tau$, the condition of a `require` or an `if` is a $\mathsf{Bool}$, and the value of a $\mathsf{write}_\tau$ has type $\tau$.

Admission accepts only well-formed plans. The plan format of this edition declares no parameter types, so a type that depends on an argument is known only at run time; Section 7.4 records what the oracle does then.

### 2.3 Dependencies

A step depends on other steps in three ways:

- **Data**: it consumes a name another step binds.
- **Control**: it may run only if a `require` earlier in its region passed, and only if the structured step that owns its region ran and, for an `if`, selected its arm.
- **Effect**: it is a write that names an earlier write in `after`.

Loops and calls make one step run several times, so the exact relation is defined on instances, in Section 2.4.

### 2.4 Instances

**Identity.** A **step instance** is $\iota = (\kappa, \ell, \rho)$: the **call path** $\kappa$ is the sequence of call sites from $R_0$ down to the step, $\ell$ is the step's site, and the **round vector** $\rho$ holds the index of every loop round that encloses the instance, outermost first, across calls. A **region instance** is a region at one $(\kappa, \rho)$: the body $R_0$, an arm of an `if` instance, one round of a loop instance, or the body of a call instance. The **owner** of a region instance other than $R_0$ is that `if`, loop or call instance. For a plan $P$ the instance set $\mathcal{I}(P)$ is finite, because loop counts are static and calls do not recurse, and it does not depend on the invocation or the basis.

**Kinds.** $\mathcal{I}(P)$ holds three kinds of instance:

- a **primitive instance** for each instance of a primitive step;
- a **head** and a **join** for each instance of a structured step. The head is the charged event: branch selection, the loop's rounds, or call overhead. The join carries the step's value and is what the step's name binds;
- a **result** $\mathrm{res}(R)$ for each region instance $R$.

Joins and results are **free**: they never fire, are never charged and never fail.

**Bindings.** A name bound by a primitive step denotes that step's instance in the same region instance, and a name bound by a structured step denotes its join. A plan parameter, a function parameter and a loop index denote values: the argument from the invocation, the value of the argument's binder at the call, and the round index. In round 0 of a fold, $\mathit{acc}$ denotes what the fold's initial name denotes; in round $j > 0$ it denotes the result of round $j-1$.

**Predecessors.** Each instance $x$ has a set $\mathrm{pred}(x)$:

- A primitive instance or a head, of a step $s$ in region instance $R$:
  - **data** $\mathrm{D}(x)$: the instance each name consumed by $s$ denotes, when it denotes one. A head consumes the condition of an `if`, the initial name of a fold, or the arguments of a call;
  - **control** $\mathrm{C}(x)$: every `require` instance earlier in $R$, and the head of $R$'s owner if $R \ne R_0$;
  - **effect** $\mathrm{E}(x)$: the write instances named in `after`.
- A result $\mathrm{res}(R)$: every `require` instance of $R$, and the instance $R$'s result name denotes, if any.
- A join: its head, and the results of both arms of an `if`, of every round of a loop, or of the callee body of a call.

The dependency relation $\prec$ is the transitive closure of $\mathrm{pred}$. It is a strict partial order (Section 5, Lemma 1).

### 2.5 Contexts

- An **invocation** $I = (\vec v, \mathit{id}_I)$ gives a scalar argument value for each parameter and an invocation identity.
- A **frozen basis** $S$ is a finite partial map from slots to typed scalar values. A **slot** is a string; its **components** are its maximal non-empty substrings between `/` characters. $S$ does not change while an evaluation runs.
- An **admitted context** $\Gamma = (\mathit{caps}, U, B)$ gives the granted capabilities, the compiler's static bound $U$, and the delegated budget $B$, with $U \le B$ checked at admission.

### 2.6 Failure occurrences

A failure occurrence is $\phi = (\iota, \mathit{code})$, where $\iota$ is the identity of a primitive instance and $\mathit{code} \in \{\mathsf{declared}(c), \mathsf{require}, \mathsf{overflow}, \mathsf{missing}, \mathsf{wrong\_type}, \mathsf{operand\_type}\}$.

Identities are totally ordered. The **position** of $\iota = (\kappa, \ell, \rho)$ is the sequence $\kappa \cdot \ell$ of sites. Compare positions lexicographically, site by site in source order, with a proper prefix first; if the positions are equal, compare the round vectors lexicographically. So the order is by call path and source position first and by round last (contract Table 7): a callee's failures sit at their call site, and two sites in one loop body give all rounds of the first site before any round of the second. Rule 3 of Section 2.2 makes equal position and rounds mean the same instance, so the order is total. Each instance has at most one failure, so identity also orders occurrences.

### 2.7 Instance states

Every instance is in exactly one state in Table 3. These five words have these meanings and no other in this document.

| State | Meaning |
| --- | --- |
| $\mathsf{blocked}$ | Not settled yet: some predecessor may not be final |
| $\mathsf{ready}$ | Every predecessor is final, and the instance is active (Section 3.2). Only primitive instances and heads are ever ready |
| $\mathsf{done}(v)$ | Final: it produced value $v$ |
| $\mathsf{failed}(\phi)$ | Final: it produced failure occurrence $\phi$. Only primitive instances fail |
| $\mathsf{inactive}$ | Final: it never runs, is never charged and contributes no failure |

_Table 3. Instance states. "Completed" means final: done, failed or inactive. The oracle's code and README call the inactive state "blocked"._

## 3. Configurations and transitions

### 3.1 Configurations

A configuration is

$$
\sigma = (\mathit{st},\; \Phi,\; \mathcal{R},\; \mathcal{W},\; c)
$$

where $\mathit{st}$ maps each instance to its state, $\Phi$ is the set of failure occurrences so far, $\mathcal{R}$ is the multiset of read dependencies, $\mathcal{W}$ is the list of staged effects with their instance identities, and $c \in \mathbb{N}$ is the accumulated semantic charge. The initial configuration $\sigma_0$ has every instance $\mathsf{blocked}$ and everything else empty.

### 3.2 Activity

Activity is decided **only** from final predecessor states. It never depends on what a worker has started (rule A6). A primitive instance or head $x$ in region instance $R$, whose predecessors are all final, becomes $\mathsf{inactive}$ if any of these holds:

- **A1** $R$ is an arm of an `if` whose head is $\mathsf{done}$ and selected the other arm.
- **A2** One of its control predecessors is a `require` that is $\mathsf{failed}$ or $\mathsf{inactive}$.
- **A3** One of its data or effect predecessors is $\mathsf{failed}$ or $\mathsf{inactive}$, or the head of $R$'s owner is $\mathsf{inactive}$.

Otherwise it becomes $\mathsf{ready}$ (**A4**). A4 holds whether or not any step uses the instance's value: this is the strict policy for unused bindings. Every $\mathsf{ready}$ instance takes a step to a final state (**A5**). No rule makes a ready instance inactive because a sibling failed.

A free instance whose predecessors are all final goes straight to a final state, by Table 4a.

| Instance | $\mathsf{done}(v)$ when | Otherwise |
| --- | --- | --- |
| $\mathrm{res}(R)$ | Every `require` of $R$ is $\mathsf{done}$, and $R$'s result name has value $v$ (or $R$ has no result name and $v = ()$) | $\mathsf{inactive}$ |
| Join of an `if` | The head is $\mathsf{done}$ and the result of the arm it selected is $\mathsf{done}(v)$ | $\mathsf{inactive}$ |
| Join of a loop without a fold | The head is $\mathsf{done}$ and the result of round $j$ is $\mathsf{done}(v_j)$ for every $j$; $v$ is the list $[v_0, \ldots, v_{n-1}]$, empty for $n = 0$ | $\mathsf{inactive}$ |
| Join of a fold | The head is $\mathsf{done}$ and the result of round $n-1$ is $\mathsf{done}(v)$; for $n = 0$, $v$ is the value of the initial name | $\mathsf{inactive}$ |
| Join of a call | The head is $\mathsf{done}$ and the result of the callee body is $\mathsf{done}(v)$ | $\mathsf{inactive}$ |

_Table 4a. Free instances. A region has no result after a guard of that region failed or was inactive, wherever in the region its result name was bound._

So a failed guard in an arm, a round or a callee does not reach past the `if`, loop or call as a control dependency. It makes the region's result unavailable, the join inactive, and the steps that consume the join inactive by A3.

### 3.3 The step judgment

$$
\Gamma;\,P;\,I;\,S \;\vdash\; \sigma \xrightarrow{\;\iota,\,\delta\;} \sigma'
$$

reads: under context $\Gamma$, plan $P$, invocation $I$ and basis $S$, a transition on instance $\iota$ moves $\sigma$ to $\sigma'$ with charge $\delta$. There are two kinds of transition.

**Settle.** If $\iota$ is $\mathsf{blocked}$ and all its predecessors are final, Section 3.2 sets its state: $\mathsf{ready}$ or $\mathsf{inactive}$ for a primitive instance or head, $\mathsf{done}(v)$ or $\mathsf{inactive}$ for a free instance. $\delta = 0$.

**Fire.** If $\iota$ is $\mathsf{ready}$, the rule for its operation (Section 3.4) gives an outcome $r \in \{\mathsf{done}(v), \mathsf{failed}(\phi)\}$, possibly a read $\rho$ or an effect $w$, and a charge $\delta$ from the tariff (Section 3.6). Then

$$
\sigma' = (\mathit{st}[\iota \mapsto r],\; \Phi \cup \{\phi \mid r = \mathsf{failed}(\phi)\},\; \mathcal{R} \uplus \rho,\; \mathcal{W} \cdot w,\; c + \delta).
$$

$\mathcal{W}$ is a list only for convenience. Its observable form is sorted by instance identity (Section 4), so firing order does not change the observation.

### 3.4 Operation rules

Write $\llbracket a \rrbracket$ for the value of name $a$: the value of the $\mathsf{done}$ instance it denotes, or the value it denotes directly (Section 2.4). An instance fires only when ready, so every name it consumes has a value. Every rule in Table 4 is a function of the instance $\iota$, $\llbracket\cdot\rrbracket$ of the names it consumes, $I$, $S$ and $\Gamma$ only (**determinism**).

| Rule | Operation | Result of firing | Plain English |
| -- | --- | ------ | --- |
| E-Const | $\mathsf{const}\,v$ | $\mathsf{done}(v)$ | A constant is its value |
| E-Arith | $\mathsf{arith}_{\oplus,\tau}(a,b)$ | $\mathsf{done}(\llbracket a\rrbracket \oplus \llbracket b\rrbracket)$ if both operands have type $\tau$ and the result is in range for $\tau$; $\mathsf{failed}(\iota,\mathsf{overflow})$ if it is out of range; $\mathsf{failed}(\iota,\mathsf{operand\_type})$ if an operand is not of type $\tau$ | Checked arithmetic: overflow is a failure |
| E-Cmp | $\mathsf{cmp}_\bowtie(a,b)$ | $\mathsf{done}(\llbracket a\rrbracket \bowtie \llbracket b\rrbracket)$ if both operands are scalars of one type, else $\mathsf{failed}(\iota,\mathsf{operand\_type})$ | Comparison, by Section 2.1 |
| E-Fail | $\mathsf{fail}\,c$ | $\mathsf{failed}(\iota,\mathsf{declared}(c))$ | A declared failure |
| E-Req | $\mathsf{require}\,a$ | $\mathsf{done}(())$ if $\llbracket a\rrbracket = \mathsf{true}$, else $\mathsf{failed}(\iota,\mathsf{require})$ | A failed guard deactivates what follows (A2) and the region's result (Table 4a) |
| E-If | head of $\mathsf{if}\,a\,R_1\,R_2$ | $\mathsf{done}$, selecting $R_1$ if $\llbracket a\rrbracket$ is true and $R_2$ otherwise | One branch event. The other arm is inactive (A1) |
| E-Loop | head of $\mathsf{loop}_n\,i\,R$ | $\mathsf{done}$. Round $j$ is the region instance of $R$ with $\rho \cdot j$ and $i = j$, for $0 \le j < n$ | $n$ round events at once. The rounds then run as their own instances |
| E-Call | head of $\mathsf{call}\,f\,\vec a$ | $\mathsf{done}$. The body of $f$ is the region instance with call path $\kappa \cdot \ell$, its parameters bound to $\llbracket\vec a\rrbracket$ in order | One call event. Body steps are charged separately |
| E-Read | $\mathsf{read}_\tau\,k$ | With slot $q = \llbracket k \rrbracket$: $\mathsf{done}(S(q))$ if $S(q)$ has type $\tau$, recording $\mathsf{slot}(q)$; $\mathsf{failed}(\iota,\mathsf{missing})$ if $q \notin \mathrm{dom}\,S$, recording $\mathsf{absent}(q)$; $\mathsf{failed}(\iota,\mathsf{wrong\_type})$ otherwise, recording $\mathsf{slot}(q)$ | A read is recorded even when it fails |
| E-Has | $\mathsf{has}\,k$ | $\mathsf{done}(q \in \mathrm{dom}\,S)$. Records $\mathsf{slot}(q)$ if present, $\mathsf{absent}(q)$ otherwise | Absence is a dependency |
| E-Write | $\mathsf{write}_\tau\,k\,a$ | $\mathsf{done}(\llbracket a\rrbracket)$ and stages $w = (\iota, q, \tau, \llbracket a\rrbracket)$ | Staged only; $S$ is never changed. The write's name binds the value written |

_Table 4. Operation rules for primitive instances and heads. A head never fails: a failure inside an arm, a round or a callee belongs to the instance that failed._

**Types at run time.** Rule 5 of Section 2.2 leaves a type unchecked when it depends on an argument. If the condition of a `require` or an `if` is then not a $\mathsf{Bool}$, or the value of a $\mathsf{write}_\tau$ is not of type $\tau$, firing the instance is a violation (Section 4.3), not a failure. Arithmetic and comparison report $\mathsf{operand\_type}$ instead, as Table 4 says.

**Keys.** $\llbracket k \rrbracket$ is the string made by concatenating, in order, each literal text of $k$ and the rendering of each name's value: a $\mathsf{U64}$ or $\mathsf{I8}$ in decimal, with a leading `-` when negative; a $\mathsf{Bool}$ as `true` or `false`; a $\mathsf{Str}$ as itself. Two slots are the same when their strings are equal. Section 7.4 records why this is not final.

**Capabilities.** A plan that contains a `read` or a `has` needs the read capability, and one that contains a `write` needs the write capability, wherever in the plan the step is. If $\Gamma$ lacks a needed capability, the evaluation is a violation (Section 4.3) and no transition is taken. The check does not depend on which arms would be selected.

### 3.5 Schedules and runs

A **schedule** chooses one enabled transition at each point. A **run** is a sequence $\sigma_0 \to \sigma_1 \to \cdots \to \sigma_m$ that follows a schedule. A run is **complete** when every instance is final in $\sigma_m$. A run is complete exactly when it is maximal, that is, when no transition is enabled at its end (Section 5, Lemma 3).

The observation of an evaluation is the observation of a complete run. A run that stops while some instance is $\mathsf{ready}$ or $\mathsf{blocked}$ is not an execution of this semantics: a serial evaluator that returns at the first failure is incomplete (A6).

The legality of a schedule depends only on which transitions are enabled. It never mentions the observation.

### 3.6 Tariff and charge

The tariff $T$ gives each charged event a price from its primitive and the **static** sizes of its operands (**C1**, **C2**). Table 5 gives the charged events (contract Table 10b).

| Event | Charged |
| --- | ------ |
| Primitive step | Once, when the instance fires, whether it succeeds or fails |
| Branch selection | Once, when the head of an `if` fires |
| Loop round | $n$ times, when the head of a loop of $n$ rounds fires. A loop of zero rounds charges nothing. The count does not depend on what happens inside the rounds |
| Call overhead | Once, when the head of a call fires, whether or not the body then fails |
| Settle; an inactive, blocked or free instance | Never |

_Table 5. Charged events. A head whose own predecessors failed is inactive, and then nothing under it is charged._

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

- **F1, F2** $\mathit{outcome}$ is $\mathsf{value}(v)$ if $\Phi = \emptyset$, where $\mathrm{res}(R_0) = \mathsf{done}(v)$ (Section 5, Lemma 5), and otherwise $\mathsf{failures}(\Phi)$ in the order of Section 2.6.
- **F3** The primary failure is the least element of $\Phi$.
- **F4** $|\Phi|$ is at most the bound computed like $U$ (L2) with a price of 1 for each $\mathsf{arith}$, $\mathsf{cmp}$, $\mathsf{fail}$, $\mathsf{require}$ and $\mathsf{read}$ and 0 for everything else. The compiler knows it.
- $\mathit{proposal}$ is $\mathcal{W}$ sorted by instance identity. Each instance stages at most one effect, so the sorted list is unique. If two effects target the same slot, **both are kept**. Merging is forbidden, and the host refuses such a proposal (D8).
- $\mathit{reads}$ is $\mathcal{R}$ as a set, in this order: every $\mathsf{slot}$ dependency before every $\mathsf{absent}$ dependency, and within each kind by the bytes of the slot string.
- $\mathit{digest} = H(\mathrm{enc}(\mathit{outcome}, \mathit{proposal}, \mathit{reads}, C))$ (contract ruling N6).

The proposal and the reads are part of the observation when the outcome is failures too. The host never settles such a proposal (Section 6.2).

### 4.2 Canonical encoding

$\mathrm{enc}$ is the byte encoding of Appendix A, version $V_{\text{obs}} = 0$, and $H$ is SHA-256. Appendix A is normative and gives test vectors; the oracle's encoder is one implementation of it. The digest binds the observation **only**. It does not identify the plan, invocation or basis. Contextual evaluation evidence binds this digest to $P$, $I$, $S$ and the pinned versions. That evidence is a host obligation (Section 6.4), not part of $\mathrm{Obs}$.

### 4.3 Violations

A violation is not an outcome. It means the semantics' assumptions were broken, so it replaces the observation and is reported alone, with no proposal and no reads:

- **F5** $C > U$ on a complete run: the admitted bound was wrong. It reports $C$ and $U$.
- The charge does not fit the evaluator's meter. In the model $c \in \mathbb{N}$ cannot overflow; an evaluator with a bounded meter reports this violation exactly when $C$ exceeds the meter.
- $\Gamma$ lacks a capability the plan needs (Section 3.4).
- The basis given to the evaluator is not the basis $S$ the invocation names.
- An instance that cannot fire reached evaluation: the plan is not well formed, a primitive has no price, or an argument has the wrong type for a `require`, `if` or `write` (Section 3.4). Admission should have refused it.

Every violation other than F5 reports a charge of 0. The charge reached when a run stops part-way depends on the schedule and is never reported.

Whether an evaluation ends in a violation does not depend on the schedule. The capability and basis checks come before any transition. F5 and the meter compare the charge $C$ of the complete run, which L1 fixes. An instance that cannot fire is ready in every run or in none, because which instances become ready and what values they consume are fixed (Section 5, Lemma 4). When several instances cannot fire, which one an evaluator names is unspecified. Appendix A defines no encoding for a violation, so the digest of a violation is not comparable between implementations.

### 4.4 Three layers of unsuccessful result

| Layer | Source | Effect |
| --- | --- | --- |
| Language | Rules F1 to F3 | Part of $\mathrm{Obs}$ |
| Host | Stale basis, key conflict, capacity, duplicate target (Section 6) | A host outcome; $\mathrm{Obs}$ is unchanged |
| Infrastructure | Crash, timeout, exhaustion | The attempt is void. A partial $\Phi$ is never reported as authoritative |

_Table 7. The three layers. They are never merged. A violation belongs to none of them; Section 7.4 records that the host's treatment of one is open._

## 5. Laws and proof obligations

Each law below is a separate obligation. One does not imply another.

### L1. Schedule invariance

For a well-formed plan $P$ and fixed $\Gamma$, $I$ and $S$ that give no violation (Section 4.3):

$$
\forall\, s_1, s_2 \in \mathrm{Complete}(P,\Gamma,I,S):\quad \mathrm{Obs}(\mathrm{Run}_{s_1}) = \mathrm{Obs}(\mathrm{Run}_{s_2})
$$

The proof has five lemmas. It is written out here and has not been reviewed or mechanised.

**Lemma 1 (order).** $\prec$ is a strict partial order on $\mathcal{I}(P)$.

_Proof._ Order the instances depth-first: the steps of a region instance in source order, and for a structured step its head, then each of its region instances in order (first arm then second, rounds by index, or the callee body), each followed by its result, then its join. This is a strict total order on a finite set. Every predecessor of $x$ comes before $x$ in it. A data predecessor is bound earlier in scope: an earlier step of the same region instance, whose instance or join precedes $x$; or a step before the owner in an enclosing region instance, which precedes the owner's head and so $x$; or the result of the previous round, which precedes the current round. A `require` earlier in the region instance precedes $x$, and so does the head of the owner. An `after` name is bound earlier in scope (rule 4 of Section 2.2). A result follows every step of its region instance, and the instance its result name denotes is in that region or earlier in scope. A join follows its head and the results of its regions. So $\prec$ is contained in a strict total order. $\square$

**Lemma 2 (bounded).** A final state never changes. Each instance takes at most one Settle and at most one Fire, so a run has at most $2\,|\mathcal{I}(P)|$ transitions.

_Proof._ Settle applies only to a $\mathsf{blocked}$ instance and Fire only to a $\mathsf{ready}$ one, and neither produces $\mathsf{blocked}$. Fire produces a final state. $\square$

**Lemma 3 (progress).** In a configuration reachable from $\sigma_0$ in which some instance is not final, some transition is enabled. So a run is complete if and only if it is maximal.

_Proof._ A $\mathsf{ready}$ instance has all its predecessors final: Settle requires it, and by Lemma 2 they stay final. Let $x$ be minimal in $\prec$ among the instances that are not final; it exists by Lemma 1. Every predecessor of $x$ is final. If $x$ is $\mathsf{blocked}$, Settle is enabled on it; if it is $\mathsf{ready}$, Fire is. $\square$

**Lemma 4 (determinacy).** There are functions $F$ and $K$ on $\mathcal{I}(P)$, fixed by $P$, $\Gamma$, $I$ and $S$, such that in every run: an instance $x$ that is final is in state $F(x)$; and if $x$ fires, the failure, read, effect and charge of that transition are $K(x)$.

_Proof._ By well-founded induction on $\prec$. Assume the claim for every $y \prec x$. $x$ leaves $\mathsf{blocked}$ only by Settle, which is enabled only when its predecessors are final; by the hypothesis their states are $F(y)$ in every run. The rules of Section 3.2 are functions of those states and of where $x$ stands in the plan, so Settle gives $x$ the same state in every run: $\mathsf{inactive}$, $\mathsf{done}(v)$ for a free instance, or $\mathsf{ready}$. If it is $\mathsf{ready}$, $x$ becomes final only by Fire. The values $\llbracket a\rrbracket$ of the names it consumes are values of instances before it in $\prec$, or come from $I$ and from the coordinates of $x$; so they are the same in every run. By Section 3.4 the outcome, read, effect and charge are functions of those values, $x$, $I$, $S$ and $\Gamma$. $\square$

**Lemma 5 (result).** In a complete run with $\Phi = \emptyset$, $\mathrm{res}(R_0)$ is $\mathsf{done}$.

_Proof._ Call an instance dead if it lies in an arm that its `if` did not select, at any depth, or is the result of such an arm. By induction along the depth-first order, every instance that is not dead is $\mathsf{done}$. For a primitive instance or head $x$, each predecessor lies in the region instance of $x$ or in one that encloses it, or is the result of the previous round of the loop that owns $x$'s region; none of these is dead when $x$ is not. So they are $\mathsf{done}$, the owner's head selected $x$'s arm, and no rule of A1 to A3 applies; $x$ is ready, fires, and does not fail because $\Phi = \emptyset$. For a free instance, the predecessors that Table 4a asks to be $\mathsf{done}$ are not dead, so they are $\mathsf{done}$. $\mathrm{res}(R_0)$ is not dead. $\square$

**Theorem (L1).** All complete runs have the same observation.

_Proof._ Take a complete run ending in $(\mathit{st}, \Phi, \mathcal{R}, \mathcal{W}, c)$. By Lemma 4, $\mathit{st} = F$. An instance reaches $\mathsf{done}$ or $\mathsf{failed}$ by firing exactly once if it is a primitive instance or head, and no other instance fires (Lemma 2). So the set of fired instances is $\mathit{Fired} = \{x \mid x \text{ primitive or head},\; F(x) \text{ is done or failed}\}$, the same in every complete run, and each contributes $K(x)$ once. Hence $c$ is the sum of the charges in $K$ over $\mathit{Fired}$, $\Phi$ is the set of the failures, $\mathcal{R}$ is the multiset union of the reads, and $\mathcal{W}$ is some ordering of the effects. Sum, union and multiset union are commutative and associative, so $c$, $\Phi$ and $\mathcal{R}$ do not depend on the order of transitions. $\mathcal{W}$ enters the observation sorted by identity, a total order (Section 2.6) in which the effects have distinct keys, so the proposal does not depend on it either. The outcome is fixed by $\Phi$ and, when $\Phi$ is empty, by $F(\mathrm{res}(R_0))$. The digest is a function of the other four parts. $\square$

Three remarks. Completeness is not an extra assumption about the semantics: by Lemma 3 it is what "maximal" means, and what it excludes is an evaluator that stops early. The proof uses no commutation of adjacent transitions; it needs only that each instance's final state and contribution are fixed (Lemma 4) and that the accumulators are commutative. And equality of observations is **not** part of the definition of a legal schedule.

### L2. Cost soundness

$$
C_{\text{semantic}} \;\le\; U_{\text{compiler}} \;\le\; B_{\text{delegated}}
$$

$U$ is computed by counting the events in Table 5 at their admitted maximum multiplicities: the larger arm of each `if`, $n$ round events and $n$ bodies for each loop, the overhead and the body of each call. The obligation is that, for every basis and invocation the admission facts allow, the fired events form a sub-multiset of the counted ones. The compiler, the lowerer and the verifier must compute the same $U$ (**C5**). Only the abstract bound calculator is in scope for this edition, and the oracle has no delegated budget $B$. Whether the real compiler computes $U$ is owed by W9.

### L3. Conflict-key soundness

For operations $A$ and $B$ with keys $K_A, K_B$, reads $R_A, R_B$ and writes $W_A, W_B$ of mutable state:

$$
\neg\,\mathrm{Overlap}(K_A, K_B) \;\Longrightarrow\; W_A \cap (R_B \cup W_B) = \emptyset \;\wedge\; W_B \cap R_A = \emptyset
$$

Here a key $k$ **covers** a slot $q$ when the components of $k$ are a prefix of the components of $q$; two keys overlap when either covers the other (contract ruling #14); and $\mathrm{Overlap}(K_A, K_B)$ holds when some key of $K_A$ overlaps some key of $K_B$. The reads include absence dependencies. The compiler's obligation is that every slot in $R_A \cup W_A$ is covered by some key in $K_A$, for every basis and invocation, and likewise for $B$.

L3 follows from that coverage. Let $q \in W_A \cap (R_B \cup W_B)$. Coverage gives $k_A \in K_A$ and $k_B \in K_B$ whose components are both prefixes of the components of $q$. Two prefixes of one sequence are comparable: the shorter is a prefix of the longer. So $k_A$ and $k_B$ overlap, against the hypothesis. The case $W_B \cap R_A$ is the same.

The proof needs component prefixes and not string prefixes: `buffer/1` is a string prefix of `buffer/10`, and those keys must not overlap. It needs overlap in both directions: `buf` and `buf/head` conflict whichever arrives first.

### L4. Atomic host refinement

Settling the selected proposals of one tick produces exactly one successor $S' = S \oplus \bigcup_{A \in \mathit{sel}} \mathit{proposal}_A$. A tick that is refused or interrupted leaves $S$ unchanged. This is a host property. L1 does not imply it.

The union is well defined when no two effects of the selected proposals target one slot. D8 gives that within a proposal. Between proposals it follows from D3 and from the coverage obligation of L3; the host of this edition does not check coverage (Section 7.4).

## 6. The host boundary

### 6.1 The evaluator's contract

One admitted plan runs against one fixed $(\Gamma, I, S)$ and produces one $\mathrm{Obs}$, or one violation.

### 6.2 The host's contract (first profile)

A tick takes a frozen candidate set $Q = \langle q_1, \ldots, q_n\rangle$, in ingress order, and one parent $S$.

| Rule | Statement | Scope |
| -- | -------- | -- |
| D1 | $Q$ and $S$ are frozen before any candidate is evaluated. An intent that arrives later belongs to a later tick | General |
| D6 (N1) | Every candidate that is evaluated in the tick is evaluated against $S$. The selected proposals compose into one $S'$. Selecting one candidate never makes another stale within the tick. Staleness begins only when the parent advances | General |
| D2, D7 (N2) | Candidates are considered in ingress order. For each, the stale check comes first: a basis other than $S$ gives a terminal stale refusal, before keys or capacity are considered | Exact basis: first profile |
| D3 | A fresh candidate is selected if its keys overlap no key already held in this tick, and it then holds its keys for the rest of the tick whatever its evaluation gives. Otherwise it is deferred. Only selected candidates are evaluated | General |
| Outcome | A selected candidate whose outcome is failures is terminal, and its proposal is never settled | General |
| D8 (N3) | A proposal with two effects on one target is refused terminally, before capacity. Two different proposals that touch one target are a key conflict, which D3 handles | General |
| D4 | Tick capacity is allocated in ingress order, after every evaluation has finished, never in completion order. A candidate that does not fit is deferred | General |
| W1 to W3 | An intent is pending or terminal. A terminal refusal never becomes a success later. Resubmitting creates a new intent against a new basis, and it inherits no evidence | General |

_Table 8. Host rules, in the order the host applies them. "First profile" marks a rule that a later profile may replace._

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

Every name in the Evidence column is a test in `crates/ambyte-oracle/src/tests/`. The records describe the oracle in the same commit as this file: design-branch commit `e407c14b` and the 2026-11-29 review commits.

| Rule | Status | Evidence |
| -- | -- | ------ |
| A1 | Adopted, tested | `w4_unselected_arm_is_inactive`, `a1_then_arm_runs_when_the_condition_is_true` |
| A2 | Adopted, tested | `w3_failed_guard_stops_the_read`, `w3_passing_guard_reads_the_element`, `a2_inactive_guard_deactivates_what_follows` |
| A3 | Adopted, tested | Data: `listing2_left_grouped_sum_overflows`. Effect: `a3_effect_after_an_inactive_write_is_inactive`. Owner: `call_with_a_failed_argument_runs_no_callee_step` |
| A4 (strict) | Adopted 2026-11-27, tested | `w2_strict_unused_failure_fails`; mutant `demand_driven_evaluation_is_detected` |
| A5, A6 | Adopted, tested | `w1_both_failures_in_source_order`; mutant `cancelling_siblings_after_a_failure_is_detected` |
| Region result (Table 4a) | Proposed 2026-11-29, tested | `failed_guard_makes_the_region_result_unavailable`, `failed_guard_in_a_round_stops_the_accumulator` |
| Occurrence identity | Adopted, tested | `w5_loop_failures_are_two_occurrences`, `w5b_two_calls_are_two_occurrences` |
| Occurrence order (2.6) | Adopted, tested | `order_is_by_site_before_round`, `order_places_a_call_body_at_its_call_site` |
| Grouping preserved | Adopted, tested | `listing2_left_grouped_sum_overflows`, `listing2_right_grouped_sum_is_127`; mutant `regrouping_a_checked_sum_is_detected` |
| Loop value and round events | Adopted, tested | `loop_values_are_the_round_list_or_the_last_accumulator`, `fold_rounds_after_a_failed_round_still_run` |
| Read dependencies | Adopted, tested | `w3_passing_guard_reads_the_element`, `missing_read_records_an_absence_dependency` |
| C3 | Adopted 2026-11-27, tested | mutant `charging_what_physically_ran_is_detected` |
| F4 | Adopted, tested | `every_schedule_agrees_with_python_and_stays_within_the_bound`, `f4_bound_counts_a_comparison_that_can_fail` |
| F5 | Adopted, tested | `f5_charge_above_bound_is_reported_alone` |
| Violations (4.3) | Adopted, tested | `ungranted_capability_is_a_violation`, `capability_is_checked_for_the_whole_plan_before_any_step`, `basis_other_than_named_is_a_violation`, `violation_observation_does_not_depend_on_the_schedule` |
| Duplicate effects kept | Adopted, tested | `duplicate_effects_are_preserved_in_the_proposal` |
| Infrastructure layer | Adopted, tested | `infrastructure_fault_voids_the_attempt` |
| Digest (N6), Appendix A | Adopted 2026-11-27, tested | `digest_distinguishes_observations`, `digest_binds_each_part_separately`, `observation_digests_match_the_appendix_vectors` |
| L1 | Tested; proof written (Section 5), not reviewed | `every_schedule_agrees_with_python_and_stays_within_the_bound`: 300 programs under 14 schedules. `l1_holds_under_every_schedule_of_the_small_plans`: 22 cases under every schedule |
| L2 | Tested for the oracle's bound only | `every_schedule_agrees_with_python_and_stays_within_the_bound`, `f5_charge_above_bound_is_reported_alone` |
| L3 / key overlap (#14) | Adopted 2026-11-27, tested; proof written (Section 5) | `ancestor_and_descendant_keys_conflict_either_way`, `keys_cover_by_path_components`, `w6_write_only_keys_are_rejected`, `w6_covering_keys_are_accepted` |
| D4 | Adopted, tested | `w7_capacity_in_ingress_order_when_finishing_in_order`, `w7_capacity_in_ingress_order_when_finishing_reversed`, `capacity_by_completion_is_caught_by_w7_event_one_decisions` |
| D6 (N1) | Adopted 2026-11-27, tested | `n1_two_fitting_proposals_settle_in_one_transition` |
| D7 (N2) | Adopted 2026-11-27, tested | `n2_stale_candidate_is_refused_before_key_contention` |
| D8 (N3) | Adopted 2026-11-27, tested | `n3_separate_writes_to_one_target_are_a_key_conflict`, `duplicate_target_is_refused_at_settlement`, `duplicate_target_is_refused_before_capacity` |
| W1 to W3 | Adopted, tested | `w8_second_edit_is_refused_stale_when_next_considered` |
| L4 | Adopted, tested in the harness only | `n1_two_fitting_proposals_settle_in_one_transition`, `duplicate_target_is_refused_at_settlement` |
| D5, traversal, creation | Not modelled | none |
| W9 | Not started | none: compiler and Echo conformance is not established for any scope |

_Table 10. Rule records. Nothing in this edition is mechanically checked. The proofs of L1 and L3 in Section 5 are written out and await review._

### 7.3 Next obligations

1. **W9**: one compiler-produced typed-read operation, run through a named Echo entry point. The witness compares the whole observation and $C_{\text{oracle}} = C_{\text{Echo}} \le U_{\text{compiler}} \le B$.
2. Review the L1 proof. Then mechanise L1 for the finite dependency model, for example in Lean.
3. Write the L2 proof for the abstract bound calculator.
4. Decide the questions in Section 7.4.

### 7.4 Open decisions

Table 11 lists what this edition does not settle. For each, two careful implementations could differ and both claim to conform. The second column is what the oracle does today; a `gap_` test pins it so that a ruling has to change a test.

| Question | Oracle today | Pinned by |
| --- | ---- | ---- |
| Is a slot a string or a path of components? May a value add components? | A string. `buf/` followed by the value `1/head` is the slot `buf/1/head`. `buf/head` and `buf//head` are two slots to the store and to D8, and one path to key coverage | `gap_a_key_value_can_add_path_components`, `gap_equal_component_paths_are_distinct_targets` |
| D4: what unit is capacity counted in, and does allocation stop at the first candidate that does not fit? | Counted in effects. A candidate that does not fit is skipped, and later candidates that fit still commit | `gap_capacity_skips_a_candidate_that_does_not_fit` |
| L4: does a tick that commits only proposals with no effects produce a new parent? | No. The parent advances only when an effect is settled | `gap_commit_without_effects_keeps_the_parent` |
| What does the host do with a violation? | It settles it as a terminal language failure | `gap_violation_settles_as_a_language_failure` |
| Does the host check that a proposal's reads and writes lie inside its keys? | No. With keys that do not cover a slot, two proposals that write it both commit, and the later in ingress order wins | `gap_uncovered_writes_to_one_target_both_commit` |
| Are parameters typed? | No. A wrongly typed argument is an $\mathsf{operand\_type}$ failure in arithmetic or a comparison, and a violation as the condition of a `require` or `if` or the value of a `write` | `f4_bound_counts_a_comparison_that_can_fail`, `violation_observation_does_not_depend_on_the_schedule` |
| May an evaluator stop as soon as the charge passes $U$? | No. F5 reports the charge $C$ of the complete run, so the run must finish | `f5_charge_above_bound_is_reported_alone` |

_Table 11. Open decisions._

## Appendix A: Canonical encoding

This appendix is normative. It defines $\mathrm{enc}$ for $V_{\text{obs}} = 0$. All integers are unsigned and big-endian. Concatenation is written $\Vert$.

| Item | Encoding |
| -- | ------ |
| $\mathrm{u64}(n)$ | 8 bytes |
| $\mathrm{str}(s)$ | $\mathrm{u64}$ of the length of $s$ in UTF-8 bytes, then those bytes |
| $\mathrm{seq}(x_1 \ldots x_m)$ | $\mathrm{u64}(m)$, then each item's encoding in order |
| Identity $(\kappa, \ell, \rho)$ | $\mathrm{seq}$ of the sites of $\kappa$ as $\mathrm{u64}$ $\Vert$ $\mathrm{u64}(\ell)$ $\Vert$ $\mathrm{seq}$ of the rounds of $\rho$ as $\mathrm{u64}$ |
| Type | One byte: `00` $\mathsf{I8}$, `01` $\mathsf{U64}$, `02` $\mathsf{Bool}$, `03` $\mathsf{Str}$ |
| Value | `00` for $()$; `01` and one two's-complement byte for an $\mathsf{I8}$; `02` $\Vert$ $\mathrm{u64}$ for a $\mathsf{U64}$; `03` and `00` or `01` for a $\mathsf{Bool}$; `04` $\Vert$ $\mathrm{str}$ for a $\mathsf{Str}$; `05` $\Vert$ $\mathrm{seq}$ of values for a list |
| Occurrence $(\iota, \mathit{code})$ | Identity, then the code: `00` $\Vert$ $\mathrm{str}(c)$ for $\mathsf{declared}(c)$; `01` $\mathsf{require}$; `02` $\mathsf{overflow}$; `03` $\mathsf{missing}$; `04` $\mathsf{wrong\_type}$; `05` $\mathsf{operand\_type}$ |
| Effect $(\iota, q, \tau, v)$ | Identity $\Vert$ $\mathrm{str}(q)$ $\Vert$ type $\Vert$ value |
| Read dependency | `00` $\Vert$ $\mathrm{str}(q)$ for $\mathsf{slot}(q)$; `01` $\Vert$ $\mathrm{str}(q)$ for $\mathsf{absent}(q)$ |
| Outcome | `00` $\Vert$ value for $\mathsf{value}(v)$; `01` $\Vert$ $\mathrm{seq}$ of occurrences, in the order of Section 2.6, for $\mathsf{failures}(\Phi)$ |
| $\mathrm{enc}$ | Outcome $\Vert$ $\mathrm{seq}$ of the proposal's effects $\Vert$ $\mathrm{seq}$ of the reads $\Vert$ $\mathrm{u64}(C)$, with the proposal and the reads in the order of Section 4.1 |

_Table 12. The canonical encoding, version 0. A site is its line number. A violation has no encoding._

Table 13 gives test vectors. Identities are written (call path, site, rounds). The script `golden_digests.py`, in the oracle's test fixtures, computes the digests from this appendix alone, and the test `observation_digests_match_the_appendix_vectors` compares them with the oracle.

| Observation | SHA-256 of $\mathrm{enc}$ |
| ------ | ------ |
| Value 1, a $\mathsf{U64}$; no proposal; no reads; $C = 4$ (W4) | `f2aafcc99dd61c4d546fb55c81b7797e` `bb4102f9634196b033f98f134dd64b37` |
| Failures $(\langle\rangle, 1, \langle\rangle)$ declared `A`, $(\langle\rangle, 2, \langle\rangle)$ declared `B`; $C = 2$ (W1) | `dffd09034e10243a67d148025d2a5c88` `630f0a1c66709068e0f52336f1b72431` |
| Failures $(\langle\rangle, 5, \langle 0\rangle)$ and $(\langle\rangle, 5, \langle 2\rangle)$, both declared `E`; $C = 21$ (W5) | `6d63fcb690155a0035257b047cc67263` `e01942aa4eb730797e55050df36ab41b` |
| Failures $(\langle 2\rangle, 1, \langle\rangle)$ and $(\langle 3\rangle, 1, \langle\rangle)$, both declared `E`; $C = 11$ (W5b) | `85435d523708b10f2874958b2468f941` `a43ace6b58044d3432cd5cdc33683ba7` |
| Value 8, a $\mathsf{U64}$; effects $(\langle\rangle, 4, \langle\rangle)$ on `buf/head`, the $\mathsf{U64}$ 8, and $(\langle\rangle, 5, \langle\rangle)$ on `buf/text`, the $\mathsf{Str}$ `one`; read $\mathsf{slot}$ `buf/head`; $C = 21$ (W8) | `6b04bed724cb1a004eb09dfaf93700f8` `c7d687c558501ce4c4d0790b518ca10d` |
| Value 127, an $\mathsf{I8}$; $C = 7$ (Listing 2, right) | `05130b512ab8d71c4e0103d53fe7c8ed` `d4737248fed04294269db7c796da49d9` |
| Failure $(\langle\rangle, 1, \langle\rangle)$ $\mathsf{missing}$; read $\mathsf{absent}$ `nope`; $C = 5$ | `bfa52a7d93a205b59dc6938c6a00c7ec` `165528f53406fa647fd543e932e86558` |
| Value $[1, 1]$, a list of $\mathsf{U64}$; $C = 4$ | `b37a58ea031644ee66a1ccf668044b4b` `0e18d97578a45d9b80e6c891a20253a7` |

_Table 13. Test vectors. Each digest is 64 hexadecimal digits, shown in two halves._
