# Ambyte Reference Oracle Test Plan

## Scope

This shelf owns the oracle's typed-atom profile under the published tariff
`ambyte-tariff/2`: prices, reads that deliver nothing, the adapter violation,
encoding version 1 and settlement of an oversize failure. It also records the
host's refusal of atom dependencies, the F5 redaction witness and three gaps
that pin undecided behaviour. The typed-atom tests are in
`crates/ambyte-oracle/src/tests/atoms/`; the others are in
`crates/ambyte-oracle/src/tests/witnesses.rs` and
`crates/ambyte-oracle/src/tests/review/gaps.rs`. All run with
`cargo test -p ambyte-oracle`. Expected charges are summed by hand in comments
from the event inventory; no test computes an expectation with the tariff.

## Requirements

| ID | Status | Requirement | Source |
| --- | --- | --- | --- |
| ORACLE-REQ-001 | implemented | The published tariff is named exactly `ambyte-tariff/2`, carries the twelve prices of `ambyte-oracle-tariff/1` unchanged, prices every primitive, and leaves `ambyte-oracle-tariff/1` unchanged. | docs/design/ambyte-tariff-2-decision.md |
| ORACLE-REQ-002 | implemented | A typed atom read is charged `5 + n` for `n` delivered bytes, 0 when inactive, and bounded by `5 + M`; the retained program is bounded at 1,048,584 and charged 13, 9, 8 and 5. | docs/design/ambyte-tariff-2-decision.md, docs/SPEC_ambyte-core-semantics-v0.md |
| ORACLE-REQ-003 | implemented | A read that delivers nothing is checked in the order missing, not an atom, wrong type, too large; it is charged 5, records the decided dependency, and makes its dependents inactive. | docs/design/ambyte-tariff-2-decision.md |
| ORACLE-REQ-004 | implemented | An adapter that delivers more than `M` bytes is the violation `AdapterExceededBound`, reported alone with no reads and a charge of 0, apart from the stored-data failure `too_large`. | docs/design/ambyte-tariff-2-decision.md |
| ORACLE-REQ-005 | implemented | `too_large` is failure tag `06` of observation encoding 1; the encoding-1 digests match an independent encoder written from Appendix A.1, and the encoding-0 vectors are unchanged. | docs/SPEC_ambyte-core-semantics-v0.md |
| ORACLE-REQ-006 | implemented | An oversize read settles as a language failure, terminal unless another candidate's violation aborts the tick, and does not itself abort another candidate of the same tick. | docs/design/ambyte-tariff-2-decision.md |
| ORACLE-REQ-007 | implemented | The host refuses every atom dependency as outside a proposal's keys by its variant, whatever the keys' text, including a key with no components. | docs/SPEC_ambyte-core-semantics-v0.md |
| ORACLE-REQ-008 | implemented | Every proper prefix of the retained package fails translation with `Cbor(Truncated)`. | docs/design/ambyte-w9-read-pricing-decision.md |
| ORACLE-REQ-009 | implemented | A charge above the admitted bound (F5) is reported alone: the full charge, no reads and no proposal, even when the run read and staged a write. | docs/SPEC_ambyte-core-semantics-v0.md |
| ORACLE-REQ-010 | gap | Behaviours the specification leaves open (its Table 11) are pinned by gap tests, so a ruling must change a test. | docs/SPEC_ambyte-core-semantics-v0.md |

## Test Cases

| ID | Status | Category | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| ORACLE-TP-001 | implemented | Identity | ORACLE-REQ-001 | The identifier and the thirteen prices are compared with Table 1 of the decision record, copied by hand; an exhaustive list of primitives finds none unpriced; tariff 1 keeps its table and prices no atom read. | `published_tariff_2_is_named_ambyte_tariff_2`, `published_tariff_2_carries_the_twelve_prices_of_tariff_1_and_reads_at_5_plus_1_per_byte`, `published_tariff_2_leaves_no_primitive_unpriced`, `tariff_1_is_unchanged_and_does_not_price_an_atom_read` | - | Calibrated: removing `Has` from the tariff fails the coverage test with `[Has]`. |
| ORACLE-TP-002 | implemented | Pricing | ORACLE-REQ-002 | Hand sums: one read of 5 bytes is 10, an inactive read 0, a guarded read's bound 16 for `M` = 8 and 24 for `M` = 16; an overflowing bound is refused at admission. | `successful_read_costs_the_lookup_plus_each_delivered_byte`, `inactive_read_costs_nothing_and_records_no_dependency`, `bound_prices_a_read_at_its_declared_maximum`, `bound_that_overflows_is_refused_at_admission` | - | |
| ORACLE-TP-003 | implemented | Witness suite | ORACLE-REQ-002, ORACLE-REQ-003 | The fourteen literal witnesses of the crate README's Table 12, each under eight schedules, compared field by field. | `atom_suite_passes_with_no_fault` | - | Runs every witness of the mutant suite. The adapter witness is tested separately. |
| ORACLE-TP-004 | implemented | Mutants | ORACLE-REQ-002, ORACLE-REQ-003 | Charging the declared maximum fails seven witnesses in the charge field alone; reading a neighbouring address fails the identical-payload witness in the reads field alone; a wrong missing code fails the absent witness in the outcome field alone. | `charging_the_declared_maximum_is_caught_by_the_charge_assertion_alone`, `charge_only_mutant_reports_the_slack_case_charge_16_for_13`, `reading_a_neighbouring_address_is_caught_by_the_dependency_assertion`, `wrong_code_for_a_missing_atom_is_caught_by_the_outcome_assertion_of_the_absent_case` | - | Test-only faults, constant `false` outside test builds. |
| ORACLE-TP-005 | implemented | Retained program | ORACLE-REQ-002 | Table 3 of the decision record: bound 1,048,584; five bytes 13; one byte 9; empty 8; absent 5. | `translated_plan_is_bounded_at_1_048_584_under_the_published_tariff`, `translated_plan_reads_five_bytes_for_13`, `translated_plan_reads_one_byte_for_9`, `translated_plan_reads_an_empty_value_for_8`, `translated_plan_fails_at_the_read_site_for_an_absent_atom` | crates/ambyte-oracle/src/tests/fixtures/node-atom-read/single-executable-operation-package.hex | Echo's retained package, pinned by digest. |
| ORACLE-TP-006 | implemented | Failure | ORACLE-REQ-003 | Missing, wrong type and too large each charge 5 with the decided dependency; a value of the right type longer than `M` is `too_large`. | `missing_read_costs_the_lookup_only`, `wrong_type_read_costs_the_lookup_only`, `stored_value_longer_than_the_bound_is_a_too_large_failure`, `another_type_at_the_same_node_is_a_wrong_type_failure` | - | The not-an-atom and wrong-type-and-oversize witnesses run in ORACLE-TP-003; calibrated by checking size before type. |
| ORACLE-TP-007 | implemented | Violation | ORACLE-REQ-004 | An adapter that delivers 9 bytes under `M` = 8 yields `AdapterExceededBound` with no reads and charge 0; the bound is 16. | `adapter_that_delivers_over_the_maximum_is_a_violation_reported_alone` | - | Calibrated: treating an oversized delivered payload as `too_large` fails it. |
| ORACLE-TP-008 | implemented | Encoding | ORACLE-REQ-005 | Four digests from `golden_digests_v1.py`, which shares no code with the encoder, including a `too_large` failure; the two profiles never share a digest. | `observation_digests_match_the_version_1_vectors`, `the_two_profiles_never_share_a_digest` | crates/ambyte-oracle/src/tests/fixtures/golden_digests_v1.py | The encoding-0 vectors are pinned by the first profile's own digest test and are unchanged. |
| ORACLE-TP-009 | implemented | Settlement | ORACLE-REQ-006 | Hand-written tick: the oversize candidate is `Failed`, the constant candidate `Committed`, and the parent advances from 0 to 1. | `oversize_failure_settles_as_a_failure_and_does_not_abort_another_candidate` | - | Under the earlier rule the tick gave `RefusedViolation` and `Aborted`. |
| ORACLE-TP-010 | gap | Discrimination | ORACLE-REQ-002 | Under `ambyte-tariff/2` the empty-value charge, 8, equals the charge of tariff 1's flat reading of an atom read, so that witness alone cannot tell the two apart. | - | - | The one-byte and five-byte witnesses do. |
| ORACLE-TP-011 | gap | Unspecified | ORACLE-REQ-003 | The record does not say what a basis with several attachments at one node returns; the memory basis holds one attachment per node. | - | - | Needs a decision before a test. |
| ORACLE-TP-012 | implemented | Settlement | ORACLE-REQ-007 | Hand-written tick: an atom read under the keys `""` and `"/"` is `RefusedOutsideKeys`, as under the key `atoms`. | `host_refuses_a_proposal_with_an_atom_dependency_as_outside_its_keys`, `host_refuses_an_atom_dependency_even_under_a_key_that_covers_every_slot` | - | Calibrated: comparing the debug text with the keys gave `Committed`. |
| ORACLE-TP-013 | implemented | Translation | ORACLE-REQ-008 | Every seventh prefix of the package, 1,497 in all, fails with exactly `TranslateError::Cbor(CborError::Truncated)`. | `no_prefix_of_the_package_translates` | crates/ambyte-oracle/src/tests/fixtures/node-atom-read/single-executable-operation-package.hex | |
| ORACLE-TP-014 | implemented | Violation | ORACLE-REQ-009 | Read `buf/0` then stage a write: read 5 + write 6 = 11 against a bound of 10 gives `ChargeExceedsBound { charge: 11, bound: 10 }` with no reads and no proposal, under eight schedules. | `f5_bound_violation_clears_reads_and_effects` | - | |
| ORACLE-TP-015 | gap | Unspecified | ORACLE-REQ-010 | Which violation an evaluation names when several instances violate is unspecified (specification Section 4.3); the oracle names the first its schedule fires. | - | - | Pinned by `gap_violation_named_depends_on_the_schedule`; open in the specification's Table 11. |
| ORACLE-TP-016 | gap | Unspecified | ORACLE-REQ-010 | Whether a slot adapter whose value contradicts its tag is a violation or `wrong_type` is undecided; the oracle delivers the value. | - | - | Pinned by `gap_a_mistagged_slot_delivers_its_value`; open in the specification's Table 11. |
| ORACLE-TP-017 | gap | Unspecified | ORACLE-REQ-010 | What the host does with two intents in one batch that share a sequence number is undecided; the decision depends on completion order. | - | - | Pinned by `gap_repeated_sequence_number_depends_on_completion_order`; open in the specification's Table 11. |
