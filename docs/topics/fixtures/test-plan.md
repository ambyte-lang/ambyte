# Fixtures Test Plan

Status: current verification design for shared fixtures and reviewed artifacts.

## Scope

In scope:

- checked-in source fixtures consumed by executable parser, validator, compiler,
  highlighter, grammar, and canonicalization behavior;
- reviewed Core golden bytes and exact digest artifacts;
- reviewed authority-facts canonical bytes and exact digest artifact;
- reviewed Edict-owned target-profile contract-resource bytes and digests;
- reviewed lawpack manifest/export canonical bytes, exact digests, and
  digest-pinned source;
- contract-graph validation of fixture references in topic test plans.

Out of scope:

- runtime-owned target-profile, contract-bundle, admission, and conformance
  fixture families that do not have executable owning behavior yet;
- tests that assert documentation prose about fixtures.

## Requirements

| ID | Status | Requirement | Source |
| --- | --- | --- | --- |
| FIXTURES-REQ-001 | implemented | Source fixtures under `fixtures/lang/` are executable behavior inputs, not illustrative prose. | fixtures/README.md |
| FIXTURES-REQ-002 | implemented | Reviewed Core golden artifacts are generated from the executable compiler and canonical encoder, then checked for exact bytes and digest stability. | fixtures/core/canonical/README.md, xtask/src/goldens.rs |
| FIXTURES-REQ-003 | implemented | Topic-shelf fixture references resolve to checked-in artifacts through the local contract graph. | xtask/src/contract_check.rs |
| FIXTURES-REQ-004 | gap | Runtime-owned target-profile, contract-bundle, admission, and conformance fixture families remain unpopulated until owning behavior lands. | fixtures/README.md, ROADMAP.md |
| FIXTURES-REQ-005 | implemented | Reviewed authority-facts golden artifacts are generated from the validated JSON review input and executable canonical codec, then checked for exact bytes and digest stability. | fixtures/authority-facts/canonical/README.md, xtask/src/goldens.rs |
| FIXTURES-REQ-006 | implemented | Reviewed Edict-owned target-profile contract resources are generated from the executable semantic model, then checked for exact canonical bytes and coordinate-framed digest stability. | fixtures/target-profile/contract-resources/README.md, xtask/src/goldens.rs |
| FIXTURES-REQ-007 | implemented | The reviewed provider contract pack and manifest are generated from Edict-owned ABI schemas and canonical target-profile resources, then checked for exact bytes, root closure, and raw digest stability. | issue #161, docs/topics/providers/test-plan.md |
| FIXTURES-REQ-008 | implemented | The reviewed Hello Echo lawpack manifest and export bytes, exact digests, and digest-pinned source are generated or checked through the executable lawpack loader. | issue #169, docs/topics/lawpacks/test-plan.md |
| FIXTURES-REQ-009 | implemented | The portable causal-cell lawpack closure is generator-owned and checked as exact canonical manifest, exports, adapter, target-configuration, and digest artifacts after an executable compiler witness. | docs/topics/lawpacks/test-plan.md |

## Fixtures

| Fixture | Purpose | Oracle |
| --- | --- | --- |
| fixtures/README.md | Fixture constitution. | Defines executable source, negative, and golden fixture roles plus placeholder digest handling. |
| fixtures/lang/bounds/bounded-hello.amblicit | Bounded source fixture. | Parses, validates, compiles to initial Core, and produces reviewed Core artifacts. |
| fixtures/lang/effects/conditional-blob.amblicit | Control-flow source fixture. | Parses and validates for current surface checks. |
| fixtures/lang/effects/read-greeting.amblicit | Imported effect source fixture. | Parses and validates with shape, lawpack, target, obstruction, and effect-call syntax. |
| fixtures/lang/types/color-match.amblicit | Variant/match source fixture. | Parses variant and match syntax. |
| fixtures/lang/tooling/highlight-smoke.amblicit | Developer-tooling source fixture. | Emits public editor highlight roles for comments, keywords, identifiers, strings, numbers, operators, punctuation, and type identifiers. |
| fixtures/core/canonical/bounded-hello.core.cbor | Reviewed canonical Core byte fixture. | Matches executable `edict.canonical-cbor/v1` output for `bounded-hello`. |
| fixtures/core/canonical/bounded-hello.core.sha256 | Reviewed Core digest fixture. | Matches executable `edict.core.module/v1` digest output for `bounded-hello`. |
| fixtures/authority-facts/canonical/example-effectful.authority-facts.json | Validated authority-facts review/input fixture. | Loads through the existing strict JSON loader before golden generation. |
| fixtures/authority-facts/canonical/example-effectful.authority-facts.cbor | Reviewed canonical authority-facts byte fixture. | Matches executable `edict.canonical-cbor/v1` output. |
| fixtures/authority-facts/canonical/example-effectful.authority-facts.sha256 | Reviewed authority-facts digest fixture. | Matches the domain-framed `edict.authority-facts/v1` digest. |
| fixtures/target-profile/contract-resources/README.md | Five reviewed Edict-owned target-profile contract resources and digest fixtures. | Every file matches the executable model and its coordinate-framed identity. |
| fixtures/provider-contracts/typed-failures-bound-v1/edict-provider-contracts.cddl | Reviewed self-contained provider CDDL pack. | Exact bytes match deterministic assembly from authoritative ABI sources. |
| fixtures/provider-contracts/typed-failures-bound-v1/manifest.json | Reviewed provider contract-pack manifest. | Exact bytes and all embedded schema/resource identities match deterministic assembly. |
| fixtures/provider-contracts/pure-intrinsic-catalog-v1/edict-provider-contracts.cddl | Reviewed self-contained provider CDDL pack. | Exact bytes match deterministic assembly from authoritative ABI sources. |
| fixtures/provider-contracts/pure-intrinsic-catalog-v1/manifest.json | Reviewed provider contract-pack manifest. | Exact bytes and all embedded schema/resource identities match deterministic assembly. |
| fixtures/provider-contracts/catalog-v3-only-v1/README.md | Current provider contract-pack publication notes. | States the `/v3`-only catalog root and that earlier pairs are frozen and pinned by hash. |
| fixtures/provider-contracts/pure-intrinsic-catalog-v1/README.md | Frozen prior provider contract-pack publication notes. | States the v2 catalog rules and points consumers to the current typed-failure publication. |
| fixtures/provider-contracts/bounded-state-fold-v1/README.md | Frozen prior provider contract-pack publication. | Exact CDDL and manifest bytes are reproduced from the frozen target-profile and pre-precondition Core schemas. |
| fixtures/provider-contracts/function-preconditions-v1/README.md | Frozen prior provider contract-pack publication. | Exact CDDL and manifest bytes are reproduced from the frozen target-profile schema. |
| fixtures/target-profile/pre-catalog-v2-target-profile.cddl | Target-profile schema bytes as published before catalog v2. | Reassembling the prior provider contract packs from these bytes reproduces their published fixtures exactly. |
| fixtures/lang/intrinsics/content-address.amblicit | Source fixture calling one target-catalog pure intrinsic. | Compiles to Core against facts admitted from a v3 catalog; the Core module validates under the current provider contract pack. |
| fixtures/target-ir/catalog-migration/v2-era.core.cbor | Canonical Core of a pure-intrinsic intent, produced at `75f78f51` from a `/v2` catalog. | `catalog_migration_changes_only_the_profile_identity` compares the `/v3` build with it. |
| fixtures/target-ir/catalog-migration/v2-era.target-ir.cbor | Canonical Target IR of the same intent at `75f78f51`. | The same witness; provenance in the directory README. |
| fixtures/lang/intrinsics/content-address-v1.amblicit | Source fixture computing one output per ContentAddressV1 node or edge vector. | Compiles against Echo's identity catalog so each output is its vector's intrinsic call (PROVIDERS-TP-067) and lowers to Target IR (PROVIDERS-TP-068). |
| fixtures/content-address-v1/README.md | Echo's six frozen ContentAddressV1 vectors, vendored byte for byte, with their inputs. | A provider running the compiled identity fixture on the listed inputs must return these identities (CLI-TP-058); Amblicit does not evaluate them. |
| fixtures/lawpack/hello-echo/README.md | First reviewed canonical lawpack fixture and digest-pinned source. | `cargo xtask lawpack-goldens --check` reproduces exact bytes and digests; the public loader corroborates the source import digest. |
| fixtures/lawpack/causal-cell/README.md | Portable capability closure for external Edict applications. | `cargo xtask lawpack-goldens --check` validates, compiles through, and reproduces the exact closure. |

## Cases

| ID | Status | Category | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| FIXTURES-TP-001 | implemented | Source behavior | FIXTURES-REQ-001 | Source fixtures are consumed through public APIs and produce stable parser, validator, compiler, and highlighter behavior. | bounded_hello_parses, read_greeting_parses, conditional_blob_fixture_parses, palette_fixture_parses, phase1_fixtures_validate_semantically, bounded_hello_compiles_to_initial_core, highlight_source_emits_editor_roles_for_fixture | fixtures/lang/bounds/bounded-hello.amblicit, fixtures/lang/effects/conditional-blob.amblicit, fixtures/lang/effects/read-greeting.amblicit, fixtures/lang/types/color-match.amblicit, fixtures/lang/tooling/highlight-smoke.amblicit | Fixtures are behavior inputs, not prose anchors. |
| FIXTURES-TP-002 | implemented | Golden artifact | FIXTURES-REQ-002 | Reviewed Core byte and digest fixtures exactly match executable compiler and encoder output. | reviewed_core_golden_bytes_match_executable_encoder, reviewed_core_digest_matches_exact_fixture | xtask/src/goldens.rs, fixtures/lang/bounds/bounded-hello.amblicit, fixtures/core/canonical/bounded-hello.core.cbor, fixtures/core/canonical/bounded-hello.core.sha256 | `cargo xtask core-goldens --check` covers the same artifact contract. |
| FIXTURES-TP-003 | implemented | Contract graph | FIXTURES-REQ-003 | Topic-shelf test plans cannot cite missing fixture paths. | contract_graph_is_valid | xtask/src/contract_check.rs, xtask/src/tests.rs, fixtures/README.md | The checker validates referenced artifacts rather than prose. |
| FIXTURES-TP-004 | gap | Future corpus | FIXTURES-REQ-004 | No runtime-owned target-profile, contract-bundle, admission, or conformance fixture corpus is claimed before owning behavior lands. | - | - | Add these families with the implementation slice that first consumes them. |
| FIXTURES-TP-005 | implemented | Golden artifact | FIXTURES-REQ-005 | Reviewed authority-facts byte and digest fixtures exactly match validated JSON input plus executable canonical codec output. | authority_facts_goldens_match_executable_codec | xtask/src/goldens.rs, fixtures/authority-facts/canonical/example-effectful.authority-facts.json, fixtures/authority-facts/canonical/example-effectful.authority-facts.cbor, fixtures/authority-facts/canonical/example-effectful.authority-facts.sha256 | `cargo xtask authority-facts-goldens --check` covers the same artifact contract. |
| FIXTURES-TP-006 | implemented | Golden artifact | FIXTURES-REQ-006 | All five reviewed target-profile contract-resource bytes and digests exactly match the executable semantic model. | target_profile_resource_goldens_match_executable_contract | xtask/src/goldens.rs, fixtures/target-profile/contract-resources/README.md | `cargo xtask target-profile-resource-goldens --check` covers the same artifact contract. |
| FIXTURES-TP-007 | implemented | Golden artifact | FIXTURES-REQ-007 | The current typed-failures-bound provider contract pack and manifest exactly match executable assembly, while check mode detects drift without modifying either file. | provider_contract_pack_goldens_match_executable_contract, provider_contract_pack_check_rejects_drift_without_rewriting | xtask/src/provider_contract_pack.rs, xtask/src/tests.rs, fixtures/provider-contracts/typed-failures-bound-v1/edict-provider-contracts.cddl, fixtures/provider-contracts/typed-failures-bound-v1/manifest.json | `cargo xtask provider-contract-pack --check` is the focused drift gate. Earlier publications remain covered by their explicit frozen-input compatibility tests. |
| FIXTURES-TP-008 | implemented | Golden artifact | FIXTURES-REQ-008 | The Hello Echo lawpack loader accepts the exact checked-in manifest/export bytes, reproduces their digests, and proves the `.amblicit` import pins the manifest identity. | hello_echo_lawpack_bundle_loads_from_exact_canonical_resources | fixtures/lawpack/hello-echo/README.md, crates/amblicit-syntax/tests/lawpack.rs, xtask/src/lawpack_goldens.rs | `cargo xtask lawpack-goldens --check` is the focused drift gate. |
| FIXTURES-TP-009 | implemented | Golden artifact | FIXTURES-REQ-009 | The causal-cell generator validates the bundle and adapter, compiles and lowers a digest-pinned Edict witness, and reproduces the exact closure bytes and digest sidecars. | lawpack_goldens_match_executable_codec | fixtures/lawpack/causal-cell/README.md, xtask/src/lawpack_goldens.rs, xtask/src/tests.rs | The fixture is a portable capability, not an exact application provider. |

## Determinism Obligations

- Source fixture tests must assert stable software behavior, such as AST shape,
  error kind, validation status, compiler output, highlighter role, or generated
  artifact equality.
- Golden tests compare behavior-derived bytes and digests against reviewed
  artifacts.
- Fixture coverage must not pass merely because a file exists or prose contains
  a phrase.

## Open Gaps

- Runtime-owned target-profile, contract-bundle, admission, and conformance
  fixture families remain future work.
- Additional reviewed Core golden fixtures should be added as lowerable Core
  language coverage expands.
