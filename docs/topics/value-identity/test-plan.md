# Semantic value identity: test plan

Requirements come from
[semantic-value-identity-v1.md](../../design/semantic-value-identity-v1.md).
Frozen digests were computed first by the independent Python encoder
`fixtures/value-identity-v1/vectors.py` (run `python3 -I
fixtures/value-identity-v1/vectors.py`); the Rust implementation never produces
an expectation. Compiler evidence only: no target advertises the capability, so
nothing here establishes provider or Echo runtime behaviour.

## Requirements

| ID | Status | Requirement | Source |
| --- | --- | --- | --- |
| VID-REQ-001 | implemented | Digest separates domain, version, encoding, type and value, and excludes target identity | docs/design/semantic-value-identity-v1.md |
| VID-REQ-002 | implemented | Typed link resolution is one bounded read with distinct outcomes; mutable names stay inert | docs/design/semantic-value-identity-v1.md |
| VID-REQ-003 | implemented | Candidate normalization refuses malformed, conflicting, missing, mistyped and cyclic content in a fixed order | docs/design/semantic-value-identity-v1.md |
| VID-REQ-004 | implemented | Equal ensures coalesce into one emitted obligation, keep every charge and every occurrence | docs/design/collections-reference-v1.md |
| VID-REQ-005 | implemented | A target without `ambyte.value-identity/v1` refuses lowering | docs/design/semantic-value-identity-v1.md |
| VID-REQ-006 | implemented | V4 meters preparation, traversal, repeated processing and verification without refunds | docs/design/semantic-value-identity-v1.md |

## Cases

All evidence is in `crates/ambyte-syntax/tests/value_identity.rs`.

| ID | Status | Scenario | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| VID-TP-001 | implemented | Leaf, node and link-type digests | VID-REQ-001 | Frozen hex vectors | leaf_digest_and_stored_form_match_the_independent_vector, type_separates_digests_of_equal_payloads, a_link_digest_and_its_expected_type_are_digest_inputs | fixtures/value-identity-v1/vectors.py | Independent encoder |
| VID-TP-002 | implemented | Domain, version and encoding separation | VID-REQ-001 | Frozen hex vectors; unknown encoding refuses decode | domain_and_version_separate_digests_of_one_stored_form, the_encoding_name_is_a_digest_input_and_an_unknown_one_does_not_decode | fixtures/value-identity-v1/vectors.py | |
| VID-TP-003 | implemented | Target identity excluded | VID-REQ-001 | Two targets emit identical digest and bytes (ruling V6: no ContentAddressV1 cross-vector) | target_identity_is_not_a_digest_input | crates/ambyte-syntax/tests/value_identity.rs | Storage IDs are a separate type |
| VID-TP-004 | implemented | Resolution outcomes | VID-REQ-002 | Resolved, Unavailable, Malformed(Decode), Malformed(DigestMismatch), WrongType | resolution_outcomes_are_distinct, resolution_does_not_follow_links | crates/ambyte-syntax/tests/value_identity.rs | |
| VID-TP-005 | implemented | Mutable name inert | VID-REQ-002 | Absent mutable target does not affect normalization | a_mutable_name_in_a_payload_stays_inert | crates/ambyte-syntax/tests/value_identity.rs | Structural: the module has no mutable-name read |
| VID-TP-006 | implemented | Closure failures | VID-REQ-003 | Exact kind and subject (least conflicting digest, failing link target, re-entered node or claimed digest) | a_missing_child_refuses_the_candidate, a_child_of_the_wrong_type_refuses_the_candidate, a_cycle_among_claimed_digests_refuses_as_a_cycle, conflicting_definitions_under_one_digest_refuse, stored_content_must_decode_and_match_its_claimed_digest | crates/ambyte-syntax/tests/value_identity.rs | Cycles need claimed digests |
| VID-TP-007 | implemented | New parent and new child, either order; child in basis | VID-REQ-003 | Normalizes, work 14 | a_new_parent_may_link_a_new_child_in_either_order, a_child_in_the_basis_satisfies_closure | crates/ambyte-syntax/tests/value_identity.rs | |
| VID-TP-008 | implemented | Equal ensures and shared content | VID-REQ-004 | One emitted item, work 12, two occurrences | equal_ensures_emit_once_but_are_charged_twice, shared_content_at_two_paths_keeps_both_occurrences | crates/ambyte-syntax/tests/value_identity.rs | R4 emit-once acceptance |
| VID-TP-009 | implemented | Work and value bounds | VID-REQ-003 | Refused before spending; exact work reported | work_is_refused_before_it_is_spent, a_value_refuses_an_empty_type_and_too_many_links | crates/ambyte-syntax/tests/value_identity.rs | |
| VID-TP-010 | implemented | Unsupported target | VID-REQ-005 | CapabilityRefused names the capability | an_unsupported_target_refuses_the_capability | crates/ambyte-syntax/tests/value_identity.rs | |
| VID-TP-011 | implemented | Failure order and basis closure | VID-REQ-003 | Decode before integrity before closure before digest verification; basis nodes are walked and verified | decode_precedes_integrity, integrity_precedes_closure_and_closure_precedes_digest_verification, closure_walks_into_the_basis, a_basis_node_that_does_not_verify_is_malformed | crates/ambyte-syntax/tests/value_identity.rs | Swapping any two steps fails a test |
| VID-TP-012 | implemented | Unencodable value | VID-REQ-003 | Preparation paid, no digest or request | an_unencodable_value_keeps_preparation_work | crates/ambyte-syntax/tests/value_identity.rs | |
| VID-TP-013 | implemented | Request and size bounds | VID-REQ-003 | Only attempted preparation paid, unrecorded, no subject | the_request_bound_refuses_the_next_request_unrecorded, oversized_forms_charge_only_attempted_preparation | crates/ambyte-syntax/tests/value_identity.rs | |
| VID-TP-014 | implemented | Exact closure charges | VID-REQ-004 | Each edge charged before its check; imported content pays edges at closure | closure_charges_each_edge_before_checking_it, imported_content_pays_its_edges_at_closure | crates/ambyte-syntax/tests/value_identity.rs | |
| VID-TP-015 | implemented | No universal closure cap; declared ceilings (V7 amended) | VID-REQ-003 | A chain past 256 closes by default; a declared node or depth ceiling refuses with a typed `CeilingExceeded` one over and passes at it; ceilings are inspectable and a target declares them | no_universal_closure_cap_remains, a_declared_node_ceiling_refuses_with_its_type_one_over_and_passes_at_it, a_declared_depth_ceiling_refuses_with_its_type_one_over_and_passes_at_it, ceilings_are_inspectable_and_a_target_declares_them | crates/ambyte-syntax/tests/value_identity.rs | |
| VID-TP-016 | implemented | Verification charged by size, once per node (V4 amended; #506) | VID-REQ-004 | Shared basis content reached by 16 links pays one decode and one digest; verification is refused before it is done when the limit is short; obligation verification is charged | shared_basis_content_is_charged_for_its_bytes_once, verification_work_is_charged_before_it_is_done, verifying_an_obligation_is_charged | crates/ambyte-syntax/tests/value_identity.rs | |
| VID-TP-017 | implemented | Preparation cost and failed attempts | VID-REQ-006 | Exact path, payload, link and digest costs, including retained prefixes of refused requests | preparation_charges_payload_nodes_and_variable_width_fields, failed_preparation_keeps_the_spent_prefix | crates/ambyte-syntax/tests/value_identity.rs | V4 |
| VID-TP-018 | implemented | Repeated processing and shared basis | VID-REQ-006 | Every decode and duplicate comparison, each incoming edge, one decode and digest per shared basis node | coalescing_preserves_every_pass_over_imported_bytes, shared_basis_content_is_charged_for_its_bytes_once | crates/ambyte-syntax/tests/value_identity.rs | Regression against #493 |
