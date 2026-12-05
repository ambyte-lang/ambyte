---
title: "Ambyte Core Semantics v0"
subtitle: "Evaluation, resource accounting and host conformance"
status: "draft"
owners:
  - "@flyingrobots"
created: "2026-11-28"
updated: "2026-11-30"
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

The PDF edition is generated from this file and is never edited by hand. It is a build output and is not committed. To build it, run `scripts/build-spec-pdf.sh` from the repository root, optionally with an output path:

```bash
bash scripts/build-spec-pdf.sh build/ambyte-core-semantics-v0.pdf
```

The script needs `pandoc` and `tectonic`.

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

The oracle also carries a second profile, the **typed-atom profile**, added for W9 Stage A (`docs/design/ambyte-w9-read-pricing-decision.md`). It is a new version of three parts, never an extension of the versions above: plan format 2 (`ambyte-oracle-ir` = `2`), primitive semantics 2 (`ambyte-oracle-primitives` = `2`) and observation encoding 1 (`ambyte-oracle-observation` = `1`). It adds `Bytes` values, typed addresses (warp, node, atom type) and the typed atom read. A context pins it with all three entries; under the first profile a plan or argument that uses one of these constructs is rejected. Sections 2 to 7 of this edition apply to the typed-atom profile except where [Section 1.5](#15-sections-2-to-7-under-the-typed-atom-profile) lists a stated difference, and Section 1.5 lists the differences (owner decision 2026-11-30, flyingrobots/amblicit#386). The laws and the L1 proof stay stated for the first profile unless separately extended; Section 1.5 says what follows for a claim that depends on them. Appendix A gives its encoding.

### 1.3 Three kinds of fact

This document keeps three facts apart: a rule is **adopted** (this is the meaning); an implementation **supports** it; there is **evidence** that it conforms. Section 7 records each one separately.

### 1.4 The typed-atom profile's capability rule

**Status: adopted 2026-11-30 (flyingrobots/amblicit#382).** This section states a rule for the typed-atom profile itself. It is the capability difference that Section 1.5 lists when it applies Sections 2 to 7 to that profile (amended 2026-11-30, flyingrobots/amblicit#386). Under Section 1.5, a basis other than the one the invocation names is a violation of this profile, as Section 4.3 states, and which of several applicable violations is named follows the least-root rule of Section 4.3, as for the first profile (ruling of 2026-12-05, ambyte-lang/ambyte#474).

| Relationship | Targets |
| --- | --- |
| `refines` | none |
| `supersedes` | none |
| `depends_on` | [Section 1.2, typed-atom profile](#12-versioned-parts), [Appendix A.1, encoding version 1](#a1-encoding-version-1-typed-atom-profile) |
| `related` | [Section 3.4, first-profile capabilities](#34-operation-rules), [Section 4.3, violations](#43-violations), [Section 1.5, TA-Scope](#15-sections-2-to-7-under-the-typed-atom-profile) |

_Table 1a. Relationships of rule TA-Cap. It does not refine or supersede Section 3.4, whose capability rule for `read`, `has` and `write` applies to the typed-atom profile unchanged (Section 1.5)._

**TA-Cap.** A typed-atom plan that contains a typed atom read needs the **atom-read capability**, wherever in the plan the read is. The check does not depend on which arms would be selected. The atom-read capability is distinct from the read capability of Section 3.4, and neither grants the other, so authority to read attachments and authority to read slots can be granted independently. This rule states no other capability a typed-atom plan needs.

If the admitted context of a plan that contains a typed atom read does not grant the atom-read capability, the evaluation is a violation, not an outcome. The violation is decided for the whole plan before any step fires. It produces no Ambyte evaluation outcome: the report carries charge 0, no reads and no proposal. It is not a language failure and has no failure occurrence. TA-Cap does not apply to a plan that contains no typed atom read, whether or not the atom-read capability is granted, or to a plan that contains a typed atom read and is granted the atom-read capability.

**Admission.** A host may refuse such a plan before evaluation. A refusal at admission produces no Ambyte evaluation observation, and this rule does not govern it; the host may still record its own refusal or diagnostic. This permission does not override a host profile whose admission policy is stricter or different. A runtime that evaluates the plan must report the violation above.

**Comparison.** Appendix A.1 defines no encoding for a violation, so the digest of this violation is not comparable between runtimes. When the missing atom-read capability is the only violation that applies, two runtimes agree on this case when each reports a violation of kind "capability not granted" that names the atom-read capability, with charge 0, no reads and no proposal. If another violation that is specified for the typed-atom profile also applies before any step fires, this rule does not prescribe which applicable violation is named. Missing atom-read authority still prevents every step from firing, and the report carries charge 0, no reads and no proposal. This clause introduces no additional violation conditions. A runtime's name for the capability, such as the oracle's `Capability::ReadAtoms`, is a representation and is not part of this rule.

### 1.5 Sections 2 to 7 under the typed-atom profile

**Status: TA-Scope, TA-Values, E-ReadAtom, TA-Obs and TA-Viol adopted 2026-11-30 by the owner (flyingrobots/amblicit#386, option (a)). Rules P1 to P7 adopted 2026-11-30 (flyingrobots/amblicit#386), ruled under the owner's delegation after three rounds of independent counsel; the owner may overrule them. Two corrections to P1, Table 1j (call and invocation arguments) and check S8 with the loop-join rule (no list of typed addresses), were made on 2026-11-30 after the council's rounds, on independent review, and decided under the same delegation. A second review then found a loop whose rounds return values of different kinds, so P1 was narrowed, also after the rounds: neither new kind may be an element of a list in this profile. Rule P7's coverage relation was replaced on 2026-11-30 as Echo ruling C014 (flyingrobots/echo#1102) requires, decided under the same delegation.** The adopted rules are decided from this specification's own typed-atom text (Section 1.2, Table 6b and its caption, Appendix A.1, Section 1.4) and from the [W9 read pricing decision](./design/ambyte-w9-read-pricing-decision.md) and the [`ambyte-tariff/2` decision](./design/ambyte-tariff-2-decision.md). No rule here takes its authority from what an implementation does.

**TA-Scope.** Under the typed-atom profile, the rules, definitions and tables of Sections 2 to 7 apply as written, within the limits Table 1b states: a stated difference, a part that does not apply, or a question that rule P1 to P7 settles. A context of this profile pins plan format 2, primitive semantics 2, observation encoding 1, the tariff `ambyte-tariff/2` (Table 6b, "the published tariff `ambyte-tariff/2` of the typed-atom profile") and the first host profile. Table 2's tariff row names the first profile's tariff; this sentence names the typed-atom profile's. Whether any other combination of versions is supported is P5. The host profile is not one of the parts the typed-atom profile changes (Section 1.2), so "first profile" in Section 6.2 and Table 8 names the first host profile, and a typed-atom context pins it.

Where this section states a difference, it takes precedence over the inherited text: Table 1b, the rules TA-Values, E-ReadAtom, TA-Obs and TA-Viol, rules P1 to P7, and P1's loop-join rule, which changes Table 4a, Settle and $F^*$. Table 1j governs one kind of difference specifically: the inherited sentences that restrict a value's kind, each with its disposition for the two new kinds. Every other rejection, type, version and host requirement that the inherited text states still applies to the typed-atom profile.

**The laws.** The laws of Section 5 and the L1 proof stay stated for the first profile unless separately extended. This section extends none of them. So, for the typed-atom profile, no claim that rests on them is established, wherever the inherited text states it:

- that $\prec$ is a strict partial order (Section 2.4, by Lemma 1). The transitive closure of $\mathrm{pred}$ still defines $\prec$; its strictness is a first-profile theorem;
- that $F^*$ of Section 4.3 is well defined. $F^*$ still prescribes, by recursion on $\prec$, where that recursion is well founded;
- that every name an instance consumes has a value when it fires (invariant H, Section 3.4);
- that a complete run exists, and that a maximal run is complete (Section 3.5, Lemma 3);
- that $\mathrm{res}(R_0)$ is $\mathsf{done}$ when $\Phi$ is empty (F1, Lemma 5). F1's value case applies when $\Phi$ is empty and $\mathrm{res}(R_0) = \mathsf{done}(v)$; this profile does not assert that an empty $\Phi$ ensures it;
- that firing order cannot change the observation (Section 3.3, last paragraph). Sorting $\mathcal{W}$ by instance identity still applies;
- that whether a value exceeds the bounds of the encoding does not depend on the schedule (Section 4.2, Corollary 1). The bounds still apply to each run;
- that a firing violation depends only on $P$, $\Gamma$, $I$ and $S$, and not on the schedule (Section 4.3). Each violation's disposition still applies;
- that the bound F4 computes holds for every run (Section 4.1). F4's counting rule applies, with TA-Obs; the claim that it bounds $\lvert\Phi\rvert$ rests on the argument of L2;
- that the outcome, proposal, reads, charge and digest, and whether F5 or the meter applies, are the same in every complete run (L1, Corollary 1);
- that two proposals that touch one target always present a key conflict, which D3 handles (Table 8, D8, last sentence). It rests on the prefix argument of L3. D8's refusal of a proposal with two effects on one target still applies;
- that the selected proposals of a tick compose into one successor $S'$ (Table 8, D6). It rests on L4 and L3. D6's rule that every candidate evaluated in a tick is evaluated against $S$ still applies;
- cost soundness of the abstract bound calculator (L2), conflict-key soundness (L3) and atomic host refinement (L4).

The transition rules, the per-run charge and observation, the sorting, the encoding limits and the dispositions of violations still apply. An evaluator of this profile reports the observation of the complete run it executed, or one violation (Section 6.1). That the result does not depend on the run chosen is not claimed, so a comparison of two runtimes compares the observations or violations of the runs they report.

| Section | Applies unchanged | Stated difference | Does not apply | Rules P1 to P7 |
| --- | --- | --- | --- | --- |
| 2.1 Values and types | The four slot types, `Unit`, `List`, checked arithmetic, comparison of the four slot types | TA-Values: $\mathsf{Bytes}$, typed addresses, $=$ and $\ne$ on $\mathsf{Bytes}$; P1, Table 1j: the scalar-only sentences for arguments, and lists | none | P1 roles of the new values; P2 comparison |
| 2.2 Plans | Step forms, scope, rules 1 to 4, 6 and 7, admission of well-formed plans only. (The reference oracle does not enforce every rule here at admission. The oracle topic shelf, [Admission rules and where the oracle enforces them](./topics/ambyte-oracle/README.md#admission-rules-and-where-the-oracle-enforces-them), lists each admission rule and where the oracle enforces it, with the gaps known at this commit; it is not claimed complete. flyingrobots/amblicit#390 owes each refusal the oracle lacks.) `read`, `has` and `write` exist in plan format 2 (Section 1.2: the profile adds constructs; Table 6b prices all three; TA-Cap grants slot and atom reads independently) | E-ReadAtom adds $\mathsf{readatom}_M\,a$ | none | P1: rule 5's call arguments, the arithmetic and slot type selectors (Table 1j), and checks S1 to S8 |
| 2.3 Dependencies | All | none | none | none |
| 2.4 Instances | Identity, bindings, predecessors, $\prec$ as the transitive closure of $\mathrm{pred}$; the kinds of instance, except one case | E-ReadAtom: the read consumes its operand. P1, loop join: a join, a free instance, is a violation when a loop without a fold would collect a $\mathsf{Bytes}$ value or a typed address, so "free instances never fail" does not hold for that join | Strictness of $\prec$ (Lemma 1) | none |
| 2.5 Contexts | Basis identity, $\Gamma = (\mathit{caps}, T, U, B)$, $U \le B$ checked at admission | TA-Values: node attachments in the basis; TA-Cap: the atom-read capability; P1, Table 1j: arguments of the new kinds | none | P3 the basis domain; P6 admission of $U$ |
| 2.6 Failure occurrences | Identity and order | TA-Obs: $\mathsf{too\_large}$ | none | none |
| 2.7 Instance states | All | none | none | none |
| 2.8 Keys and slots | All, for the four slot types. Its "coverage (L3) applies to the whole resulting path" names the path the host's coverage check uses, not L3's theorem (row 5) | none | none | P1: the new values are not fragments |
| 3.1 Configurations | All | TA-Obs: atom dependencies in $\mathcal{R}$ | none | none |
| 3.2 Activity | A1 to A6, the round-entry rule, Table 4a except one case | P1, loop join: the join of a loop without a fold whose round results are done is a violation when a round's result is a $\mathsf{Bytes}$ value or a typed address | none | none |
| 3.3 Step judgment | Settle, fire, violation, sorting of $\mathcal{W}$ | P1, loop join: Settle of that join gives the violation, not $\mathsf{done}$, and no transition is taken | "Firing order does not change the observation" | none |
| 3.4 Operation rules | Determinism, E-Const to E-Write for the values they already take, keys, the capability rule for `read`, `has` and `write` | E-ReadAtom; TA-Cap; E-Cmp $=$ and $\ne$ on $\mathsf{Bytes}$ | Invariant H | P1 run-time roles; P2; P4 a bad read operand |
| 3.5 Schedules and runs | Schedules, runs, completeness, observation of a complete run, legality | none | Existence of a complete run; maximal means complete (Lemma 3) | none |
| 3.6 Tariff and charge | C1 to C3, Table 5, Tables 6 and 6b. A typed atom read has no price under `ambyte-oracle-tariff/1`, so a plan with one is not admissible under that tariff | none: C1 and Table 6b already state the profile's prices | none | none |
| 4.1 Observation | F1's value case, F2, F3, proposal, and D8's within-proposal rule: both effects on one target are kept and the host refuses such a proposal (D8's cross-candidate claim: row 6) | TA-Obs: reads, digest, F4 counting | F1's appeal to Lemma 5; the global F4 bound | none |
| 4.2 Canonical encoding | $H$, the `u64` limits on each run, what the digest binds | TA-Obs: $\mathrm{enc}_1$ | Schedule independence of the limits | none |
| 4.3 Violations | F5, meter, capability, basis mismatch, an instance that cannot fire, charge 0 except F5, $F^*$ as a prescription, the least root among several violations (#474) | TA-Viol; TA-Cap; TA-Obs: meter ceiling for encoding 1; P1: the loop-join case of $F^*$ and the new kinds in a key, condition or written value; P4 | Well-definedness of $F^*$; schedule independence of firing violations | P5; P6 |
| 4.4 Three layers | Table 7 | none | none | none |
| 5 Laws | none | none | L1 to L4 and their lemmas (owner decision) | none |
| 6 Host boundary | 6.1 (as qualified above), 6.2 and Table 8 under the first host profile, except the two guarantees named below, 6.3, 6.4 | none | D8's cross-candidate guarantee and D6's composition into one $S'$ (they rest on L3 and L4) | P6 (Echo's bound check); P7 coverage of atom dependencies by atom-read declarations, which D3 does not reserve |
| 7 Conformance | 7.1, 7.3, 7.4 | 7.2: records for the rules of this section | none | none |

_Table 1b. How each section reaches the typed-atom profile. A part that the table does not name applies unchanged._

**TA-Values.** The typed-atom profile adds two kinds of value to Section 2.1 (Section 1.2, Table 14):

- a **byte string** of type $\mathsf{Bytes}$: a finite sequence of bytes whose length fits a `u64`. Two byte strings are equal when their bytes are equal;
- a **typed address** $(w, n, t)$: the 32-byte identities of a warp, a node and an atom type. Two typed addresses are equal when all three identities are equal. Appendix A.1 gives a typed address a value encoding and no type encoding, so it is not a type of $\tau$.

The types are $\tau ::= \cdots \mid \mathsf{Bytes}$. E-Cmp with $=$ on two $\mathsf{Bytes}$ operands is $\mathsf{true}$ exactly when their bytes are equal (Table 14 caption). Section 2.1's operator vocabulary has $\ne$ as the negation of $=$, so $\ne$ on two $\mathsf{Bytes}$ operands is $\mathsf{true}$ exactly when their bytes differ. The prices that Table 6b gives `Cmp` and `Const` do not themselves permit an operation; which roles the new values may take is P1, and which comparisons apply to them is P2.

The basis $S$ of this profile also gives, for each warp and node identity $(w, n)$, its attachments. Within the basis domain where each $(w, n)$ has zero or one attachment, that attachment is an atom with a type identity $t'$ and a payload $p \in \mathsf{Bytes}$, or an attachment that is not an atom (`ambyte-tariff/2` decision, Table 5). E-ReadAtom is stated for that domain only. A basis outside it is P3.

| Relationship | Targets |
| --- | --- |
| `refines` | [Section 2.1, values and types](#21-values-and-types), [Section 2.5, contexts](#25-contexts) |
| `supersedes` | none |
| `depends_on` | [Section 1.2, typed-atom profile](#12-versioned-parts), [Appendix A.1, Table 14](#a1-encoding-version-1-typed-atom-profile), [`ambyte-tariff/2` decision](./design/ambyte-tariff-2-decision.md) |
| `related` | [Rules P1 to P3](#15-sections-2-to-7-under-the-typed-atom-profile) |

_Table 1c. Relationships of rule TA-Values._

**E-ReadAtom.** The step $\mathsf{readatom}_M\,a$ is a primitive step at site $\ell$. $M$, the declared maximum payload length, is a static fact of the site, and $a$ is a name. The step consumes $a$, so when $a$ denotes an instance, that instance is a data predecessor of the read (Section 2.4). With $\iota$ the identity of the instance that fires and $(w, n, t) = \llbracket a \rrbracket$, firing gives the first result in Table 1d that holds.

Each firing adds one read dependency to $\mathcal{R}$, on the address $(w, n, t)$ that was asked for, type included; Section 4.1 makes the reads a set, so two firings on one address give one dependency in the observation. A failed read delivers no payload: a step that consumes it is inactive by A3, and a region result or join that would carry it is inactive by Table 4a. The read is charged by `ambyte-tariff/2`: $5 + \lvert p \rvert$ on success, 5 on each failure, and nothing when the instance is inactive. Its static bound is $5 + M$ (Table 6b), and the bound arithmetic must reject overflow and missing prices (Section L2, "The arithmetic for $U$ must reject overflow and missing prices").

| Clause | Statement | Record |
| --- | --- | --- |
| Form | A site with a declared maximum $M$ and an operand name $a$ | Table 6b ("declared maximum $M$"); C1 ("declared static facts of its site"); Table 15 ("a typed atom read at site 1 with $M = 1{,}048{,}576$") |
| Premise | $\llbracket a \rrbracket$ is a typed address. A value of another kind is P4 | Section 1.2 and Table 14: an address is a value |
| Capability | The plan needs the atom-read capability | TA-Cap (Section 1.4) |
| 1. Missing | No attachment at $(w, n)$: $\mathsf{failed}(\iota, \mathsf{missing})$, recording $\mathsf{atom\_absent}((w, n, t))$. No payload is delivered or materialised | Table 6b caption; `ambyte-tariff/2` decision, Table 5 and its caption; vector T3 |
| 2. Not an atom | An attachment that is not an atom: $\mathsf{failed}(\iota, \mathsf{wrong\_type})$, recording $\mathsf{atom}((w, n, t))$. No payload is delivered or materialised | Table 6b caption; `ambyte-tariff/2` decision, Table 5 and its caption |
| 3. Other type | An atom of type $t' \ne t$, whatever its length: $\mathsf{failed}(\iota, \mathsf{wrong\_type})$, recording $\mathsf{atom}((w, n, t))$. No payload is delivered or materialised | Table 6b caption; `ambyte-tariff/2` decision, Table 5 and its caption; vector T4 |
| 4. Too large | An atom of type $t$ whose stored payload $p$ has $\lvert p \rvert > M$: $\mathsf{failed}(\iota, \mathsf{too\_large})$, recording $\mathsf{atom}((w, n, t))$. No payload is delivered or materialised | Table 6b caption; `ambyte-tariff/2` decision, Table 5, its caption and "An oversized stored value is a language failure"; vector T5 |
| 5. Success | An atom of type $t$ with $\lvert p \rvert \le M$: $\mathsf{done}(p)$, a $\mathsf{Bytes}$ value, recording $\mathsf{atom}((w, n, t))$ | C1 and Table 6b ("delivers $n$ payload bytes"); W9 read pricing decision, Table 1; vectors T1 and T2 |
| Charge | $5 + \lvert p \rvert$ for result 5; 5 for results 1 to 4; 0 when inactive | Section 3.6 and Table 6b; `ambyte-tariff/2` decision, Table 2 |

_Table 1d. The clauses of E-ReadAtom and the record each rest on. Results 1 to 5 are a logical lookup on the frozen basis, so E-ReadAtom is a function of $x$, $\llbracket a \rrbracket$, $S$ and $\Gamma$, as Section 3.4 requires. What a basis adapter delivers is outside this lookup: an adapter that delivers more than $M$ bytes is the implementation-boundary violation of TA-Viol, distinct from both the lookup and result 4._

| Relationship | Targets |
| --- | --- |
| `refines` | [Section 3.4, operation rules](#34-operation-rules) |
| `supersedes` | none |
| `depends_on` | [Section 3.6, Table 6b](#36-tariff-and-charge), [Appendix A.1](#a1-encoding-version-1-typed-atom-profile), [`ambyte-tariff/2` decision](./design/ambyte-tariff-2-decision.md), [W9 read pricing decision](./design/ambyte-w9-read-pricing-decision.md), [TA-Cap](#14-the-typed-atom-profiles-capability-rule) |
| `related` | [E-Read in Table 4](#34-operation-rules), [L2, checked bound arithmetic](#l2-cost-soundness) |

_Table 1e. Relationships of rule E-ReadAtom. It adds a row to Table 4 for this profile and changes no existing row._

**TA-Obs.** Under the typed-atom profile:

- the failure codes of Section 2.6 also include $\mathsf{too\_large}$ (Table 14; `ambyte-tariff/2` decision, "Encoding"), and occurrences keep the order of Section 2.6;
- $\mathcal{R}$ (Section 3.1) and the reads of Section 4.1 also hold the dependencies $\mathsf{atom}(a)$ and $\mathsf{atom\_absent}(a)$. The reads are ordered by kind ($\mathsf{slot}$, $\mathsf{absent}$, $\mathsf{atom}$, $\mathsf{atom\_absent}$), then by slot string or by address in the order of Table 14 (Table 14 caption). This order sorts dependencies in an observation; it is not a comparison a plan can make (P2);
- $V_{\text{obs}} = 1$: $\mathrm{enc}$ in Sections 4.1 and 4.2 is $\mathrm{enc}_1$ of Appendix A.1. $\mathrm{enc}_1$ encodes the charge as a `u64`, so for version 1 too the meter ceiling of Section 4.3 is at most $2^{64}-1$, and the meter is checked on each run as Section 4.3 states;
- F4's counting rule prices each typed atom read at 1: one firing can give at most one of its three failures (Table 6b caption). The claim that the resulting count bounds $\lvert\Phi\rvert$ is not made for this profile (see the laws above).

| Relationship | Targets |
| --- | --- |
| `refines` | [Section 2.6](#26-failure-occurrences), [Section 4.1](#41-definition), [Section 4.2](#42-canonical-encoding) |
| `supersedes` | none |
| `depends_on` | [Appendix A.1](#a1-encoding-version-1-typed-atom-profile), [`ambyte-tariff/2` decision](./design/ambyte-tariff-2-decision.md) |
| `related` | [E-ReadAtom](#15-sections-2-to-7-under-the-typed-atom-profile) |

_Table 1f. Relationships of rule TA-Obs._

**TA-Viol.** The violations of Section 4.3 apply to the typed-atom profile, each with its disposition, including the basis check $b_I \ne \mathit{id}_S$ and the rule that every violation other than F5 reports a charge of 0. A host may also find a basis mismatch at admission, where it is the stale-basis refusal (`ambyte-tariff/2` decision, "Invocation unpacking and basis selection"); that refusal produces no observation. In addition:

- when a typed atom read fires (it is ready under Section 3.2), a basis adapter that delivers a payload longer than the site's $M$ has broken its port contract. That is a violation at the implementation boundary, reported alone with no proposal, no reads and a charge of 0 (Table 6b caption; `ambyte-tariff/2` decision). It depends on the supplied adapter, not on $P$, $\Gamma$, $I$ and $S$, so, like the meter, it is not a case of $F^*$;
- a missing atom-read capability is a violation by TA-Cap.

F5 applies to an executed complete run whose charge $C$ exceeds $U$. A $U$ that is lower than a sound bound, on a run whose charge does not exceed it, is not an F5 violation; P6 states what a host does about it.

| Relationship | Targets |
| --- | --- |
| `refines` | [Section 4.3, violations](#43-violations) |
| `supersedes` | none |
| `depends_on` | [`ambyte-tariff/2` decision](./design/ambyte-tariff-2-decision.md), [TA-Cap](#14-the-typed-atom-profiles-capability-rule) |
| `related` | [Echo one admission path, O10](./design/echo-one-admission-path-decisions.md) |

_Table 1g. Relationships of rule TA-Viol._

| Relationship | Targets |
| --- | --- |
| `refines` | [Section 1.2, typed-atom profile](#12-versioned-parts) |
| `supersedes` | none |
| `depends_on` | [TA-Values, E-ReadAtom, TA-Obs, TA-Viol](#15-sections-2-to-7-under-the-typed-atom-profile), [TA-Cap](#14-the-typed-atom-profiles-capability-rule) |
| `related` | [flyingrobots/amblicit#386](https://github.com/flyingrobots/amblicit/issues/386), [Section 7.3, W9](#73-next-obligations) |

_Table 1h. Relationships of rule TA-Scope. It replaces the exclusion sentence of Section 1.2, which that section now carries in amended form; no rule of Sections 2 to 7 is superseded._

#### Rules P1 to P7

**Adopted 2026-11-30 (flyingrobots/amblicit#386).** Table 10 records, for each, what a named test covers and the witnesses still owed. Where they state a difference, it takes precedence over the inherited text; Table 1j lists the inherited value-kind restrictions they change.

**P1. Roles of the new values.** Table 1i gives every role a $\mathsf{Bytes}$ value or a typed address may take in plan format 2.

| Role | $\mathsf{Bytes}$ | Typed address |
| --- | --- | --- |
| Plan argument (Section 2.5) | Yes | Yes |
| Call argument and function parameter | Yes | Yes |
| Constant ($\mathsf{const}\,v$) | Yes | Yes |
| Fold initializer and accumulator, fold result, region result, join of an `if` or a call, outcome value | Yes | Yes |
| Element of a list: a round result of a loop without a fold, or an element of a list constant | No: refused by S8 where evident; otherwise a violation when the loop's join settles | No: refused by S8 where evident; otherwise a violation when the loop's join settles |
| Operand of $\mathsf{readatom}_M$ | No | Yes |
| Operand of E-Cmp | $=$ and $\ne$ only (P2) | No (P2) |
| Operand of E-Arith | No: $\mathsf{operand\_type}$, as E-Arith states | No: $\mathsf{operand\_type}$, as E-Arith states |
| Condition of `require` or `if` | No: violation, as Section 3.4 states | No: violation, as Section 3.4 states |
| Key fragment (Section 2.8) | No | No |
| Slot value: the $\tau$ of $\mathsf{read}_\tau$ or $\mathsf{write}_\tau$, the value of a `write` | No | No |

_Table 1i. Roles of the new values under P1. Slots keep the four slot types of Section 2.1, whichever way a value arrives, through a constant, an argument, a call or a read._

The retained program needs only these roles: a typed address as a plan argument and as a read operand, and a $\mathsf{Bytes}$ value as the read's result, a plan argument, an operand of $=$ and the plan's result. The other roles Table 1i permits, call arguments and parameters, constants, fold values and joins of an `if` or a call, are kept because each carries exactly one value from one instance to another without operating on it. Their result is that single value, of a kind the profile defines (TA-Values), and no rule fails on it. A fold's result is the last round's accumulator, or its initial value for zero rounds (Table 4a), so it is one value, even when rounds give values of different kinds.

A list is different: a loop without a fold collects one value per round, and its rounds can give values of different kinds. Neither new kind may therefore be an element of a list in a typed-atom plan. TA-Values keeps $\mathsf{Bytes}$ in $\tau$, as the adopted records put it; P1 restricts only the roles a value may take in a typed-atom plan, so no plan of this profile forms a $\mathsf{List}(\mathsf{Bytes})$. No record requires one: neither pricing decision nor Appendix A.1 mentions a list of the new kinds, and this edition's subset excludes arrays (Table 1).

Table 1j names each inherited sentence that restricts a value's kind, and its disposition for each new kind under this profile. Where Table 1j says a sentence is different, this rule overrides it for the typed-atom profile only.

| Inherited sentence | $\mathsf{Bytes}$ | Typed address |
| --- | --- | --- |
| Section 2.1: "A value $v$ is an element of the set its type denotes" | Unchanged: $\mathsf{Bytes}$ is a type (TA-Values) | Different: a value with no type in $\tau$ (TA-Values) |
| Section 2.1: "slots, arguments, comparisons, reads and writes use scalars only" | Different for arguments: permitted. Comparisons: P2. Slots, reads and writes: unchanged | Different for arguments: permitted. Comparisons: P2. Slots, reads and writes: unchanged |
| Section 2.1: "Comparison is $\bowtie$ ... on two scalars of one type" | Different: $=$ and $\ne$ apply (P2) | Unchanged: no comparison (P2) |
| Section 2.1: "$\mathsf{List}(\tau)$ is the value of a loop without a fold" | Different: not an element of a list in this profile's plans (S8 and the loop-join rule below) | Unchanged: no list, since an address is not in $\tau$ (S8 and the loop-join rule below) |
| Section 2.2, rule 5: "every name in a key expression and every call argument has a scalar type" | Different for call arguments: permitted. Key names: unchanged (S2) | Different for call arguments: permitted. Key names: unchanged (S2) |
| Section 2.5: "a scalar argument value for each parameter" | Different: permitted | Different: permitted |
| Section 2.5: a basis maps slots to "typed scalar values" | Unchanged | Unchanged |
| Section 2.8: the renderings of a fragment | Unchanged: not a fragment (S2; violation at firing) | Unchanged: not a fragment (S2; violation at firing) |
| Section 3.4, types at run time: a key-expression name "has a $\mathsf{Unit}$ or $\mathsf{List}$ value" is a violation | Different: also a violation | Different: also a violation |
| Section 3.4, types at run time: "an argument of a call has a $\mathsf{Unit}$ or $\mathsf{List}$ value" is a violation | Unchanged: not a violation | Unchanged: not a violation |
| Section 3.4, types at run time: a condition that is not a $\mathsf{Bool}$; a written value not of type $\tau$ | Unchanged: violation | Unchanged: violation |
| Section 3.4, E-Cmp: "both operands are scalars of one type, else $\mathsf{operand\_type}$" | Different: $=$ and $\ne$ on two $\mathsf{Bytes}$ compare; otherwise $\mathsf{operand\_type}$ (P2) | Unchanged: $\mathsf{operand\_type}$ (P2) |
| Section 3.4, E-Arith: operands of type $\tau$, else $\mathsf{operand\_type}$ | Unchanged | Unchanged |
| Section 2.1: "Arithmetic is $\oplus \in \{+, -, \times\}$ on $\mathsf{I8}$ and $\mathsf{U64}$", which bounds the type selector $\tau$ of $\mathsf{arith}_{\oplus,\tau}$ | Unchanged: the selector is $\mathsf{I8}$ or $\mathsf{U64}$. A plan whose selector is $\mathsf{Bytes}$ is not well formed and is refused at admission; a plan format that cannot represent such a selector, as the reference oracle's cannot, has nothing to refuse. A legal integer operation that receives a $\mathsf{Bytes}$ operand at firing gives $\mathsf{operand\_type}$ (E-Arith); S7 refuses an operand of evident kind $\mathsf{Bytes}$ | Unchanged: no selector names an address; an address operand at firing gives $\mathsf{operand\_type}$, and S7 refuses an evident one |
| Section 2.2: the type selector $\tau$ of $\mathsf{read}_\tau$ and $\mathsf{write}_\tau$ | Different: S1 refuses $\tau = \mathsf{Bytes}$, which the plan format can express | Unchanged: an address has no type, so no selector names it |

_Table 1j. Inherited sentences that restrict a value's kind, and their disposition under P1. "Different" means P1 overrides the sentence for that kind in this profile; "unchanged" means it applies as written._

A name has an **evident kind** when the plan alone fixes the kind of its value: a name bound by $\mathsf{const}\,v$ has the kind of $v$ (a typed address, $\mathsf{Bytes}$ or a type of Section 2.1); a name bound by a $\mathsf{readatom}_M$ has $\mathsf{Bytes}$; by $\mathsf{arith}_{\oplus,\tau}$, $\tau$; by `cmp` or `has`, $\mathsf{Bool}$; by $\mathsf{read}_\tau$, $\tau$; and a loop index has $\mathsf{U64}$. Every other name has no evident kind: a plan or function parameter, a fold accumulator, and the join of an `if`, a loop or a call. Admission does not follow values through arguments, calls, joins or accumulators. The evident kind is a static fact used only by the checks below; it adds no type to $\tau$ and no type tag to any encoding.

Admission also refuses a plan, as not well formed, when one of these checks fails:

1. **S1.** No $\mathsf{read}_\tau$ or $\mathsf{write}_\tau$ has $\tau = \mathsf{Bytes}$.
2. **S2.** No name in a key expression has evident kind $\mathsf{Bytes}$ or typed address.
3. **S3.** The condition of a `require` or an `if` does not have evident kind $\mathsf{Bytes}$ or typed address.
4. **S4.** The value of a `write` does not have evident kind $\mathsf{Bytes}$ or typed address.
5. **S5.** The operand of a $\mathsf{readatom}_M$ has no evident kind, or has evident kind typed address (P4).
6. **S6.** No operand of a $<$ or $\le$ comparison has evident kind $\mathsf{Bytes}$, and no operand of any comparison has evident kind typed address (P2).
7. **S7.** No operand of an $\mathsf{arith}_{\oplus,\tau}$ has evident kind $\mathsf{Bytes}$ or typed address (rule 5 of Section 2.2).
8. **S8.** The result name of the body of a loop without a fold does not have evident kind $\mathsf{Bytes}$ or typed address, and no constant is a list that contains a $\mathsf{Bytes}$ value or a typed address.

Each check reads only the plan. These eight are the whole of what P1, P2 and P4 add to admission; the inherited well-formedness rules of Section 2.2 apply as Table 1j states. **Loop join.** When the join of a loop without a fold would settle as $\mathsf{done}$ and a round's result is a $\mathsf{Bytes}$ value or a typed address, which S8 cannot see when that value has no evident kind, the evaluation is a violation of Section 4.3, reported alone with charge 0, no reads and no proposal. For this profile this is a difference to Table 4a, whose free instances otherwise never fail, and to Settle (Section 3.3), which then takes no transition. It treats the value as P4 treats a bad read operand. It is also a case of $F^*$ (Section 4.3): for such a join, when no predecessor has $F^*$ equal to $\mathsf{violation}$ and the second bullet would give $\mathsf{done}(v)$ with an element of either new kind, $F^*$ of the join is $\mathsf{violation}$. The well-definedness of $F^*$ stays unclaimed for this profile (see the laws).

**Unchecked entry.** Checks S1 to S8, and P5's version check, are made by admission, for the plan admission is given. An interface that lets a host supply an admitted context without admission is unchecked. So is evaluating a plan under a context that admission produced for a different plan: admission is a fact about the plan it checked, and a context that does not identify its plan cannot carry that fact to another one. An evaluation entered either way, with a plan or version set those checks would refuse, is outside the admitted path, and the static rules do not govern its result. The firing rules still apply to whatever fires. As P5 says for unchecked contexts, a defensive response at such an interface would be a separately specified interface. The reference oracle's context does not identify its plan (flyingrobots/amblicit#390).

Whenever a value of either new kind reaches a role that Table 1i forbids, through any permitted path (an argument, a call argument or call result, a join, a fold initializer or accumulator, a loop's list, a region result), and the instance is otherwise ready to fire (its predecessors are final and it is active under A1 to A3, Section 3.2), it fires and the result is the one Section 3.4 states for that role, extended to the new kinds. An instance that A1 to A3 make inactive stays inactive and gives no result, whatever its operands would be. The loop join keeps its own rule, applied when the join settles. A key fragment, condition or written value of either new kind is a violation, as for $\mathsf{Unit}$ and $\mathsf{List}$. An arithmetic operand gives $\mathsf{operand\_type}$, as E-Arith states. A comparison follows P2, a $\mathsf{readatom}_M$ operand follows P4, and a value of either new kind in a loop's list follows the loop-join rule above.

| Relationship | Targets |
| --- | --- |
| `refines` | [Section 2.2, rule 5](#22-plans), [Section 2.5, contexts](#25-contexts), [Section 3.4, types at run time](#34-operation-rules) |
| `supersedes` | none |
| `depends_on` | [TA-Values](#15-sections-2-to-7-under-the-typed-atom-profile), [Section 2.4, instances](#24-instances), [Appendix A.1](#a1-encoding-version-1-typed-atom-profile) |
| `related` | [P2 and P4](#15-sections-2-to-7-under-the-typed-atom-profile), [Section 2.8](#28-key-expressions-and-slots-proposed-adapter) |

_Table 1k. Relationships of rule P1._

**P2. Comparison.** E-Cmp applies $=$ and $\ne$ to two $\mathsf{Bytes}$ operands, by TA-Values. It applies neither $<$ nor $\le$ to $\mathsf{Bytes}$, and no operator to a typed address. Address equality (TA-Values) and the order in which Table 14 sorts dependencies are facts of the observation, not plan operators. Admission refuses such a comparison when check S6 of P1 fails. A comparison that is ready to fire (Section 3.2) and whose unsupported operands reach it through any permitted path of P1, such as arguments, call results, joins or accumulators, gives $\mathsf{failed}(\iota, \mathsf{operand\_type})$, as E-Cmp states for operands it does not compare. The reference oracle follows this rule: it reports $\mathsf{operand\_type}$ for both cases, and its admission applies check S6 (Table 10, P2 row). Comparisons of the four slot types are unchanged.

| Relationship | Targets |
| --- | --- |
| `refines` | [E-Cmp, Section 3.4](#34-operation-rules), [TA-Values](#15-sections-2-to-7-under-the-typed-atom-profile) |
| `supersedes` | none |
| `depends_on` | [P1, check S6](#15-sections-2-to-7-under-the-typed-atom-profile) |
| `related` | [Appendix A.1, Table 14](#a1-encoding-version-1-typed-atom-profile) |

_Table 1l. Relationships of rule P2._

**P3. The basis domain.** A basis of the typed-atom profile has zero or one attachment at each $(w, n)$. A basis with more is outside the profile and is not admitted: the host refuses the invocation before evaluation, as Section 2.8 does for a basis it cannot keep canonical. An adapter over a store that can hold several attachments at one node must first define a projection to this domain; until one is specified, such a store is not a basis of this profile. Within the domain, the dispositions of E-ReadAtom are unchanged.

| Relationship | Targets |
| --- | --- |
| `refines` | [TA-Values](#15-sections-2-to-7-under-the-typed-atom-profile) |
| `supersedes` | none |
| `depends_on` | [`ambyte-tariff/2` decision, Table 5](./design/ambyte-tariff-2-decision.md) |
| `related` | [Section 2.8](#28-key-expressions-and-slots-proposed-adapter), [E-ReadAtom](#15-sections-2-to-7-under-the-typed-atom-profile) |

_Table 1m. Relationships of rule P3._

**P4. A read whose operand is not a typed address.** Admission refuses a plan, as not well formed, when check S5 of P1 fails: the operand of a $\mathsf{readatom}_M$ is a constant whose value is not a typed address, or a name bound by a $\mathsf{readatom}_M$, an `arith`, a `cmp`, a `has` or a $\mathsf{read}_\tau$, or a loop index. A constant whose value is a typed address is a valid operand. A parameter, an accumulator and the join of an `if`, a loop or a call have no evident kind and are not refused at admission. If the read is ready to fire (Section 3.2) and its operand's value is not a typed address, through any permitted path of P1, firing the read is a violation of Section 4.3 ("an instance that cannot fire"): reported alone, with charge 0, no reads and no proposal.

| Relationship | Targets |
| --- | --- |
| `refines` | [E-ReadAtom](#15-sections-2-to-7-under-the-typed-atom-profile) |
| `supersedes` | none |
| `depends_on` | [P1, check S5](#15-sections-2-to-7-under-the-typed-atom-profile), [Section 4.3](#43-violations) |
| `related` | [TA-Viol](#15-sections-2-to-7-under-the-typed-atom-profile) |

_Table 1n. Relationships of rule P4._

**P5. Version sets.** This edition supports two version sets: the first profile's, as Table 2 gives it, and the typed-atom profile's, as TA-Scope gives it. A context that pins any other set, including a mixed set whose plan has no typed atom read, is unspecified (Section 1.1) and must be refused before any step fires; that refusal produces no Ambyte observation. This edition does not require an evaluator to report a violation for such a context. A structured response at an evaluator entry point that accepts unchecked contexts would be a separately specified interface.

| Relationship | Targets |
| --- | --- |
| `refines` | [Section 1.1](#11-what-this-edition-covers), [TA-Scope](#15-sections-2-to-7-under-the-typed-atom-profile) |
| `supersedes` | none |
| `depends_on` | [Section 1.2, Table 2](#12-versioned-parts) |
| `related` | [Section 4.3](#43-violations) |

_Table 1o. Relationships of rule P5._

**P6. A bound $U$ that is too low.** F5 applies to an executed complete run with $C > U$, unchanged. For the Echo host profile, within the bounded-read domain of Echo ruling C008, installation recomputes the bound and refuses the package unless both carried bound fields equal its result, so a carried $U$ lower or higher than the recomputation is refused before any invocation is admitted (Echo `docs/architecture/one-admission-path.md`, "The bound `U`: computation and carriage", ruling C008 of 2026-11-30). That is a host-profile rule cited to that ruling, not an Ambyte admission rule. Whether Ambyte admission in general must check an externally supplied $U$ against a computed bound stays open. A package whose read has $M = 16$, with static bound $24$, that carries $U = 13$ and reads five bytes, with $C = 13$, is refused at installation under C008 and gives no F5 violation if evaluated.

| Relationship | Targets |
| --- | --- |
| `refines` | [TA-Viol](#15-sections-2-to-7-under-the-typed-atom-profile) |
| `supersedes` | none |
| `depends_on` | [Echo one admission path](https://github.com/flyingrobots/echo/blob/main/docs/architecture/one-admission-path.md) (ruling C008) |
| `related` | [Section 2.5, contexts](#25-contexts), [L2](#l2-cost-soundness) |

_Table 1p. Relationships of rule P6._

**P7. Coverage of atom dependencies by atom-read declarations.** Rule Coverage of Section 6.2 also covers the dependencies $\mathsf{atom}(a)$ and $\mathsf{atom\_absent}(a)$. Besides its keys, a candidate has a set of **atom-read declarations**: pairs $(w, n)$ of a warp identity and a node identity under which its atom dependencies may fall, which the host supplies with the invocation. A dependency $\mathsf{atom}((w, n, t))$ or $\mathsf{atom\_absent}((w, n, t))$ is covered exactly when the pair $(w, n)$, warp and node together, is one of the candidate's atom-read declarations; a declaration of the same node identity under another warp does not cover it. The type $t$ is not part of the relation; it decides the observation and its failures (E-ReadAtom). By P3 a basis has at most one attachment at each $(w, n)$. A key covers slots only (Section L3), so no key, including the root key with no components, covers an atom dependency, and an atom-read declaration covers no slot. A host validates coverage on every complete observation, value or failures (Echo design decision O2), and records the uncovered atom dependencies beside the candidate's disposition, as host evidence outside the observation and its digest. If settlement reaches the coverage check, an uncovered atom dependency of a successful observation causes `RefusedOutsideKeys`, terminal, before D8 and capacity, even when its proposal has no effect; when every atom dependency of a successful observation is declared, the declarations satisfy the atom portion of the coverage check: no atom dependency of the observation causes `RefusedOutsideKeys`; the candidate passes the coverage check only if its slot dependencies and proposed writes also pass the slot-key check, and its disposition is then decided by the remaining checks of settlement (Section 6.2: D8, capacity, the unit's outcome), exactly as for any other candidate. A failed observation keeps the disposition settlement gives it, with its uncovered atom dependencies recorded beside it (the language failure, `Failed`, unless the unit's outcome decides otherwise). If a peer's violation aborts the settlement unit, a candidate with a complete observation stays pending as `Aborted`, with its observation and its coverage evidence kept; a violating candidate is `RefusedViolation` and a void candidate keeps `Void` (Section 6.2, Violation row). The stale check comes first, as D2 and D7 state: a candidate whose basis is not the parent is refused stale before its keys or its atom-read declarations are considered. Atom-read declarations are checked by coverage only. They are not keys in the sense of Table 8: D3 does not reserve them, they neither overlap a key nor are deferred by one, and a candidate holds no reservation for them. So sharing an atom-read declaration cannot itself defer a candidate; ordinary D3 selection on the candidates' keys still applies, and two candidates that read the same atom and hold overlapping keys are decided by D3 as any others. This rule establishes only that, when the writers of a tick already have a valid serial order from the frozen parent $S$, placing before them a candidate with an empty proposal that reads $S$ preserves that order and every observation in it (D6: every candidate is evaluated against $S$). It establishes nothing about whether the writers are consistent with one another, and it claims no conflict-key property for the declarations (Section 5 does not apply to this profile, Table 1b). How a host carries the declarations is a host-profile rule. For the Echo host profile, a bounded read's atom-read declarations are the read aperture its admission accepted, and no other field carries them ([Echo `docs/architecture/one-admission-path.md`](https://github.com/flyingrobots/echo/blob/30a4a78d26d454e0557029c917ad0116c44f4298/docs/architecture/one-admission-path.md#coverage-of-a-bounded-reads-atom-dependencies-ruling-c014), "Coverage of a bounded read's atom dependencies", ruling C014 of 2026-11-30, K1, K2 and K6, at Echo merge commit `30a4a78d` on `main`, flyingrobots/echo#1109). That is a host-profile rule cited to that ruling, not an Ambyte rule. Before 2026-11-30's replacement, P7 stated that no key covers an atom dependency, so that a successful typed read could not settle; this rule replaces that relation, and keeps that rule's coverage evidence.

| Relationship | Targets |
| --- | --- |
| `refines` | [Section 6.2, rule Coverage](#62-the-hosts-contract-first-profile) |
| `supersedes` | [P7 as adopted 2026-11-30 (no key covers an atom dependency)](#rules-p1-to-p7) |
| `depends_on` | [Echo one admission path, decisions](./design/echo-one-admission-path-decisions.md) (O2), [Echo one admission path](https://github.com/flyingrobots/echo/blob/main/docs/architecture/one-admission-path.md) (ruling C007), [Echo one admission path at `30a4a78d`](https://github.com/flyingrobots/echo/blob/30a4a78d26d454e0557029c917ad0116c44f4298/docs/architecture/one-admission-path.md#coverage-of-a-bounded-reads-atom-dependencies-ruling-c014) (ruling C014), [L3](#l3-conflict-key-soundness) |
| `related` | [TA-Obs](#15-sections-2-to-7-under-the-typed-atom-profile) |

_Table 1q. Relationships of rule P7._

Table 1r lists every violation, failure and refusal this section introduces, and where each is raised.

| New case | Kind | Raised | Sections it changes |
| --- | --- | --- | --- |
| Atom-read capability not granted (TA-Cap) | Violation | Before any step fires, for the whole plan | 3.4, 4.3 |
| Typed atom read: `missing`, `wrong_type`, `too_large` (E-ReadAtom) | Language failure | When the read fires; $F^*$, third bullet | 2.6, 3.4 |
| Adapter delivers more than $M$ (TA-Viol) | Violation | When the read fires, at the implementation boundary; not a case of $F^*$ | 4.3 |
| A new kind as a key fragment, condition or written value, or a read operand that is not an address (P1, P4) | Violation | When the instance fires; $F^*$, third bullet ("an instance that cannot fire") | 3.4, 4.3 |
| A new kind in a loop's list (P1, loop join) | Violation | When the join would settle; the loop-join case of $F^*$ | 3.2, 3.3, 4.3 |
| Unsupported comparison or arithmetic on a new kind (P1, P2) | Language failure, $\mathsf{operand\_type}$ | When the instance fires; $F^*$, third bullet | 3.4 |
| A plan failing one of S1 to S8 (P1, P2, P4) | Admission refusal, no observation | Before evaluation | 2.2 |
| A basis outside the domain (P3) | Host refusal, no observation | Before evaluation | 2.5 |
| An unsupported version set (P5) | Refusal, no observation | Before any step fires | 1.1, 4.3 |
| A carried $U$ that differs from Echo's recomputation (P6) | Host refusal at installation, no observation | Before any invocation | 2.5 (Echo host profile only) |
| An atom dependency whose $(w, n)$ is not an atom-read declaration (P7) | Host refusal, `RefusedOutsideKeys`, or host evidence beside `Failed` or `Aborted` | At settlement | 6.2 |

_Table 1r. New violations, failures and refusals of the typed-atom profile._

**Witness W9.** For a typed atom read, the terms of W9 (Section 7.3) have these meanings. The observation is $\mathrm{Obs}$ of Section 4.1 with TA-Obs. $C_{\text{oracle}}$ and $C_{\text{Echo}}$ are each the semantic charge $C$ (C3, Section 3.6) of the complete run that runtime reports, priced by Table 6b and E-ReadAtom, and $C_{\text{specified}}$ is the charge Section 7.3 derives from the tariff for the case; their equality compares those values and does not claim that any is the same under every schedule. $U_{\text{compiler}}$ is the bound $U$ of the admitted context (Section 2.5), and $B$ its delegated budget, the scalar semantic budget of Echo decision O7. $U \le B$ is checked at admission (Section 2.5), and an executed complete run with $C > U$ is the violation F5 (Section 4.3). The retained program passes its typed address as a plan argument, which P1 permits. W9 also requires the successful read to settle and commit in Echo's tick (Section 7.3); under rule P7, when the invocation declares its $(w, n)$, the declarations satisfy the atom portion of the coverage check: no atom dependency of the observation causes `RefusedOutsideKeys`; the candidate passes the coverage check only if its slot dependencies and proposed writes also pass the slot-key check, and its disposition is then decided by the remaining checks of settlement (Section 6.2), as for any other candidate.

## 2. Objects

### 2.1 Values and types

Types are $\tau ::= \mathsf{I8} \mid \mathsf{U64} \mid \mathsf{Bool} \mid \mathsf{Str} \mid \mathsf{Unit} \mid \mathsf{List}(\tau)$. A value $v$ is an element of the set its type denotes. The **scalar** types are $\mathsf{I8}$, $\mathsf{U64}$, $\mathsf{Bool}$ and $\mathsf{Str}$: slots, arguments, comparisons, reads and writes use scalars only. $\mathsf{Unit}$ is the value of a region with no result name, and $\mathsf{List}(\tau)$ is the value of a loop without a fold.

Arithmetic is $\oplus \in \{+, -, \times\}$ on $\mathsf{I8}$ and $\mathsf{U64}$, and it is **checked**: a result outside the type's range is a failure, never a wrapped value. Comparison is $\bowtie\; \in \{<, \le, =, \ne\}$ on two scalars of one type. Integers compare by value, $\mathsf{false} < \mathsf{true}$, and strings compare by their UTF-8 bytes.

### 2.2 Plans

A plan $P$ is a tuple $(\mathit{params}, R_0)$, where $R_0$ is the body region, together with the functions it calls. A **region** $R$ is a finite sequence of steps $s_1 \ldots s_k$ in source order, with an optional result name. A **step** $s = (\ell, \mathit{name}, o)$ has a source site $\ell$, a bound name $\mathit{name}$ (none for `require`), and an operation $o$:

$$
\begin{aligned}
o ::=\;& \mathsf{const}\,v \mid \mathsf{arith}_{\oplus,\tau}(a,b) \mid \mathsf{cmp}_{\bowtie}(a,b) \mid \mathsf{fail}\,c \mid \mathsf{require}\,a \\
\mid\;& \mathsf{if}\,a\,R_1\,R_2 \mid \mathsf{loop}_n\,i\,R\,[\mathit{acc}\leftarrow a] \mid \mathsf{call}\,f\,\vec a \\
\mid\;& \mathsf{read}_\tau\,k \mid \mathsf{has}\,k \mid \mathsf{write}_\tau\,k\,a\,[\mathsf{after}\,\vec e]
\end{aligned}
$$

Here $a, b, e$ are names, $n \in \mathbb{N}$ is a static round count with $n \le 2^{64}$, so every round index $0 \le j < n$ is a $\mathsf{U64}$, and $k$ is a **key expression**: a sequence of literal texts and names, which `read`, `has` and `write` consume (Section 2.8). A site $\ell$ is a `u64`, and sites compare numerically. The steps `if`, `loop` and `call` are **structured**; the others are **primitive**.

**Scope.** A name bound by a step is in scope for the later steps of its region and for the regions nested in those steps. A later step may bind the same name again; a use refers to the nearest earlier binding. A loop body also sees the index $i$, a $\mathsf{U64}$, and with a fold the accumulator $\mathit{acc}$. A function body sees only its parameters. A name bound inside an arm, a loop body or a function body is not visible outside it: the enclosing `if`, loop or call binds its own name to the value of the region. A region's result name is any name in scope at the end of the region.

A plan is **well formed** when:

1. every name is in scope where it is used, and a call passes as many arguments as its function has parameters;
2. loop counts are static and the call graph is acyclic;
3. every site is unique within the plan body or function body that contains it, nested regions included;
4. every name in an `after` list is bound by a `write`;
5. every type that can be checked statically matches: the operands of $\mathsf{arith}_{\oplus,\tau}$ have type $\tau$, the condition of a `require` or an `if` is a $\mathsf{Bool}$, the value of a $\mathsf{write}_\tau$ has type $\tau$, and every name in a key expression and every call argument has a scalar type;
6. the parameter names of the plan, and of each function, are distinct, and a fold's index name differs from its accumulator name;
7. a key expression made only of literal texts spells a canonical slot (Section 2.8).

Admission accepts only well-formed plans. The plan format of this edition declares no parameter types, so a type that depends on an argument is known only at run time; Section 7.4 records what the oracle does then.

### 2.3 Dependencies

A step depends on other steps in three ways:

- **Data**: it consumes a name another step binds.
- **Control**: it may run only if a `require` earlier in its region passed, and only if its region was entered: the structured step that owns the region ran and, for an `if`, selected its arm, and for a loop, the round was entered.
- **Effect**: it is a write that names an earlier write in `after`.

Loops and calls make one step run several times, so the exact relation is defined on instances, in Section 2.4.

### 2.4 Instances

**Identity.** A **step instance** is $\iota = (\kappa, \ell, \rho)$: the **call path** $\kappa$ is the sequence of call sites from $R_0$ down to the step, $\ell$ is the step's site, and the **round vector** $\rho$ holds the index of every loop round that encloses the instance, outermost first, across calls. A **region instance** is a region at one $(\kappa, \rho)$: the body $R_0$, an arm of an `if` instance, round $j$ of a loop instance of $n$ rounds, for $0 \le j < n$, with round vector $\rho \cdot j$, or the body of a call instance, with call path $\kappa \cdot \ell$. The **owner** of a region instance other than $R_0$ is that `if`, loop or call instance. For a plan $P$ the instance set $\mathcal{I}(P)$ is finite, because loop counts are static and calls do not recurse (rule 2 of Section 2.2), and it does not depend on the invocation or the basis.

**Kinds.** $\mathcal{I}(P)$ holds four kinds of instance:

- a **primitive instance** for each instance of a primitive step;
- a **head** and a **join** for each instance of a structured step. The head of an `if` is charged one branch event and the head of a call one call event; the head of a loop is charged nothing. The join carries the step's value and is what the step's name binds;
- a **round entry** $\mathrm{ent}(L, j)$ for each round $j$ of each loop instance $L$, charged one round event (owner ruling 2026-11-29, decision 3). Its identity is that of $L$ with round vector $\rho \cdot j$;
- a **result** $\mathrm{res}(R)$ for each region instance $R$.

Heads and round entries are **entries**. Joins and results are **free**: they never fire, are never charged and never fail. The **entry of a region instance** $R \ne R_0$, written $\mathrm{entry}(R)$, is the round entry of $R$ if $R$ is a loop round, and otherwise the head of $R$'s owner.

**Bindings.** A name bound by a primitive step denotes that step's instance in the region instance where the binding is in scope: the same region instance, or the enclosing one that holds the binding step. A name bound by a structured step denotes its join. A plan parameter, a function parameter and a loop index denote values: the argument from the invocation, the matching component of the value of the call head (Table 4), and the round index. In round 0 of a fold, $\mathit{acc}$ denotes the value of the fold's head, which is the value of the initial name; in round $j > 0$ it denotes the result of round $j-1$.

**Predecessors.** Each instance $x$ has a set $\mathrm{pred}(x)$:

- A primitive instance or a head, of a step $s$ in region instance $R$:
  - **data** $\mathrm{D}(x)$: the instance each name consumed by $s$ denotes, when it denotes one. A head consumes the condition of an `if`, the initial name of a fold, or the arguments of a call; `read`, `has` and `write` consume the names in their key expression;
  - **control** $\mathrm{C}(x)$: every `require` instance earlier in $R$, and $\mathrm{entry}(R)$ if $R \ne R_0$;
  - **effect** $\mathrm{E}(x)$: the write instances named in `after`.
- A round entry $\mathrm{ent}(L, j)$: the head of $L$; and, if $L$ is a fold and $j > 0$, the result of round $j-1$. Every step of round $j$ is control-dependent on $\mathrm{ent}(L, j)$, so a fold round after a round with no result is not entered.
- A result $\mathrm{res}(R)$: every `require` instance of $R$, $\mathrm{entry}(R)$ if $R \ne R_0$, and the instance $R$'s result name denotes, if any.
- A join: its head, and the results of both arms of an `if`, of every round of a loop, or of the callee body of a call.

The dependency relation $\prec$ is the transitive closure of $\mathrm{pred}$. It is a strict partial order (Section 5, Lemma 1).

### 2.5 Contexts

- An **invocation** $I = (\vec v, \mathit{id}_I, b_I)$ gives a scalar argument value for each parameter, an invocation identity, and the identity $b_I$ of the basis it names.
- A **frozen basis** $S$ has an identity $\mathit{id}_S$ and is a finite partial map from slots (Section 2.8) to typed scalar values. $S$ does not change while an evaluation runs.
- An **admitted context** $\Gamma = (\mathit{caps}, T, U, B)$ gives the granted capabilities, the pinned tariff $T$ (Section 3.6), the compiler's static bound $U$, and the delegated budget $B$, with $U \le B$ checked at admission.

### 2.6 Failure occurrences

A failure occurrence is $\phi = (\iota, \mathit{code})$, where $\iota$ is the identity of a primitive instance and $\mathit{code} \in \{\mathsf{declared}(c), \mathsf{require}, \mathsf{overflow}, \mathsf{missing}, \mathsf{wrong\_type}, \mathsf{operand\_type}\}$.

Identities are totally ordered. The **position** of $\iota = (\kappa, \ell, \rho)$ is the sequence $\kappa \cdot \ell$ of sites. Compare positions lexicographically, site by site in numeric order (a site is a `u64`, Section 2.2), with a proper prefix first; if the positions are equal, compare the round vectors lexicographically, rounds in numeric order. So the order is by call path and site first and by round last (contract Table 7): a callee's failures sit at their call site, and two sites in one loop body give all rounds of the lower site before any round of the higher. The order of sites need not follow the nesting of regions: a step inside a loop body may have a lower site than the loop. Appendix A and the oracle's `Identity` order use this numeric order. Rule 3 of Section 2.2 makes equal position and rounds mean the same step instance (a structured step's head and join share it, but neither fails), so the order is total. Each instance has at most one failure, so identity also orders occurrences.

### 2.7 Instance states

Every instance is in exactly one state in Table 3. These five words have these meanings and no other in this document.

| State | Meaning |
| --- | --- |
| $\mathsf{blocked}$ | Not settled yet: some predecessor may not be final |
| $\mathsf{ready}$ | Every predecessor is final, and the instance is active (Section 3.2). Only primitive instances and entries (heads and round entries) are ever ready |
| $\mathsf{done}(v)$ | Final: it produced value $v$ |
| $\mathsf{failed}(\phi)$ | Final: it produced failure occurrence $\phi$. Only primitive instances fail |
| $\mathsf{inactive}$ | Final: it never runs, is never charged and contributes no failure |

_Table 3. Instance states. "Completed" means final: done, failed or inactive. The oracle's code and README call the inactive state "blocked"._

### 2.8 Key expressions and slots (proposed adapter)

**Status: proposed in ADR-0003; adopted by the owner on 2026-11-29. The oracle refuses a non-canonical slot and a non-scalar fragment (2026-11-29).** This section is the one rule for slots and key rendering in this document.

A **slot** is a non-empty sequence of non-empty string **components**, none containing `/`. Its canonical text is those components joined by one `/`, with no leading, trailing or doubled separator. The empty component sequence is allowed only as the root conflict key, which covers every slot; it is not a slot that can be read or written. There is no Unicode normalization and no special treatment of `.` or `..`. Two slots are the same when their component sequences are equal, which for canonical spellings is when their texts are equal.

The parts of a key expression are **fragments**, not components. $\llbracket k \rrbracket$ is made by concatenating the fragments in order, with no separator inserted:

- a literal text is copied exactly;
- a name's value is rendered: an $\mathsf{I8}$ or $\mathsf{U64}$ in base ten with no leading zeros, with `-` only for a negative $\mathsf{I8}$; a $\mathsf{Bool}$ as `true` or `false`; a $\mathsf{Str}$ as its exact UTF-8 text.

The result must be a canonical slot spelling; a non-canonical result is a firing violation (Section 3.4). A $\mathsf{Unit}$ or $\mathsf{List}$ value is not a fragment: rule 5 of Section 2.2 forbids it, and at run time it is a violation (Section 3.4). A `/` inside a rendered string is a separator, so coverage (L3) applies to the whole resulting path.

For example, the literal `buf/` followed by a name whose value is the $\mathsf{U64}$ 3 denotes `buf/3`. The fragments `a` and `bc` denote the same one-component slot as the fragments `ab` and `c`; neither denotes a two-component path. `a/bc` and `ab/c` are distinct two-component paths. A non-canonical spelling such as `a//bc` is a violation, never silently normalized.

Every slot in an admitted basis must also have a canonical spelling. A string read from the basis and used as a fragment needs a proof over the admitted basis and input domain, or a checked admission restriction; admission that sees only the plan cannot inspect it. If that obligation cannot be met, the invocation is not admitted. A run-time failure code or a dynamic validation protocol would be a separate design, not an implicit fallback.

The oracle concatenates fragments as above and reports a non-canonical result, or a non-scalar fragment, as a violation. It checks a literal-only key before any step runs (rule 7 of Section 2.2) and a key with a name when it is rendered. A host must also keep every slot of an admitted basis canonical; the oracle's in-memory store does not check that. Still owed: how to admit a selector string read from the basis, so that this violation cannot occur for an admitted invocation.

## 3. Configurations and transitions

### 3.1 Configurations

A configuration is

$$
\sigma = (\mathit{st},\; \Phi,\; \mathcal{R},\; \mathcal{W},\; c)
$$

where $\mathit{st}$ maps each instance to its state, $\Phi$ is the set of failure occurrences so far, $\mathcal{R}$ is the multiset of read dependencies, $\mathcal{W}$ is the list of staged effects with their instance identities, and $c \in \mathbb{N}$ is the accumulated semantic charge. The initial configuration $\sigma_0$ has every instance $\mathsf{blocked}$ and everything else empty.

### 3.2 Activity

Activity is decided **only** from final predecessor states and from where the instance stands in the plan. It never depends on what a worker has started (rule A6). A primitive instance or head $x$ in region instance $R$, whose predecessors are all final, becomes $\mathsf{inactive}$ if any of these holds:

- **A1** $R$ is an arm of an `if` whose head is $\mathsf{done}$ and selected the other arm.
- **A2** One of its control predecessors is a `require` that is $\mathsf{failed}$ or $\mathsf{inactive}$.
- **A3** One of its data or effect predecessors is $\mathsf{failed}$ or $\mathsf{inactive}$, or $\mathrm{entry}(R)$ is $\mathsf{inactive}$.

A round entry whose predecessors are all final becomes $\mathsf{inactive}$ if the loop's head is $\mathsf{inactive}$ or, for a fold round $j > 0$, if the result of round $j-1$ is $\mathsf{inactive}$ (A3). Then every step of that round is inactive by A3, and so is every later round's entry.

Otherwise it becomes $\mathsf{ready}$ (**A4**). A4 holds whether or not any step uses the instance's value: this is the strict policy for unused bindings. Every $\mathsf{ready}$ instance takes a step to a final state (**A5**). No rule makes a ready instance inactive because a sibling failed.

A free instance whose predecessors are all final goes straight to a final state, by Table 4a.

| Instance | $\mathsf{done}(v)$ when | Otherwise |
| --- | --- | --- |
| $\mathrm{res}(R)$ | If $R \ne R_0$: $\mathrm{entry}(R)$ is $\mathsf{done}$ and, if $R$ is an arm, the owner's head selected $R$. Every `require` of $R$ is $\mathsf{done}$, and $R$'s result name has value $v$ (or $R$ has no result name and $v = ()$) | $\mathsf{inactive}$ |
| Join of an `if` | The head is $\mathsf{done}$ and the result of the arm it selected is $\mathsf{done}(v)$ | $\mathsf{inactive}$ |
| Join of a loop without a fold | The head is $\mathsf{done}$ and the result of round $j$ is $\mathsf{done}(v_j)$ for every $j$; $v$ is the list $[v_0, \ldots, v_{n-1}]$, empty for $n = 0$ | $\mathsf{inactive}$ |
| Join of a fold | The head is $\mathsf{done}(v_0)$ and, for $n > 0$, the result of round $n-1$ is $\mathsf{done}(v)$; for $n = 0$, $v = v_0$, the value of the initial name | $\mathsf{inactive}$ |
| Join of a call | The head is $\mathsf{done}$ and the result of the callee body is $\mathsf{done}(v)$ | $\mathsf{inactive}$ |

_Table 4a. Free instances. A region result settles only after the region's entry, and is inactive if the region was not entered or, for an arm, not selected. A region has no result after a guard of that region failed or was inactive, wherever in the region its result name was bound._

So a failed guard in an arm, a round or a callee does not reach past the `if`, loop or call as a control dependency. It makes the region's result unavailable, the join inactive, and the steps that consume the join inactive by A3. In a fold it also makes every later round inactive, through the next round's entry.

### 3.3 The step judgment

$$
\Gamma;\,P;\,I;\,S \;\vdash\; \sigma \xrightarrow{\;x,\,\delta\;} \sigma'
$$

reads: under context $\Gamma$, plan $P$, invocation $I$ and basis $S$, a transition on instance $x \in \mathcal{I}(P)$ moves $\sigma$ to $\sigma'$ with charge $\delta$. There are two kinds of transition.

**Settle.** If $x$ is $\mathsf{blocked}$ and all its predecessors are final, Section 3.2 sets its state: $\mathsf{ready}$ or $\mathsf{inactive}$ for a primitive instance or entry, $\mathsf{done}(v)$ or $\mathsf{inactive}$ for a free instance. $\delta = 0$. Settle changes only $\mathit{st}(x)$: $\sigma' = (\mathit{st}[x \mapsto r], \Phi, \mathcal{R}, \mathcal{W}, c)$ (frame condition).

**Fire.** If $x$ is $\mathsf{ready}$, the rule for its operation (Section 3.4) gives an outcome $r \in \{\mathsf{done}(v), \mathsf{failed}(\phi)\}$, possibly a read dependency $d$ or an effect $w$, and a charge $\delta$ from the tariff (Section 3.6). Then

$$
\sigma' = (\mathit{st}[x \mapsto r],\; \Phi \cup \{\phi \mid r = \mathsf{failed}(\phi)\},\; \mathcal{R} \uplus d,\; \mathcal{W} \cdot w,\; c + \delta).
$$

If the rule for $x$ gives a violation instead (Section 3.4, or Section 3.6 for a charged event, primitive or entry, with no price), no transition is taken and the evaluation reports that violation (Section 4.3).

$\mathcal{W}$ is a list only for convenience. Its observable form is sorted by instance identity (Section 4), so firing order does not change the observation.

### 3.4 Operation rules

Write $\llbracket a \rrbracket$ for the value of name $a$: the value of the $\mathsf{done}$ instance it denotes, or the value it denotes directly (Section 2.4). An instance fires only when ready, so every name it consumes has a value (Section 5, invariant H). Every rule in Table 4 is a function of the instance $x$ (its identity, round vector included, and its step in $P$), $\llbracket\cdot\rrbracket$ of the names it consumes, $I$, $S$ and $\Gamma$ only (**determinism**). In Table 4, $\iota$ is the identity of the instance that fires.

| Rule | Operation | Result of firing | Plain English |
| -- | --- | ------ | --- |
| E-Const | $\mathsf{const}\,v$ | $\mathsf{done}(v)$ | A constant is its value |
| E-Arith | $\mathsf{arith}_{\oplus,\tau}(a,b)$ | $\mathsf{done}(\llbracket a\rrbracket \oplus \llbracket b\rrbracket)$ if both operands have type $\tau$ and the result is in range for $\tau$; $\mathsf{failed}(\iota,\mathsf{overflow})$ if it is out of range; $\mathsf{failed}(\iota,\mathsf{operand\_type})$ if an operand is not of type $\tau$ | Checked arithmetic: overflow is a failure |
| E-Cmp | $\mathsf{cmp}_\bowtie(a,b)$ | $\mathsf{done}(\llbracket a\rrbracket \bowtie \llbracket b\rrbracket)$ if both operands are scalars of one type, else $\mathsf{failed}(\iota,\mathsf{operand\_type})$ | Comparison, by Section 2.1 |
| E-Fail | $\mathsf{fail}\,c$ | $\mathsf{failed}(\iota,\mathsf{declared}(c))$ | A declared failure |
| E-Req | $\mathsf{require}\,a$ | $\mathsf{done}(())$ if $\llbracket a\rrbracket = \mathsf{true}$, $\mathsf{failed}(\iota,\mathsf{require})$ if $\llbracket a\rrbracket = \mathsf{false}$ | A failed guard deactivates what follows (A2) and the region's result (Table 4a) |
| E-If | head of $\mathsf{if}\,a\,R_1\,R_2$ | $\mathsf{done}(\llbracket a\rrbracket)$, selecting $R_1$ if $\llbracket a\rrbracket$ is $\mathsf{true}$ and $R_2$ if it is $\mathsf{false}$ | One branch event. The other arm is inactive (A1) |
| E-Loop | head of $\mathsf{loop}_n\,i\,R\,[\mathit{acc}\leftarrow a]$ | $\mathsf{done}(\llbracket a\rrbracket)$ for a fold, $\mathsf{done}(())$ otherwise. Round $j$ is the region instance of $R$ with $\rho \cdot j$ and $i = j$, for $0 \le j < n$ | No charge. Each round is charged by its own entry |
| E-Round | round entry $\mathrm{ent}(L, j)$ | $\mathsf{done}(())$ | One round event, charged only if the round is entered |
| E-Call | head of $\mathsf{call}\,f\,\vec a$ | $\mathsf{done}(\llbracket\vec a\rrbracket)$. The body of $f$ is the region instance with call path $\kappa \cdot \ell$, its parameters bound to $\llbracket\vec a\rrbracket$ in order | One call event. Body steps are charged separately |
| E-Read | $\mathsf{read}_\tau\,k$ | With slot $q = \llbracket k \rrbracket$: $\mathsf{done}(S(q))$ if $S(q)$ has type $\tau$, recording $\mathsf{slot}(q)$; $\mathsf{failed}(\iota,\mathsf{missing})$ if $q \notin \mathrm{dom}\,S$, recording $\mathsf{absent}(q)$; $\mathsf{failed}(\iota,\mathsf{wrong\_type})$ otherwise, recording $\mathsf{slot}(q)$ | A read is recorded even when it fails |
| E-Has | $\mathsf{has}\,k$ | $\mathsf{done}(q \in \mathrm{dom}\,S)$. Records $\mathsf{slot}(q)$ if present, $\mathsf{absent}(q)$ otherwise | Absence is a dependency |
| E-Write | $\mathsf{write}_\tau\,k\,a$ | $\mathsf{done}(())$ and stages $w = (\iota, q, \tau, \llbracket a\rrbracket)$ | Staged only; $S$ is never changed. A write is an effect, not data (owner ruling 2026-11-29, decision 1) |

_Table 4. Operation rules for primitive instances and entries. In E-Read, E-Has and E-Write, $q = \llbracket k \rrbracket$ by Section 2.8. A basis adapter reports each present slot as a tag and a value; E-Read applies only when the value has the type of its tag, and otherwise firing is the violation `AdapterMistaggedSlot` (Section 4.3), checked before the tag is compared with $\tau$ and before any dependency is recorded. A pair that agrees but whose tag is not $\tau$ is still $\mathsf{wrong\_type}$. E-Has observes presence only and does not inspect the value (ruling of 2026-12-05, ambyte-lang/ambyte#474). An entry never fails: a failure inside an arm, a round or a callee belongs to the instance that failed._

**Types at run time.** Rule 5 of Section 2.2 leaves a type unchecked when it depends on an argument. Firing the instance is then a violation (Section 4.3), not a failure, if:

- the condition of a `require` or an `if` is not a $\mathsf{Bool}$;
- the value of a $\mathsf{write}_\tau$ is not of type $\tau$;
- a name in a key expression has a $\mathsf{Unit}$ or $\mathsf{List}$ value;
- an argument of a call has a $\mathsf{Unit}$ or $\mathsf{List}$ value;
- the rendered key $\llbracket k \rrbracket$ of a `read`, `has` or `write` is not a canonical slot spelling (Section 2.8).

Arithmetic and comparison report $\mathsf{operand\_type}$ instead, as Table 4 says.

**Keys.** Section 2.8 defines $\llbracket k \rrbracket$ and when two slots are the same. E-Read, E-Has and E-Write apply only when $\llbracket k \rrbracket$ is a canonical slot; otherwise firing is a violation, whether the non-canonical text came from a literal that admission missed, an argument, or a value read from the basis.

**Capabilities.** A plan that contains a `read` or a `has` needs the read capability, and one that contains a `write` needs the write capability, wherever in the plan the step is. If $\Gamma$ lacks a needed capability, the evaluation is a violation (Section 4.3) and no transition is taken. The check does not depend on which arms would be selected.

### 3.5 Schedules and runs

A **schedule** chooses one enabled transition at each point. A **run** is a sequence $\sigma_0 \to \sigma_1 \to \cdots \to \sigma_m$ that follows a schedule. A run is **complete** when every instance is final in $\sigma_m$. For an evaluation with no violation, a run is complete exactly when it is maximal, that is, when no transition is enabled at its end, and a complete run exists (Section 5, Lemma 3).

The observation of an evaluation is the observation of a complete run. A run that stops while some instance is $\mathsf{ready}$ or $\mathsf{blocked}$ is not an execution of this semantics: a serial evaluator that returns at the first failure is incomplete (A6).

The legality of a schedule depends only on which transitions are enabled. It never mentions the observation.

### 3.6 Tariff and charge

The tariff $T$ gives each charged event a price (**C1**, **C2**). The governing text of C1 is fixed by `docs/design/ambyte-tariff-2-decision.md`:

> **C1.** The tariff is versioned. It defines the price of each charged event as a pure function of the event's primitive or entry, the declared static facts of its site, and any logical measures the tariff names for that primitive. For each measure it names, the tariff states the unit, the value on success, the value on failure, and the static bound. For a typed atom read under `ambyte-tariff/2` the measure is the number of logical payload bytes delivered, which excludes storage encoding, compression, framing and buffer capacity. For every admitted event the tariff defines a statically established upper bound on its price over all invocations and bases the plan admits. Timing, scheduling, caching and physical execution strategy cannot affect a price or a measure. `ambyte-oracle-tariff/1` names no measure, so under the first profile every price depends only on the primitive or entry and the static sizes of its operands.

A primitive that fires is charged whether it succeeds or fails, according to the tariff's rule for that event. For a typed atom read, the delivered-payload-byte measure is zero when the read fails without delivering a payload; the lookup fee still applies.

Table 5 gives the charged events (contract Table 10b).

| Event | Charged |
| --- | ------ |
| Primitive step | Once, when the instance fires, whether it succeeds or fails |
| Branch selection | Once, when the head of an `if` fires |
| Loop round | Once per active round, when its round entry fires. The loop's head charges nothing, and a loop of zero rounds charges nothing. A fold round after a round with no result is not entered and is not charged |
| Call overhead | Once, when the head of a call fires, whether or not the body then fails |
| Settle; an inactive, blocked or free instance | Never |

_Table 5. Charged events (owner ruling 2026-11-29, decision 3, for loop rounds). An entry whose own predecessors failed is inactive, and then nothing under it is charged._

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

_Table 6. Tariff `ambyte-oracle-tariff/1`. Its prices are not reconciled with any runtime. A plan that uses a primitive with no price is not admissible._

Table 6b gives the published tariff `ambyte-tariff/2` of the typed-atom profile, in tariff units, as the oracle implements it (`Tariff::ambyte_v2`). It is not a byte count and not a step of any runtime. Its twelve other prices are those of Table 6. The laws of Section 5 are stated for the first profile, and nothing here extends the L1 proof to this tariff.

| Event | Price | Static bound |
| --- | --- | --- |
| Const | 1 | 1 |
| Arith I8 | 2 | 2 |
| Arith U64 | 3 | 3 |
| Cmp | 2 | 2 |
| Fail | 1 | 1 |
| Require | 1 | 1 |
| Branch selection | 2 | 2 |
| Loop round | 1 | 1 |
| Call overhead | 4 | 4 |
| Read (slot) | 5 | 5 |
| Has | 4 | 4 |
| Write | 6 | 6 |
| Typed atom read that delivers $n$ payload bytes, declared maximum $M$ | $5 + n$ | $5 + M$ |
| Typed atom read that delivers nothing (missing, not an atom, wrong type, too large) | 5 | $5 + M$ |
| Typed atom read that is inactive | 0 | $5 + M$ |

_Table 6b. Tariff `ambyte-tariff/2`: lookup fee $a = 5$, price of a delivered payload byte $b = 1$. A typed atom read checks in order: missing ($\mathsf{missing}$, dependency $\mathsf{atom\_absent}(a)$), an attachment that is not an atom ($\mathsf{wrong\_type}$), an atom of another type ($\mathsf{wrong\_type}$), an atom of the right type longer than $M$ ($\mathsf{too\_large}$); the last three record $\mathsf{atom}(a)$. None delivers a payload, and later sites that depend on the read are inactive. An adapter that delivers more than $M$ bytes has broken its port contract: that is a violation, not a failure._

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

$\mathrm{enc}$ is the byte encoding of Appendix A, version $V_{\text{obs}} = 0$, and $H$ is SHA-256. Appendix A is normative and gives test vectors; the oracle's encoder is one implementation of it. Version 0 assumes that the charge, every sequence and string length, every site and every round index fit in a `u64`. A charge above $2^{64}-1$ is a meter violation (Section 4.3). A string, sequence, site or round index above that bound has no version-0 encoding; whether one occurs does not depend on the schedule (Section 5, Corollary 1). The digest binds the observation **only**. It does not identify the plan, invocation or basis. Contextual evaluation evidence binds this digest to $P$, $I$, $S$ and the pinned versions. That evidence is a host obligation (Section 6.4), not part of $\mathrm{Obs}$.

### 4.3 Violations

A violation is not an outcome. It means the semantics' assumptions were broken, so it replaces the observation and is reported alone, with no proposal and no reads:

- **F5** $C > U$ on a complete run: the admitted bound was wrong. It reports $C$ and $U$.
- The charge does not fit the evaluator's meter. In the model $c \in \mathbb{N}$ cannot overflow; an evaluator with a bounded meter reports this violation exactly when $C$ exceeds the meter. For $V_{\text{obs}} = 0$ the meter ceiling is at most $2^{64}-1$, so every charge it accepts can be encoded (Section 4.2).
- $\Gamma$ lacks a capability the plan needs (Section 3.4).
- The basis given to the evaluator is not the one the invocation names: $b_I \ne \mathit{id}_S$.
- An instance that cannot fire reached evaluation: the plan is not well formed, a charged event (primitive or entry) has no price, or a value has the wrong type for a `require`, `if`, `write`, key expression or call argument, or a rendered key is not a canonical slot (Section 3.4). Admission should have refused it.

Every violation other than F5 reports a charge of 0. The charge reached when a run stops part-way depends on the schedule and is never reported.

**Violation-freedom without schedules.** Whether an instance cannot fire is defined without runs. Let $F^*$ map each $x \in \mathcal{I}(P)$ to $\mathsf{done}(v)$, $\mathsf{failed}(\phi)$, $\mathsf{inactive}$ or $\mathsf{violation}$, by well-founded recursion on $\prec$ (Lemma 1):

- if some $y \in \mathrm{pred}(x)$ has $F^*(y) = \mathsf{violation}$, then $F^*(x) = \mathsf{violation}$;
- otherwise Section 3.2, applied to $F^*(y)$ for the predecessors $y$, to the values of the instances $y \prec x$ that $x$ consumes, to $I$ and to the round vector of $x$ (with $()$ for a region with no result name), decides whether $x$ is $\mathsf{inactive}$, or, for a free instance, $\mathsf{done}(v)$;
- otherwise $x$ is a primitive instance or entry that would be ready, and $F^*(x)$ is the outcome Section 3.4 gives it from those values, $I$, $S$ and $\Gamma$; it is $\mathsf{violation}$ in the cases above, and also when it is a charged event with no price (Section 3.6).

$F^*$ is well defined. By well-founded induction on $\prec$ (finite, Lemma 1): whenever $F^*(u) = \mathsf{done}(\cdot)$ for an entry $u$, the loop head is $\mathsf{done}$ if $u = \mathrm{ent}(L, j)$, and the entry of every enclosing region instance $R' \ne R_0$, with every enclosing call head and fold head, is $\mathsf{done}$ and $\prec u$. Inductive step: if $F^*(u) = \mathsf{done}(\cdot)$, bullet 1 ruled out a violation among $\mathrm{pred}(u)$ and bullet 2 ruled out $\mathsf{inactive}$, and entries never fail, so $F^*$ of the loop head (for $u = \mathrm{ent}(L, j)$) or of $\mathrm{entry}(R)$ (for a head in $R \ne R_0$) is $\mathsf{done}(\cdot)$, and the hypothesis applies to that predecessor $\prec u$. For $\mathrm{res}(R)$ of a callee body, the call head read is $\mathrm{entry}(R)$ itself. So when $x$ passes the second bullet as ready, or is $\mathrm{res}(R)$ with $F^*(\mathrm{entry}(R)) = \mathsf{done}$, every parameter or round-0 accumulator it reads is the payload of a $\mathsf{done}$ head $y \prec x$.

The evaluation **has a firing violation** when $F^*(x) = \mathsf{violation}$ for some $x$. That depends only on $P$, $\Gamma$, $I$ and $S$, not on the schedule. The capability and basis checks come before any transition, so they do not depend on it either. F5, the meter and the `u64` bounds of Section 4.2 are not premises of L1: they compare quantities that L1 fixes, and so they are decided in Corollary 1, which is proved after it (Section 5). When several instances cannot fire, an evaluator names the violation of the **least root**: among the instances $x$ with $F^*(x) = \mathsf{violation}$ none of whose predecessors is a violation, the one of least identity in the order of F2, and the violation Section 3.4 gives it. An instance that awaits a violated instance, through an input, a guard or a region result, is violated itself; it is neither inactive nor a second root. The set of roots depends only on $P$, $\Gamma$, $I$ and $S$, so the named violation and its kind do not depend on the schedule. An evaluator therefore keeps firing the other ready instances after a root, and a charge that leaves the meter on the way does not stop it: a root takes precedence over the meter violation and over F5, which apply as before when there is no root. A basis adapter that breaks its port contract at a read (`AdapterExceededBound`, `AdapterMistaggedSlot`) is a root at that read, given an adapter whose replies are stable (ruling of 2026-12-05, ambyte-lang/ambyte#474). Appendix A defines no encoding for a violation, so the digest of a violation is not comparable between implementations.

### 4.4 Three layers of unsuccessful result

| Layer | Source | Effect |
| --- | --- | --- |
| Language | Rules F1 to F3 | Part of $\mathrm{Obs}$ |
| Host | Stale basis, key conflict, reads or writes outside the keys, duplicate target, capacity (Section 6) | A host outcome; $\mathrm{Obs}$ is unchanged |
| Infrastructure | Crash, timeout, exhaustion | The attempt is void. A partial $\Phi$ is never reported as authoritative |

_Table 7. The three layers. They are never merged. A violation belongs to none of them: it aborts the tick's settlement, and the host refuses the violating intent terminally as `RefusedViolation`, never as a language failure (Section 6.2; Echo design decision O10, owner 2026-11-29, which replaces decision 5's per-candidate refusal)._

## 5. Laws and proof obligations

Each law below is a separate obligation. One does not imply another.

### L1. Schedule invariance

For a well-formed plan $P$ and fixed $\Gamma$, $I$ and $S$ such that $\Gamma$ grants every capability $P$ needs, $b_I = \mathit{id}_S$, and $F^*(x) \ne \mathsf{violation}$ for every $x \in \mathcal{I}(P)$ (Section 4.3): $\mathrm{Complete}(P,\Gamma,I,S)$ is not empty, and

$$
\forall\, s_1, s_2 \in \mathrm{Complete}(P,\Gamma,I,S):\quad (\mathit{outcome}, \mathit{proposal}, \mathit{reads}, C)(\mathrm{Run}_{s_1}) = (\mathit{outcome}, \mathit{proposal}, \mathit{reads}, C)(\mathrm{Run}_{s_2}).
$$

The hypothesis does not mention F5, the meter or the encoding bounds. Corollary 1 decides them from the fixed four-tuple and then extends the equality to the whole observation $\mathrm{Obs}$, digest included.

The proof has five lemmas and an invariant. It was written for this edition and reviewed independently four times (reviewer Neon, 2026-11-29). It was repaired after each of the first three reviews, and the fourth approved it at commit `00237197`. It has not been mechanised. Throughout, "run" means a finite sequence of transitions from $\sigma_0$, complete or not. A round entry $\mathrm{ent}(L, j)$ **belongs to** the region instance that holds the step of $L$, like $L$'s head and join (Section 2.4).

**Lemma 1 (order).** $\prec$ is a strict partial order on $\mathcal{I}(P)$.

_Proof._ Define a sequence $\mathrm{DFS}(R)$ for each region instance $R$, recursively: for each step of $R$ in source order, list its primitive instance, or, for a structured step, its head, then

- for an `if`: $\mathrm{DFS}(R_1)$ then $\mathrm{DFS}(R_2)$;
- for a loop of $n$ rounds: for $j = 0, \ldots, n-1$, the round entry $\mathrm{ent}(L, j)$ then $\mathrm{DFS}$ of round $j$;
- for a call: $\mathrm{DFS}$ of the callee body;

then its join; and end with $\mathrm{res}(R)$. Take $\mathrm{DFS}(R_0)$. The recursion terminates, because loop counts are static and the call graph is acyclic (rule 2 of Section 2.2), and it lists every instance of $\mathcal{I}(P)$ exactly once, $\mathrm{res}(R_0)$ last. So its order $<$ is a strict total order on $\mathcal{I}(P)$.

Every $y \in \mathrm{pred}(x)$ has $y < x$:

- A data predecessor of a step instance is the instance of a binding in scope (rule 1 and the scope rule of Section 2.2): an earlier step of the same region instance, or a step of an enclosing region instance that comes before the structured step enclosing $x$. For a structured step the binding denotes its join, which ends that step's listing. Both cases are listed before $x$. If the name is the accumulator of an enclosing fold in round $j > 0$, the predecessor is the result of round $j-1$, which is listed before $\mathrm{ent}(L, j)$ and so before everything in round $j$, at any depth.
- A control predecessor is an earlier `require` of the same region instance, or $\mathrm{entry}(R)$, which is listed before $\mathrm{DFS}(R)$ (the owner's head for an arm or callee body, the round entry for a round).
- An effect predecessor is a write bound earlier in scope, by rule 1 and the scope rule, and is a write by rule 4; it is listed before $x$ as above.
- The predecessors of $\mathrm{ent}(L, j)$ are the head of $L$ and, if $L$ is a fold and $j > 0$, the result of round $j-1$, both listed before it.
- The predecessors of $\mathrm{res}(R)$ are the `require` instances of $R$ and, if $R \ne R_0$, $\mathrm{entry}(R)$, listed before $\mathrm{DFS}(R)$ ends, and the instance its result name denotes, which is in $R$ or earlier in scope as for data.
- A join comes after its head and after the results of all its region instances.

The order $<$ is transitive and contains $\mathrm{pred}$, so it contains the transitive closure $\prec$. Since $<$ is irreflexive, so is $\prec$, and $\prec$ is transitive by definition. $\square$

**Lemma 2 (bounded).** A final state never changes. Each instance takes at most one Settle and at most one Fire, so a run has at most $2\,|\mathcal{I}(P)|$ transitions. A transition on $x$ changes no other instance's state.

_Proof._ Settle applies only to a $\mathsf{blocked}$ instance and Fire only to a $\mathsf{ready}$ one, and neither produces $\mathsf{blocked}$. Fire produces a final state. Both change only $\mathit{st}(x)$ among the states (Section 3.3). $\square$

**Invariant H.** In every configuration reached by a run:

1. if $\mathit{st}(x) \ne \mathsf{blocked}$, every $y \prec x$ is final;
2. if $x$ is $\mathsf{ready}$, or is an entry that is $\mathsf{done}$, then:
   - (a) if $x = \mathrm{ent}(L, j)$, the head of $L$ is $\mathsf{done}$ and $\prec x$;
   - (b) for the region instance $R$ that $x$ belongs to, and every region instance $R' \ne R_0$ enclosing or equal to $R$, $\mathrm{entry}(R')$ is $\mathsf{done}$ and $\mathrm{entry}(R') \prec x$; and if $R'$ is a round of a loop $L'$, the head of $L'$ is $\mathsf{done}$ and $\prec x$;
   - (c) every name $x$ consumes denotes a $\mathsf{done}$ instance $y \prec x$, or a value from $I$, from the round vector of $x$, or from the payload of a $\mathsf{done}$ call head or fold head $y \prec x$.

_Proof._ By induction on the length of the run. In $\sigma_0$ every instance is $\mathsf{blocked}$, so both parts hold. Suppose they hold before a transition on $x$. By Lemma 2 the transition changes only $\mathit{st}(x)$, and every instance named in a conclusion of part 1 or 2 for another instance $x' \ne x$ is final and stays final, so both parts still hold for every $x' \ne x$. It remains to check $x$.

- **Fire on $x$.** $x$ was $\mathsf{ready}$, so both parts held for it; its new state is final and the states below it do not change, so both still hold.
- **Settle on $x$, part 1.** Settle requires every $y \in \mathrm{pred}(x)$ final. Each such $y$ is not $\mathsf{blocked}$, so by part 1 for $y$ every $z \prec y$ is final. Hence every instance $\prec x$ is final.
- **Settle making a primitive instance or head $x$ ready, in region instance $R$.** If $R = R_0$, clause b is vacuous. Otherwise $\mathrm{entry}(R) \in \mathrm{C}(x)$ is final, and since A3 did not apply it is not $\mathsf{inactive}$; entries never fail, so it is $\mathsf{done}$. It is an entry that is $\mathsf{done}$, so part 2 for it gives clause b for every region instance enclosing $R$, with each entry and loop head $\prec \mathrm{entry}(R) \prec x$. If $R$ is a round of $L'$, the head of $L'$ is $\mathsf{done}$ and $\prec \mathrm{entry}(R) \prec x$ by clause a for $\mathrm{entry}(R)$. Clause c: each data predecessor is final and, since A3 did not apply, $\mathsf{done}$. A parameter of the enclosing call is the payload of the call head, which is $\mathrm{entry}(R')$ for the callee body $R'$; a round-0 accumulator of an enclosing fold $L'$ is the payload of the head of $L'$. Both are $\mathsf{done}$ and $\prec x$ by clause b. A plan parameter comes from $I$ and a loop index from the round vector.
- **Settle making $x = \mathrm{ent}(L, j)$ ready.** The head of $L$ is in $\mathrm{pred}(x)$ and final; by the round-entry rule of Section 3.2 it is not $\mathsf{inactive}$, and heads never fail, so it is $\mathsf{done}$ (clause a). Part 2 for that head, which is $\mathsf{done}$, gives clause b for the region instance $R$ the head and $x$ belong to, through the head $\prec x$. A round entry consumes no names, so clause c is vacuous.
- **Settle making $x$ inactive or, for a free instance, done.** Part 2 does not apply to a free instance or to an inactive one. $\square$

**Lemma 4 (determinacy).** Let $F = F^*$ (Section 4.3). For a primitive instance or entry $x$ with $F(x)$ not $\mathsf{inactive}$, let $K(x)$ be the failure, read dependency, effect and charge that Section 3.4 and the tariff $T$ of Section 3.6 give it. In every run:

1. an instance $x$ that is final is in state $F(x)$;
2. if $x$ is $\mathsf{ready}$, Fire is enabled on $x$ and gives state $F(x)$ and contribution $K(x)$; so if $x$ fires, its transition contributes exactly $K(x)$.

$F$ and $K$ are fixed by $P$, $\Gamma$ (including $T$), $I$ and $S$, for each $x \in \mathcal{I}(P)$.

_Proof._ By well-founded induction on $\prec$, which is well-founded because $\mathcal{I}(P)$ is finite (Section 2.4) and $\prec$ is a strict partial order (Lemma 1). Assume the claim for every $y \prec x$. $x$ leaves $\mathsf{blocked}$ only by Settle, which requires every $y \in \mathrm{pred}(x)$ final; by Lemma 2 they stay final, and by the hypothesis each is in state $F(y)$. Settle then decides the new state:

- **Primitive instance or entry.** Section 3.2 decides $\mathsf{ready}$ or $\mathsf{inactive}$ from the states of $\mathrm{pred}(x)$ and the position of $x$ in $P$ only. These are the same in every run, and the result agrees with $F(x)$ when $F(x)$ is $\mathsf{inactive}$.
- **Join.** Each row of Table 4a reads only the states and values of $\mathrm{pred}(x)$: the head and the region results, and for a fold with $n = 0$ the head's payload $v_0$.
- **$\mathrm{res}(R)$.** If $R \ne R_0$ and $\mathrm{entry}(R)$ is not $\mathsf{done}$, or $R$ is an arm the owner did not select, Table 4a gives $\mathsf{inactive}$ without reading the result name. Otherwise it reads the `require` states of $R$ and the result name. That name denotes an instance in $\mathrm{pred}(x)$; or a plan parameter (from $I$) or loop index (from the round vector of $x$); or a function parameter or round-0 accumulator, which can occur only in $R \ne R_0$. Or $R$ has no result name, giving $()$. In the parameter or accumulator case $\mathrm{entry}(R)$ is a $\mathsf{done}$ entry, and the call head or fold head $y$ whose payload is read is $\mathsf{done}$ and $y \prec x$: if $R$ is the callee body of $y$, then $y = \mathrm{entry}(R) \in \mathrm{pred}(x)$; if $R$ is round 0 of fold $y$, then $\mathrm{entry}(R) = \mathrm{ent}(y, 0)$ and Invariant H clause 2(a) gives $y$ $\mathsf{done}$ and $y \prec \mathrm{entry}(R) \prec x$; otherwise $R$ lies strictly inside the callee body or round 0 of $y$, which encloses the region $\mathrm{entry}(R)$ belongs to, so clause 2(b) applied to $\mathrm{entry}(R)$ gives $y$ $\mathsf{done}$ and $y \prec \mathrm{entry}(R) \prec x$. In each case $y$ is final and $y \prec x$, so it is in state $F(y)$ by the hypothesis.

In each case the settled state is the same in every run, and equals $F(x)$ whenever it is final (free instances, or $\mathsf{inactive}$ primitive instances and entries). Otherwise $x$ is a primitive instance or entry that settles $\mathsf{ready}$, the only way an instance reaches $\mathsf{ready}$, so bullet 2 of $F^*$ does not return $\mathsf{inactive}$, $F(x)$ is given by bullet 3 of Section 4.3, and $K(x)$ is defined; $x$ becomes final only by Fire. At any configuration where $x$ is $\mathsf{ready}$, Invariant H part 2 gives that the values $x$ consumes come from $\mathsf{done}$ instances $y \prec x$, whose states are $F(y)$, or from $I$ or the round vector. Section 3.4 makes the outcome, read and effect a function of those values, $x$, $I$, $S$ and $\Gamma$, and Section 3.6 makes the charge a function of the primitive or entry, the static sizes of its operands and the tariff $T$ in $\Gamma$. Since $F(x) \ne \mathsf{violation}$, the rule gives $\mathsf{done}(v)$ or $\mathsf{failed}(\phi)$, so Fire is enabled, its state is $F(x)$ and its contribution is $K(x)$. $\square$

**Lemma 3 (progress).** In every configuration reached by a run in which some instance is not final, some transition is enabled. So a run is complete if and only if it is maximal, and a complete run exists.

_Proof._ $\mathcal{I}(P)$ is finite (Section 2.4) and $\prec$ is a strict partial order (Lemma 1), so the set of instances that are not final has a $\prec$-minimal element $x$. Every predecessor of $x$ is final. If $x$ is $\mathsf{blocked}$, Settle is enabled on it. If $x$ is $\mathsf{ready}$, Fire is enabled on it by Lemma 4, clause 2. (Only primitive instances and entries are ever $\mathsf{ready}$: $\sigma_0$ makes every instance $\mathsf{blocked}$, Settle never makes a free instance $\mathsf{ready}$, and Fire never produces $\mathsf{ready}$; Table 3.) Conversely, in a complete run no instance is $\mathsf{blocked}$ or $\mathsf{ready}$, so neither Settle nor Fire is enabled, and the run is maximal. By Lemma 2 every run has at most $2\,|\mathcal{I}(P)|$ transitions, so extending a run one enabled transition at a time ends in a maximal run, which is complete. $\square$

**Lemma 5 (result).** In a complete run with $\Phi = \emptyset$, $\mathrm{res}(R_0)$ is $\mathsf{done}$.

_Proof._ Call a region instance **alive** by recursion along the tree of region instances: $R_0$ is alive; a region instance $R \ne R_0$ is alive if the region instance that holds its owner is alive, $F(\mathrm{entry}(R))$ is $\mathsf{done}$, and, if $R$ is an arm, the owner's head selected $R$. The instances of a region instance $R$ are the instances of its steps (primitive instances, heads, joins and round entries) and $\mathrm{res}(R)$.

We show, by induction along the order of Lemma 1, that every instance of an alive region instance is $\mathsf{done}$. Let $x$ be one, in alive $R$, and assume the claim for the instances before it. Every final state is $F$ (Lemma 4), $\Phi = \emptyset$ means no instance is $\mathsf{failed}$, and every instance is final.

- A `require`, data or effect predecessor of $x$ is an instance of $R$ or of an alive region instance enclosing it, listed before $x$, so it is $\mathsf{done}$. When it is the result of round $j-1$ of an enclosing fold $L$ whose round $j$ is alive, the region instance holding $L$ is alive, and round $j-1$ is alive too: $\mathrm{ent}(L, j)$ is $\mathsf{done}$, so its predecessor $\mathrm{res}(\text{round } j-1)$ is $\mathsf{done}$, and by Table 4a so is $\mathrm{ent}(L, j-1)$.
- If $R \ne R_0$, $\mathrm{entry}(R)$ is $\mathsf{done}$, and, if $R$ is an arm, selected $R$, because $R$ is alive.
- So for a primitive instance or head, no rule of A1 to A3 applies; $x$ became $\mathsf{ready}$, and since the run is complete it fired. It did not fail, because $\Phi$ only grows and is empty at the end. So $x$ is $\mathsf{done}$.
- For a round entry $\mathrm{ent}(L, j)$: the head of $L$ is an instance of $R$ listed before it, so $\mathsf{done}$; for a fold and $j > 0$, round $j-1$ is alive by the induction (its entry is listed earlier and is $\mathsf{done}$), so its result is $\mathsf{done}$. The entry fires and never fails, so it is $\mathsf{done}$.

For a free instance $x$, each row of Table 4a:

- $\mathrm{res}(R)$: if $R \ne R_0$, $\mathrm{entry}(R)$ is $\mathsf{done}$ and, if $R$ is an arm, selected $R$; every `require` of $R$ is $\mathsf{done}$; the result name denotes an instance of $R$ or of an enclosing alive region instance, which is $\mathsf{done}$, or the result of the previous round of an enclosing fold, which is $\mathsf{done}$ as above, or a value (a parameter, a loop index, a round-0 accumulator) given by $I$, the round vector or a $\mathsf{done}$ entry; with no result name, $v = ()$.
- Join of an `if`: the head is $\mathsf{done}$ and the arm it selected is alive, so its result is $\mathsf{done}$.
- Join of a loop without a fold: the head is $\mathsf{done}$; each round entry is $\mathsf{done}$ by the case above, so each round is alive and its result is $\mathsf{done}$.
- Join of a fold: the head is $\mathsf{done}(v_0)$. For $n = 0$ the value is $v_0$. For $n > 0$, each round is alive in turn, by the round-entry case, so the result of round $n-1$ is $\mathsf{done}$.
- Join of a call: the head is $\mathsf{done}$, so the callee body is alive and its result is $\mathsf{done}$.

$R_0$ is alive, so $\mathrm{res}(R_0)$ is $\mathsf{done}$. $\square$

**Theorem (L1).** Under the hypothesis of L1, a complete run exists, and all complete runs end with the same $(\mathit{outcome}, \mathit{proposal}, \mathit{reads}, C)$.

_Proof._ A complete run exists by Lemma 3. Take a complete run ending in $(\mathit{st}, \Phi, \mathcal{R}, \mathcal{W}, c)$. By Lemma 4, $\mathit{st} = F$. In $\sigma_0$ every instance is $\mathsf{blocked}$ and the accumulators are empty and zero (Section 3.1). Settle changes only $\mathit{st}(x)$ (Section 3.3). Fire applies only to a $\mathsf{ready}$ instance, and only primitive instances and entries are ever $\mathsf{ready}$ ($\sigma_0$ makes every instance $\mathsf{blocked}$, Settle never makes a free instance $\mathsf{ready}$, and Fire never produces $\mathsf{ready}$; Sections 3.1 to 3.3), each firing at most once (Lemma 2). A primitive instance or entry with $F(x)$ $\mathsf{done}$ or $\mathsf{failed}$ reached that state only by Fire, since Settle gives it only $\mathsf{ready}$ or $\mathsf{inactive}$, so it fired exactly once. Conversely, one with $F(x) = \mathsf{inactive}$ did not fire: Fire produces only $\mathsf{done}$ or $\mathsf{failed}$, and a final state never changes (Lemma 2). So the set of fired instances is $\mathit{Fired} = \{x \mid x \text{ a primitive instance or entry},\; F(x) \text{ is done or failed}\}$, the same in every complete run, and each contributes $K(x)$ once (Lemma 4). Hence:

- $c$ is the sum of the charges in $K$ over $\mathit{Fired}$, and addition is commutative and associative;
- $\Phi$ is the set of the failures in $K$. Only primitive instances fail, each at most once, and distinct primitive instances have distinct identities (rule 3 of Section 2.2, with the call path and round vector), so $\Phi$ has distinct identities and sorts uniquely in the total order of Section 2.6;
- $\mathcal{R}$ is the multiset union of the reads, which does not depend on order; $\mathit{reads}$ is its set of distinct elements in the total order of Section 4.1, so it is unique;
- $\mathcal{W}$ is some ordering of the effects. Only primitive write instances stage effects, each at most one, with distinct identities, so sorting by identity gives one proposal.

The outcome is fixed by $\Phi$ and, when $\Phi$ is empty, by $F(\mathrm{res}(R_0))$, which is $\mathsf{done}(v)$ by Lemma 5. $\square$

**Corollary 1 (F5, the meter, the encoding and the digest).** Under the hypothesis of L1, each of the following is decided by the four-tuple the Theorem fixes, and so does not depend on the schedule:

1. whether $C > U$ (F5);
2. whether $C$ exceeds the evaluator's meter, whose ceiling for $V_{\text{obs}} = 0$ is at most $2^{64}-1$ (Section 4.3);
3. whether the four-tuple fits the bounds of $V_{\text{obs}} = 0$ (Section 4.2): $C$, every string and sequence length, every site, and every round index fit in a `u64`.

When none of the violations in items 1 and 2 applies and item 3 holds, $\mathrm{enc}$ of Appendix A is defined on the four-tuple and gives the same bytes in every complete run, so the digest is the same, and $\mathrm{Obs}(\mathrm{Run}_{s_1}) = \mathrm{Obs}(\mathrm{Run}_{s_2})$ for all complete runs.

_Proof._ The four-tuple is the same in every complete run (Theorem). $U$, the meter ceiling and the bounds are fixed by $\Gamma$, the implementation and $V_{\text{obs}}$, so each test gives the same answer in every complete run. When item 3 holds, every integer that Appendix A encodes as a `u64` fits, so $\mathrm{enc}$ is a function of the four-tuple, and $H$ is a function of its bytes. $\square$

If instead $F^*(x) = \mathsf{violation}$ for some $x$, take such an $x$ that is $\prec$-minimal. By minimality bullet 1 of $F^*$ did not apply, and bullet 2 never gives a violation, so bullet 3 did: $x$ is a primitive instance or entry that settles $\mathsf{ready}$. No instance below it violates, so the argument of Lemma 4 applies to every $y \prec x$. Then no complete run exists: a complete run would have to make $x$ final, but $x$ can become final only by Fire, which gives the violation. And every maximal run (one with no enabled transition) reaches the violation: if some $y \prec x$ were not final, a $\prec$-minimal such $y^*$ has $F^*(y^*) \ne \mathsf{violation}$, so Settle or Fire would be enabled on $y^*$, against maximality. So every $y \prec x$ is final, $x$ settles $\mathsf{ready}$, and its Fire gives the violation. This is a statement about runs of the transition system. An evaluator that stops at the first violation it meets has not produced a maximal run, since other transitions may still be enabled; it witnesses correctly that no complete run exists, because every maximal extension of its run ends in a violation.

Lemma 3 is stated after Lemma 4 because its proof uses Lemma 4; Lemma 4 does not use Lemma 3.

Three remarks. Completeness is not an extra assumption about the semantics: by Lemma 3 it is what "maximal" means, and what it excludes is an evaluator that stops early. The proof uses no commutation of adjacent transitions; it needs only that each instance's final state and contribution are fixed (Lemma 4) and that the accumulators are commutative. And equality of observations is **not** part of the definition of a legal schedule.

### L2. Cost soundness

The required inequality is $C_{\text{semantic}}\le U_{\text{compiler}}\le B_{\text{delegated}}$. The abstract calculator uses the structural recurrence below, with fixed nonnegative tariff prices:

$$
\begin{aligned}
U(R)&=\sum_{s\in R} U(s),\\
U(\mathsf{primitive})&=T(\mathsf{primitive}),\\
U(\mathsf{if}\,a\,R_1\,R_2)&=T(\mathsf{branch})+\max(U(R_1),U(R_2)),\\
U(\mathsf{loop}_n\,R)&=n\,(T(\mathsf{round})+U(R)),\\
U(\mathsf{call}\,f)&=T(\mathsf{call})+U(\mathit{body}_f).
\end{aligned}
$$

For a tariff with a measure, $U(\mathsf{primitive})$ is the tariff's static bound for that site, which is $5 + M$ for a typed atom read under `ambyte-tariff/2`.

Inactive work costs zero; a selected branch costs at most the maximum arm bound; a loop charges at most its declared rounds, one round event for each round entry that fires and nothing for a round that is not entered or for the loop's head; joins are free. Structural induction therefore gives cost domination under the rules of Section 3. It does **not** require the selected arm's events to be a sub-multiset of the more expensive arm's events: a cheaper arm can contain different primitives. The finite instance set containing both alternatives supplies the event-count bound for termination; the max recurrence supplies the tighter numeric cost bound.

The arithmetic for $U$ must reject overflow and missing prices. The real compiler, lowerer and verifier must agree on the bound and prove their translation preserves these charged events (**C5**); W9 still owes that connection. The oracle's admission helper does not accept or check the delegated budget $B$.

### L3. Conflict-key soundness

For operations $A$ and $B$ with keys $K_A, K_B$, reads $R_A, R_B$ and writes $W_A, W_B$ of mutable state:

$$
\neg\,\mathrm{Overlap}(K_A, K_B) \;\Longrightarrow\; W_A \cap (R_B \cup W_B) = \emptyset \;\wedge\; W_B \cap R_A = \emptyset
$$

Here a key $k$ **covers** a slot $q$ when the components of $k$ are a prefix of the components of $q$; two keys overlap when either covers the other (contract ruling #14); and $\mathrm{Overlap}(K_A, K_B)$ holds when some key of $K_A$ overlaps some key of $K_B$. The reads include absence dependencies. The compiler's obligation is that every slot in $R_A \cup W_A$ is covered by some key in $K_A$, for every basis and invocation, and likewise for $B$.

The host now checks coverage too (Section 6.2, rule Coverage; owner ruling 2026-11-29, decision 4). It refuses, terminally, a proposal whose reads or writes include a slot that none of its keys covers. So L3 no longer rests on the compiler alone: every proposal that settles satisfies coverage for the run that produced it, and a compiler that breaks coverage produces refusals, not lost updates. The compiler's obligation remains, because a refusal is still a failed operation.

L3 follows from that coverage. Let $q \in W_A \cap (R_B \cup W_B)$. Coverage gives $k_A \in K_A$ and $k_B \in K_B$ whose components are both prefixes of the components of $q$. Two prefixes of one sequence are comparable: the shorter is a prefix of the longer. So $k_A$ and $k_B$ overlap, against the hypothesis. The case $W_B \cap R_A$ is the same.

The proof needs component prefixes and not string prefixes: `buffer/1` is a string prefix of `buffer/10`, and those keys must not overlap. It needs overlap in both directions: `buf` and `buf/head` conflict whichever arrives first.

### L4. Atomic host refinement

Settling the selected proposals of one tick produces exactly one successor $S' = S \oplus \bigcup_{A \in \mathit{sel}} \mathit{proposal}_A$. A tick that is refused or interrupted leaves $S$ unchanged. This is a host property. L1 does not imply it.

The union is well defined when no two effects of the selected proposals target one slot. D8 gives that within a proposal. Between proposals it follows from D3 and from coverage, which the host checks before settling (rule Coverage of Section 6.2).

Every commit is receipt-bearing and advances the parent, including a tick whose committed proposals have no effects: then $S'$ has the same state as $S$ but a new identity, and an intent that still names $S$ is stale (Echo design decision O11, owner 2026-11-29). Only a commit advances the parent: a tick with no candidates, a tick whose candidates are all deferred or void, and an aborted settlement leave it unchanged. Parent identities never wrap or saturate; at the last identity no commit is possible, so the settlement is aborted and its candidates stay pending. Capacity is counted in effect occurrences, and a candidate that does not fit is skipped while later candidates that fit still commit (Echo design decisions O5 and O14).

## 6. The host boundary

### 6.1 The evaluator's contract

One admitted plan runs against one fixed $(\Gamma, I, S)$ and produces one $\mathrm{Obs}$, or one violation.

### 6.2 The host's contract (first profile)

A tick takes a frozen candidate set $Q = \langle q_1, \ldots, q_n\rangle$, in ingress order, and one parent $S$.

| Rule | Statement | Scope |
| -- | -------- | -- |
| D1 | $Q$ and $S$ are frozen before any candidate is evaluated. An intent that arrives later belongs to a later tick | General |
| Sequence | The candidates of $Q$ carry distinct sequence numbers, including a candidate whose sequence is already terminal. A host refuses a batch that repeats one before selection: nothing is evaluated and no status changes. In a valid batch, a candidate whose sequence is already terminal is skipped with no evaluation and no new decision. A host precondition, not a language rule (ruling of 2026-12-05, ambyte-lang/ambyte#474) | General |
| D6 (N1) | Every candidate that is evaluated in the tick is evaluated against $S$. The selected proposals compose into one $S'$. Selecting one candidate never makes another stale within the tick. Staleness begins only when the parent advances | General |
| D2, D7 (N2) | Candidates are considered in ingress order. For each, the stale check comes first: a basis other than $S$ gives a terminal stale refusal, before keys or capacity are considered | Exact basis: first profile |
| D3 | A fresh candidate is selected if its keys overlap no key already held in this tick, and it then holds its keys for the rest of the tick whatever its evaluation gives. Otherwise it is deferred. Only selected candidates are evaluated | General |
| Violation | If any selected candidate's evaluation reports a violation (Section 4.3), the tick's settlement is aborted: nothing settles, no outcome is recorded, and the parent does not advance. Dispositions, by the candidate's position (Echo design decision O10, owner 2026-11-29, superseding decision 5; see [the decision record](./design/echo-one-admission-path-decisions.md)): every candidate whose evaluation reports a violation is refused terminally as `RefusedViolation`, whatever the order evaluations finish in; every other evaluated candidate, with a value or a language failure, is `Aborted`: pending, its complete observation kept, and decided again in a later tick, so an aborted language failure is not yet terminal; a candidate refused stale, deferred on keys, or void keeps that disposition and has no observation; an intent already terminal before the tick is not reconsidered. A violation is never a language failure | General |
| Outcome | A selected candidate whose outcome is failures is terminal, and its proposal is never settled | General |
| Coverage | A proposal whose reads, present or absent, or writes include a slot that none of its keys covers (L3) is refused terminally, `RefusedOutsideKeys`, before capacity (owner ruling 2026-11-29, decision 4) | General |
| D8 (N3) | A proposal with two effects on one target is refused terminally, before capacity. Two different proposals that touch one target are a key conflict, which D3 handles | General |
| D4 | Tick capacity is allocated in ingress order, after every evaluation has finished, never in completion order. A candidate that does not fit is deferred | General |
| W1 to W3 | An intent is pending or terminal. A terminal refusal never becomes a success later. Resubmitting creates a new intent against a new basis, and it inherits no evidence | General |

_Table 8. Host rules, in the order the host applies them. "First profile" marks a rule that a later profile may replace._

After every selected evaluation has finished, the host settles each candidate in ingress order, checking in this order: a violation, a language failure, a read or write outside the keys, a duplicate target (D8), then capacity (D4). Every refusal before capacity is terminal. The oracle's harness (`settle` in `crates/ambyte-oracle/src/harness.rs`) applies this order.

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

Every name in the Evidence column is a test in `crates/ambyte-oracle/src/tests/`. The records were written against the oracle's tests. When this sentence was written, `cargo test -p ambyte-oracle` reported 151 passed; that count is a historical note, not a claim about the revision that contains this file. A test is a witness for the concrete case it names, not universal conformance; where a row's evidence is narrower than its rule, the row says so after "Limit".

| Rule | Status | Evidence |
| -- | -- | ------ |
| A1 | Adopted, tested | `w4_unselected_arm_is_inactive`, `a1_then_arm_runs_when_the_condition_is_true`. Limit: no general branch proof |
| A2 | Adopted, tested | `w3_failed_guard_stops_the_read`, `w3_passing_guard_reads_the_element`, `a2_inactive_guard_deactivates_what_follows` |
| A3 | Adopted, tested | Data: `listing2_left_grouped_sum_overflows`. Effect: `a3_effect_after_an_inactive_write_is_inactive`. Owner: `call_with_a_failed_argument_runs_no_callee_step` |
| A4 (strict) | Adopted 2026-11-27, tested | `w2_strict_unused_failure_fails`; mutant `demand_driven_evaluation_is_detected`. Limit: one finite witness and one named mutant |
| A5, A6 | Adopted, tested | `w1_both_failures_in_source_order`; mutant `cancelling_siblings_after_a_failure_is_detected`. Limit: no physical liveness guarantee |
| Region result (Table 4a) | Proposed 2026-11-29, tested | `failed_guard_makes_the_region_result_unavailable`, `failed_guard_in_a_round_stops_the_accumulator`. Owner's entry before the result (Neon P0): `callee_returning_its_parameter_waits_for_the_call` |
| E-Write returns $()$ | Adopted 2026-11-29 (decision 1), tested | `duplicate_effects_are_preserved_in_the_proposal`, whose plan returns a write's binding and expects $()$ |
| Loop rounds (Table 5) | Adopted 2026-11-29 (decision 3), tested | `fold_rounds_after_a_failed_round_are_not_entered`, `failed_guard_in_a_round_stops_the_accumulator`, `loop_values_are_the_round_list_or_the_last_accumulator` |
| Occurrence identity | Adopted, tested | `w5_loop_failures_are_two_occurrences`, `w5b_two_calls_are_two_occurrences`. Limit: no test that admission rejects colliding sites |
| Occurrence order (2.6) | Adopted, tested | `order_is_by_site_before_round`, `order_places_a_call_body_at_its_call_site` |
| Grouping preserved | Adopted, tested | `listing2_left_grouped_sum_overflows`, `listing2_right_grouped_sum_is_127`; mutant `regrouping_a_checked_sum_is_detected`. Limit: specific checked-addition cases |
| Read dependencies | Adopted, tested | `w3_passing_guard_reads_the_element`, `missing_read_records_an_absence_dependency` |
| C3 | Adopted 2026-11-27, tested | mutant `charging_what_physically_ran_is_detected`. Limit: the mutant also changes the failures, so it does not isolate a charge-only error |
| F4 | Adopted, tested | `every_schedule_agrees_with_python_and_stays_within_the_bound`, `f4_bound_counts_a_comparison_that_can_fail` |
| F5 | Adopted, tested | `f5_charge_above_bound_is_reported_alone`, `f5_bound_violation_clears_reads_and_effects` (a read and a staged write are cleared) |
| Violations (4.3) | Adopted, tested | `ungranted_capability_is_a_violation`, `capability_is_checked_for_the_whole_plan_before_any_step`, `basis_other_than_named_is_a_violation`, `violation_observation_does_not_depend_on_the_schedule`, `non_scalar_key_part_is_a_violation`, `non_scalar_call_argument_is_a_violation` |
| TA-Cap, typed-atom capability (1.4) | Adopted 2026-11-30 (flyingrobots/amblicit#382), tested | `typed_read_without_read_capability_is_a_violation` (flyingrobots/amblicit#375): a plan with a typed atom read, granted only the slot read capability, gives the violation naming the atom-read capability, with charge 0, no reads and no proposal. The same test shows the oracle's admission helper refusing that grant, which TA-Cap permits and does not require. Further, through the evaluator: `a_typed_read_with_an_empty_grant_is_a_violation`, `a_typed_read_granted_both_capabilities_is_evaluated` (value, read, charge 10), `a_typed_atom_plan_without_a_typed_read_needs_no_capability` and `a_typed_read_in_an_unselected_arm_still_needs_the_capability` (oracle test plan, ORACLE-TP-020 to ORACLE-TP-023). Limit: no test of a typed atom read inside a loop or a callee |
| TA-Scope, Sections 2 to 7 under the typed-atom profile (1.2, 1.5) | Adopted 2026-11-30 (flyingrobots/amblicit#386, owner, option (a)) | Not tested: it classifies rules and has no behaviour of its own; each difference is witnessed under its own row. Limit: no law of Section 5 is extended to the profile, and the claims that rest on the laws are not established for it (Section 1.5) |
| TA-Values, values and basis (1.5) | Adopted 2026-11-30 (flyingrobots/amblicit#386, owner, option (a)), tested | `bytes_are_equal_when_their_content_is_equal`: $=$ on a read's `Bytes` value and an equal `Bytes` argument passes the guard (value `alpha`, read $\mathsf{atom}(a)$; charge under a test tariff that prices the read flat, so not the `ambyte-tariff/2` charge). `another_type_at_the_same_node_is_a_wrong_type_failure`: an atom of another type at the node gives `wrong_type` with $\mathsf{atom}$ of the requested address. `the_same_node_in_another_warp_is_missing`: the same node in another warp gives `missing` with $\mathsf{atom\_absent}$. `failed_guard_after_a_read_refunds_nothing` (run by `atom_suite_passes_with_no_fault`, under `ambyte-tariff/2`): $=$ on the read's `alpha` and an expected `bravo` is false, so the guard fails. Limit: not tested: $\ne$ on `Bytes`. Owed: that witness |
| E-ReadAtom, typed atom read (1.5) | Adopted 2026-11-30 (flyingrobots/amblicit#386, owner, option (a)); its clauses decided 2026-11-29 in the `ambyte-tariff/2` decision; tested | `atom_suite_passes_with_no_fault` runs thirteen witnesses under `ambyte-tariff/2` and eight schedules, comparing outcome, proposal, reads, charge and bound: success with $n = 1$, $n = 5$ (under $M = 8$ and $M = 16$) and $n = M$; an empty value; missing, and another type, each making the guard inactive; too large; another type and too large (`wrong_type`); not an atom; two reads of one atom (one dependency, charge 23); a failed guard after a read; identical payloads at two addresses. `typed_atom_observation_vectors_match_the_specification`: T1 to T5 under `ambyte-tariff/2`. `successful_read_costs_the_lookup_plus_each_delivered_byte` (10, $\mathsf{atom}$), `missing_read_costs_the_lookup_only` (5, $\mathsf{atom\_absent}$), `wrong_type_read_costs_the_lookup_only` (5, $\mathsf{atom}$) and `inactive_read_costs_nothing_and_records_no_dependency` (no reads, charge 2) under `ambyte-tariff/2`. `atom_read_delivers_the_stored_bytes_and_a_typed_dependency` and `stored_value_longer_than_the_bound_is_a_too_large_failure` assert outcome and dependency under a test tariff that prices the read flat, so not the `ambyte-tariff/2` charge. Limit: every witness reads in the top region. Not tested: a read in a callee whose result and join are then inactive. Owed: that witness |
| TA-Obs, failure code, reads and encoding (1.5) | Adopted 2026-11-30 (flyingrobots/amblicit#386, owner, option (a)), tested | `typed_atom_observation_vectors_match_the_specification`: canonical bytes, length and digest of T1 to T5, with `too_large` as tag `06`. `observation_digests_match_the_version_1_vectors`: four digests from `golden_digests_v1.py`, among them a returned address and `too_large`, under a test tariff that prices the read flat, so not the `ambyte-tariff/2` charge. `read_dependencies_order_by_kind_then_warp_node_and_type`: reads ordered $\mathsf{atom}$ (lower node), $\mathsf{atom}$ (higher node), $\mathsf{atom\_absent}$. `the_two_profiles_never_share_a_digest`: one constant plan has equal outcome and charge and different digests under the two profiles. Limit: not tested: F4's count for a failing typed read; slot and atom dependencies ordered in one observation. Owed: those two witnesses |
| TA-Viol, violations (1.5) | Adopted 2026-11-30 (flyingrobots/amblicit#386, owner, option (a)), tested | `adapter_that_delivers_over_the_maximum_is_a_violation_reported_alone`: an adapter delivering 9 bytes under $M = 8$, under `ambyte-tariff/2`, gives the violation with no reads and charge 0, and the bound is 16. Capability: the TA-Cap row. Limit: not tested: a typed-atom basis mismatch; F5 under `ambyte-tariff/2`. Owed: those two witnesses |
| P1, roles of the new values (1.5) | Adopted 2026-11-30 (flyingrobots/amblicit#386), tested | Plan arguments: `translated_plan_reads_five_bytes_for_13` runs the retained package with the address and the expected `Bytes` value as parameters (value `alpha`, read $\mathsf{atom}(a)$, charge 13), and `bytes_are_equal_when_their_content_is_equal` passes a `Bytes` argument. Call arguments: `an_address_constant_passed_to_a_call_is_read_by_the_callee` (charge 15), `an_address_argument_passed_to_a_call_is_read_by_the_callee` (14), `a_bytes_argument_passed_to_a_call_is_returned` (4). Admission: `a_bytes_slot_read_is_refused_at_admission` and `a_bytes_slot_write_is_refused_at_admission` (S1) with the positive control `a_u64_slot_read_is_admitted`; `a_typed_read_value_as_an_if_condition_is_refused_at_admission` (S3, `if`); `a_list_constant_holding_an_address_is_refused_at_admission` (S8, an address in a list literal); a typed read's value in a key, as a `require` condition, as a written value and in arithmetic, refused by S2, S3, S4 and S7 at that step; `a_loop_collecting_a_typed_read_value_is_refused_at_admission` and `a_list_constant_holding_bytes_is_refused_at_admission` (S8), with the positive control `a_list_constant_of_u64_is_admitted`. Firing: the same four uses fed by a `Bytes` parameter are admitted and give a violation alone (key, condition, written value) or `operand_type` with charge 3 (arithmetic). Loop join: a loop returning a `Bytes` argument, an address argument, or `Bytes` then `U64`, each gives a violation with no reads, no proposal and charge 0. Name tracking: `a_named_require_is_refused_at_admission` (a `require` carrying a name, which Section 2.2's step form does not give it, is refused) and `an_empty_named_bytes_constant_keeps_its_evident_kind` (admission tracks names by the evaluator's binding rule). Limit: eight branches of the role walk have no witness that fails when the branch is removed (flyingrobots/amblicit#390, G10): S2 on a `read`'s key and on a `write`'s key; the evident kind of a name bound by `arith`, `cmp`, `has` or a slot read; the walk into an `if`'s then-arm (the else-arm is covered); the loop index's and the fold accumulator's entries in scope; the fold's exemption from S8; and the walk into a callee's body. The oracle does not check the invocation's arguments for the typed-atom profile, so a plan argument that is a list holding a `Bytes` value or an address can be returned as the result, a value P1 forbids (flyingrobots/amblicit#390). not tested: an address constant as a fold initializer; a callee-local value refused by S2. Echo's run of the retained program is W9's obligation. Owed: those witnesses |
| P2, comparison (1.5) | Adopted 2026-11-30 (flyingrobots/amblicit#386), tested | `ordering_comparison_of_two_bytes_arguments_fails_with_operand_type`: $<$ on two `Bytes` arguments gives `operand_type` at its site, no reads, charge 2. `ordering_comparison_of_two_address_arguments_fails_with_operand_type`: the same for two address arguments. `ordering_a_typed_read_value_is_refused_at_admission` and `comparing_an_address_constant_is_refused_at_admission`: check S6 refuses each at the comparison's site. `equality_of_a_typed_read_value_is_admitted`: $=$ on a read's value is admitted and evaluates. Limit: not tested: a `Bytes` call result reaching an ordering comparison. Owed: that witness |
| P3, basis domain (1.5) | Adopted 2026-11-30 (flyingrobots/amblicit#386) | Not tested. The oracle's in-memory basis keeps one attachment per warp and node (`crates/ambyte-oracle/src/harness/atoms.rs`), so it cannot present the basis this rule refuses. Owed: a basis that keeps two attachments at one node through the admission boundary, one of them an atom of the requested type, refused before evaluation (oracle test plan ORACLE-TP-011) |
| P4, non-address read operand (1.5) | Adopted 2026-11-30 (flyingrobots/amblicit#386), tested | `atom_read_of_a_value_that_is_not_an_address_is_a_violation`: a `Bytes` argument as the operand gives a violation (outcome only). `a_u64_argument_as_the_read_operand_is_a_violation_reported_alone`: a `U64` argument gives a violation with no reads, no proposal and charge 0. `a_u64_constant_as_the_read_operand_is_refused_at_admission` and `a_typed_read_value_as_the_read_operand_is_refused_at_admission`: check S5 refuses each at the read's site. `an_address_constant_as_the_read_operand_is_admitted_and_read`: value `alpha`, read $\mathsf{atom}(a)$, charge 11. Limit: not tested: a call or join result as the operand. Owed: that witness |
| P5, version sets (1.5) | Adopted 2026-11-30 (flyingrobots/amblicit#386), tested | `mixed_profile_versions_are_rejected`: admission refuses a set that pins only plan format 2. `a_fully_pinned_mixed_version_set_without_a_typed_read_is_refused`: admission refuses plan format 2 and primitives 2 with observation encoding 0. `a_typed_atom_context_with_tariff_1_is_refused`: `AdmittedContext::admit`, the oracle's checked admission, refuses typed-atom pins with `ambyte-oracle-tariff/1`, before pricing; `a_typed_atom_context_with_the_published_tariff_is_admitted` is its positive control. Tests that cost a plan under a synthetic tariff use a test-only fixture route that skips only this pin. Limit: three parts of the version set are not checked. First, the oracle's `admit` accepts the first profile's semantic pins with `ambyte-tariff/2`, which P5 refuses; changing it would change the first profile's admission, so it is left as a recorded gap. Second, it treats an absent first-profile entry, even an empty semantic-version map, as the first profile's version, for legacy contexts, although Section 1.2 requires every part pinned; this is base behaviour, preserved. Third, the host-profile pin (Table 2, $V_{\text{host}}$) is not checked, because the oracle represents no host profile. Owed: the three refusals and their witnesses (flyingrobots/amblicit#390) |
| P6, a bound that is too low (1.5) | Adopted 2026-11-30 (flyingrobots/amblicit#386) | Not tested: host rule, witness owed by the host profile. Owed (Echo, ruling C008): a package with $M = 16$, static bound 24, carried $U = 13$, refused at installation; F5 is not reached for $C = 13$ |
| P7, coverage of atom dependencies (1.5) | Adopted 2026-11-30 (flyingrobots/amblicit#386); relation replaced 2026-11-30 under Echo ruling C014 (flyingrobots/echo#1102), tested in the oracle's in-memory host | Declared: `a_successful_read_whose_warp_and_node_are_declared_commits`: a successful read whose $(w, n)$ is declared, with no slot keys, is `Committed` and the parent advances from 0 to 1, with no evidence. Not declared: `a_successful_read_with_no_declaration_or_another_warps_declaration_is_refused`: with no declaration, and with the same node declared only under another warp, `RefusedOutsideKeys` with `atom(a)` recorded as evidence. Slot keys: `host_refuses_a_proposal_with_an_atom_dependency_as_outside_its_keys` (key `atoms`), `host_refuses_an_atom_dependency_even_under_a_key_that_covers_every_slot` (`""` and `/`), `a_successful_read_under_the_root_key_alone_is_refused_outside_keys` (`""`, empty proposal): each with no declaration, `RefusedOutsideKeys`. $\mathsf{atom\_absent}$: `a_missing_read_is_covered_by_its_warp_and_node`: a missing read is `Failed` either way, with no evidence when declared and `atom_absent(a)` when its node is declared only under another warp. Failure: `a_failed_read_outside_its_declarations_is_failed_with_the_uncovered_dependency`: `too_large`, undeclared, is `Failed` with `atom(a)` as evidence. Abort: `a_violating_peer_aborts_a_failed_read_and_keeps_its_observation_and_evidence`: a violator, that failed read and a void peer give `RefusedViolation`, `Aborted` with the observation and `atom(a)` kept, and `Void`, and the parent stays. No reservation: `two_reads_of_one_atom_in_one_tick_both_commit` (no slot keys), `a_read_beside_a_slot_writer_both_commit`; D3 still applies: `two_reads_of_one_atom_with_the_same_slot_key_defer_the_second`. Harness precondition, not a rule: a tick with a typed-atom candidate and a repeated sequence number is refused before evaluation (`a_typed_atom_tick_with_a_repeated_sequence_is_refused`, `a_typed_atom_tick_whose_void_duplicate_holds_a_key_is_refused`, `a_mixed_profile_tick_with_a_repeated_sequence_is_refused`, `a_violating_and_a_failed_read_under_one_sequence_are_refused_in_either_order`, `a_first_profile_duplicate_in_a_tick_with_a_typed_atom_candidate_is_refused`; each asserts no evaluator call). Slot portion still applies: `a_covered_read_with_an_uncovered_slot_write_is_refused_for_the_slot` (a declared read with an unkeyed write of `x` is `RefusedOutsideKeys("x")`, no atom evidence). Not a conflict-key witness: `key_soundness_refuses_a_typed_atom_operation` (the L3 helper refuses the profile). Stale first: `a_stale_candidates_key_function_is_not_called` (first profile, results as before for deterministic, side-effect-free key functions). Limit: the in-memory host's evidence is a map from the candidate to its uncovered atom dependencies; the rule does not fix the form of host evidence, and Echo's place for it is open (ruling C014, K4). The tests reach the read through a test evaluator over an in-memory snapshot, not through a compiled package. Nothing here is a conflict-key property of the declarations (Table 1b). Of the typed-atom witnesses, the older two slot-key tests admit through the test-only fixture route with a synthetic tariff, and the others admit through `admit` under `ambyte-tariff/2`. The stale-first witness `a_stale_candidates_key_function_is_not_called` is a first-profile witness under `ambyte-oracle-tariff/1` |
| Well-formedness rules 6 and 7 (2.2) | Adopted 2026-11-29, tested | `duplicate_parameter_names_are_not_well_formed`, `fold_index_equal_to_its_accumulator_is_not_well_formed`, `non_canonical_literal_key_is_not_well_formed`. The oracle checks them before any step runs and reports a violation; its admission helper does not check them |
| A loop of zero rounds needs no round price (3.6) | Adopted, tested | `loop_of_zero_rounds_needs_no_round_price` |
| Key adapter (2.8) | Adopted 2026-11-29 (ADR-0003), tested | `non_canonical_literal_key_is_not_well_formed`, `non_canonical_rendered_key_is_a_violation`, `non_scalar_key_part_is_a_violation`, `non_scalar_call_argument_is_a_violation`, `gap_a_key_value_can_add_path_components`. Not tested: canonical slots in the basis itself |
| Duplicate effects kept | Adopted, tested | `duplicate_effects_are_preserved_in_the_proposal` |
| Infrastructure layer | Adopted, tested | `infrastructure_fault_voids_the_attempt`. Limit: no mixed-fault batch and no interrupted commit |
| Digest (N6), Appendix A | Adopted 2026-11-27, tested | `digest_distinguishes_observations`, `digest_binds_each_part_separately`, `observation_digests_match_the_appendix_vectors` |
| L1 | Proved for the model: the fourth independent review (Neon, 2026-11-29) approved the proof at `00237197`. Not mechanised. Tested | `every_schedule_agrees_with_python_and_stays_within_the_bound`: 300 programs under 14 schedules; the comparison with Python covers the outcome kind, the ordered failures and the charge, and the Rust-to-Rust comparison across schedules covers the whole observation. `l1_holds_under_every_schedule_of_the_small_plans`: 22 plans under every schedule, 739 in all. Neon's P0 witness: `callee_returning_its_parameter_waits_for_the_call` |
| L2 | Argument written (Section 5); tested for the oracle's bound only | `every_schedule_agrees_with_python_and_stays_within_the_bound`, `f5_charge_above_bound_is_reported_alone`. Limit: no real compiler bound and no delegated budget |
| L3 / key overlap (#14) | Adopted 2026-11-27, tested; proof written (Section 5), not independently reviewed | `ancestor_and_descendant_keys_conflict_either_way`, `keys_cover_by_path_components`, `w6_write_only_keys_are_rejected`, `w6_covering_keys_are_accepted`. Limit: example coverage, not a proof that a compiler covers |
| Coverage (host, decision 4) | Adopted 2026-11-29, tested | `host_refuses_a_proposal_outside_its_keys`: two uncovered writes to one slot are both refused, in either ingress order, and nothing settles |
| Violation (host, O10) | Adopted 2026-11-29, tested | `a_violation_aborts_the_whole_settlement`: an F5 violation refuses its intent, aborts a peer that would have committed, and leaves the store and parent unchanged. Limit: one kind of violation |
| Commit without effects (L4, O11) | Adopted 2026-11-29, tested | `commit_without_effects_advances_the_parent`: the parent advances, the state is unchanged, and an intent naming the old parent is then stale |
| Settlement domain (O10, O11) | Adopted 2026-11-29, tested | `o10_every_position_has_one_disposition` (every position, two violators, both completion orders), `o11_only_a_commit_advances_the_parent`, `o11_read_only_commit_makes_a_deferred_peer_stale`, `parent_identity_never_wraps` |
| D4 | Adopted, tested | `w7_capacity_in_ingress_order_when_finishing_in_order`, `w7_capacity_in_ingress_order_when_finishing_reversed`, `capacity_by_completion_is_caught_by_w7_event_one_decisions`. Limit: capacity counted in effects, the harness's unit only |
| D6 (N1) | Adopted 2026-11-27, tested | `n1_two_fitting_proposals_settle_in_one_transition`. Limit: its workload does not read $S$, so an evaluator that saw a changing snapshot could pass |
| D7 (N2) | Adopted 2026-11-27, tested | `n2_stale_candidate_is_refused_before_key_contention`, `n2_stale_candidate_before_fresh_does_not_block_key`. Limit: not every interaction of staleness with capacity |
| D8 (N3) | Adopted 2026-11-27, tested | `n3_separate_writes_to_one_target_are_a_key_conflict`, `duplicate_target_is_refused_at_settlement`, `duplicate_target_is_refused_before_capacity` |
| W1 to W3 | Adopted, tested | `w8_second_edit_is_refused_stale_when_next_considered`, `w3_resubmitted_intent_against_new_basis_succeeds`. Limit: no check that a resubmission inherits no evidence |
| L4 | Adopted, tested in the in-memory harness only | `n1_two_fitting_proposals_settle_in_one_transition`, `duplicate_target_is_refused_at_settlement`, `l4_refused_and_void_ticks_leave_store_unchanged`. Limit: no witness for intermediate visibility or for interrupting a commit in progress |
| D5, traversal, creation | Not modelled | none |
| W9 | Conformance established for a scope, 2026-12-01, re-witnessed 2026-12-05 UTC: one compiler-produced typed-atom read (the retained single-read package, `ambyte-tariff/2`, $M = 1{,}048{,}576$) under Echo's host profile, through the public `TrustedRuntimeHost::tick_once`; and, run by Echo's conformance test alone, the compiler's two-read program over two distinct atoms ($U = 2{,}097{,}168$) through the same entry point. The single-read package is also issued by the Jim application: Jim compiles its own Ambyte source into a package byte-identical to Echo's retained package and runs every single-read case below through its product host (`native/jedit-echo-host`, driven by the editor's TypeScript adapter) into that entry point (flyingrobots/jedit `4b6b2e15a912a1c7b4fb56c9c217a59fd07393af`, #417; workspace proof flyingrobots/jim `f1a8be99286fbe1aef23e63a3a700ab5ac1b12a2`, #7, CI run 46830274686, whose `constellation-proof` receipt lists each case's digest and charge), the low-$U$ mutation included (flyingrobots/jedit `2b50dd855476eaee1d19cdb5629ca56785922e97`, #419: the same checked-in patch, vendored with its SHA-256 checked against Echo's, applied to a scratch copy of the pinned Echo; workspace proof flyingrobots/jim `177364b3b47a152a8760908865fb5f13231454b9`, #8, CI run 46902211223) | `w9_typed_read_conformance` in Echo's `tests/ambyte-w9-conformance` at flyingrobots/echo `6e9784b0f68739ae79ba078ec61b18d967bf8164` (#1113), strengthened at `e54187743560a8f3a0d9184cad80183c95590a2c` (#1219) and `1aac89b8f831047137cfc10c0c2dbba7ec8a0b18` (#1220), oracle then pinned at `49da8e3b40abb4ea06a9d3dd43f008c1c339a7d4`; last witnessed at flyingrobots/echo `83a7aaf8991dfc7dd04732a3cdeab26b5f20b5e8`, oracle pinned at `34d56fcb7747a28a14a96fea3f534f3d9b32ed8d`, by Echo CI job "Ambyte W9 conformance (oracle and Echo)" in run 47483393434 (22 parts and `w9_two_read_conformance` pass, no recorded frontier remains): the whole observation and its SHA-256 digest equal the oracle's for the five-byte and empty successes and the missing-attachment, two wrong-type and too-large failures (the missing case records the dependency `atom_absent` of the read address; the others record `atom` of it); $C_{\text{oracle}} = C_{\text{Echo}} \le U_{\text{compiler}} \le B$ unscaled (13, 8, 5; $U = 1{,}048{,}584$); admitted at $B = U$; obstructed before evaluation at $B = U - 1$ with `SemanticBudgetExceeded`, the submission remaining pending; compiler, lowerer, verifier, oracle and Echo agree on $U$ (the verifier's own recomputed $U$ is read through its `verify_reporting_bound`); a read outside the grant's aperture stops as `ReadOutsideAperture` through the public tick; a read without the capability is `CapabilityNotGranted(ReadAtoms)` with charge 0 (Echo's `EchoOperationViolationV1::charge()`), no reads and no proposal, equal to the oracle's; a stale basis is refused before it is evaluated while a fresh read in the same tick commits; for the two-read program through the same public tick, the whole observation, its digest and the exact charge equal the oracle's in five cases (both succeed, 24; both empty, 16; the first guard fails; the second read missing; the second read of the wrong type), it is admitted at $B = U$ and obstructed before evaluation at $B = U - 1$ with `SemanticBudgetExceeded`, and the oracle, Echo and the compiler agree on its $U$ (`w9_two_read_conformance`). The low-$U$ negative is the labelled mutation run of flyingrobots/echo#1085 option (3), a separate step of the same job and, through Jim, of Jim's workspace proof: `ChargeExceedsBound` with charge $M + 8$ and bound $M + 7$, equal to the oracle's; Jim's workspace proof also runs a calibration with the guard's price intact, which fails. Limits: two program shapes, one read and two reads of distinct atoms (the compiler's emitted bound covers N >= 1 reads, `U = sum(5 + M_i) + 3N`; no witness exists for N > 2); the Jim-issued run covers the single-read package only; the stale refusal's precedence over the aperture stop is witnessed through the public tick, and its occurrence before any evaluation inside Echo (`stale_candidate_does_not_reach_evaluation`); a bounded read has no effect demand, so it takes no settlement capacity and capacity precedence does not arise for it; observation equality rests on the SHA-256 digest, since the oracle does not expose its encoding bytes |

_Table 10. Rule records. Nothing in this edition is mechanically checked. The L1 proof is proved for the model: after repairs for three independent reviews, a fourth approved it. Its non-blocking notes P3-1, P3-2, P4-1 and P5-1 are recorded in that review. The L3 proof and the L2 argument have not been independently reviewed._

### 7.3 Next obligations

1. **W9** (conformance established for the scope stated in Table 10's W9 row, 2026-12-01; other programs and host profiles remain owed): one compiler-produced typed-read operation, run through Echo's full tick: admission, evaluation, settlement and, for its successful read, commit. Evaluation alone does not meet W9 (owner's requirement, 2026-11-30). The witness compares the whole observation and $C_{\text{oracle}} = C_{\text{Echo}} = C_{\text{specified}} \le U_{\text{compiler}} \le B$ (owner's decision, 2026-11-30). $C_{\text{specified}}$ is derived from the tariff independently of both runtimes, because two runtimes that agree can share one mistake. For the retained program (a typed atom read with $M = 1{,}048{,}576$, a comparison and a guard; Table 15) under `ambyte-tariff/2`:
   - a five-byte success costs $(5 + 5) + 2 + 1 = 13$: the read's $5 + n$ with $n = 5$ (Table 6b), a comparison 2 and a guard 1 (Table 6b, carried from Table 6);
   - an empty success costs $(5 + 0) + 2 + 1 = 8$;
   - each read failure (missing, not an atom, wrong type, too large) costs 5: the read's lookup fee (Table 6b), with the comparison and the guard inactive by A3 and charged nothing (Table 5);
   - the bound is $U = (5 + M) + 2 + 1 = 1{,}048{,}584$: the read's static bound $5 + M$ (Table 6b), plus 2 and 1.

   Under rule P7, for a successful typed read whose $(w, n)$ is declared, the declarations satisfy the atom portion of the coverage check: no atom dependency of the observation causes `RefusedOutsideKeys`; the candidate passes the coverage check only if its slot dependencies and proposed writes also pass the slot-key check, and its disposition is then decided by the remaining checks of settlement (Section 6.2), as for any other candidate. W9's commit is Echo's rule (Echo decision O11 and ruling C003, restated by ruling C014, K5), because L4 does not apply to this profile (Table 1b). For the retained program, both are now witnessed (Table 10, W9 row): the success cases drive Echo's public tick and require `Committed`, so the tick's atom-coverage check against the accepted read aperture (ruling C014, K1 and K2) passed for a declared address. Still owed: a witness through the public tick that an address outside the accepted aperture stops as `ReadOutsideAperture` before lookup (for the retained program the same accepted aperture governs evaluation and coverage, so `RefusedOutsideKeys` is unreachable for it), and any program shape other than the retained one (the two-read shape is priced by the compiler and the oracle and awaits Echo).
2. Apply the fourth review's non-blocking notes (P3-1, P3-2, P4-1, P5-1) in a later edit with its own review, so the approved text stays as reviewed. Mechanise L1 for the finite dependency model, for example in Lean.
3. Review the L2 argument for the abstract bound calculator and the L3 proof.
4. Specify how a selector string read from the basis is admitted, so that a non-canonical rendered key cannot occur for an admitted invocation (Section 2.8).
5. Decide the questions in Section 7.4.

### 7.4 Open decisions

Table 11 lists what this edition does not settle. For each, two careful implementations could differ and both claim to conform. The second column is what the oracle does today; a `gap_` test pins it so that a ruling has to change a test.

The owner's rulings of 2026-11-29 closed three earlier rows. A violation is refused as its own host outcome (decision 5, since superseded by Echo design decision O10; Section 6.2). The host checks that a proposal's reads and writes lie inside its keys (decision 4, Section 6.2). A slot is a path of components and a key expression is a sequence of fragments (ADR-0003, Section 2.8); that row stays below for its remaining work.

The typed-atom profile's questions are settled by rules P1 to P7 (Section 1.5), not here.

| Question | Oracle today | Pinned by |
| --- | ---- | ---- |
| Slots and key rendering: resolved by Section 2.8. Remaining: how to admit a selector string read from the basis, and canonical slots in the basis | Refuses a non-canonical or non-scalar rendered key as a violation. `buf/` followed by the value `1/head` is the slot `buf/1/head` | `gap_a_key_value_can_add_path_components`, `non_canonical_rendered_key_is_a_violation` |
| Are parameters typed? | No. A wrongly typed argument is an $\mathsf{operand\_type}$ failure in arithmetic or a comparison, and a violation as the condition of a `require` or `if` or the value of a `write`. A $\mathsf{Unit}$ or $\mathsf{List}$ key part or call argument is a violation (Section 3.4) | `f4_bound_counts_a_comparison_that_can_fail`, `violation_observation_does_not_depend_on_the_schedule`, `non_scalar_key_part_is_a_violation`, `non_scalar_call_argument_is_a_violation` |
| May an evaluator stop as soon as the charge passes $U$? | No. F5 reports the charge $C$ of the complete run, so the run must finish | `f5_charge_above_bound_is_reported_alone` |

_Table 11. Open decisions. Three rows were decided on 2026-12-05 (ambyte-lang/ambyte#474): the violation named when several instances cannot fire (Section 4.3, the least root), a slot value that contradicts its tag (the violation `AdapterMistaggedSlot`, Section 3.4 reads), and a repeated sequence number in one batch (refused, Section 6.2 rule Sequence). The capacity unit and scan (O5, O14) and the identity of a commit without effects (O11) were decided by the owner on 2026-11-29 and are stated in L4; `gap_capacity_skips_a_candidate_that_does_not_fit` still pins the capacity behaviour._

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

_Table 12. The canonical encoding, version 0. A site is a `u64`; the oracle stores it as a `u32`, its source line number, widened to `u64`. Every integer encoded here must fit a `u64` (Section 4.2). A violation has no encoding._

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

### A.1 Encoding version 1 (typed-atom profile)

For $V_{\text{obs}} = 1$, $\mathrm{enc}_1 =$ `FF` $\Vert$ $\mathrm{u64}(1)$ $\Vert$ $\mathrm{enc}$, where $\mathrm{enc}$ is laid out as in Table 12 with the additions of Table 14. No version-0 encoding starts with `FF`.

| Item | Encoding |
| -- | ------ |
| Typed address $(w, n, t)$ | 96 bytes: the 32 bytes of the warp, of the node, then of the atom type |
| Type | `04` $\mathsf{Bytes}$ |
| Value | `06` $\Vert$ $\mathrm{u64}$ of the length $\Vert$ the bytes, for a $\mathsf{Bytes}$; `07` $\Vert$ typed address, for an address |
| Read dependency | `02` $\Vert$ typed address for $\mathsf{atom}(a)$; `03` $\Vert$ typed address for $\mathsf{atom\_absent}(a)$ |
| Occurrence code | `06` $\mathsf{too\_large}$ |

_Table 14. Additions of encoding version 1. Two $\mathsf{Bytes}$ values are equal when their bytes are equal. Two typed addresses are equal when all three identities are equal, and they order by warp, then node, then type, as unsigned bytes. The reads are ordered by kind ($\mathsf{slot}$, $\mathsf{absent}$, $\mathsf{atom}$, $\mathsf{atom\_absent}$), then by slot string or address. A decoder of version 1 rejects an unknown failure tag. Version 0 has no $\mathsf{too\_large}$, so no version-0 encoding contains code `06`. The script `golden_digests_v1.py` computes four test vectors from this table alone, one of them a $\mathsf{too\_large}$ failure, and the test `observation_digests_match_the_version_1_vectors` compares them with the oracle._

Table 15 gives typed-atom test vectors of $\mathrm{enc}_1$. They are derived by hand from the rules of Table 12 and Table 14 and recomputed by `scripts/check-typed-atom-vectors.py`, which uses only the Python standard library and checks that this section lists the same bytes, lengths and digests. The script was written from this appendix and shares no code with the oracle. The vectors were then compared with the oracle: the test `typed_atom_observation_vectors_match_the_specification` runs the retained program's shape (a typed atom read at site 1 with $M = 1{,}048{,}576$, a comparison at site 2, a guard at site 3, the read value returned) under `ambyte-tariff/2` and finds the same outcome, reads, charge, canonical bytes and digest for all five. The oracle's public interface exposes only the digest; the test reads the bytes through an accessor that exists in test builds only. Each vector has an empty proposal and one read. The addresses are $a = (\texttt{01}^{32}, \texttt{02}^{32}, \texttt{03}^{32})$ and $a' = (\texttt{01}^{32}, \texttt{09}^{32}, \texttt{03}^{32})$, where $\texttt{xx}^{32}$ is 32 bytes of `xx`. The charges are those of Table 6b for the retained program: $(5 + 5) + 2 + 1$, $5 + 2 + 1$, and 5 for a read that delivers nothing.

| Vector | Observation | Length | SHA-256 of $\mathrm{enc}_1$ |
| -- | ------ | -- | ------ |
| T1 | Value $\mathsf{Bytes}$ `alpha`; read $\mathsf{atom}(a)$; $C = 13$ | 145 | `af572794ee2d1c1449a4e7f16b250908` `e31a34ec8e88c6eebbacf80c8220bbde` |
| T2 | Value $\mathsf{Bytes}$, empty; read $\mathsf{atom}(a)$; $C = 8$ | 140 | `75ce83c8d7d8892c0cdbb0062a1a7a99` `c535ca4960592153d3bf8b1b4fd5c5f6` |
| T3 | Failure $(\langle\rangle, 1, \langle\rangle)$ $\mathsf{missing}$; read $\mathsf{atom\_absent}(a')$; $C = 5$ | 164 | `6332d4636c7ae7954d0598bbb285f364` `1cbda33b161432a12df08a05ec2c71ba` |
| T4 | Failure $(\langle\rangle, 1, \langle\rangle)$ $\mathsf{wrong\_type}$; read $\mathsf{atom}(a)$; $C = 5$ | 164 | `ac77d5da3aab10d74f877d7386342378` `3283eb2a40be6198a556435329b84519` |
| T5 | Failure $(\langle\rangle, 1, \langle\rangle)$ $\mathsf{too\_large}$; read $\mathsf{atom}(a)$; $C = 5$ | 164 | `0179bf4a86cbf8c15323d641aa07dd43` `d39a2071f85d0149cff38c78eeb9f5ca` |

_Table 15. Typed-atom test vectors of encoding version 1. Each digest is 64 hexadecimal digits, shown in two halves. Vector T4 covers both causes of $\mathsf{wrong\_type}$, which encode identically._

The bytes of each vector, in hexadecimal:

```text
T1 ff000000000000000100060000000000000005616c7068610000000000000000000000000000000102010101010101010101010101010101010101010101010101010101010101010102020202020202020202020202020202020202020202020202020202020202020303030303030303030303030303030303030303030303030303030303030303000000000000000d
T2 ff00000000000000010006000000000000000000000000000000000000000000000001020101010101010101010101010101010101010101010101010101010101010101020202020202020202020202020202020202020202020202020202020202020203030303030303030303030303030303030303030303030303030303030303030000000000000008
T3 ff00000000000000010100000000000000010000000000000000000000000000000100000000000000000300000000000000000000000000000001030101010101010101010101010101010101010101010101010101010101010101090909090909090909090909090909090909090909090909090909090909090903030303030303030303030303030303030303030303030303030303030303030000000000000005
T4 ff00000000000000010100000000000000010000000000000000000000000000000100000000000000000400000000000000000000000000000001020101010101010101010101010101010101010101010101010101010101010101020202020202020202020202020202020202020202020202020202020202020203030303030303030303030303030303030303030303030303030303030303030000000000000005
T5 ff00000000000000010100000000000000010000000000000000000000000000000100000000000000000600000000000000000000000000000001020101010101010101010101010101010101010101010101010101010101010101020202020202020202020202020202020202020202020202020202020202020203030303030303030303030303030303030303030303030303030303030303030000000000000005
```

For example, T5 reads, in order: `ff` and $\mathrm{u64}(1)$ (A.1); outcome `01` and $\mathrm{seq}$ of one occurrence, `0000000000000001` (Table 12); the identity $(\langle\rangle, 1, \langle\rangle)$ as an empty $\mathrm{seq}$, $\mathrm{u64}(1)$ and an empty $\mathrm{seq}$; code `06` (Table 14); the proposal as an empty $\mathrm{seq}$; the reads as $\mathrm{seq}$ of one item, `02` and the 96 bytes of $a$ (Table 14); and $\mathrm{u64}(5)$. That is $9 + 1 + 8 + 24 + 1 + 8 + 8 + 97 + 8 = 164$ bytes. T1 has `00`, then `06`, $\mathrm{u64}(5)$ and `616c706861` in place of the failure sequence, for $9 + 15 + 8 + 105 + 8 = 145$ bytes.
