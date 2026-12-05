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

## Cases

All evidence is in `crates/amblicit-syntax/tests/value_identity.rs`.

| ID | Status | Scenario | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| VID-TP-001 | implemented | Leaf, node and link-type digests | VID-REQ-001 | Frozen hex vectors | leaf_digest_and_stored_form_match_the_independent_vector, type_separates_digests_of_equal_payloads, a_link_digest_and_its_expected_type_are_digest_inputs | fixtures/value-identity-v1/vectors.py | Independent encoder |
| VID-TP-002 | implemented | Domain, version and encoding separation | VID-REQ-001 | Frozen hex vectors; unknown encoding refuses decode | domain_and_version_separate_digests_of_one_stored_form, the_encoding_name_is_a_digest_input_and_an_unknown_one_does_not_decode | fixtures/value-identity-v1/vectors.py | |
| VID-TP-003 | implemented | Target identity excluded | VID-REQ-001 | Two targets emit identical digest and bytes | target_identity_is_not_a_digest_input | crates/amblicit-syntax/tests/value_identity.rs | Storage IDs are a separate type |
| VID-TP-004 | implemented | Resolution outcomes | VID-REQ-002 | Resolved, Unavailable, Malformed(Decode), Malformed(DigestMismatch), WrongType | resolution_outcomes_are_distinct, resolution_does_not_follow_links | crates/amblicit-syntax/tests/value_identity.rs | |
| VID-TP-005 | implemented | Mutable name inert | VID-REQ-002 | Absent mutable target does not affect normalization | a_mutable_name_in_a_payload_stays_inert | crates/amblicit-syntax/tests/value_identity.rs | |
| VID-TP-006 | implemented | Closure failures | VID-REQ-003 | Exact kind and least-digest subject | a_missing_child_refuses_the_candidate, a_child_of_the_wrong_type_refuses_the_candidate, a_cycle_among_claimed_digests_refuses_as_a_cycle, conflicting_definitions_under_one_digest_refuse, stored_content_must_decode_and_match_its_claimed_digest | crates/amblicit-syntax/tests/value_identity.rs | Cycles need claimed digests |
| VID-TP-007 | implemented | New parent and new child, either order; child in basis | VID-REQ-003 | Normalizes, work 6 | a_new_parent_may_link_a_new_child_in_either_order, a_child_in_the_basis_satisfies_closure | crates/amblicit-syntax/tests/value_identity.rs | |
| VID-TP-008 | implemented | Equal ensures and shared content | VID-REQ-004 | One emitted item, work 4, two occurrences | equal_ensures_emit_once_but_are_charged_twice, shared_content_at_two_paths_keeps_both_occurrences | crates/amblicit-syntax/tests/value_identity.rs | R4 emit-once acceptance |
| VID-TP-009 | implemented | Work and value bounds | VID-REQ-003 | Refused before spending; exact work reported | work_is_refused_before_it_is_spent, a_value_refuses_an_empty_type_and_too_many_links | crates/amblicit-syntax/tests/value_identity.rs | |
| VID-TP-010 | implemented | Unsupported target | VID-REQ-005 | CapabilityRefused names the capability | an_unsupported_target_refuses_the_capability | crates/amblicit-syntax/tests/value_identity.rs | |
