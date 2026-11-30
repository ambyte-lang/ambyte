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
- **Atom dependencies in the host.** The host refuses a proposal with an atom
  dependency as outside its keys by the dependency's variant, so even a key
  with no components does not cover it ([ORACLE-REQ-007]).
- **Package prefixes.** Every proper prefix of the retained package fails
  translation as truncated CBOR ([ORACLE-REQ-008]).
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

## What is not established

- No compiler bound and no runtime has been compared with these charges. W9 is
  not passed.
- The specification's laws are stated for the first profile. The L1 proof is
  not claimed for the typed-atom profile or for `ambyte-tariff/2`.
- The oracle has no host-profile pin, so rule P5's host-profile part is not
  checked. A context is not bound to the plan it was admitted for.
- The in-memory basis keeps one attachment per node, so rule P3's refusal of
  a node with two attachments cannot be exercised (ORACLE-TP-011).
- The in-memory host records no coverage evidence beside a failed
  observation, which rule P7 requires of a host (ORACLE-TP-040).
- The in-memory host does not settle a successful typed-atom read: a proposal
  with an atom dependency is refused as outside its keys.
- Three behaviours are undecided and pinned by gap tests so a ruling must
  change them: which of several violations is named, how a slot adapter whose
  value contradicts its tag is classified, and how the host treats a repeated
  sequence number. The specification's Table 11 lists them (test plan
  ORACLE-TP-015 to ORACLE-TP-017).
