# Core IR Test Plan

## Checked integer operation identity (#263)

| ID | Status | Requirement | Source |
| --- | --- | --- | --- |
| COREIR-REQ-041 | implemented | Checked integer operations use generic Core calls `core.integer.checked*` and require `core.option/v1`, because they return `Option<T>`; a missing capability fails Core integrity before encoding. `core.integer.min` and `core.integer.max` need no capability. | issue #263 |

| ID | Status | Category | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| COREIR-TP-061 | implemented | Checked capability | COREIR-REQ-041 | Specified: stripping `core.option/v1` from a module with a checked call refuses structured Core integrity with `InvalidDefinition`. | target_rechecks_integer_signatures_and_capability | crates/ambyte-syntax/tests/checked_arithmetic.rs | No Core expression variant or ABI field is added. |

## Option operation identity (#261)

| ID | Status | Requirement | Source |
| --- | --- | --- | --- |
| COREIR-REQ-040 | implemented | Option operations use typed generic Core calls `core.option.*` and require `core.option/v1`; canonical bytes retain operation, item coordinate, operands and capability. Missing capability refuses before encoding. | issue #261 |

| ID | Status | Category | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| COREIR-TP-060 | implemented | Option identity | COREIR-REQ-040 | Specified: repeat compilation preserves bytes; changing the operation or item coordinate moves identity; stripping the capability refuses structured Core integrity with `InvalidDefinition`; the reviewed Core golden for the Option and enum specimen matches. | option_identity_is_repeatable_and_capability_bound, core_goldens_match_executable_encoder | crates/ambyte-syntax/tests/source_options.rs, xtask/src/tests.rs, fixtures/core/canonical/option-spine.core.cbor | Core golden pins the canonical bytes. Mutation-checked: removing the capability check turns the identity test red. |

## Bounded list operation identity (#289)

| ID | Status | Requirement | Source |
| --- | --- | --- | --- |
| COREIR-REQ-034 | implemented | List operations use typed generic Core calls and require `core.list/v1`; canonical bytes retain operation, operand coordinates, operands and capability. Missing capability refuses before encoding. | issue #289 |

| ID | Status | Category | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| COREIR-TP-045 | implemented | List identity | COREIR-REQ-034 | Repeat compilation preserves bytes; operand/operation changes alter identity; stripping the capability refuses structured Core integrity. | bounded_list_capability_is_required_for_canonical_encoding, bounded_list_identity_changes_with_operands_and_unknown_capabilities_refuse, bounded_lists_accumulate_through_invariant_fold_state | crates/ambyte-syntax/tests/bounded_list_operations.rs | Unknown capabilities remain explicit target refusals. |

Status: current verification design for the Core semantic model, CDDL schema,
canonical encoder, and reviewed Core golden artifacts.

## Scope

In scope:

- `edict.core/v1` semantic model boundaries;
- normative CDDL declarations in `docs/abi/edict-core.cddl`;
- local-reference normalization shape;
- input-constraint and predicate-tree shape;
- reference canonical encoder and digest behavior for the current in-memory Core
  module model;
- require-failure arm encoding for terminal obstruction and preserved
  obstruction continuation;
- canonical byte validation through decode and re-encode stability, including a
  deterministic nesting limit for adversarial canonical values;
- reviewed Core golden bytes and exact digest fixtures produced from the
  executable encoder;
- explicit non-claim that the Core module schema freezes no self-hash, target
  IR, or admission bundles;
- deterministic contract metadata linking this shelf to executable tests.

Out of scope:

- full source-to-Core language coverage;
- target-profile lowering;
- bundle/admission validation.

## Requirements

| ID | Status | Requirement | Source |
| --- | --- | --- | --- |
| COREIR-REQ-001 | implemented | Core modules are semantic artifacts with `apiVersion: "edict.core/v1"`, imports, types, intents, and required Core capabilities. | docs/abi/edict-core.cddl, issue #3 |
| COREIR-REQ-002 | implemented | Core type schema covers bounded scalars, records, variants, options, lists, maps, and capability references. | docs/abi/edict-core.cddl, issue #3 |
| COREIR-REQ-003 | implemented | Core expressions and predicates are separate schema families. | docs/abi/edict-core.cddl, issue #3 |
| COREIR-REQ-004 | implemented | Core blocks/nodes represent ordered semantic execution with locals, effects, guards, branches, bounded loops, match blocks, proof obligations, and a result expression. | docs/abi/edict-core.cddl, issue #3 |
| COREIR-REQ-005 | implemented | Local references carry alpha-stable identity through `local-ref` with `alphaName`; source binder spelling is not identity. | docs/abi/edict-core.cddl, issue #3 |
| COREIR-REQ-006 | implemented | Input constraints carry predicate trees, not validator coordinate strings. | docs/abi/edict-core.cddl, EDICT-CORE-WHERE-HASH-001 |
| COREIR-REQ-007 | implemented | The Core module schema does not embed a self-hash, reviewed golden bytes, exact Core digests, target IR, or admission bundles. | ROADMAP.md, docs/abi/edict-core.cddl |
| COREIR-REQ-008 | implemented | `docs/abi/edict-core.cddl` is the normative machine-readable schema for `edict.core/v1`. | docs/abi/edict-core.cddl, issue #19 |
| COREIR-REQ-009 | implemented | Core states the required operation profile; verified operation mode is external verifier/admission evidence, not a Core field. | docs/abi/edict-core.cddl, EDICT-CORE-VERIFIED-EXTERNAL-001 |
| COREIR-REQ-010 | implemented | Accepted and rejected Core schema-shape fixtures are checked against the CDDL declarations. | docs/abi/edict-core.cddl, issue #19 |
| COREIR-REQ-011 | implemented | Edict-authored lawpack pure helper bodies use a pure `core-fn-body` shape, not the effect-capable `core-block` node algebra. | docs/abi/edict-core.cddl, docs/abi/edict-lawpack.cddl |
| COREIR-REQ-012 | implemented | Core modules have a reference `edict.canonical-cbor/v1` encoder that emits deterministic bytes from semantic Core values. | issue #21, crates/ambyte-syntax/src/canonical.rs |
| COREIR-REQ-013 | implemented | Canonical Core bytes can be decoded to a canonical value and re-encoded without byte changes; non-canonical encodings reject. | issue #21, crates/ambyte-syntax/src/canonical.rs |
| COREIR-REQ-014 | implemented | Reviewed Core golden byte fixtures and exact digest fixtures are produced from the executable canonical encoder and checked for stability. | issue #22, docs/SPEC_continuum-contract-bundle-v1.md |
| COREIR-REQ-015 | implemented | The Rust Core IR model and reference canonical encoder represent the first supported semantic effect-node shape. | issue #62, docs/abi/edict-core.cddl |
| COREIR-REQ-016 | implemented | The Rust Core IR model and reference canonical encoder represent `require` nodes with distinct terminal and preserved-obstruction failure arms. | issue #129, docs/abi/edict-core.cddl |
| COREIR-REQ-017 | implemented | Canonical encoding and decoding accept values through the public `MAX_CANONICAL_NESTING_DEPTH` of 128 nested containers and reject the next level with stable `CanonicalErrorKind::NestingLimitExceeded`, without changing canonical Core bytes or digests below the limit. | issue #146, crates/ambyte-syntax/src/canonical.rs |
| COREIR-REQ-018 | implemented | A Core intent may bind one optional typed basis expression. The expression participates in canonical bytes and digest when present, while the absent representation preserves existing `basis none` Core bytes. | docs/SPEC_edict-language-v1.md, docs/abi/edict-core.cddl |
| COREIR-REQ-019 | implemented | Core integer type and value identity preserves exact supported width and signedness, and canonical encoding rejects values outside the declared integer domain. | docs/SPEC_edict-language-v1.md, EDICT-LANG-INTLIT-001 |
| COREIR-REQ-020 | implemented | Core represents typed external-action requests as deterministic non-callable data and requires each request operation to remain in the exact digest-locked capability-import closure before canonical identity exists. | issue #172, docs/abi/edict-core.cddl |
| COREIR-REQ-021 | implemented | A Core branch may carry one optional result binding; when present, the selected block result becomes that local and the binding participates in canonical Core identity. | issue #192, docs/abi/edict-core.cddl |
| COREIR-REQ-022 | implemented | Core byte types may carry an optional minimum in addition to their required maximum; exact source lengths lower as equal minimum and maximum, while max-only types omit the minimum and retain their prior canonical shape. | issue #200, docs/abi/edict-core.cddl |
| COREIR-REQ-023 | implemented | Every byte interval coordinate emitted by Core type lowering resolves back to the same bounded Core type, including distinct minimum and maximum bounds. | issue #201 |
| COREIR-REQ-024 | implemented | Structural Core type compatibility accepts the same maximum type depth as imported compiler type resolution and fails closed beyond that shared bound. | issue #201 |
| COREIR-REQ-025 | implemented | Every Core type reference classifies without module state as intrinsic, canonical self-describing structural syntax, or a named reference. Canonical structural records use sorted identifier fields and recursively canonical child references; malformed, duplicate, non-canonical, or over-depth constructors fail closed. | issue #201 |
| COREIR-REQ-026 | implemented | Intrinsic and canonical structural references resolve from their own fixed syntax and may not appear as `core.types` keys. Only named definitions occupy the table, so callers cannot shadow or redefine self-describing Core identity before canonical encoding or Target artifact construction. | issue #201 |
| COREIR-REQ-027 | implemented | One authoritative module-level type-integrity judgment validates every named definition, including valid unused definitions, and every graph-carried type reference before raw Core can produce canonical bytes, a digest, Target IR, or a result projection. The judgment exposes a structured failure kind and path and mints an opaque validated-Core witness. | issue #201, docs/SPEC_edict-language-v1.md |
| COREIR-REQ-028 | implemented | Core type depth is measured over the fully expanded acyclic semantic graph. Named references consume no structural edge or reset the remaining budget; every memoized named result records a context-free expansion height, and validity is independent of table order, root order, and prior traversal. Exactly depth 128 is valid and depth 129 rejects. | issue #201, docs/SPEC_edict-language-v1.md |

## Fixtures

| Fixture | Purpose | Oracle |
| --- | --- | --- |
| docs/abi/edict-core.cddl | Normative Core semantic schema. | Required semantic declarations exist and forbidden byte/hash freeze fields are absent. |
| fixtures/lang/bounds/bounded-hello.ambyte | Initial pure local-record source-to-Core fixture. | Compiled Core module canonicalizes deterministically and produces the reviewed Core golden artifacts. |
| fixtures/core/canonical/statement-branch.core.hex | Test-owned reviewed canonical bytes for the inline `STATEMENT_BRANCH` source in `canonical_encoding.rs`, represented as lowercase hex for text review. | The decoded branch omits `binding`, and the executable encoder reproduces every byte; this fixture is not managed by `cargo xtask core-goldens`. |
| fixtures/core/canonical/statement-branch.core.sha256 | Test-owned reviewed digest for the inline `STATEMENT_BRANCH` source in `canonical_encoding.rs`. | The executable Core digest reproduces the exact digest committed by the reviewed bytes; this fixture is not managed by `cargo xtask core-goldens`. |
| fixtures/lang/external-actions/workspace-snapshot.ambyte | Typed external-request source-to-Core fixture. | Compiled Core preserves the complete request and exact capability closure in generated canonical bytes. |
| fixtures/core/schema/accepted/core-module-minimal.fields | Accepted Core module field-shape fixture. | Required `core-module` fields are present and no unknown fields appear. |
| fixtures/core/schema/accepted/core-intent-minimal.fields | Accepted Core intent field-shape fixture. | Required `core-intent` fields are present and no unknown fields appear. |
| fixtures/core/schema/accepted/core-fn-body-minimal.fields | Accepted pure Core function body field-shape fixture. | Required `core-fn-body` fields are present and no unknown fields appear. |
| fixtures/core/schema/rejected/core-module-missing-intents.fields | Rejected Core module field-shape fixture. | Missing required `intents` rejects. |
| fixtures/core/schema/rejected/local-ref-missing-alpha-name.fields | Rejected local reference field-shape fixture. | Missing required `alphaName` rejects. |
| fixtures/core/schema/rejected/core-intent-unknown-verified-mode.fields | Rejected Core intent field-shape fixture. | External verifier evidence field rejects as non-Core. |
| fixtures/core/schema/rejected/core-fn-body-effect-node-field.fields | Rejected pure Core function body field-shape fixture. | Effect-capable `nodes` field rejects as non-Core helper body shape. |
| fixtures/core/canonical/bounded-hello.core.cbor | Reviewed canonical Core byte fixture for the initial pure local-record source fixture. | Executable Core encoding exactly matches the checked-in byte fixture. |
| fixtures/core/canonical/bounded-hello.core.sha256 | Exact reviewed Core module digest for the initial pure local-record source fixture. | Domain-separated executable Core digest exactly matches the checked-in review rendering. |
| fixtures/core/canonical/workspace-snapshot.core.cbor | Reviewed canonical Core byte fixture for the typed workspace-snapshot request. | `cargo xtask core-goldens --check` compares the checked-in bytes to executable regeneration. |
| fixtures/core/canonical/workspace-snapshot.core.sha256 | Exact reviewed Core module digest for the typed workspace-snapshot request. | `cargo xtask core-goldens --check` compares the checked-in review digest to executable regeneration. |

## Test Cases

| ID | Status | Category | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| COREIR-TP-001 | implemented | Golden path | COREIR-REQ-001, COREIR-REQ-002, COREIR-REQ-003, COREIR-REQ-004, COREIR-REQ-005, COREIR-REQ-006, COREIR-REQ-008, COREIR-REQ-009, COREIR-REQ-011 | `edict-core.cddl` contains the required module, type, intent, block, node, expression, predicate, function-body, input-constraint, local-ref, alpha-name, and operation-profile declarations. | core_cddl_declares_v1_semantic_model | docs/abi/edict-core.cddl | Static schema contract regression. |
| COREIR-TP-002 | implemented | Boundary guard | COREIR-REQ-007 | `edict-core.cddl` contains no fields that freeze self-hash, byte, digest, target, or admission artifacts. | core_cddl_has_no_digest_freeze_fields | docs/abi/edict-core.cddl | Golden byte and digest fixtures live outside the Core schema. |
| COREIR-TP-003 | implemented | Contract graph | COREIR-REQ-001, COREIR-REQ-002, COREIR-REQ-003, COREIR-REQ-004, COREIR-REQ-005, COREIR-REQ-006, COREIR-REQ-007, COREIR-REQ-008, COREIR-REQ-009, COREIR-REQ-010, COREIR-REQ-011 | The topic shelf resolves requirement IDs, case IDs, sources, evidence test names, fixtures, and local links. | contract_graph_is_valid | docs/abi/edict-core.cddl | Executed by `cargo xtask contract-check` and `cargo xtask verify`. |
| COREIR-TP-004 | implemented | Schema validation | COREIR-REQ-008, COREIR-REQ-010, COREIR-REQ-011 | Accepted and rejected Core field-shape fixtures validate against the required and allowed fields extracted from `edict-core.cddl`. | core_schema_shape_fixtures_match_cddl | fixtures/core/schema/accepted/core-module-minimal.fields, fixtures/core/schema/accepted/core-intent-minimal.fields, fixtures/core/schema/accepted/core-fn-body-minimal.fields, fixtures/core/schema/rejected/core-module-missing-intents.fields, fixtures/core/schema/rejected/local-ref-missing-alpha-name.fields, fixtures/core/schema/rejected/core-intent-unknown-verified-mode.fields, fixtures/core/schema/rejected/core-fn-body-effect-node-field.fields | Lightweight schema-shape validation, not full CDDL instance validation. |
| COREIR-TP-005 | planned | Schema validation | COREIR-REQ-008 | Accepted and rejected Core instance fixtures validate against the CDDL through a complete CDDL validator. | - | - | Deferred until the validator harness exists. |
| COREIR-TP-006 | implemented | Golden artifact | COREIR-REQ-014 | Reviewed golden bytes and exact digest fixtures are produced from the executable encoder. | reviewed_core_golden_bytes_match_executable_encoder, reviewed_core_digest_matches_exact_fixture | fixtures/core/canonical/bounded-hello.core.cbor, fixtures/core/canonical/bounded-hello.core.sha256 | Initial reviewed Core artifact check. |
| COREIR-TP-007 | implemented | Canonical encoding | COREIR-REQ-012 | Equivalent Core modules with maps constructed in different orders encode to the same bytes. | canonical_core_bytes_are_independent_of_map_construction_order | fixtures/lang/bounds/bounded-hello.ambyte | Tests map-order independence without freezing reviewed golden bytes. |
| COREIR-TP-008 | implemented | Canonical encoding | COREIR-REQ-012 | Mutating a semantic Core field changes canonical bytes. | canonical_core_bytes_change_when_core_meaning_changes | fixtures/lang/bounds/bounded-hello.ambyte | Tests mutation sensitivity without computing a digest. |
| COREIR-TP-009 | implemented | Canonical validation | COREIR-REQ-013 | Decoding canonical bytes and re-encoding them returns identical bytes; non-canonical bytes and duplicate map keys reject. | canonical_core_bytes_decode_and_reencode_stably, noncanonical_cbor_bytes_reject_with_stable_error_kind, canonical_cbor_rejects_duplicate_map_keys_on_encode | fixtures/lang/bounds/bounded-hello.ambyte | Encode and decode paths validate canonical byte shape. |
| COREIR-TP-010 | implemented | Alpha stability | COREIR-REQ-005, COREIR-REQ-012 | Source binder renaming that preserves Core local identity does not change canonical bytes. | canonical_core_bytes_are_source_alpha_rename_invariant | fixtures/lang/bounds/bounded-hello.ambyte | Tests source names do not enter Core identity. |
| COREIR-TP-011 | implemented | Platform independence | COREIR-REQ-012 | Canonical integer encodings use fixed CBOR width thresholds and big-endian multi-byte payloads. | canonical_cbor_integer_widths_are_platform_independent | - | Tests primitive encoder behavior, not a Core golden fixture. |
| COREIR-TP-012 | implemented | Canonical validation | COREIR-REQ-012, COREIR-REQ-013 | Core imports without resolved digests reject before canonical bytes are emitted. | canonical_core_rejects_unresolved_import_digest | fixtures/lang/bounds/bounded-hello.ambyte | Prevents floating imported semantics from entering the Core canonical preimage. |
| COREIR-TP-013 | implemented | Canonical encoding | COREIR-REQ-012 | Import alias spelling does not change canonical Core bytes when the resolved coordinate and digest are unchanged. | canonical_core_bytes_ignore_import_alias_spelling | fixtures/lang/bounds/bounded-hello.ambyte | Tests source-local import alias spelling is excluded from the Core canonical preimage. |
| COREIR-TP-014 | implemented | Canonical encoding | COREIR-REQ-012 | Reordering the same resolved Core imports does not change canonical bytes. | canonical_core_bytes_are_independent_of_import_order | fixtures/lang/bounds/bounded-hello.ambyte | Tests import declaration order is excluded from the Core canonical preimage. |
| COREIR-TP-015 | implemented | Alpha stability | COREIR-REQ-005, COREIR-REQ-012 | Source parameter renaming that preserves Core local identity does not change canonical bytes. | canonical_core_bytes_are_parameter_alpha_rename_invariant | fixtures/lang/bounds/bounded-hello.ambyte | Tests parameter source spelling does not enter Core identity. |
| COREIR-TP-016 | implemented | Canonical encoding | COREIR-REQ-012 | Reordering or duplicating the same required Core capability set does not change canonical bytes. | canonical_core_bytes_treat_required_capabilities_as_a_set | fixtures/lang/bounds/bounded-hello.ambyte | Tests capability flags are encoded as a canonical set. |
| COREIR-TP-017 | implemented | Canonical validation | COREIR-REQ-013 | Oversized declared CBOR collection lengths reject with a stable error instead of panicking or allocating from untrusted length. | oversized_cbor_array_length_returns_error_without_panicking | - | Tests public decode robustness for malformed canonical bytes. |
| COREIR-TP-018 | implemented | Canonical encoding | COREIR-REQ-012 | Uppercase and lowercase SHA-256 hex review forms encode to the same digest bytes. | canonical_core_bytes_normalize_digest_hex_case | fixtures/lang/bounds/bounded-hello.ambyte | Tests digest review rendering case does not affect canonical digest bytes. |
| COREIR-TP-019 | implemented | Canonical encoding | COREIR-REQ-012 | Reordering the same Core input constraints does not change canonical bytes. | canonical_core_bytes_are_independent_of_input_constraint_order | fixtures/lang/bounds/bounded-hello.ambyte | Tests coordinate-keyed constraint facts are sorted before encoding. |
| COREIR-TP-020 | implemented | Golden artifact | COREIR-REQ-014 | Core module digests are stable for equivalent canonical Core values and change when Core meaning changes. | core_module_digest_is_stable_for_equivalent_core_ordering, core_module_digest_changes_when_core_meaning_changes | fixtures/lang/bounds/bounded-hello.ambyte, fixtures/core/canonical/bounded-hello.core.sha256 | Tests digest stability and mutation sensitivity. |
| COREIR-TP-021 | implemented | Local identity | COREIR-REQ-005, COREIR-REQ-012, COREIR-REQ-014 | Changing a Core local identity changes canonical bytes and the Core module digest. | canonical_core_bytes_change_when_local_identity_changes, core_module_digest_changes_when_local_identity_changes | fixtures/lang/bounds/bounded-hello.ambyte, fixtures/core/canonical/bounded-hello.core.sha256 | Tests compiler-owned local `id` participates in the canonical preimage. |
| COREIR-TP-022 | implemented | Canonical encoding | COREIR-REQ-004, COREIR-REQ-012, COREIR-REQ-015 | Changing a semantic effect node coordinate changes canonical Core bytes. | canonical_core_bytes_change_when_effect_coordinate_changes | - | Tests effect-node meaning participates in the canonical preimage without adding a reviewed golden fixture. |
| COREIR-TP-023 | implemented | Canonical encoding | COREIR-REQ-004, COREIR-REQ-012, COREIR-REQ-016 | Terminal `require` obstruction and `continue obstructed` failure arms are distinct Core values and Core digests; reason kind and payload value mutations move the digest while payload field order and non-semantic formatting do not. | terminal_and_continue_obstructed_require_arms_are_core_distinct, obstruction_reason_mutations_move_core_digest | - | Tests require-failure arm meaning participates in the canonical preimage without adding a reviewed golden fixture. |
| COREIR-TP-024 | implemented | Canonical validation | COREIR-REQ-012, COREIR-REQ-013, COREIR-REQ-014, COREIR-REQ-017 | Encoding and decoding accept a scalar wrapped in exactly 128 arrays, domain-framed hashing preserves that full artifact nesting budget, both codec paths reject depth 129 with `NestingLimitExceeded`, and the reviewed Core bytes and digest remain unchanged. | canonical_nesting_limit_is_enforced_on_encode_and_decode, canonical_artifact_digest_accepts_the_public_nesting_boundary, reviewed_core_golden_bytes_match_executable_encoder, reviewed_core_digest_matches_exact_fixture | fixtures/core/canonical/bounded-hello.core.cbor, fixtures/core/canonical/bounded-hello.core.sha256 | The exact-boundary unit evidence lives in `canonical::canonical_artifact_tests`; digest framing does not become part of artifact nesting, and the already-validated-value helper remains crate-private. |
| COREIR-TP-025 | implemented | Canonical validation | COREIR-REQ-017 | Encoding and decoding accept exactly 128 nested empty arrays or maps and reject the 129th container even when it has no child value that would otherwise cross the depth guard. | canonical_nesting_limit_counts_empty_terminal_containers | crates/ambyte-syntax/src/canonical.rs | Code Lawyer regression for PR #150; prevents empty terminal containers from bypassing the public container-count bound. |
| COREIR-TP-026 | implemented | Canonical encoding | COREIR-REQ-012, COREIR-REQ-014, COREIR-REQ-018 | Adding or changing an explicit Core basis expression changes canonical Core bytes and digest; the reference-encoded operation Core satisfies the published schema, while omitting basis retains the reviewed `basis none` golden bytes and digest. | explicit_basis_and_semantic_input_mutations_move_target_identity, core_root_accepts_reference_encoded_operation_basis, reviewed_core_golden_bytes_match_executable_encoder, reviewed_core_digest_matches_exact_fixture | fixtures/lang/operations/explicit-basis-u64.ambyte, fixtures/core/canonical/bounded-hello.core.cbor | Proves basis is semantic while retaining provider-v1 compatibility. |
| COREIR-TP-027 | implemented | Canonical validation | COREIR-REQ-012, COREIR-REQ-019 | `U64::MAX` and the signed fixed-width minima canonicalize under their exact declared domains; an out-of-range value or a value incompatible with its declared width rejects before canonical identity exists, and the reference-encoded exact-width operation satisfies the published schema. | operation_prerequisite_fixture_preserves_fixed_width_basis_and_lawpack_closure, signed_fixed_width_minima_preserve_exact_domains, out_of_range_u64_and_cross_width_values_reject_before_core, canonical_core_rejects_values_outside_their_declared_integer_domain, core_root_accepts_reference_encoded_operation_basis | fixtures/lang/operations/explicit-basis-u64.ambyte | Prevents host-width and GraphQL-width narrowing from entering Core. |
| COREIR-TP-028 | implemented | External request | COREIR-REQ-012, COREIR-REQ-014, COREIR-REQ-017, COREIR-REQ-020 | Request fields survive canonical Core encoding, repeated compilation is byte-identical, authority mutations move Core and Target identity, removing the exact capability import makes the artifact unencodable, a request with atomic operands passes Core integrity and reaches closure inspection at graph depth 128, while depth 129 returns Core `DepthExceeded` before encoding maps that invalid graph to `UnsupportedValue`, and the owner-generated request golden reproduces exact bytes and digest. | workspace_observation_request_compiles_as_non_callable_data, request_artifacts_are_reproducible, every_request_authority_field_moves_core_and_target_identity, request_operation_must_remain_in_core_and_target_capability_closure, nested_request_validation_distinguishes_graph_depth_and_closure_failures, core_goldens_match_executable_encoder | crates/ambyte-syntax/tests/external_action_requests.rs, fixtures/core/canonical/workspace-snapshot.core.cbor, fixtures/core/canonical/workspace-snapshot.core.sha256 | Request construction performs no external effect; the fixture distinguishes Core graph depth from missing closure authority. |
| COREIR-TP-029 | implemented | Branch result identity | COREIR-REQ-004, COREIR-REQ-012, COREIR-REQ-021 | A compiler-produced branch-yield carries one result binding; removing only that binding changes the canonical Core digest. A statement-only branch omits the binding field and retains exact reviewed canonical bytes and digest. | effectful_branch_yield_lowers_to_bound_core_branch, effectful_branch_yield_mutation_moves_core_digest, statement_branch_omits_binding_and_preserves_exact_canonical_identity | crates/ambyte-syntax/tests/compiler_spine.rs, crates/ambyte-syntax/tests/canonical_encoding.rs | Statement-only branches omit the binding and retain null block results. |
| COREIR-TP-030 | implemented | Scalar interval identity and compatibility | COREIR-REQ-002, COREIR-REQ-012, COREIR-REQ-022 | Exact byte types encode both equal interval bounds and move Core identity relative to max-only bytes; max-only byte types continue omitting `min` from canonical Core; a minimum above the maximum rejects before identity. | exact_bytes_and_imported_nominal_aliases_preserve_core_identity, max_only_bytes_preserve_prior_canonical_shape, invalid_byte_interval_rejects_before_core_identity | crates/ambyte-syntax/tests/compiler_spine.rs, crates/ambyte-syntax/tests/canonical_encoding.rs | Exact byte length is structural Core meaning; application nominal identity remains in the referenced lawpack coordinate. |
| COREIR-TP-031 | implemented | Scalar interval resolution | COREIR-REQ-002, COREIR-REQ-022, COREIR-REQ-023 | A valid pure binding typed with `Bytes<min=M,max=N>` resolves both bounds and lowers, while values outside the interval remain rejected. | ranged_core_byte_coordinates_lower_as_builtin_types | crates/ambyte-syntax/tests/target_ir.rs | The type coordinate is compiler-produced structural meaning, not application vocabulary. |
| COREIR-TP-032 | implemented | Type compatibility depth | COREIR-REQ-002, COREIR-REQ-024 | A pure binding copied through a 128-level structural Core type chain remains compatible and lowers, matching the accepted compiler boundary rather than rejecting at the legacy depth of 64. | `target_lowering_accepts_compiler_type_depth_boundary` | crates/ambyte-syntax/tests/target_ir.rs | The shared bound remains finite so cyclic or over-depth caller-built Core fails closed. |
| COREIR-TP-033 | implemented | Canonical structural references | COREIR-REQ-002, COREIR-REQ-024, COREIR-REQ-025 | Canonical structural record references round-trip through one Core parser and renderer, including nested records and records inside lists; unsorted or duplicate fields, malformed constructors, and depth beyond the shared bound reject. | `canonical_structural_type_references_round_trip` | crates/ambyte-syntax/src/core_ir.rs | The executable grammar, not a module table entry, owns structural identity. |
| COREIR-TP-034 | implemented | Self-describing identity boundary | COREIR-REQ-012, COREIR-REQ-025, COREIR-REQ-026 | Caller-authored `core.types` entries keyed by an intrinsic or canonical structural reference reject before canonical Core bytes and before Target IR artifacts. | `core_type_table_rejects_self_describing_reference_keys` | crates/ambyte-syntax/tests/canonical_encoding.rs, crates/ambyte-syntax/tests/target_ir.rs | Named definitions cannot shadow or redefine fixed or self-describing Core identity. |
| COREIR-TP-035 | implemented | Whole-module type integrity | COREIR-REQ-012, COREIR-REQ-025, COREIR-REQ-026, COREIR-REQ-027 | A deterministic matrix rejects invalid scalar definitions, malformed or unresolved children, nominal mismatch, empty variants, cycles, depth overflow, unused malformed definitions, and mutations on every type-bearing graph surface with stable kinds and paths. Canonical bytes, Core digests, Target artifacts, and projection artifacts remain absent; a valid unused authored named definition remains accepted and hash-significant. | `whole_module_type_integrity_reports_stable_kinds_and_paths`, `valid_unused_named_definition_mints_a_borrowed_witness`, `canonical_core_rejects_every_invalid_named_definition_including_unused_entries`, `valid_unused_named_definition_remains_hash_significant`, `every_core_type_bearing_surface_crosses_one_integrity_boundary`, `malformed_raw_core_cannot_emit_or_verify_a_result_projection` | crates/ambyte-syntax/src/core_ir.rs, crates/ambyte-syntax/tests/canonical_encoding.rs, crates/ambyte-syntax/tests/target_ir.rs, crates/ambyte-syntax/tests/result_projection.rs | The validator traverses the complete artifact rather than only Target-reachable expressions. |
| COREIR-TP-036 | implemented | Expanded named-type depth | COREIR-REQ-025, COREIR-REQ-027, COREIR-REQ-028 | Lexically reordered equivalent named graphs, repeated shallow/exact/over-limit occurrences, relative and qualified spellings, and graph-carried uses all apply one memoized expansion height at the occurrence depth. Cycles remain distinct, every structural constructor obeys the same recurrence, depth 128 succeeds, and depth 129 rejects with stable kinds and paths. | `named_type_depth_is_independent_of_table_order`, `named_type_depth_accepts_exact_boundary`, `named_type_depth_checks_every_occurrence`, `named_type_depth_uses_resolved_table_identity`, `named_type_cycles_remain_distinct_from_depth_exhaustion`, `named_type_expansion_height_covers_every_structural_constructor` | crates/ambyte-syntax/src/core_ir.rs | RED on `99efde24`: the boolean named cache let a prior shallow validation erase later depth obligations. |
| COREIR-TP-037 | implemented | Bounded summary construction | COREIR-REQ-028 | A long acyclic named structural chain rejects with `DepthExceeded` before exhausting the validation stack; a chain of exactly 128 edges remains valid. Depth failures identify the checked root occurrence independently of cached traversal history. | `named_type_expansion_bounds_recursive_descent` | crates/ambyte-syntax/src/core_ir.rs | RED in the initial height implementation: 4096 acyclic named options exhausted the stack. |

## Determinism Obligations

- Static schema tests read checked-in files only.
- Tests assert structured schema declarations and forbidden field names, not
  rendered prose.
- The contract graph checker verifies requirement/case/evidence/fixture links.
- Schema-shape fixtures are checked by extracting required and allowed fields
  from the checked-in CDDL, not by duplicating a prose field list.
- Golden artifact tests compare behavior-derived bytes and digests against
  reviewed fixtures. Generator-owned Core fixtures are regenerated with
  `cargo xtask core-goldens --write`. The statement-branch hex and digest are
  test-owned: an intentional source or encoder change must regenerate both from
  the exact `canonical_encoding.rs` test path in one reviewed change, then run
  that test and `cargo xtask verify`; `core-goldens` does not manage them.

## Open Gaps

- Full CDDL instance validation fixtures still require a validation harness.
- Initial source-to-in-memory-Core lowering exists in the compiler-spine shelf;
  full source language coverage is still open.
- Additional reviewed Core golden fixtures remain open as Core language coverage
  expands beyond the initial pure local-record fixture.

## Executable graph depth

| ID | Status | Requirement | Source |
| --- | --- | --- | --- |
| COREIR-REQ-029 | implemented | Public Core integrity validation bounds the combined nesting of expressions, predicates and blocks at 128 edges before canonical or Target traversal, preserving a deterministic DepthExceeded path. | issue #220, crates/ambyte-syntax/src/core_ir.rs |

| ID | Status | Category | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| COREIR-TP-038 | implemented | Graph depth | COREIR-REQ-029 | Depth 128 passes the integrity judgment; 129 fails for expressions, predicates, mixed transitions, nested blocks and mixed block-expression paths. Canonical encoding and Target lowering reject the same over-limit Core. | core_graph_expression_depth_has_an_exact_boundary, core_graph_predicate_depth_has_an_exact_boundary, core_graph_expression_predicate_transitions_share_one_depth_budget, core_graph_nested_blocks_share_the_expression_depth_budget | crates/ambyte-syntax/tests/core_graph_depth.rs | Stable error kind and exact path; no stress workload or process crash. Canonical CBOR has its own separate container budget. |

## Source-owned function identity

| ID | Status | Requirement | Source |
| --- | --- | --- | --- |
| COREIR-REQ-030 | implemented | Source-owned typed pure function tables enter Core identity; the empty table is omitted, alpha-renamed locals preserve identity, and changed bodies or unused definitions change identity. Canonical/type validation checks the complete executable closure. | issue #226 |

| ID | Status | Category | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| COREIR-TP-039 | implemented | Function identity | COREIR-REQ-030 | Alpha-renamed parameters/locals encode identically; body changes and added unused definitions move identity; function-free Core has no new map. | source_function_local_alpha_renaming_preserves_semantic_identity, source_function_body_and_unused_definition_change_identity, function_free_core_omits_the_new_table | crates/ambyte-syntax/tests/source_functions.rs | Malformed public Core cases also run in this suite; existing golden fixtures remain unchanged. |
| COREIR-TP-040 | implemented | Public function graph integrity | COREIR-REQ-030 | Forged captures, forward local references and recursive functions refuse canonical encoding or Target admission. | public_core_function_scope_and_cycle_checks_do_not_trust_the_compiler | crates/ambyte-syntax/tests/source_functions.rs | Tests mutate compiler-produced Core. |


## Variant expressions

| ID | Status | Requirement | Source |
| --- | --- | --- | --- |
| COREIR-REQ-031 | implemented | Variant expressions carry an exact type reference, case and optional payload under the existing Core schema. Integrity checks reject unknown/nonvariant types, invalid cases and wrong payload presence; all expression walkers descend into payloads under existing scope/depth budgets. | docs/abi/edict-core.cddl |

| ID | Status | Category | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| COREIR-TP-041 | implemented | Variant expressions | COREIR-REQ-031 | Invalid constructor metadata cannot canonicalize; Target independently checks payload types; Core integrity checks payload scope; nested payloads do not hide helper calls or graph-depth violations. | raw_constructor_metadata_is_checked_before_canonical_encoding, variant_payloads_cannot_hide_capture_cycle_or_graph_depth, target_rechecks_constructor_payload_types_and_exact_union_identity, target_rejects_union_identity_substitution_through_helper_calls, target_totality_checks_reach_guarded_lookups_in_variant_payloads | crates/ambyte-syntax/tests/variant_constructors.rs | Core reference integrity and Target expression typing remain distinct judgments. |

## Match expression identity and scope

| ID | Status | Requirement | Source |
| --- | --- | --- | --- |
| COREIR-REQ-032 | implemented | Match expressions retain the scrutinee and lexical arm binders in canonical identity; integrity and function graph validation visit every arm. Structural integrity remains distinct from Target match typing. | docs/abi/edict-core.cddl |

| ID | Status | Category | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| COREIR-TP-042 | implemented | Match identity | COREIR-REQ-032 | Canonical arms retain their binder references, renamed source binders preserve bytes and recursive calls hidden in arms refuse. | variant_matches_preserve_scrutinee_and_arm_local_payloads, variant_matches_are_alpha_stable, match_arms_cannot_hide_recursive_calls | crates/ambyte-syntax/tests/variant_matches.rs | Does not prove every malformed caller-owned Core boundary. |
| COREIR-TP-043 | planned | Match integrity negatives | COREIR-REQ-032 | Empty and duplicate arms, malformed case names, invalid binder types and empty identities fail at the Core integrity boundary; valid structural mutations reach Target typing. | - | - | Separate Core rejection from Target-only rejection. |

## Bounded state fold

| ID | Status | Requirement | Source |
| --- | --- | --- | --- |
| COREIR-REQ-033 | implemented | Fold canonical identity retains initial, helper, bound and state type; capability/signature/cycle validation is independent of source compilation. | docs/abi/edict-core.cddl |

| ID | Status | Category | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| COREIR-TP-044 | implemented | Fold identity and authority | COREIR-REQ-033 | All fold fields survive encoding; missing capability or invalid helper/state metadata fails InvalidDefinition at the fold result; a zero bound does not hide recursion. | bounded_fold_preserves_initial_state_static_step_and_iteration_bound, fold_core_requires_capability_and_declared_step_state, zero_bound_does_not_hide_recursive_step_authority | crates/ambyte-syntax/tests/bounded_state_fold.rs | Initial value typing is checked by Target separately. |

## Function preconditions (#264)

| ID | Status | Requirement | Source |
| --- | --- | --- | --- |
| COREIR-REQ-035 | implemented | `functions.<name>.preconditions` is a source-ordered, hash-significant `[+ precondition-predicate]` of at most 16 conjuncts and 256 Core nodes, omitted when empty so earlier canonical bytes are unchanged; integrity refuses non-parameter locals, same-module function calls, fold and match with InvalidDefinition at `functions.<name>.preconditions[<index>]`. | EDICT-CORE-FN-PRECONDITION-001, issue #264 |

| ID | Status | Category | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| COREIR-TP-046 | implemented | Canonical shape and digest | COREIR-REQ-035 | The canonical map orders `body, params, returnType, preconditions` with two entries; a precondition-free function has no key; removing a precondition changes the digest. | core_preconditions_are_hash_significant_and_omitted_when_empty | crates/ambyte-syntax/tests/function_preconditions.rs | |
| COREIR-TP-047 | implemented | Integrity scope | COREIR-REQ-035 | A forged non-parameter local and a forged self-call in a precondition each fail InvalidDefinition. | core_integrity_refuses_preconditions_outside_the_parameter_scope | crates/ambyte-syntax/tests/function_preconditions.rs | |
| COREIR-TP-048 | implemented | Reviewed golden | COREIR-REQ-035 | The executable encoder reproduces the reviewed Core bytes and digest for Jedit's reproducer; earlier Core goldens are unchanged. | core_goldens_match_executable_encoder | xtask/src/tests.rs, fixtures/core/canonical/function-precondition.core.cbor, fixtures/core/canonical/function-precondition.core.sha256 | Class-5 change detector; the field-level oracle is COREIR-TP-046. |
| COREIR-TP-049 | implemented | Conjunct cap | COREIR-REQ-035 | 16 conjuncts (8 listed plus an 8-way `&&`) compile; 17 refuse InvalidBound in the compiler; a forged 17th precondition fails Core integrity with InvalidDefinition. | a_function_holds_at_most_sixteen_precondition_conjuncts | crates/ambyte-syntax/tests/function_preconditions.rs | Bounds call re-proof to 16 fact scans (safety-review round 3, F14). Removing the integrity cap fails exactly this test. |
| COREIR-TP-050 | implemented | Node cap | COREIR-REQ-035 | A forged `any` of 85 `local != const` comparisons (256 nodes) passes Core integrity, one more node fails InvalidDefinition, and a 100-way source disjunction refuses InvalidBound. | a_function_holds_at_most_256_precondition_nodes | crates/ambyte-syntax/tests/function_preconditions.rs | Bounds obligation building per call (safety-review round 4, F20). Removing the integrity node cap fails exactly this test. |
| COREIR-TP-051 | implemented | Positional parameters | COREIR-REQ-035 | A precondition-bearing function whose parameter ids are swapped (every reference kept consistent) fails Core integrity with InvalidDefinition at `functions.first.params`, and Target refuses it. | precondition_bearing_parameters_are_named_by_position | crates/ambyte-syntax/tests/function_preconditions.rs | Safety-review round 5 (F22): substitution by `arg.N` name and by position must agree for an independent provider. |
| COREIR-TP-062 | implemented | Precondition forms, Core against Target | COREIR-REQ-035 | Each validator is run directly on the same Core. Both accept `x == x` for a scalar parameter, an ordinary record of it and a field of that record; both refuse an ordered record that contains `fail`, Core with InvalidDefinition at the precondition and Target with InvalidCoreIdentity. Target alone is also checked to refuse a total ordered record. | core_and_target_agree_on_scalar_record_and_failing_preconditions, known_gap_core_accepts_a_total_ordered_record_that_target_refuses | crates/ambyte-syntax/src/target_ir/function_preconditions.rs | Oracle: the spec's Function Preconditions and Typed Function Failures sections. Issue #543. |
| COREIR-TP-063 | gap | Total ordered record in a precondition | COREIR-REQ-035 | Specified: Core refuses it with InvalidDefinition, because EDICT-CORE-FAIL-RECORD-001 refuses every `orderedRecord` whose fields cannot fail. Observed: Core accepts it, as an operand and under a field access; Target refuses both. | known_gap_core_accepts_a_total_ordered_record_that_target_refuses | crates/ambyte-syntax/src/target_ir/function_preconditions.rs | Found by issue #543. The gap test pins today's acceptance, so the repair must change it. |
