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
- **F5.** A charge above the admitted bound is reported with the full charge
  and no reads or proposal, even when the run read and staged a write
  ([ORACLE-REQ-009]).

## What is not established

- No compiler bound and no runtime has been compared with these charges. W9 is
  not passed.
- The specification's laws are stated for the first profile. The L1 proof is
  not claimed for the typed-atom profile or for `ambyte-tariff/2`.
- The in-memory host does not settle a successful typed-atom read: a proposal
  with an atom dependency is refused as outside its keys.
- Three behaviours are undecided and pinned by gap tests so a ruling must
  change them: which of several violations is named, how a slot adapter whose
  value contradicts its tag is classified, and how the host treats a repeated
  sequence number. The specification's Table 11 lists them (test plan
  ORACLE-TP-015 to ORACLE-TP-017).
