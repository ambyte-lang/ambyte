# Collections reference model: conformance plan

The draft contract is the source of requirements. Fixture expectations are
authored independently of the transition evaluator. Implemented rows below
name executable evidence; the other rows remain planned. A passing model fixture
does not establish production compiler or runtime conformance.

## Requirements

| ID | Status | Requirement | Source |
| --- | --- | --- | --- |
| COLL-REQ-001 | implemented | Canonical places, payload separation, and stable ownership | docs/design/collections-reference-v1.md |
| COLL-REQ-002 | implemented | Fixed-basis evaluation and complete positive/negative support | docs/design/collections-reference-v1.md |
| COLL-REQ-003 | implemented | Normalize and validate the whole candidate before atomic admission | docs/design/collections-reference-v1.md |
| COLL-REQ-004 | implemented | Bound actual work and retain distinct deterministic outcomes | docs/design/collections-reference-v1.md |
| COLL-REQ-005 | implemented | Typed immutable content closure and evidence-preserving ensures | docs/design/collections-reference-v1.md |
| COLL-REQ-006 | implemented | Corpus detects omitted capacity, range, and owner guards | docs/design/collections-reference-v1.md |
| COLL-REQ-007 | implemented | Versioned artifact shapes, exact semantic binding, and feature agreement confer no authority | docs/design/collections-wire-v1.md |
| COLL-REQ-008 | implemented | Public model reference documents its limits and provides executable workflow examples | docs/topics/rust-standards/README.md |
| COLL-REQ-009 | implemented | The production compiler encodes, decodes and digests slot-feature artifacts exactly as the artifact contract fixes them, and refuses malformed or unsupported artifacts with stable kinds | docs/design/collections-wire-v1.md |
| COLL-REQ-010 | implemented | A package's collection artifacts are emitted for a target only after its declared requirement equals the features they use and the target's capability offer agrees, in the wire contract's negotiation order | docs/design/collections-wire-v1.md |
| COLL-REQ-012 | implemented | A straight-line slot operation lowers (the current lowering handles no other body; owner rulings 2026-12-07, W6), for a bound input and the target's basis, limits and evidence, to one candidate whose support and mutations are the codec's own closure, whose feature requirement is derived from the whole lowered program, and whose emission path goes through capability admission against the target's offer (the encoder stays public; admission is a gate for callers, not enforced) | docs/design/collections-wire-v1.md |
| COLL-REQ-011 | implemented | Source names slot places in a typed namespace and compiles witnessed get/add/replace/remove through the `ambyte.collections@1` lawpack to existing Core effects, refusing aliased places, payloads as places or owners, unwitnessed or foreign readings, descriptions as authority, and operations without their operation-level failures | docs/design/collections-reference-v1.md |
| COLL-REQ-013 | implemented | A payload focus description is inert, names its observation in its put/get laws, and explains the flat read without changing it | docs/design/collections-reference-v1.md |
| COLL-REQ-014 | implemented | Compile complete bounded entry scans and filtered removal at one basis, retaining all selection dependencies and refusing unsupported consumers | docs/design/collections-wire-v1.md |
| COLL-REQ-015 | implemented | Compile point operations and scans into one validated membership candidate with complete support, retained work and deterministic refusals | docs/design/collections-reference-v1.md |

## Cases

| ID | Status | Scenario | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| COLL-TP-001 | implemented | Two adds compete for the last slot | COLL-REQ-002, COLL-REQ-003 | First admission succeeds; second conflicts without state changes | competing_adds_conflict_on_the_observed_cardinality | crates/ambyte-collections-model/tests/conformance.rs | Model only; no production concurrency claim |
| COLL-TP-002 | implemented | Empty iteration races insertion | COLL-REQ-002 | Empty reading contains range support; later admission conflicts after insertion | empty_iteration_keeps_range_support_and_detects_insertion | crates/ambyte-collections-model/tests/conformance.rs | Model only; explicit support and state oracles |
| COLL-TP-003 | implemented | Parent removal races child insertion | COLL-REQ-001, COLL-REQ-002 | At most one commits; exact state remains valid in both schedules | parent_removal_and_child_insertion_conflict_in_both_schedules | crates/ambyte-collections-model/tests/conformance.rs | Model only; checks owner and children-range support |
| COLL-TP-004 | implemented | Full collection exchanges one member | COLL-REQ-003 | Final count fits capacity; an oversized candidate refuses without changing state | full_collection_can_exchange_members_atomically, whole_candidate_capacity_refuses_two_adds_into_one_slot | crates/ambyte-collections-model/tests/conformance.rs | Model only; initial omitted-capacity scaffold failed the refusal oracle |
| COLL-TP-005 | implemented | Add/get and remove/get in one operation | COLL-REQ-002 | Reads return the original absence/payload, irrespective of buffered writes | buffered_add_and_remove_do_not_change_reads | crates/ambyte-collections-model/tests/conformance.rs | Model only; final state checked separately from readings |
| COLL-TP-006 | implemented | Aliases mutate one place | COLL-REQ-001, COLL-REQ-003 | Identical and mixed exclusive mutations refuse; different collection fields stay distinct | canonical_aliases_refuse_even_identical_mutations, remove_then_add_is_still_two_exclusive_mutations, same_key_in_different_fields_is_not_an_alias | crates/ambyte-collections-model/tests/conformance.rs | Model only; omitted exclusivity check failed both refusal oracles |
| COLL-TP-007 | implemented | Repeated identical ensures | COLL-REQ-005 | One physical obligation remains, work spent on both stays charged, conflicting content refuses | identical_ensures_coalesce_into_one_obligation, identical_ensures_keep_the_work_spent_on_both_requests, conflicting_ensures_do_not_normalize | crates/ambyte-collections-model/tests/immutable_content.rs | Symbolic content model only |
| COLL-TP-008 | implemented | Remove then re-add across admitted operations | COLL-REQ-001 | Place identity is reused; stale readings are refused despite equal payload | place_reuse_does_not_refresh_old_observations | crates/ambyte-collections-model/tests/conformance.rs | Model only; retained slot versions distinguish place reuse |
| COLL-TP-009 | implemented | Replace an owner's payload | COLL-REQ-001 | Owned members remain unchanged and payload copying creates no ownership | replacing_and_copying_payloads_preserve_structural_ownership | crates/ambyte-collections-model/tests/conformance.rs | Model only; payloads are opaque scalar application data |
| COLL-TP-010 | implemented | Payload key disagrees with storage key | COLL-REQ-001 | Traversal and removal use the storage key and preserve the other slot | entry_keys_are_authoritative_even_when_payloads_name_other_keys | crates/ambyte-collections-model/tests/conformance.rs | Model only; exact reading and final-state oracles |
| COLL-TP-011 | implemented | Move fails at destination | COLL-REQ-001, COLL-REQ-003 | Source membership and stable owner remain intact; no partial changes | failed_move_preserves_source_membership_and_stable_owner | crates/ambyte-collections-model/tests/conformance.rs | Model only; no Jedit planner imported |
| COLL-TP-012 | implemented | Same-value replacement | COLL-REQ-003 | Payload equality holds but prior observation evidence becomes stale | same_value_replacement_still_invalidates_prior_write_evidence | crates/ambyte-collections-model/tests/conformance.rs | Model only; not an Echo write receipt |
| COLL-TP-013 | implemented | Nonmatching scans and nested work exhaust bounds | COLL-REQ-002, COLL-REQ-004 | Actual inspections consume shared work, exact bounds pass, one-short refuses | nested_traversals_charge_all_inspections, nested_work_does_not_reset_the_operation_budget, nested_scan_coverage_is_shared | crates/ambyte-collections-model/tests/nested_evaluation.rs | Nonmatching scan work persists across group boundaries, 13 units succeed and 12 refuse |
| COLL-TP-014 | implemented | Multiple failures are simultaneously possible | COLL-REQ-004 | Declared phase and canonical-subject precedence selects a stable outcome; whole-operation attribution survives grouping | duplicate_attribution_uses_the_least_place_in_either_request_order, domain_order_is_place_order_instead_of_request_or_kind_order, conflict_reports_the_first_canonical_support_fact_before_domains, integrity_precedes_missing_closure_and_names_the_conflicting_id | crates/ambyte-collections-model/tests/failure_attribution.rs | Small public-API fixtures; explicit kind/subject oracles, not compiler source spans |
| COLL-TP-015 | implemented | New ensured parent names a new child | COLL-REQ-005 | Complete candidate closure permits either order, missing, cyclic, or mistyped links refuse | a_new_parent_can_precede_its_new_child, a_new_child_can_precede_its_new_parent, a_missing_child_refuses_the_complete_proposal, a_content_cycle_refuses, a_child_of_the_wrong_kind_refuses | crates/ambyte-collections-model/tests/immutable_content.rs | Symbolic typed closure, not production hashing |
| COLL-TP-016 | implemented | Attempt mutation of immutable content | COLL-REQ-005 | Mutable place operations cannot address content, different content or kind under one ID is integrity failure | content_kind_cannot_change_under_one_identity, mutable_place_operations_do_not_address_content, conflicting_concurrent_ensures_refuse_the_second_admission | crates/ambyte-collections-model/tests/content_admission.rs | Separate immutable namespace, append-only publication |
| COLL-TP-017 | implemented | Remove children and their nonempty owner together | COLL-REQ-001, COLL-REQ-003 | Snapshot NotEmpty refuses in either request order without changing state | removing_children_does_not_satisfy_snapshot_emptiness | crates/ambyte-collections-model/tests/conformance.rs | Model only; candidate emptiness is insufficient |
| COLL-TP-018 | implemented | New owner plus child; empty owner removal plus child | COLL-REQ-001, COLL-REQ-003 | New-owner population is unsupported; owner-survival violation refuses atomically | a_new_owner_cannot_be_populated_in_the_same_candidate, an_empty_owner_cannot_be_removed_while_adding_a_child | crates/ambyte-collections-model/tests/conformance.rs | Model only; separate structured failure kinds |
| COLL-TP-019 | implemented | Absent, unavailable, incomplete, and conflicting observations | COLL-REQ-002, COLL-REQ-004 | Distinct structured outcomes; failed coverage yields no candidate | member_obstructions_do_not_mean_unavailable_observation, nonmatching_entries_consume_work_and_scan_coverage, exhausted_work_cannot_be_used_as_an_absence_witness, empty_iteration_keeps_range_support_and_detects_insertion | crates/ambyte-collections-model/tests/conformance.rs | Model only; unavailable owner is distinct from absent slot |
| COLL-TP-020 | implemented | Filter excludes an inspected payload | COLL-REQ-002 | Changing that payload invalidates the selection evidence | excluded_payloads_still_support_a_filtered_reading | crates/ambyte-collections-model/tests/conformance.rs | Model only; a result filter does not erase observation support |
| COLL-TP-021 | implemented | Disable capacity validation | COLL-REQ-006 | Generated overfull proposals expose invalid accepted state and retain a minimized capacity counterexample | bounded_trace_corpus_preserves_collection_laws, minimized_capacity_trace_refuses_without_publication, corpus_catches_omitted_capacity | crates/ambyte-collections-model/tests/trace_corpus.rs, crates/ambyte-collections-model/tests/calibration.rs | In-tree `calibration` fault `OmitCapacity`; independent array cardinality oracle |
| COLL-TP-022 | implemented | Drop empty-range support | COLL-REQ-006 | Generated empty-read/insertion schedules expose incorrectly admitted stale selection | bounded_trace_corpus_preserves_collection_laws, minimized_empty_range_trace_rejects_nonmatching_insertion, corpus_catches_omitted_empty_range_support | crates/ambyte-collections-model/tests/trace_corpus.rs, crates/ambyte-collections-model/tests/calibration.rs | In-tree `calibration` fault `OmitRangeSupport`; interference derived from committed requests, not model support |
| COLL-TP-023 | implemented | Omit owner-survival validation | COLL-REQ-006 | Empty-owner removal plus child produces a minimized orphan counterexample | bounded_trace_corpus_preserves_collection_laws, minimized_ownership_trace_refuses_orphan_publication, corpus_catches_omitted_owner_survival | crates/ambyte-collections-model/tests/trace_corpus.rs, crates/ambyte-collections-model/tests/calibration.rs | In-tree `calibration` fault `OmitOwnerSurvival`; independent parent relation |
| COLL-TP-024 | implemented | Bounded generated traces | COLL-REQ-001, COLL-REQ-003, COLL-REQ-006 | Independent state/ownership/capacity, fixed-basis readings, refusal atomicity, and history interference; reproducible deletion-minimal counterexample on disagreement | bounded_trace_corpus_preserves_collection_laws | crates/ambyte-collections-model/tests/trace_corpus.rs | Six places, three collections, two actors; mutable subset only |
| COLL-TP-025 | implemented | Exact whole-operation work budget | COLL-REQ-004 | Empty-root add costs 12 units; budget 11 refuses at the final evidence update with nine units spent and no state change | whole_operation_budget_includes_atomic_admission | crates/ambyte-collections-model/tests/conformance.rs | Explicit cost oracle specified before the meter; no Echo gas claim |

## Validation boundary

| ID | Status | Scenario | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| COLL-TP-035 | implemented | Negotiate required and offered collection contract headers | COLL-REQ-007 | Exact v1/version/semantic digest match, canonical feature sets, traversal dependency, explicit refusal of unsupported features; agreement is metadata only | matching_unknown_versions_are_still_unsupported, equal_versions_do_not_hide_different_semantics, a_known_but_unoffered_feature_refuses, malformed_required_header_precedes_malformed_offer | crates/ambyte-collections-model/tests/contract_agreement.rs | Pure reference agreement; production codec and target admission belong to downstream issues |
| COLL-TP-036 | implemented | Documented model and agreement workflows | COLL-REQ-002, COLL-REQ-003, COLL-REQ-005, COLL-REQ-007, COLL-REQ-008 | Fixed-basis absence survives a proposed add, typed parent/child content publishes jointly, agreement returns only required features | buffered_add_and_remove_do_not_change_reads, a_new_parent_can_precede_its_new_child, a_target_may_offer_more_features_than_the_operation_requires | crates/ambyte-collections-model/src/lib.rs, crates/ambyte-collections-model/src/contract.rs, crates/ambyte-collections-model/tests/conformance.rs, crates/ambyte-collections-model/tests/immutable_content.rs, crates/ambyte-collections-model/tests/contract_agreement.rs | Named public-API fixtures validate the workflow behavior; the workspace gate additionally executes all three doctests |
| COLL-TP-037 | implemented | Slot body goldens | COLL-REQ-009 | Each slot body variant (description, absent reading, add candidate, refused outcome) encodes to the bytes of a hand-built canonical value (same canonical encoder) and to a literal pinned hex vector, decodes back, and digests to a pinned digest cross-checked with Python hashlib; kinds do not alias | each_slot_body_variant_matches_its_pinned_vector, each_slot_body_variant_encodes_to_the_hand_built_canonical_bytes, each_slot_body_variant_decodes_from_the_hand_built_bytes, each_artifact_digest_uses_the_documented_frame, kinds_cannot_alias_by_dropping_the_discriminator, present_unavailable_and_admitted_statuses_round_trip | crates/ambyte-syntax/tests/collections_artifact.rs, fixtures/collections/slot-artifact-vectors.txt | Codec only; grants no authority and claims no target support |
| COLL-TP-038 | implemented | Hostile slot artifacts | COLL-REQ-009 | Unknown fields, contract header faults (the version and semantic coordinate are reported before any shape fault; a non-text feature is an unknown feature), unsupported traversal/content bodies, undeclared slot use, unsorted or incomplete support, aliases, mismatched mutations, foreign roots, unknown or miscategorized failure codes, exceeded limits, oversized and noncanonical bytes each refuse with their own kind | unknown_fields_refuse_at_every_level, envelope_contract_failures_use_their_wire_codes, an_unknown_version_with_other_fields_still_reports_the_version, a_non_text_feature_is_an_unknown_feature, this_codec_refuses_traversal_and_content_bodies_explicitly, slot_use_without_the_slot_feature_refuses, support_must_be_sorted_unique_and_complete, canonical_aliases_refuse_even_with_identical_values, mutations_must_be_the_normalized_requests, places_outside_the_basis_root_refuse, failure_codes_are_closed_and_bound_to_their_category, bounds_are_checked_against_the_declared_limits, oversized_and_noncanonical_bytes_refuse_before_decoding, encoding_refuses_an_invalid_typed_artifact | crates/ambyte-syntax/tests/collections_artifact.rs | Shape and reconstruction checks only; evidence verification belongs to the target |
| COLL-TP-039 | implemented | Admit or refuse the slot capability for a package | COLL-REQ-010 | No offer refuses a slot package with unsupportedFeature and emits nothing; an inert package needs no offer; a slot offer admits and the admitted package then encodes; superset offers admit; digest mismatch, unknown versions and malformed headers refuse requirement-first with their contract codes; undeclared or overdeclared use, artifact feature claims beyond the requirement and foreign artifact semantics refuse; features are checked entry by entry like the reference | a_target_without_the_capability_refuses_a_slot_package_before_emission, a_target_without_the_capability_still_admits_a_package_that_uses_no_feature, a_target_offering_slot_admits_and_only_then_emits_bytes, a_target_may_offer_more_known_features_than_the_package_uses, a_different_semantic_digest_refuses, unknown_versions_refuse_even_when_both_sides_agree, malformed_headers_use_their_contract_codes_requirement_first, feature_use_is_derived_from_the_artifacts_not_the_declaration, each_artifact_must_bind_the_package_semantics, feature_order_and_recognition_are_checked_entry_by_entry, an_artifact_cannot_claim_a_feature_the_package_did_not_declare, an_unknown_name_is_reported_before_its_order | crates/ambyte-syntax/tests/collections_capability.rs | Compiler-side admission only; Echo's provider judgment is echo#1125 |
| COLL-TP-040 | implemented | Compile slot operations from source | COLL-REQ-011 | The operations specimen lowers to three `get`, one each of `add`, `replace`, `remove`, then `commit` Core effects, with no new node kind; `commit` alone maps capacity, duplicateMutation and ownerSurvival; a reading keeps ownerMissing, unavailable and incomplete as distinct read failures while present/absent is its `Option` value | get_add_replace_and_remove_under_one_owner_compile_to_core_effects, a_slot_reading_keeps_owner_unavailable_and_incomplete_apart_from_absent | crates/ambyte-syntax/tests/collections_slot_source.rs, fixtures/lang/collections-slot/collections.lawpack.json, fixtures/lang/collections-slot/SlotOperations.ambyte, fixtures/lang/collections-slot/ReadSlot.ambyte | Core only; candidate lowering is COLL-TP-042 |
| COLL-TP-041 | implemented | Refuse unsound slot source | COLL-REQ-011 | Second mutation of one canonical place through another spelling is `SlotPlaceAlias`; a payload as place or owner and a copied description as witness are `TypeMismatch` (nominal `Owner`, `Seen`, `Description`); a reading from the input or of another place is `ForeignSlotReading`; a missing or partial `commit` is `UndeclaredOperationFailures`; a `capacity` arm at an `add` site is `MissingContextFact` | two_access_paths_to_one_canonical_place_are_refused, a_payload_used_as_a_place_is_refused, a_payload_used_as_an_owner_is_refused, an_operation_without_its_operation_level_failures_is_refused, a_commit_that_omits_an_operation_level_failure_is_refused, an_add_site_cannot_catch_a_candidate_wide_capacity_failure, a_reading_from_another_basis_used_as_current_is_refused, a_reading_of_another_place_does_not_witness_a_mutation, a_copied_description_used_as_authority_is_refused, a_place_hidden_behind_a_long_let_chain_is_still_refused | crates/ambyte-syntax/tests/collections_slot_source.rs, fixtures/lang/collections-slot/collections.lawpack.json, fixtures/lang/collections-slot/SlotOperations.ambyte, fixtures/lang/collections-slot/ReadSlot.ambyte | Places that differ only at run time are left to candidate normalization |
| COLL-TP-042 | implemented | Lower a slot operation to an admitted candidate | COLL-REQ-012 | Requests keep authored order under the input's owner path; support equals ruling W2's union (hand-listed); work is 24 by the reference preparation units (an add to a root collection costs 4, as the reference states); the requirement is `slot`, derived from the program, including an unexecuted branch; Echo's offer admits and the admitted bytes equal the candidate's; no offer, a content-only offer and a foreign semantic digest refuse | restock_lowers_to_one_candidate_in_authored_request_order, candidate_support_is_exactly_what_the_requests_observe, candidate_work_follows_the_reference_preparation_schedule, a_read_only_operation_lowers_to_a_get_candidate, feature_use_is_derived_from_the_lowered_program, echo_with_the_collections_offer_admits_the_candidate, a_target_without_the_slot_capability_refuses_the_package, an_offer_for_other_semantics_is_refused, the_adapter_targets_echo_and_no_placeholder_target_remains, the_echo_offer_names_the_lawpack_semantics_and_the_slot_feature | crates/ambyte-syntax/tests/collections_slot_lowering.rs, fixtures/lang/collections-slot/echo-collections-offer.json, fixtures/lang/collections-slot/collections.lawpack.json | Compiler side only; Echo publishes and verifies the offer in echo#1125, echo#1126 and echo#948 |
| COLL-TP-043 | implemented | Refuse slot operations with no single-candidate form | COLL-REQ-012 | A slot effect under a branch or bounded loop is `SlotEffectUnderControl`, a typed refusal of the current lowering (not a language law, owner rulings 2026-12-07 W6) that names the current lowering, never reads the input and never runs the program; a computed field is `UnloweredPlace`; a missing key or a non-path owner is `InputMismatch`; two bound places that alias refuse with the codec's `DuplicateMutation`; too few requests refuse with `BoundExceeded`; an unknown intent is `UnknownIntent`; a basis other than the authored `basis input.anchor` is `BasisMismatch`; a read after `commit` is `AfterCommit`; an intent with no slot effect is `NoSlotOperation`; a `require` in the body, top level or inside a branch, is `UnloweredGuard` | a_slot_effect_under_an_unexecuted_branch_still_counts_as_use, a_field_that_is_not_a_literal_is_refused, an_input_that_does_not_bind_a_place_is_refused, an_owner_that_is_not_an_owner_path_is_refused, bound_values_that_alias_one_place_are_refused_by_normalization, a_request_limit_below_the_operation_is_refused, an_unknown_intent_is_refused, a_basis_other_than_the_authored_basis_is_refused, a_read_after_commit_is_refused, an_intent_without_slot_effects_is_refused, a_guard_in_a_slot_operation_is_refused, a_guard_nested_in_a_branch_is_refused, an_effect_outside_the_collections_lawpack_is_refused_top_level_and_nested, a_written_value_that_is_neither_literal_nor_input_is_refused, an_intent_without_an_authored_basis_has_no_basis_to_bind, a_collections_intent_that_breaks_source_law_is_refused_as_source_law, unsupported_control_flow_is_a_typed_refusal_of_the_current_lowering, control_flow_is_refused_before_any_input_is_read | crates/ambyte-syntax/tests/collections_slot_lowering.rs | Refusals happen before any byte is emitted; `MixedEffects` (top level and nested), `UnloweredValue`, `SourceLaw` and the missing-basis `BasisMismatch` have specimens; `UnauthenticatedLawpack` is defensive and unreachable through the public API (the effect-signature table is private). The authored `budget` is not compared with `binding.limits`: they count different units (Core evaluation versus collections work), and the codec checks the candidate against `binding.limits`. A literal owner is not yet lowered |
| COLL-TP-044 | implemented | Build and copy a payload focus description | COLL-REQ-013 | No state change; plain data with no world binding; `get` adds no support or work beyond one slot observation | building_and_copying_a_description_observes_and_grants_nothing, a_description_is_not_bound_to_the_world_it_was_built_beside, get_records_exactly_the_named_observation_and_no_other_read | crates/ambyte-collections-model/tests/payload_focus.rs | RED: unresolved `PayloadFocus` at 7f0466a5 |
| COLL-TP-045 | implemented | Put/get laws through a description | COLL-REQ-013 | get and replace name `Slot(place)` and, when nested, `Owner(owner)`, exactly the support recorded; put-get reads the put value next snapshot only; same-value put still stales older readings; two puts refuse | replace_names_the_same_observation_as_get, a_nested_focus_names_its_owner_and_slot_observations, a_nested_replace_records_exactly_the_named_observations, put_then_get_reads_the_put_value_in_the_next_snapshot_only, a_same_value_put_is_still_a_write, two_puts_through_one_description_are_two_exclusive_mutations | crates/ambyte-collections-model/tests/payload_focus.rs | Model only |
| COLL-TP-046 | implemented | Flat `ReplaceRange` through the public compiler path | COLL-REQ-013 | Exactly one Core effect, `text.readFact` on `input.address`; Target IR bytes equal the pre-existing golden; one root-focus observation per authored read (correspondence documented, not tested) | the_flat_operation_keeps_its_bytes_and_its_one_read, get_records_exactly_the_named_observation_and_no_other_read | crates/ambyte-syntax/tests/flat_payload_focus.rs, crates/ambyte-collections-model/tests/payload_focus.rs, fixtures/lang/bounded-read/ReplaceRange.ambyte | Golden predates #292; the byte check is a baseline guard, not a RED case |

The public API denies missing documentation. Enabling that lint before writing
the reference produced 41 missing-documentation errors; this is documentation
validation, not behavioral RED. The completed reference passes the lint and
three doctests. The topic registry accepts named Rust test functions, so its
evidence column names the companion public-API fixtures. The doctests execute
snapshot preparation/admission, complete typed content publication, and metadata
agreement through the public API. The same
124 model tests also pass in the optimized profile. Flattening content
normalization's outer action match preserves its charge/order behavior; the
existing content fixtures and calibrated assertions cover that mechanical change.

Rust 1.96 coverage instrumentation over all ten package test binaries reports
721 of 733 model source lines executed (98.36%). The contract and world-origin
modules each reach 100% line coverage. The report inventories all nine source
files and retains matching binaries, profiles, and source hashes outside Git.
Doctests and test-source lines are excluded from that measurement. Branch
coverage was not instrumented, and this package result does not establish the
workspace coverage floor or replace semantic assertion calibration. The seven
unexecuted model functions are checked-arithmetic error closures behind the
finite request, membership, history, and work-unit envelopes; those checks remain.

At source checkpoint `18815d56011859df83cdde731b2937e15cef70d3`, the complete
Linux workspace test run plus the twelve public `xtask` verification commands
executes 43,042 of 49,575 source lines (86.82%). The test-only measurement is
42,694 of 49,575 (86.12%). Both reports include inline test modules but exclude
separate test files; neither measures doctests or branch coverage. All nine model
source files and 89 existing source files are present. The existing files are
unchanged from base `66bf6bac369f67e32ddaee099c3198bd30f885a1`; their measured
coverage is 42,321 of 48,842 lines (86.65%). This is a candidate measurement,
not an execution of the base revision. The workspace's 90% target remains unmet.
Raw profiles, coverage maps, tool/source/object hashes, driver versions, and
both measurements are retained losslessly outside Git.

The whole workspace also passes `cargo +1.96.0 test --workspace --all-features
--release --locked`, including doctests. Exact-checkpoint
[CI run 42561511241](https://github.com/ambyte-lang/ambyte/actions/runs/42561511241)
passes both pinned `cargo-deny` checks: the root workspace and the provider guest
workspace. These checks do not replace acceptance or independent review.

The 22 contract-agreement fixtures were written against a no-check scaffold;
all 22 failed at behavior assertions before implementation. The completed checker
passes them alongside the 98 prior model cases. Its output is checked metadata,
not a decoded wire body, published semantic digest, observation capability,
candidate, or execution receipt. It has no world/provider/I/O access.
Nine selected mutations were each detected by their designated behavior
assertions: accepting an unknown version or semantic coordinate, ignoring the
semantic digest, ignoring feature order, omitting traversal's prerequisite,
checking the offer first, reversing missing-feature selection, granting unused
offered features, and ignoring unknown features. The source was restored and
the package cache invalidated before the 120-case suite and strict Clippy passed.
Verbatim output, the finite TypeScript driver, and exact before/after sources
are retained outside Git. This does not calibrate the downstream byte codec.

Failure-attribution fixtures specify logical subjects and phase precedence
before implementation. The initial scaffold retained the old decisions and
reported every subject as `Operation`: 19 assertions failed and the foreign-basis
control passed. The normalized-duplicate work case also failed on its category:
an early duplicate hid the work required to select the canonical duplicate.
Twenty public-API cases now pass. Their logical subject is attached to the
whole-operation refusal; no compiler source-span adapter is present.

Twelve bounded calibration mutations were each detected by their designated
behavior assertion: first duplicate instead of least duplicate, ensure before
exclusive normalization, largest conflicting content ID, reversed domain order,
content before membership, domains before corroboration, omitted origin check,
largest overfull collection, authored edge order, capacity before owner survival,
closure before integrity, and reversed support order. Each run cleaned only this
crate's shared target artifacts before compiling. Original sources were restored
and all 98 focused cases plus strict Clippy passed afterward. This calibration
covers the selected failure-precedence rules. Content calibration and the
capacity, empty-range, and owner-survival corpus calibration are recorded below.
These bounded campaigns do not establish exhaustive assertion calibration.

Six additional mutable-law mutations are detected by their designated
`conformance` fixtures: omit snapshot emptiness, permit a new owner and child
together, erase children on payload replacement, skip evidence for an equal
payload write, report payloads as traversal keys, and read buffered mutations.
The first two fail their expected refusal; the equal-write fault fails the
stale-reading refusal. The remaining faults fail exact state or reading
comparisons. Each isolated command is `cargo +1.96.0 test -p
ambyte-collections-model --test conformance --locked -- --exact TEST_NAME`.
Before/after source pairs and verbatim diagnostics are retained outside Git.
All 26 crate files match the source manifest after restoration, and all 124
model tests pass in both debug and optimized profiles. This campaign calibrates
these six mutable-law assertions; it does not establish exhaustive calibration.

Verbatim evidence, exact source hashes, original/mutated source pairs, and the
finite TypeScript driver are retained outside Git. The initial failure-attribution
driver failed during Node type stripping, before executing a model test; that
setup failure is retained separately and is not behavioral RED. The successful
focused command is `cargo +1.96.0 test -p ambyte-collections-model --test
failure_attribution --locked`; the restored suite uses `--tests --locked`.

Immutable-content fixtures use the symbolic-ID contract and exact costs
in `collections-reference-v1.md`. A leaf ensure costs six, two identical leaf
ensures cost nine and publish one node, and a new one-edge parent plus leaf costs
15. Missing, mistyped, cyclic, conflicting, oversized, and stale-basis proposals
must refuse without changing mutable or immutable state. Weak names stay inert.

| ID | Status | Scenario | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| COLL-TP-031 | implemented | Content link bound and whole-operation work | COLL-REQ-004, COLL-REQ-005 | A fifth link refuses before copying, exact cost succeeds and one-short refuses atomically | a_fifth_content_link_refuses_before_copying, a_leaf_ensure_uses_six_work_units, a_leaf_ensure_refuses_one_unit_short_without_publication | crates/ambyte-collections-model/tests/immutable_content.rs | Catalog and history bounds are covered by COLL-TP-034 |
| COLL-TP-032 | implemented | Content closure stays on the captured basis | COLL-REQ-002, COLL-REQ-005 | Later child insertion cannot repair a missing child, an established typed child supports a parent, identical concurrent ensures publish once, conflicting ensures refuse | later_child_insertion_does_not_repair_a_missing_basis_child, an_existing_typed_child_can_support_a_new_parent, identical_concurrent_ensures_publish_once, conflicting_concurrent_ensures_refuse_the_second_admission | crates/ambyte-collections-model/tests/content_admission.rs | Immutable state only grows through validated ensures |
| COLL-TP-033 | implemented | Joint mutable and immutable admission | COLL-REQ-003, COLL-REQ-005 | A failure in either namespace prevents publication in both, weak names do not read mutable slots | a_mutable_capacity_failure_prevents_content_publication, a_content_failure_prevents_mutable_publication, a_mutable_name_is_inert_immutable_data | crates/ambyte-collections-model/tests/immutable_content.rs | No intermediate application-state changes |
| COLL-TP-034 | implemented | Content storage and history bounds | COLL-REQ-004, COLL-REQ-005 | Four links and 64 nodes fit, a 65th node refuses, exhausted history permits existing identical content but refuses new publication | four_content_links_are_admitted, sixty_four_content_nodes_fit, a_sixty_fifth_live_content_node_refuses, an_existing_ensure_can_be_corroborated_after_history_exhaustion, new_content_refuses_after_history_exhaustion | crates/ambyte-collections-model/tests/content_admission.rs | Storage is bounded independently of mutable membership |

The first immutable-content RED run failed 13 behavior assertions and passed the
mutable-capacity control. The publication suite's initial RED run stopped at its
11 seed-publication assertions. Those failures demonstrate the missing public
ensure path, not calibration of deeper concurrent/closure assertions. All 25
content cases now execute their assertions successfully.

Seventeen later content mutations each fail a designated behavior assertion:
ignore live identity conflicts, accept a changed kind, use the live closure
basis, drop captured content, republish identical content, erase content during
mutable writes, allow a 65th node, reject a 64th node, reject four links, allow
five links, refuse an idempotent ensure after history exhaustion, admit new
content after exhaustion, skip edge kinds, skip cycle detection, publish content
before member validation, publish members before content validation, and charge
publication work after writing. Seed publication succeeds for the selected
later-behavior checks. The exact-limit cases deliberately fail at their primary
preparation/admission operation. Unrelated failures in a mutation run do not
count as calibration of later assertions.

The three early-publication faults retain the expected refusal category but fail
the final exact-snapshot comparison. This demonstrates why a refusal kind alone
cannot establish atomicity. The focused command is `cargo +1.96.0 test -p
ambyte-collections-model --test content_admission --test immutable_content
--locked --no-fail-fast`. The driver restores all three affected source files
and invalidates this package's artifacts between variants. The restored
124-test model suite and strict Clippy pass. Verbatim diagnostics, original and
mutated source pairs, source hashes, and the bounded TypeScript driver are
retained outside Git. These selected failures do not establish exhaustive
mutation coverage or production content correctness.

Nested evaluation uses explicit request groups. Groups retain the same basis,
work meter, scan count, and whole-candidate normalizer. Each group entry costs
one work unit; group nodes count toward the 64-request envelope. Four nested
groups are admitted, a fifth refuses before evaluation. For two traversals of
one root member under two group nodes, the first rejecting the payload and the
second selecting it, preparation costs 11 and corroboration costs two. Budget
13 succeeds, 12 refuses, and a shared scan limit of one refuses as incomplete.

| ID | Status | Scenario | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| COLL-TP-030 | implemented | Nested candidates preserve operation scope | COLL-REQ-002, COLL-REQ-003, COLL-REQ-004 | Nested reads use the original snapshot, aliases refuse globally, full-collection exchange uses final count, all nested nodes share bounds | nested_reads_ignore_buffered_writes, exclusive_aliases_across_groups_refuse, nested_exchange_uses_whole_candidate_capacity, four_groups_preserve_the_leaf_observation, a_fifth_group_refuses_before_evaluation, sixty_four_nodes_include_group_overhead, nested_nodes_cannot_hide_a_sixty_fifth_request | crates/ambyte-collections-model/tests/nested_evaluation.rs | Reference request groups do not add a compiler language feature |

| ID | Status | Scenario | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| COLL-TP-029 | implemented | Different worlds reuse numeric versions | COLL-REQ-002 | Candidate from another world refuses even when membership or versions are equal, same-world snapshot clones remain admissible | a_reading_from_another_world_cannot_be_corroborated, equal_membership_does_not_transfer_mutation_authority, an_empty_candidate_still_belongs_to_its_world, cloning_a_snapshot_preserves_its_origin | crates/ambyte-collections-model/tests/basis_binding.rs | Model origin binding is distinct from production wire identity |

Structural-bound cases are specified before their implementation. V1 admits at
most 64 live members, 64 requests per operation, four owner-path components,
and 128 successful mutating admissions per world. Constructors reject duplicate
places, orphaned members, and over-capacity collections. Model bounds are distinct
from operation work exhaustion; a refused candidate preserves all live state.

| ID | Status | Scenario | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| COLL-TP-026 | implemented | Exact structural limits and one beyond | COLL-REQ-001, COLL-REQ-004 | 64 members and requests pass, 65 refuse, depth four passes, depth five refuses before copying | initial_state_preserves_exactly_sixty_four_members, initial_state_refuses_a_sixty_fifth_member, sixty_four_requests_keep_their_observations, a_sixty_fifth_request_refuses_before_evaluation, adding_a_sixty_fifth_live_member_is_atomic_refusal, four_owner_components_are_representable, a_fifth_owner_component_refuses, a_fifth_owner_collection_refuses | crates/ambyte-collections-model/tests/structural_bounds.rs | Fixed small-model envelope, not production limits |
| COLL-TP-027 | implemented | Invalid initial world | COLL-REQ-001, COLL-REQ-003 | Duplicate place, missing owner and collection over capacity return distinct typed failures | initial_state_refuses_duplicate_places, initial_state_refuses_an_orphan, initial_state_refuses_collection_over_capacity, initial_state_accepts_a_child_before_its_owner | crates/ambyte-collections-model/tests/structural_bounds.rs | Constructor input establishes model invariants |
| COLL-TP-028 | implemented | Finite version history | COLL-REQ-002, COLL-REQ-004 | Admission 128 succeeds, 129 refuses without state change, read-only corroboration still succeeds | the_one_hundred_twenty_ninth_mutation_refuses, read_only_admission_survives_exhausted_mutation_history, refused_operations_do_not_consume_mutation_history | crates/ambyte-collections-model/tests/structural_bounds.rs | Refused operations do not advance history |
| COLL-TP-047 | implemented | Empty, maximum and filtered scans with excluded payloads, foreign or partial evidence and independent resource limits | COLL-REQ-014 | Ordered storage keys, exact support and typed refusal | traversal_fold_requires_both_features, empty_and_maximum_keep_the_range_and_each_inspection, removing_equal_bytes_uses_storage_keys_and_retains_excluded_payloads, empty_filter_still_charges_all_physical_reads, incomplete_foreign_and_malformed_evidence_refuse, traversal_requires_explicit_compatible_offer_and_refuses_slot_lowering, nested_scans_cannot_reset_the_operation_limits, missing_commit_cannot_authorize_removal, removal_source_requires_every_failure_arm, removal_lowering_rechecks_each_commit_arm, unavailable_is_distinct_from_partial_coverage, duplicate_anchor_cannot_hide_a_substituted_basis | crates/ambyte-syntax/tests/collections_slot_lowering/traversal.rs | Compiler only |
| COLL-TP-048 | implemented | Emit reading and candidate for a filtered removal only on a compatible offer | COLL-REQ-014 | Canonical artifacts preserve keys, range, rejected rows, empty support and exact work. Slot-only consumer refuses both | emitted_obligations_refuse_slot_only_consumers | crates/ambyte-syntax/tests/collections_slot_lowering/traversal.rs | No provider execution |
| COLL-TP-049 | implemented | The provider, resource, contract, and profile must match the trusted offer | COLL-REQ-014 | Reject swapped offer bytes and another target profile | refuses_untrusted_or_foreign_offers | crates/ambyte-syntax/tests/collections_slot_lowering/offer.rs | Fixture provider only |
| COLL-TP-050 | implemented | A bound offer targets another operation profile | COLL-REQ-014 | Distinguish a profile mismatch from a missing feature | admission_distinguishes_foreign_profiles_from_missing_features | crates/ambyte-syntax/tests/collections_slot_lowering/offer.rs | Compiler only |
| COLL-TP-051 | implemented | Full exchange, stable owner and fixed-basis observations | COLL-REQ-015 | Validate only the complete proposal. Keep exact readings, aggregate counts and work | full_exchange, identity_and_failure_maps_are_exact | crates/ambyte-syntax/tests/collections_slot_lowering/membership.rs | No production execution |
| COLL-TP-052 | implemented | Exclusive mutations, bounded work, domain, survival, and capacity failures | COLL-REQ-015 | Preserve subject and precedence | refusal_order, owner_rules, canonical_domains_precede_capacity | crates/ambyte-syntax/tests/collections_slot_lowering/membership.rs | Compiler only |
| COLL-TP-053 | implemented | No capability downgrade or payload ownership transfer | COLL-REQ-015 | Old consumers and malformed payloads refuse | no_downgrade, point_only_still_requires_membership, reject_structural_payloads_and_inconsistent_basis | crates/ambyte-syntax/tests/collections_slot_lowering/membership.rs | No target support |
| COLL-TP-054 | implemented | Malformed snapshot extents in both orders | COLL-REQ-015 | Bounds precede collection mismatches, then evidence failures. Duplicate keys fail even within capacity | snapshot_refusal_precedence, duplicate_key_within_capacity | crates/ambyte-syntax/tests/collections_slot_lowering/membership.rs | Compiler only |

RED/GREEN evidence must name the actual command, source revision, fixture, and
failure. Setup failures do not establish behavioral RED. Mutation calibration
must show that each broken interpretation is caught by a relevant independent
oracle, rather than by an unrelated setup or parser failure.

Generated mutable traces use seeds 159, 296, 290, and 201400007, printed by the
guarded launch command before test execution. Each seed generates 64 cases:
capacity, empty-range scheduling, owner survival, and random-walk families.
Every case uses six places across three collections, two actors, at most 24
steps and four requests per preparation. Capacity is one or two; payloads are
small signed integers. Preparation replaces that actor's prior pending attempt;
commit without a pending attempt is a no-op schedule step. Limits remain high
enough for this envelope; exact work/scan exhaustion is tested separately.

The oracle uses a six-element optional-value array and committed request history.
It independently calculates fixed-basis readings, request domains, interference,
and final membership. It never calls model support or validation helpers. After
each admission it checks capacity, ownership, exact expected membership, and
full-snapshot equality on refusal. This is a finite sequential schedule explorer,
not a production concurrent runtime or immutable-content generator.

For a disagreement, delete initial members, schedule steps, and individual
requests while preserving the same violation class. The reducer permits at
most 16,384 trial replays and reports whether no single deletion remains. This
is deletion-minimality in the stated reduction space, not globally shortest
input or proof over all schedules. Retain the original seed/case and complete
reduced trace. Tests perform no file/network I/O; output is captured by the
guarded runner's bounded log. Each case has at most 126 removable elements, so
the restart-on-success reduction plus final fixed-point check fits the declared
replay bound. The guarded suite has a 120-second timeout.

The three omitted guards each failed both the generated-corpus assertion and
their named replay assertion. Seed 159 cases 0, 1, and 2 reduced to the retained
fixtures in `tests/traces/regressions.rs`, after 12, 11, and 11 replay trials.
The capacity trace adds a second member to a capacity-one collection. The range
trace inserts a payload excluded by the original empty selection, which still
invalidates that reading. The ownership trace removes an empty owner while
adding its child. Removing any single retained member, step, or request no
longer exposes the same violation in a valid trace.

The focused RED command is `cargo +1.96.0 test -p ambyte-collections-model
--test trace_corpus --locked` against each deliberately mutated model. Restored
sources pass `cargo +1.96.0 test -p ambyte-collections-model --tests --locked`:
124 tests, including 256 generated traces and the three replay fixtures.
Strict package Clippy also passes. Each mutation and the restored run invalidated
this package's cached artifacts. Original/mutated sources, reduced output,
source manifests, and the finite TypeScript calibration driver are retained
outside Git. These three detected mutations establish their named oracles;
they do not establish complete assertion calibration or exhaustive scheduling.

The required repository gate remains `cargo xtask verify`; local
execution uses the shared guarded Docker worker and project resource budget.
