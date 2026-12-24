# Ambyte reference oracle: typed atoms and `ambyte-tariff/2`

This shelf owns what the reference oracle in `crates/ambyte-oracle` does today
for the typed-atom profile and the published tariff `ambyte-tariff/2`. The law
is owned by the [specification](../../SPEC_ambyte-core-semantics-v0.md)
(Section 3.6 for C1 and the tariff tables, L2 for the bound, Appendix A.1 for
encoding version 1). The reasons are in the
[tariff 2 decision record](../../design/ambyte-tariff-2-decision.md). The
[crate README](../../../crates/ambyte-oracle/README.md) gives the witness
tables. The [test plan](test-plan.md) maps each statement to its tests.

## What is true in HEAD

- **Tariff.** `Tariff::ambyte_v2()` is the one constructor of the published
  tariff. Its identifier is exactly `ambyte-tariff/2`. It carries the twelve
  prices of `ambyte-oracle-tariff/1` unchanged, and it prices a typed atom read
  that delivers `n` payload bytes at `5 + n`, with the bound `5 + M` for the
  declared maximum `M` ([ORACLE-REQ-001], [ORACLE-REQ-002]).
  `ambyte-oracle-tariff/1` is unchanged and prices no typed atom read. A
  parameterised draft exists only in test builds.
- **Reads that deliver nothing.** A read checks in order: missing, not an atom,
  wrong type, too large. Each delivers no payload, is charged 5, and makes the
  sites that depend on it inactive. Missing records `atom_absent(address)`; the
  others record `atom(address)`. An attachment that is not an atom and an atom
  of another type are both `wrong_type`. An atom of the right type longer than
  `M` is the language failure `too_large` ([ORACLE-REQ-003]).
- **Adapter breach.** A basis adapter that delivers a payload longer than `M`
  is the violation `AdapterExceededBound`, reported alone with no reads and a
  charge of 0 ([ORACLE-REQ-004]).
- **Encoding.** `too_large` is failure tag `06` of observation encoding 1. The
  first profile's encoding 0 cannot contain it, and its vectors are unchanged
  ([ORACLE-REQ-005]).
- **Settlement.** In the in-memory host, a candidate whose read is `too_large`
  settles as a failure. It is not a violation, so it does not itself abort the
  tick. The failure is terminal when the tick is not aborted; if another
  selected candidate reports a violation, decision O10 aborts the tick and the
  `too_large` candidate stays pending as `Aborted`. The witness for
  [ORACLE-REQ-006] has a peer that commits in the same tick.
- **Atom dependencies in the host (rule P7).** An `Operation` carries
  atom-read declarations (`atom_reads`, a function of the invocation's
  arguments giving (warp, node) pairs; `no_atom_reads` declares none). Under
  the typed-atom profile an `atom` or `atom_absent` dependency is covered
  exactly when its (warp, node) is declared; no slot key covers one, even a
  key with no components. When every atom dependency of a successful
  observation is declared, the declarations satisfy the atom portion of the coverage check: no atom dependency of the observation causes `RefusedOutsideKeys`; the candidate passes the coverage check only if its slot dependencies and proposed writes also pass the slot-key check, and its disposition is then decided by the remaining checks of settlement (D8, capacity, the unit's outcome), exactly as
  for any other candidate. If settlement reaches the coverage check, an uncovered atom
  dependency of a successful observation causes `RefusedOutsideKeys`, before
  D8 and capacity. A failed observation keeps the disposition settlement
  gives it, with its uncovered atom dependencies recorded beside it. The
  declarations reserve nothing, so sharing one cannot itself defer a
  candidate; ordinary D3 selection on slot keys still applies. For every
  complete observation the tick records the uncovered atom dependencies in
  `TickReport::uncovered`, beside `Failed`, a refusal, or `Aborted` when a
  peer's violation aborts the tick. `run_tick` returns
  `Result<TickReport, TickError>`: a tick with any typed-atom candidate and a
  repeated ingress sequence is refused before selection and evaluation as
  `TickError::DuplicateSequence { sequence }`, a precondition of the reference
  harness (its report is keyed by sequence, and rule P7 binds a declaration
  to the candidate that produced the observation), not a rule of the
  language. An all-first-profile tick keeps the documented duplicate-sequence
  behaviour (ORACLE-TP-017). Under the first profile an atom dependency
  is still refused by its variant. `key_soundness`, the L3 witness, accepts
  first-profile operations only and refuses any other as `NotFirstProfile`.
  For deterministic, side-effect-free key functions (the contract `KeyFn`
  documents) first-profile results are unchanged. The stale check runs before the key
  function is called ([ORACLE-REQ-007]).
- **Package prefixes.** Every proper prefix of the retained package fails
  translation as truncated CBOR ([ORACLE-REQ-008]).
- **Package operands.** In the package translator a local operand names the
  binding of an earlier read step and nothing else. An earlier requirement is
  not a value: the target IR gives a requirement no binding, and the compiler's
  execution-order check makes no local available after one, so an operand that
  spells the translator's own `<id>/predicate` name is refused, as is the empty
  name of a guard step ([ORACLE-REQ-024]).
- **Value roles (rule P1).** For a typed-atom plan, `AdmittedContext::admit`
  applies the specification's static checks S1 to S8 (module `roles`): no
  `Bytes` slot type, and no `Bytes` value or typed address whose kind its
  binding step makes evident used as a key fragment, a condition, a written
  value, an arithmetic operand or a list element. A refusal names the check
  and the site (`AdmissionError::Role`). At firing, a `Bytes` value or an
  address reaching one of those roles through a parameter gives the result
  Section 3.4 states, and a loop join that would collect one is a violation
  reported alone ([ORACLE-REQ-014]). A `Bytes` value and an address are
  permitted call arguments ([ORACLE-REQ-015]).
- **Comparisons (rule P2).** An ordering comparison with a `Bytes` operand, or
  any comparison with an address operand, is the language failure
  `operand_type` at firing, and admission refuses an evident one (check S6)
  ([ORACLE-REQ-012]).
- **Read operands (rule P4).** Admission refuses a typed read whose operand is
  evidently not an address (check S5); a non-address operand at firing is a
  violation reported alone ([ORACLE-REQ-013]).
- **Version sets (rule P5).** Admission refuses a context whose semantic pins
  mix the two profiles, and a typed-atom context whose tariff is not
  `ambyte-tariff/2` (`AdmissionError::TariffNotInProfile`) ([ORACLE-REQ-016]).
  Tests that cost a typed-atom plan under a synthetic tariff admit through a
  test-only fixture route.
- **Unchecked entry.** `AdmittedContext::with_bound_unchecked` builds a
  context without admission; its precondition is that the plan passed the
  profile's admission checks ([ORACLE-REQ-018]).
- **Profiles.** The typed-atom run-time rules apply only under that profile;
  under the first profile the evaluator keeps its earlier results
  ([ORACLE-REQ-017]).
- **F5.** A charge above the admitted bound is reported with the full charge
  and no reads or proposal, even when the run read and staged a write
  ([ORACLE-REQ-009]).
- **Fold memory.** Each fold round after round 0 refers to the previous
  round's result through a free handle that resolves it once, so the bindings
  the evaluator retains grow linearly with the number of rounds. The handle
  charges nothing, is blocked when the result has no value, so a later round
  is still not entered, and is settled by the core outside the schedule, so a
  schedule dispatches the same instances as before ([ORACLE-REQ-021]). A body
  that returns a captured input still copies it into each round's result
  (ambyte-lang/ambyte#489).

## Admission rules and where the oracle enforces them

This table lists the static rules of the specification that require a typed-atom plan, its context or its basis to be refused before evaluation, and where the oracle enforces each. It records the gaps known at this commit. They were found by two passes over the specification and by seven rounds of independent review. The first pass read Sections 2 to 4 and Section 1.5 for every rule that says "admission accepts only", "refused", "not admissible", "not admitted" or "rejected", including each numbered rule of Section 2.2. The second walked Sections 2 to 4 sentence by sentence for every obligation phrased with "must", "is not admitted", "is rejected", "requires" or "obligation" that binds admission or a host. Each row was then traced in `AdmittedContext::admit` and what it calls (`roles.rs`, `static_bound.rs`), in the evaluator's entry (`evaluate`, `evaluator/wellformed.rs`) and in the firing rules. Paths are under `crates/ambyte-oracle/src/`. "At admission" means `admit` refuses the plan. "At evaluation start" and "at firing" mean the plan is admitted and the evaluator reports a violation or failure. "Nowhere" means no check exists.

**This table is not claimed complete.** To add a gap found later:

1. Add a row here with the rule, the oracle's behaviour with file and line, and an example plan.
2. Add an entry for it to ambyte-lang/ambyte#390, with its owed witness.
3. Cite it in the pull request or commit that finds it.

Such a gap is covered by the owner's specification-first exception of 2026-11-30 in the same way as those listed here.

| Rule (specification) | Oracle enforces it | Where | Example plan showing the gap |
| --- | --- | --- | --- |
| 2.2 rule 1: every name in scope where used | As each region is instantiated: the top region at evaluation start, a nested region when its `if`, loop or call fires; an unbound name in a region never entered is never checked | `evaluator/structure.rs:203` (`lookup`) | `return y` with `y` never bound |
| 2.2 rule 1: a call passes as many arguments as its function has parameters | Nowhere; an unused missing parameter is never looked up | `evaluator/structure.rs:157` (`zip`) | `f()` calling `f(x)` whose body returns `const U64(1)`: admitted, value `U64(1)`, charge 5 |
| 2.2 step form: a `require` binds no name | At admission, for a typed-atom plan; admission and evaluation share one binding rule (`Op::binds_name`) | `roles.rs:75` (`RoleCheck::NamedRequire`) | none |
| 2.2 rule 2: static loop counts; acyclic call graph | Unrepresentable | `ir.rs` (`rounds: u32`; functions held by `Rc`, no cycle without interior mutability) | none |
| 2.2 rule 3: unique sites within a body | Nowhere | none | two steps at site 1 |
| 2.2 rule 4: every name in `after` is bound by a write | Nowhere; any bound name is accepted as an input | `ir.rs:218` (`Op::inputs`; `after` appended at `:231`) | a write whose `after` names a constant |
| 2.2 rule 5: arithmetic operands of type $\tau$ | At firing (`operand_type`) | `harness.rs:149` | `b = const Bool(true)`, `arith<+, U64>(b, b)`: admitted, `operand_type` at firing |
| 2.2 rule 5: a `require` or `if` condition is a `Bool` | At firing (violation) | `evaluator/mod.rs:366`, `:372` | `c = const U64(1)`, `require c` |
| 2.2 rule 5: a written value of type $\tau$ | At firing (violation) | `evaluator/slots.rs:49` | `v = const Str("a")`, `write<U64>(k, v)` |
| 2.2 rule 5 and Table 1j: key names of a permitted kind | At firing (violation), for `Unit`, `List`, `Bytes` and typed addresses | `evaluator/slots.rs:75` | a key naming a loop's list (a key naming a `Bytes` parameter is not a gap: P1 makes it a violation at firing, as `a_bytes_argument_in_a_key_is_a_violation_reported_alone` asserts) |
| 2.2 rule 5 and Table 1j: call arguments of a permitted kind | At firing (violation), for `Unit` and `List` only; `Bytes` and typed addresses are permitted arguments in the typed-atom profile | `evaluator/structure.rs:149` | a call passing a loop's list |
| 2.2 rule 6: distinct parameter names; fold index differs from accumulator | At evaluation start (violation) | `evaluator/wellformed.rs:21`, `:45`, called at `evaluator/mod.rs:109` | parameters `x, x` |
| 2.2 rule 7: a literal-only key spells a canonical slot | At evaluation start (violation) | `evaluator/wellformed.rs:72` | `has("a//b")` |
| 2.1 and Table 1j: arithmetic selector is `I8` or `U64` | Unrepresentable | `ir.rs` (`IntTy`) | none |
| 3.6 (Table 6 caption): every charged event has a price | At admission | `static_bound.rs:50`, via `context.rs:142` | none |
| L2: bound arithmetic rejects overflow | At admission | `static_bound.rs:50` | none |
| 2.5: $U \le B$ checked at admission | Nowhere; the oracle takes no $B$ | none | any plan with a budget below its bound |
| 3.4 and TA-Cap: needed capabilities granted | At admission (and as a violation at evaluation start) | `context.rs:147`; `evaluator/mod.rs:103` | none |
| P5: semantic pins name a supported profile | At admission, except omitted first-profile entries (next row) | `context.rs:126` (`Profile::of`) | none |
| 1.2 and P5: every versioned part is pinned | Nowhere for the first profile: `Profile::of` treats an absent entry as the first profile's version, for contexts older than the typed-atom profile (documented above `Profile::of`, `profile.rs:78`); base behaviour, preserved | `profile.rs:78` | an empty semantic-version map, tariff 1 and a constant plan: admitted |
| P5: a typed-atom context pins `ambyte-tariff/2` | At admission | `context.rs:134` | none |
| P5: the first profile's set includes `ambyte-oracle-tariff/1` | Nowhere | `context.rs:127` | first-profile pins with `ambyte-tariff/2` and a constant plan: admitted |
| P5: the host-profile pin | Nowhere; no host profile in the API | none | none expressible |
| P3: zero or one attachment per node | Nowhere; the basis type cannot hold more | `harness/atoms.rs:25` | none expressible |
| 2.8: a string read from the basis and used as a key fragment needs a proof over the admitted basis or a checked admission restriction; otherwise the invocation is not admitted | Nowhere; `admit` sees no basis or selector evidence, and the evaluator rejects the rendered key at firing (`evaluator/slots.rs:75`) | `context.rs` (`admit`) | a basis with slot `sel` holding `Str("a//b")`; `s = read<Str>("sel")`; `has(s)`: admitted, a violation when the key renders |
| 2.8: every slot of an admitted basis is canonical | Nowhere | `harness.rs` (`MemoryBasis`) | a basis slot `a//b` |
| 4.2 and 6.4: contextual evidence binds the digest to the plan, invocation, basis and versions | Not the oracle's obligation: the specification gives it to the host, owned by Echo; the oracle builds no receipt (`observation.rs:5`) | none | none (not a gap of the oracle) |
| S1 to S8 (rule P1, with P2 and P4) | At admission | `roles.rs:66`, via `context.rs:139` | none |

The table has 28 physical rows; counting S1 to S8 separately gives 35 expanded rows, including one host evidence row. Eighteen are known gaps: rule 1 (scope and arity), rule 3, rule 4, rule 5 (five rows), rule 6, rule 7, $U \le B$, omitted first-profile pins, the first-profile tariff, the host-profile pin, P3, selectors read from the basis and canonical basis slots. The contextual-evidence row belongs to the host and is not counted.

## What is not established

- No compiler bound and no runtime has been compared with these charges. W9 is
  not passed.
- The specification's laws are stated for the first profile. The L1 proof is
  not claimed for the typed-atom profile or for `ambyte-tariff/2`.
- The oracle has no host-profile pin, so rule P5's host-profile part is not
  checked. A context is not bound to the plan it was admitted for.
- Under the first profile, a loop without a fold can collect values of
  different types, which Section 2.1's `List(τ)` does not allow; that
  inherited gap is ambyte-lang/ambyte#393.
- The in-memory basis keeps one attachment per node, so rule P3's refusal of
  a node with two attachments cannot be exercised (ORACLE-TP-011).
- The in-memory store holds no atoms. Through `default_evaluate` a typed read
  therefore finds no atom and observes `missing` with `atom_absent`; when
  settlement reaches that candidate's own checks its disposition is `Failed`
  (with the dependency as evidence when undeclared). A witness that needs an
  atom to be present uses a test evaluator over an in-memory snapshot. No
  compiled package has been settled through the host.
- Three formerly open behaviours were decided on 2026-12-05
  (ambyte-lang/ambyte#474): several violations name the least root under
  every schedule; a slot adapter whose value contradicts its tag is the
  violation `AdapterMistaggedSlot`; a batch that repeats a sequence number is
  refused before selection under every profile (test plan ORACLE-TP-015 to
  ORACLE-TP-017).
