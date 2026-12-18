//! Intrinsic catalog publication boundary: which published contract pack
//! admits which `edict.target-profile.intrinsics` catalog version.
//!
//! Oracles: for the pure contracts a consumer requires, the compiler's own
//! admission API (`admit_target_pure_intrinsics`) decides what a pack must
//! admit and refuse wherever CDDL can state the rule; published pack bytes are
//! the checked-in fixtures.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use amblicit_provider_schema::{
    assemble_provider_contract_pack, ProviderArtifactSchemaRegistry,
    ProviderContractInstanceValidationErrorKind, ProviderContractPack, ProviderContractPackInput,
    ProviderSchemaRegistryFailure, ResolvedProviderSchemaArtifact,
};
use amblicit_syntax::{
    admit_target_pure_intrinsics, canonical_target_profile_contract_resources, compile_to_core,
    decode_canonical_cbor, digest_target_intrinsics_catalog, encode_canonical_cbor,
    encode_core_module, parse_module, CanonicalValue as V, CompilerContext, CompilerErrorKind,
    CoreBudget, CoreExpr, CoreNode, RequiredPureIntrinsic, ResourceRef, TargetPureIntrinsicFact,
    TargetPureIntrinsicFailureKind, CORE_MODULE_DIGEST_DOMAIN, TARGET_IR_ARTIFACT_DIGEST_DOMAIN,
};
use amblicit_syntax::{
    bind_target_provider_manifest, ProviderArtifactKind, ProviderArtifactRef,
    ProviderArtifactSchemaValidationErrorKind, ProviderArtifactSchemaValidator,
    ProviderArtifactSource, ProviderSchemaBinding, ProviderSchemaFormat, TargetProviderManifest,
    TARGET_EFFECT_COST_MAX_DEPTH, TARGET_PROVIDER_ABI, TARGET_PROVIDER_MANIFEST_API_VERSION,
};

const CATALOG_CONTRACT: &str = "target-profile-intrinsics";
const CATALOG: &str = "echo.dpo@1.intrinsics";
const CONTENT_ADDRESS: &str = "echo.dpo@1.contentAddress";
const VERSION: &str = "echo.content-address/v1";
const ID: &str = "Bytes<exact=32>";
const EDGE: &str = "Record<edgeType:Bytes<exact=32>,to:Bytes<exact=32>>";

/// Target-profile schema as published before the catalog v2 pack.
const PRE_CATALOG_V2_TARGET_PROFILE_CDDL: &[u8] =
    include_bytes!("../../../fixtures/target-profile/pre-catalog-v2-target-profile.cddl");
/// Core schema as published before typed failures.
const PRE_TYPED_FAILURE_CORE_CDDL: &[u8] =
    include_bytes!("../../../fixtures/core/pre-typed-failure-core.cddl");
/// Target IR schema as published before typed failures.
const PRE_TYPED_FAILURE_TARGET_IR_CDDL: &[u8] =
    include_bytes!("../../../fixtures/target-ir/pre-typed-failure-target-ir.cddl");

/// A CBOR text value.
fn text(value: &str) -> V {
    V::Text(value.into())
}

/// A CBOR map with text keys, in the given order.
fn map(entries: Vec<(&str, V)>) -> V {
    V::Map(
        entries
            .into_iter()
            .map(|(key, value)| (text(key), value))
            .collect(),
    )
}

/// A CBOR array of text values.
fn texts(values: &[&str]) -> V {
    V::Array(values.iter().map(|value| text(value)).collect())
}

/// The fields a pure contract carries in both catalog versions.
fn pure_fields() -> Vec<(&'static str, V)> {
    vec![
        ("intrinsicClass", text("pure")),
        ("typeParameters", V::Array(Vec::new())),
        (
            "argumentTypes",
            texts(&[
                ID,
                ID,
                ID,
                "Bytes<max=1048576>",
                "List<echo.dpo@1.OutgoingEdge,max=16>",
            ]),
        ),
        ("returnType", text(ID)),
        ("guardSupport", V::Bool(false)),
        (
            "footprintTemplate",
            text("echo.dpo@1.contentAddress.footprint"),
        ),
        ("costTemplate", text("echo.dpo@1.contentAddress.cost")),
        ("writeClass", text("none")),
    ]
}

/// An effect intrinsic, whose shape is the same in both catalog versions.
fn effect_entry() -> V {
    map(vec![
        ("intrinsicClass", text("effect")),
        ("typeParameters", V::Array(Vec::new())),
        ("argumentTypes", texts(&["echo.dpo@1.replace.input"])),
        ("returnType", text("echo.dpo@1.replace.result")),
        ("effectKind", text("replace")),
        ("effectFailures", V::Map(Vec::new())),
        ("guardSupport", V::Bool(true)),
        ("footprintTemplate", text("echo.dpo@1.replace.footprint")),
        ("costTemplate", text("echo.dpo@1.replace.cost")),
        ("writeClass", text("replace")),
        ("canParticipateInAtomicGuard", V::Bool(true)),
    ])
}

/// A v1 catalog: one pure and one effect intrinsic, no cost rule.
fn catalog_v1() -> V {
    map(vec![
        ("apiVersion", text("edict.target-profile.intrinsics/v1")),
        (
            "intrinsics",
            map(vec![
                (CONTENT_ADDRESS, map(pure_fields())),
                ("echo.dpo@1.replace", effect_entry()),
            ]),
        ),
    ])
}

/// A `/v2` catalog, the superseded version: the same intrinsics, the pure one
/// with a complete contract. Current-version fixtures derive from it
/// (`catalog_v3`); as itself it is a negative fixture.
fn catalog_v2() -> V {
    let mut pure = pure_fields();
    pure.push(("contractVersion", text(VERSION)));
    pure.push((
        "costRule",
        map(vec![
            ("base", V::Integer(71)),
            (
                "perArgumentMax",
                V::Array([0, 0, 0, 1, 67].map(V::Integer).to_vec()),
            ),
        ]),
    ));
    map(vec![
        ("apiVersion", text("edict.target-profile.intrinsics/v2")),
        ("types", map(vec![("echo.dpo@1.OutgoingEdge", text(EDGE))])),
        (
            "intrinsics",
            map(vec![
                (CONTENT_ADDRESS, map(pure)),
                ("echo.dpo@1.replace", effect_entry()),
            ]),
        ),
    ])
}

/// The digest-locked target profile the intrinsics belong to.
fn target() -> ResourceRef {
    ResourceRef {
        coordinate: "echo.dpo@1".into(),
        digest: Some(format!("sha256:{}", "1".repeat(64))),
    }
}

/// What the compiler's admission API decides for one catalog value.
fn compiler_admission(
    catalog: &V,
) -> Result<Vec<TargetPureIntrinsicFact>, Vec<TargetPureIntrinsicFailureKind>> {
    let bytes = encode_canonical_cbor(catalog).expect("canonical catalog");
    let pinned = ResourceRef {
        coordinate: CATALOG.into(),
        digest: Some(digest_target_intrinsics_catalog(CATALOG, &bytes).expect("catalog digest")),
    };
    let required = [RequiredPureIntrinsic {
        coordinate: CONTENT_ADDRESS.into(),
        contract_version: VERSION.into(),
    }];
    admit_target_pure_intrinsics(&target(), &pinned, &bytes, &required)
        .map_err(|failures| failures.into_iter().map(|failure| failure.kind).collect())
}

/// Core schema as published before function `preconditions`.
const PRE_PRECONDITION_CORE_CDDL: &[u8] =
    include_bytes!("../../../fixtures/core/pre-precondition-core.cddl");
/// Core schema as published before the obstruction arm's `payload`
/// (flyingrobots/amblicit#452); every pack before `arm-payloads-v1` embeds it.
const PRE_ARM_PAYLOAD_CORE_CDDL: &[u8] =
    include_bytes!("../../../fixtures/core/pre-arm-payload-core.cddl");
/// Current Core schema.
const CORE_CDDL: &[u8] = include_bytes!("../../../docs/abi/edict-core.cddl");

/// The lawpack adapter schema as published before `keyTemplates`
/// (flyingrobots/amblicit#427); every frozen pack was assembled from it.
const PRE_KEY_TEMPLATES_ADAPTER_CDDL: &[u8] =
    include_bytes!("../../../fixtures/lawpack/pre-key-templates-lawpack-adapter.cddl");

/// A frozen contract pack: the authoritative ABI sources, except for the
/// Core, target-profile and Target IR schemas, which the caller selects, and
/// the adapter schema from before `keyTemplates`.
fn pack_with(
    core_cddl: &'static [u8],
    target_profile_cddl: &'static [u8],
    target_ir_cddl: &'static [u8],
) -> ProviderContractPack {
    pack_with_adapter(
        core_cddl,
        target_profile_cddl,
        target_ir_cddl,
        PRE_KEY_TEMPLATES_ADAPTER_CDDL,
    )
}

/// [`pack_with`] with the caller's adapter schema.
fn pack_with_adapter(
    core_cddl: &'static [u8],
    target_profile_cddl: &'static [u8],
    target_ir_cddl: &'static [u8],
    lawpack_adapter_cddl: &'static [u8],
) -> ProviderContractPack {
    assemble_provider_contract_pack(ProviderContractPackInput {
        common_cddl: include_bytes!("../../../docs/abi/edict-common.cddl"),
        core_cddl,
        lawpack_cddl: include_bytes!("../../../docs/abi/edict-lawpack.cddl"),
        lawpack_adapter_cddl,
        target_profile_cddl,
        authority_facts_cddl: include_bytes!("../../../docs/abi/edict-authority-facts.cddl"),
        result_projection_cddl: include_bytes!("../../../docs/abi/edict-result-projection.cddl"),
        target_ir_cddl,
        source_closure_cddl: Some(include_bytes!(
            "../../../docs/abi/edict-source-closure.cddl"
        )),
        contract_resources: canonical_target_profile_contract_resources(),
    })
    .expect("pack assembles")
}

/// The two latest publications that admit only v1 catalogs, each reproduced
/// from its frozen inputs and checked against its published bytes.
fn frozen_v1_catalog_packs() -> [(&'static str, ProviderContractPack); 2] {
    let packs = [
        (
            "bounded-state-fold-v1",
            pack_with(
                PRE_PRECONDITION_CORE_CDDL,
                PRE_CATALOG_V2_TARGET_PROFILE_CDDL,
                PRE_TYPED_FAILURE_TARGET_IR_CDDL,
            ),
            include_bytes!(
                "../../../fixtures/provider-contracts/bounded-state-fold-v1/edict-provider-contracts.cddl"
            )
            .as_slice(),
            include_bytes!("../../../fixtures/provider-contracts/bounded-state-fold-v1/manifest.json")
                .as_slice(),
        ),
        (
            "function-preconditions-v1",
            pack_with(
                PRE_TYPED_FAILURE_CORE_CDDL,
                PRE_CATALOG_V2_TARGET_PROFILE_CDDL,
                PRE_TYPED_FAILURE_TARGET_IR_CDDL,
            ),
            include_bytes!(
                "../../../fixtures/provider-contracts/function-preconditions-v1/edict-provider-contracts.cddl"
            )
            .as_slice(),
            include_bytes!(
                "../../../fixtures/provider-contracts/function-preconditions-v1/manifest.json"
            )
            .as_slice(),
        ),
    ];
    packs.map(|(name, pack, cddl, manifest)| {
        assert_eq!(
            pack.cddl_bytes(),
            cddl,
            "frozen inputs no longer reproduce the published {name} schema"
        );
        assert_eq!(
            pack.manifest_bytes(),
            manifest,
            "frozen inputs no longer reproduce the published {name} manifest"
        );
        (name, pack)
    })
}

/// The pure-catalog publication remains an exact frozen pair after the
/// cumulative typed-failure publication becomes current.
#[test]
fn pure_intrinsic_catalog_publication_is_reproduced_from_frozen_failure_inputs() {
    let pack = assemble_provider_contract_pack(ProviderContractPackInput {
        common_cddl: include_bytes!("../../../docs/abi/edict-common.cddl"),
        core_cddl: PRE_TYPED_FAILURE_CORE_CDDL,
        lawpack_cddl: include_bytes!("../../../docs/abi/edict-lawpack.cddl"),
        lawpack_adapter_cddl: PRE_KEY_TEMPLATES_ADAPTER_CDDL,
        target_profile_cddl: PRE_EFFECT_COST_TARGET_PROFILE_CDDL,
        authority_facts_cddl: include_bytes!("../../../docs/abi/edict-authority-facts.cddl"),
        result_projection_cddl: include_bytes!("../../../docs/abi/edict-result-projection.cddl"),
        target_ir_cddl: PRE_TYPED_FAILURE_TARGET_IR_CDDL,
        source_closure_cddl: Some(include_bytes!(
            "../../../docs/abi/edict-source-closure.cddl"
        )),
        contract_resources: canonical_target_profile_contract_resources(),
    })
    .expect("frozen pure-catalog publication assembles");

    assert_eq!(
        pack.cddl_bytes(),
        include_bytes!(
            "../../../fixtures/provider-contracts/pure-intrinsic-catalog-v1/edict-provider-contracts.cddl"
        ),
        "pure-catalog CDDL bytes remain frozen"
    );
    assert_eq!(
        pack.manifest_bytes(),
        include_bytes!(
            "../../../fixtures/provider-contracts/pure-intrinsic-catalog-v1/manifest.json"
        ),
        "pure-catalog manifest bytes remain frozen"
    );
}

/// Each frozen v1-catalog pack refuses a catalog that compiler admission
/// accepts.
#[test]
fn frozen_packs_refuse_the_catalog_the_compiler_admits() {
    let catalog = catalog_v3();
    let facts = compiler_admission(&catalog).expect("compiler admits the v3 catalog");
    assert_eq!(facts.len(), 1, "one required pure intrinsic is admitted");

    for (name, pack) in frozen_v1_catalog_packs() {
        assert_eq!(
            pack.validate_contract(CATALOG_CONTRACT, &catalog),
            Err(ProviderContractInstanceValidationErrorKind::SchemaMismatch),
            "{name} must not admit a v3 catalog"
        );
    }
}

/// Each frozen v1-catalog pack still admits a v1 catalog, which compiler
/// admission refuses.
#[test]
fn frozen_packs_admit_the_v1_catalog_the_compiler_refuses() {
    let catalog = catalog_v1();
    assert_eq!(
        compiler_admission(&catalog),
        Err(vec![TargetPureIntrinsicFailureKind::MalformedCatalog]),
        "the compiler admits pure intrinsics only from a v3 catalog"
    );

    for (name, pack) in frozen_v1_catalog_packs() {
        assert_eq!(
            pack.validate_contract(CATALOG_CONTRACT, &catalog),
            Ok(()),
            "{name} must still admit a v1 catalog"
        );
    }
}

// --- The current catalog publication (`/v3` only) ---------------------------------------------

/// The current publication, assembled from the authoritative ABI sources.
fn current_docs_pack() -> ProviderContractPack {
    pack_with_adapter(
        CORE_CDDL,
        include_bytes!("../../../docs/abi/edict-target-profile.cddl"),
        include_bytes!("../../../docs/abi/edict-target-ir.cddl"),
        include_bytes!("../../../docs/abi/edict-lawpack-adapter.cddl"),
    )
}

/// The value of one field of a CBOR map, for mutation.
fn field_mut<'a>(value: &'a mut V, key: &str) -> &'a mut V {
    let V::Map(entries) = value else {
        panic!("{key}: not a map")
    };
    &mut entries
        .iter_mut()
        .find(|(name, _)| name == &text(key))
        .unwrap_or_else(|| panic!("missing field {key}"))
        .1
}

/// Remove one field, which must be present, from a CBOR map.
fn remove_field(value: &mut V, key: &str) {
    let V::Map(entries) = value else {
        panic!("{key}: not a map")
    };
    let before = entries.len();
    entries.retain(|(name, _)| name != &text(key));
    assert_eq!(entries.len() + 1, before, "missing field {key}");
}

/// The catalog's `contentAddress` pure contract, for mutation.
fn pure_contract_mut(catalog: &mut V) -> &mut V {
    field_mut(field_mut(catalog, "intrinsics"), CONTENT_ADDRESS)
}

/// The current pack admits the v3 catalog that compiler admission accepts.
#[test]
fn current_docs_pack_admits_the_catalog_the_compiler_admits() {
    let pack = current_docs_pack();
    let catalog = catalog_v3();
    compiler_admission(&catalog).expect("compiler admits the v3 catalog");

    pack.validate_contract(CATALOG_CONTRACT, &catalog)
        .expect("the current pack admits a v3 catalog");
}

/// The current pack refuses a v1 catalog.
#[test]
fn current_docs_pack_refuses_a_v1_catalog() {
    let pack = current_docs_pack();

    assert_eq!(
        pack.validate_contract(CATALOG_CONTRACT, &catalog_v1()),
        Err(ProviderContractInstanceValidationErrorKind::SchemaMismatch),
        "a v1 catalog belongs to the frozen v1-catalog packs"
    );
}

/// Any non-empty contract text that admission accepts, including line breaks,
/// whitespace and non-ASCII characters, is also accepted by the current pack.
#[test]
fn current_docs_pack_admits_any_nonempty_contract_text() {
    let pack = current_docs_pack();
    for field in ["contractVersion", "footprintTemplate", "costTemplate"] {
        for value in ["\n", " ", "a\nb", "\u{e9}"] {
            let mut catalog = catalog_v3();
            *field_mut(pure_contract_mut(&mut catalog), field) = text(value);
            let mut required_version = VERSION;
            if field == "contractVersion" {
                required_version = value;
            }
            let bytes = encode_canonical_cbor(&catalog).expect("canonical catalog");
            let pinned = ResourceRef {
                coordinate: CATALOG.into(),
                digest: Some(
                    digest_target_intrinsics_catalog(CATALOG, &bytes).expect("catalog digest"),
                ),
            };
            let required = [RequiredPureIntrinsic {
                coordinate: CONTENT_ADDRESS.into(),
                contract_version: required_version.into(),
            }];
            admit_target_pure_intrinsics(&target(), &pinned, &bytes, &required)
                .unwrap_or_else(|failures| panic!("{field}={value:?}: admission {failures:?}"));

            assert_eq!(
                pack.validate_contract(CATALOG_CONTRACT, &catalog),
                Ok(()),
                "{field}={value:?}: published schema"
            );
        }
    }
}

/// Thirteen single-field corruptions that admission refuses are refused by the
/// current pack too. Type resolution is not among them: admission owns it.
#[test]
fn current_docs_pack_refuses_contracts_the_compiler_refuses() {
    use TargetPureIntrinsicFailureKind as K;
    type Mutation = fn(&mut V);
    // Each row breaks one requirement the compiler's admission API reads.
    let cases: [(&str, Mutation, &[K]); 13] = [
        (
            "v1 api version with complete contracts",
            |v| *field_mut(v, "apiVersion") = text("edict.target-profile.intrinsics/v1"),
            &[K::MalformedCatalog],
        ),
        (
            "unknown catalog field",
            |v| {
                let V::Map(entries) = v else { panic!("map") };
                entries.push((text("extra"), V::Bool(true)));
            },
            &[K::MalformedCatalog],
        ),
        (
            "missing contract version",
            |v| remove_field(pure_contract_mut(v), "contractVersion"),
            &[K::MalformedContract],
        ),
        (
            "empty contract version",
            |v| *field_mut(pure_contract_mut(v), "contractVersion") = text(""),
            &[K::MalformedContract],
        ),
        (
            "empty footprint template",
            |v| *field_mut(pure_contract_mut(v), "footprintTemplate") = text(""),
            &[K::MalformedContract],
        ),
        (
            "empty cost template",
            |v| *field_mut(pure_contract_mut(v), "costTemplate") = text(""),
            &[K::MalformedContract],
        ),
        (
            "missing cost rule",
            |v| remove_field(pure_contract_mut(v), "costRule"),
            &[K::MalformedContract],
        ),
        (
            "generic pure contract",
            |v| *field_mut(pure_contract_mut(v), "typeParameters") = texts(&["T"]),
            &[K::MalformedContract],
        ),
        (
            "negative cost base",
            |v| *field_mut(field_mut(pure_contract_mut(v), "costRule"), "base") = V::Integer(-1),
            &[K::InvalidCostRule],
        ),
        (
            "text cost base",
            |v| *field_mut(field_mut(pure_contract_mut(v), "costRule"), "base") = text("71"),
            &[K::InvalidCostRule],
        ),
        (
            "negative cost coefficient",
            |v| {
                let V::Array(coefficients) = field_mut(
                    field_mut(pure_contract_mut(v), "costRule"),
                    "perArgumentMax",
                ) else {
                    panic!("coefficient array")
                };
                coefficients[3] = V::Integer(-1);
            },
            &[K::InvalidCostRule],
        ),
        (
            "cost rule without coefficients",
            |v| {
                remove_field(
                    field_mut(pure_contract_mut(v), "costRule"),
                    "perArgumentMax",
                );
            },
            &[K::InvalidCostRule],
        ),
        (
            "provider type that is not a type reference",
            |v| *field_mut(field_mut(v, "types"), "echo.dpo@1.OutgoingEdge") = V::Integer(1),
            &[K::UnresolvedType, K::InvalidProviderType],
        ),
    ];
    let pack = current_docs_pack();

    for (case, mutate, compiler_refusal) in cases {
        let mut catalog = catalog_v3();
        mutate(&mut catalog);
        assert_eq!(
            compiler_admission(&catalog),
            Err(compiler_refusal.to_vec()),
            "{case}: compiler admission"
        );
        assert_eq!(
            pack.validate_contract(CATALOG_CONTRACT, &catalog),
            Err(ProviderContractInstanceValidationErrorKind::SchemaMismatch),
            "{case}: published schema"
        );
    }
}

/// The current pack refuses a catalog with an incomplete uncalled pure entry.
#[test]
fn current_docs_pack_requires_complete_contracts_for_uncalled_pure_intrinsics() {
    // Publication rule: every pure intrinsic in a v3 catalog carries a
    // complete monomorphic contract, whether or not a consumer requires it.
    let pack = current_docs_pack();
    let generic = {
        let mut fields = pure_fields();
        fields.retain(|(key, _)| *key != "typeParameters");
        fields.push(("typeParameters", texts(&["T"])));
        fields.push(("contractVersion", text(VERSION)));
        fields.push((
            "costRule",
            map(vec![
                ("base", V::Integer(1)),
                ("perArgumentMax", V::Array(vec![V::Integer(0); 5])),
            ]),
        ));
        map(fields)
    };
    for (case, uncalled) in [
        ("generic pure constructor", generic),
        ("v1-shaped pure intrinsic", map(pure_fields())),
    ] {
        let mut catalog = catalog_v3();
        let V::Map(intrinsics) = field_mut(&mut catalog, "intrinsics") else {
            panic!("intrinsics map")
        };
        intrinsics.push((text("echo.dpo@1.uncalled"), uncalled));

        assert_eq!(
            pack.validate_contract(CATALOG_CONTRACT, &catalog),
            Err(ProviderContractInstanceValidationErrorKind::SchemaMismatch),
            "{case}: published schema"
        );
    }
}

/// The compiler context the source fixture names, with no target facts.
fn fixture_context() -> CompilerContext {
    CompilerContext::new()
        .with_operation_profile("p.read", "continuum.profile.read-only/v1")
        .with_budget(
            "p.small",
            CoreBudget {
                max_steps: 65_536,
                max_allocated_bytes: 1_048_576,
                max_output_bytes: 65_536,
            },
        )
}

/// Without admitted facts the fixture's intrinsic call does not resolve.
#[test]
fn source_fixture_does_not_compile_without_catalog_facts() {
    let source = include_str!("../../../fixtures/lang/intrinsics/content-address.amblicit");

    let errors = compile_to_core(
        &parse_module(source).expect("fixture parses"),
        &fixture_context(),
    )
    .expect_err("the intrinsic call needs admitted facts")
    .into_iter()
    .map(|error| error.kind)
    .collect::<Vec<_>>();

    assert_eq!(errors, [CompilerErrorKind::UnresolvedFunction]);
}

/// Source calling a pure intrinsic from a published v3 catalog compiles to
/// Core that the current pack accepts.
#[test]
fn source_calling_a_catalog_v3_pure_intrinsic_compiles_to_core() {
    let pack = current_docs_pack();
    let catalog = catalog_v3();
    pack.validate_contract(CATALOG_CONTRACT, &catalog)
        .expect("the current pack admits the catalog the source is compiled against");
    let facts = compiler_admission(&catalog).expect("compiler admits the v3 catalog");
    let mut context = fixture_context();
    for fact in facts {
        context = context.with_target_pure_intrinsic(fact);
    }
    let source = include_str!("../../../fixtures/lang/intrinsics/content-address.amblicit");

    let core = compile_to_core(&parse_module(source).expect("fixture parses"), &context)
        .expect("fixture compiles to Core");

    let CoreNode::Let {
        value: CoreExpr::Call { callee, args, .. },
        ..
    } = &core.intents["ids"].body.nodes[0]
    else {
        panic!("the intent's first node is not an intrinsic call binding")
    };
    assert_eq!(callee, CONTENT_ADDRESS);
    assert_eq!(args.len(), 5);
    let encoded = encode_core_module(&core).expect("Core encodes");
    pack.validate_domain(
        CORE_MODULE_DIGEST_DOMAIN,
        &decode_canonical_cbor(&encoded).expect("Core decodes"),
    )
    .expect("the current pack admits the compiled Core module");
}

// --- The catalog v3 (effect cost template) publication (#341) ---------------

/// Target-profile schema as published before catalog v3.
const PRE_EFFECT_COST_TARGET_PROFILE_CDDL: &[u8] =
    include_bytes!("../../../fixtures/target-profile/pre-effect-cost-target-profile.cddl");

/// Echo's `/v3` catalog, vendored byte for byte from Echo #1029.
const ECHO_V3_CATALOG: &[u8] =
    include_bytes!("../../../fixtures/echo-target-intrinsics-v3/resource.target-intrinsics-3.cbor");

fn echo_v3_catalog() -> V {
    decode_canonical_cbor(ECHO_V3_CATALOG).expect("vendored Echo catalog is canonical CBOR")
}

/// The typed-failures publication, reproduced from its frozen inputs. Its
/// Target IR schema is the one before `semanticBound`.
fn typed_failures_pack() -> ProviderContractPack {
    let pack = pack_with(
        PRE_ARM_PAYLOAD_CORE_CDDL,
        PRE_EFFECT_COST_TARGET_PROFILE_CDDL,
        include_bytes!("../../../fixtures/target-ir/pre-semantic-bound-target-ir.cddl"),
    );
    assert_eq!(
        pack.cddl_bytes(),
        include_bytes!(
            "../../../fixtures/provider-contracts/typed-failures-v1/edict-provider-contracts.cddl"
        ),
        "frozen inputs no longer reproduce the published typed-failures-v1 schema"
    );
    assert_eq!(
        pack.manifest_bytes(),
        include_bytes!("../../../fixtures/provider-contracts/typed-failures-v1/manifest.json"),
        "frozen inputs no longer reproduce the published typed-failures-v1 manifest"
    );
    pack
}

/// A small v3 catalog: the v2 catalog with a cost template on its effect.
fn catalog_v3() -> V {
    let mut catalog = catalog_v2();
    *field_mut(&mut catalog, "apiVersion") = text("edict.target-profile.intrinsics/v3");
    let V::Map(effect) = field_mut(field_mut(&mut catalog, "intrinsics"), "echo.dpo@1.replace")
    else {
        panic!("effect entry is a map")
    };
    effect.push((
        text("effectCostRule"),
        map(vec![
            ("steps", map(vec![("const", V::Integer(1))])),
            ("bytes", map(vec![("const", V::Integer(344))])),
        ]),
    ));
    catalog
}

fn effect_rule_mut(catalog: &mut V) -> &mut V {
    field_mut(
        field_mut(field_mut(catalog, "intrinsics"), "echo.dpo@1.replace"),
        "effectCostRule",
    )
}

/// Oracle: amblicit#341 "Final effect cost-template format"; Echo's catalog
/// passes the compiler's admission (`effect_cost_templates.rs`). Regression:
/// the pack published by #351 passed direct CDDL validation but failed to load
/// in the registry (`SchemaCompileFailed`) once a provider bound its catalog.
#[test]
fn current_pack_admits_echo_v3_catalog() {
    assert!(current_pack_admits(&echo_v3_catalog()));
}

/// The frozen typed-failures publication keeps refusing a v3 catalog.
#[test]
fn typed_failures_publication_refuses_a_v3_catalog() {
    assert_eq!(
        typed_failures_pack().validate_contract(CATALOG_CONTRACT, &echo_v3_catalog()),
        Err(ProviderContractInstanceValidationErrorKind::SchemaMismatch)
    );
}

/// Echo's published contract pack has exactly these bytes (SHA-256 `ed60e6ad…`,
/// Echo ruling C010), so until Echo replaces its schema a typed read emitted
/// with `semanticBound` fails its schema check, which runs before the lowerer;
/// the same Target IR without the field passes.
#[test]
fn typed_failures_publication_refuses_an_emitted_semantic_bound() {
    let pack = typed_failures_pack();
    let mut target_ir = decode_canonical_cbor(include_bytes!(
        "../../../fixtures/target-ir/canonical/echo-bounded-read.target-ir.cbor"
    ))
    .expect("canonical Target IR golden");
    assert_eq!(
        pack.validate_domain(TARGET_IR_ARTIFACT_DIGEST_DOMAIN, &target_ir),
        Err(ProviderArtifactSchemaValidationErrorKind::SchemaMismatch)
    );
    remove_field(
        field_mut(field_mut(&mut target_ir, "intents"), "replaceRange"),
        "semanticBound",
    );
    pack.validate_domain(TARGET_IR_ARTIFACT_DIGEST_DOMAIN, &target_ir)
        .expect("without the field the published schema accepts the typed read");
}

/// One catalog wire version (#374): the current pack's root refuses a `/v2`
/// catalog, the superseded version, even one that is otherwise well formed.
#[test]
fn current_pack_refuses_a_v2_catalog() {
    assert!(!current_pack_admits(&catalog_v2()));
}

/// The compiler admits only `/v3` catalogs (#374): a `/v2` catalog is
/// malformed.
#[test]
fn compiler_admission_refuses_a_v2_catalog() {
    assert_eq!(
        compiler_admission(&catalog_v2()),
        Err(vec![TargetPureIntrinsicFailureKind::MalformedCatalog])
    );
}

#[test]
fn current_pack_admits_a_minimal_v3_catalog() {
    assert!(current_pack_admits(&catalog_v3()));
}

/// Catalog v3 requires a template on every effect intrinsic.
#[test]
fn current_pack_refuses_a_v3_effect_without_a_template() {
    let mut catalog = catalog_v3();
    remove_field(
        field_mut(field_mut(&mut catalog, "intrinsics"), "echo.dpo@1.replace"),
        "effectCostRule",
    );
    assert!(!current_pack_admits(&catalog));
}

/// Malformed templates: a one-term sum, an unknown measure, a missing half,
/// and a negative constant.
#[test]
fn current_pack_refuses_malformed_v3_templates() {
    let malformed = [
        map(vec![
            (
                "steps",
                map(vec![(
                    "sum",
                    V::Array(vec![map(vec![("const", V::Integer(1))])]),
                )]),
            ),
            ("bytes", map(vec![("const", V::Integer(0))])),
        ]),
        map(vec![
            (
                "steps",
                map(vec![("measure", map(vec![("unknown", text("steps"))]))]),
            ),
            ("bytes", map(vec![("const", V::Integer(0))])),
        ]),
        map(vec![("steps", map(vec![("const", V::Integer(1))]))]),
        map(vec![
            ("steps", map(vec![("const", V::Integer(-1))])),
            ("bytes", map(vec![("const", V::Integer(0))])),
        ]),
    ];
    for (index, rule) in malformed.into_iter().enumerate() {
        let mut catalog = catalog_v3();
        *effect_rule_mut(&mut catalog) = rule;
        assert!(!current_pack_admits(&catalog), "malformed template {index}");
    }
}

/// A malformed `parameters` declaration is refused.
#[test]
fn current_pack_refuses_a_malformed_v3_parameter() {
    let mut catalog = catalog_v3();
    let V::Map(fields) = &mut catalog else {
        panic!("catalog is a map")
    };
    fields.push((
        text("parameters"),
        map(vec![(
            "maxEdgeScans",
            map(vec![("path", texts(&[])), ("kind", text("uint"))]),
        )]),
    ));
    assert!(!current_pack_admits(&catalog));
}

/// `/v3`-only keys do not make a `/v2` catalog valid.
#[test]
fn current_pack_refuses_a_v2_catalog_with_a_template() {
    let mut catalog = catalog_v3();
    *field_mut(&mut catalog, "apiVersion") = text("edict.target-profile.intrinsics/v2");
    assert!(!current_pack_admits(&catalog));
}

#[test]
fn current_pack_refuses_a_v2_catalog_with_parameters() {
    let mut catalog = catalog_v2();
    let V::Map(fields) = &mut catalog else {
        panic!("catalog is a map")
    };
    fields.push((text("parameters"), V::Map(Vec::new())));
    assert!(!current_pack_admits(&catalog));
}

/// A v3 catalog declaring `count` well-formed parameters.
fn catalog_v3_with_parameters(count: usize) -> V {
    let mut catalog = catalog_v3();
    let V::Map(fields) = &mut catalog else {
        panic!("catalog is a map")
    };
    let declarations = (0..count)
        .map(|index| {
            (
                text(&format!("p{index}")),
                map(vec![
                    ("path", texts(&["graphReads"])),
                    ("kind", text("uint")),
                ]),
            )
        })
        .collect();
    fields.push((text("parameters"), V::Map(declarations)));
    catalog
}

/// Oracle: the decoder's limit, `MAX_DECLARATIONS` = 64 in
/// `crates/amblicit-syntax/src/target_ir/effect_parameters.rs`.
#[test]
fn current_pack_admits_v3_parameters_at_the_decoder_limit() {
    assert!(current_pack_admits(&catalog_v3_with_parameters(64)));
}

#[test]
fn current_pack_refuses_v3_parameters_above_the_decoder_limit() {
    assert!(!current_pack_admits(&catalog_v3_with_parameters(65)));
}

/// Oracle: the decoder refuses `then` after no item step (`effect_costs.rs`).
#[test]
fn current_pack_refuses_then_after_no_item_step() {
    let mut catalog = catalog_v3();
    *effect_rule_mut(&mut catalog) = map(vec![
        (
            "steps",
            map(vec![(
                "measure",
                map(vec![(
                    "bytesMax",
                    map(vec![(
                        "path",
                        map(vec![
                            ("side", text("input")),
                            ("fields", texts(&["rows"])),
                            ("item", V::Integer(0)),
                            ("then", texts(&["a"])),
                        ]),
                    )]),
                )]),
            )]),
        ),
        ("bytes", map(vec![("const", V::Integer(0))])),
    ]);
    assert!(!current_pack_admits(&catalog));
}

// --- The current pack through the provider artifact-schema registry ---------
//
// A provider package vendors the pack CDDL as one artifact schema and binds
// its roots to domains; the compiler loads that package through
// `ProviderArtifactSchemaRegistry::from_manifest`, whose safety audit is
// stricter than validating against the CDDL directly. Every assertion about
// what the current pack admits therefore also runs through the registry.

const PACK_SCHEMA_ROLE: &str = "schema.provider-contracts";
const V3_CATALOG_DOMAIN: &str = "runtime.dpo.intrinsics/v3";

fn sha256_review(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("sha256:{:x}", Sha256::digest(bytes))
}

fn review_resource(coordinate: &str, digest: String) -> ResourceRef {
    ResourceRef {
        coordinate: coordinate.to_owned(),
        digest: Some(digest),
    }
}

/// A provider manifest that carries `schema` under one role and binds each
/// `(domain, root)` pair to it, loaded through the compiler's registry path.
fn registry_binding(
    schema: &[u8],
    bindings: &[(String, String)],
) -> Result<ProviderArtifactSchemaRegistry, ProviderSchemaRegistryFailure> {
    let manifest = TargetProviderManifest {
        api_version: TARGET_PROVIDER_MANIFEST_API_VERSION.to_owned(),
        provider_abi: TARGET_PROVIDER_ABI.to_owned(),
        provider: review_resource("runtime.provider@1", format!("sha256:{}", "3".repeat(64))),
        artifacts: vec![ProviderArtifactRef {
            role: PACK_SCHEMA_ROLE.to_owned(),
            artifact_kind: ProviderArtifactKind::ArtifactSchema,
            resource: review_resource("runtime.provider-artifacts.cddl@1", sha256_review(schema)),
            source: ProviderArtifactSource::Generated {
                semantic_source: review_resource(
                    "runtime.semantic-source@1",
                    format!("sha256:{}", "1".repeat(64)),
                ),
                generator: review_resource(
                    "runtime.provider-generator@1",
                    format!("sha256:{}", "2".repeat(64)),
                ),
            },
        }],
        schema_bindings: bindings
            .iter()
            .map(|(domain, root)| ProviderSchemaBinding {
                domain: domain.clone(),
                schema_role: PACK_SCHEMA_ROLE.to_owned(),
                format: ProviderSchemaFormat::SelfContainedCddlV1,
                root_rule: root.clone(),
            })
            .collect(),
    };
    let validated = bind_target_provider_manifest(&manifest).expect("manifest validates");
    ProviderArtifactSchemaRegistry::from_manifest(
        &validated,
        [ResolvedProviderSchemaArtifact {
            role: PACK_SCHEMA_ROLE.to_owned(),
            bytes: Arc::from(schema),
        }],
        bindings.iter().map(|(domain, _)| domain.as_str()),
    )
}

/// The current pack's catalog root bound to a `/v3` intrinsics domain, as Echo
/// binds `echo.dpo.intrinsics/v3`. Built once: construction audits the schema.
fn current_catalog_registry() -> &'static ProviderArtifactSchemaRegistry {
    static REGISTRY: OnceLock<ProviderArtifactSchemaRegistry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        registry_binding(
            CURRENT_PACK_CDDL,
            &[(
                V3_CATALOG_DOMAIN.to_owned(),
                "intrinsics-document".to_owned(),
            )],
        )
        .unwrap_or_else(|failure| {
            panic!("the current pack's catalog root must load in the registry: {failure}")
        })
    })
}

/// The published catalog-v3 pack, `effect-cost-catalog-v1` (frozen at its
/// first publication), as a provider package vendors it. Its catalog root is
/// the one the target-profile ABI source states: `/v2` or `/v3`.
const CURRENT_PACK_CDDL: &[u8] = include_bytes!(
    "../../../fixtures/provider-contracts/arm-payloads-v1/edict-provider-contracts.cddl"
);

/// What the current pack decides for `catalog`. Direct CDDL validation and
/// the registry must agree, and a refusal from either must be a schema
/// mismatch, not an unknown contract or an unsupported domain.
fn current_pack_admits(catalog: &V) -> bool {
    let direct = current_docs_pack().validate_contract(CATALOG_CONTRACT, catalog);
    let registry = current_catalog_registry().validate_canonical_value(V3_CATALOG_DOMAIN, catalog);
    match (direct, registry) {
        (Ok(()), Ok(())) => true,
        (
            Err(ProviderContractInstanceValidationErrorKind::SchemaMismatch),
            Err(ProviderArtifactSchemaValidationErrorKind::SchemaMismatch),
        ) => false,
        (direct, registry) => {
            panic!("direct CDDL ({direct:?}) and the registry ({registry:?}) disagree or refuse for the wrong reason")
        }
    }
}

/// Every root the current pack publishes, contract or domain, loads in the
/// registry. Oracle: the pack manifest lists the roots a provider may bind.
#[test]
fn registry_loads_every_root_of_the_current_pack() {
    let pack = current_docs_pack();
    assert_eq!(
        pack.cddl_bytes(),
        CURRENT_PACK_CDDL,
        "the committed current pack is stale; run cargo xtask provider-contract-pack --write"
    );
    let roots: BTreeSet<&str> = pack
        .manifest()
        .contracts
        .iter()
        .map(|binding| binding.root_rule.as_str())
        .chain(
            pack.manifest()
                .domains
                .iter()
                .map(|binding| binding.root_rule.as_str()),
        )
        .collect();
    assert_eq!(roots.len(), 12, "witness count of published roots");
    let refused: Vec<String> = roots
        .iter()
        .filter_map(|root| {
            registry_binding(
                CURRENT_PACK_CDDL,
                &[(format!("runtime.pack-root.{root}/v1"), (*root).to_owned())],
            )
            .err()
            .map(|failure| format!("{root}: {failure}"))
        })
        .collect();
    assert_eq!(refused, Vec::<String>::new());
}

/// `n` nested products whose first factor nests; the innermost expression,
/// `leaf`, sits at level `n` (steps is level 0).
fn nested_expression(n: usize, leaf: V) -> V {
    (0..n).fold(leaf, |inner, _| {
        map(vec![(
            "product",
            V::Array(vec![inner, map(vec![("const", V::Integer(1))])]),
        )])
    })
}

/// A `bytesMax` measure (level 1) whose type, at level 2, nests records until
/// a `word` at level `n`.
fn nested_type_measure(n: usize) -> V {
    let ty = (2..n).fold(map(vec![("word", V::Null)]), |inner, _| {
        map(vec![("record", map(vec![("f", inner)]))])
    });
    map(vec![("measure", map(vec![("bytesMax", ty)]))])
}

fn catalog_v3_with_steps(steps: V) -> V {
    let mut catalog = catalog_v3();
    *effect_rule_mut(&mut catalog) = map(vec![
        ("steps", steps),
        ("bytes", map(vec![("const", V::Integer(0))])),
    ]);
    catalog
}

/// Oracle: the published depth, `TARGET_EFFECT_COST_MAX_DEPTH`
/// (`docs/abi/edict-target-profile.cddl`). Effect-cost admission enforces the
/// same levels (`effect_cost_admission_reads_nesting_exactly_to_the_published_depth`).
#[test]
fn current_pack_admits_cost_nesting_exactly_to_the_published_depth() {
    let depth = TARGET_EFFECT_COST_MAX_DEPTH;
    let constant = map(vec![("const", V::Integer(1))]);
    let parameter = map(vec![("measure", map(vec![("parameter", text("p"))]))]);
    let cases = [
        (
            "expression at the limit",
            nested_expression(depth, constant.clone()),
            true,
        ),
        (
            "expression past the limit",
            nested_expression(depth + 1, constant),
            false,
        ),
        (
            "parameter measure at the limit",
            nested_expression(depth - 1, parameter.clone()),
            true,
        ),
        (
            "parameter measure past the limit",
            nested_expression(depth, parameter),
            false,
        ),
        ("type at the limit", nested_type_measure(depth), true),
        ("type past the limit", nested_type_measure(depth + 1), false),
    ];
    for (name, steps, admitted) in cases {
        assert_eq!(
            current_pack_admits(&catalog_v3_with_steps(steps)),
            admitted,
            "{name}"
        );
    }
}

/// The schema applies the depth limit to every rule in the catalog, including
/// an effect no program uses; the compiler admits the same catalog because it
/// reads only used effects' rules
/// (`effect_cost_admission_ignores_an_unused_effect_nested_past_the_limit`).
#[test]
fn current_pack_refuses_an_unused_effect_nested_past_the_limit() {
    let mut catalog = catalog_v3();
    let V::Map(intrinsics) = field_mut(&mut catalog, "intrinsics") else {
        panic!("intrinsics is a map")
    };
    let mut unused = intrinsics
        .iter()
        .find(|(key, _)| *key == text("echo.dpo@1.replace"))
        .map(|(_, entry)| entry.clone())
        .expect("effect entry");
    *field_mut(&mut unused, "effectCostRule") = map(vec![
        (
            "steps",
            nested_expression(
                TARGET_EFFECT_COST_MAX_DEPTH + 1,
                map(vec![("const", V::Integer(1))]),
            ),
        ),
        ("bytes", map(vec![("const", V::Integer(0))])),
    ]);
    intrinsics.push((text("echo.dpo@1.unused-effect"), unused));
    assert!(!current_pack_admits(&catalog));
}

// --- The bound pack (typed-failures-bound-v1) --------------------------------

/// The published bound pack: `typed-failures-v1` plus the `semanticBound` arm.
const BOUND_PACK_CDDL: &[u8] = include_bytes!(
    "../../../fixtures/provider-contracts/typed-failures-bound-v1/edict-provider-contracts.cddl"
);
const BOUND_PACK_MANIFEST: &[u8] =
    include_bytes!("../../../fixtures/provider-contracts/typed-failures-bound-v1/manifest.json");
/// The current Target IR schema, which carries `? semanticBound`.
/// The Target IR schema before `effectBound` and `effectKeys` (#428), which every frozen pack embeds.
const TARGET_IR_CDDL: &[u8] =
    include_bytes!("../../../fixtures/target-ir/pre-effect-bound-target-ir.cddl");
/// The Target IR schema as published before `semanticBound`.
const PRE_SEMANTIC_BOUND_TARGET_IR_CDDL: &[u8] =
    include_bytes!("../../../fixtures/target-ir/pre-semantic-bound-target-ir.cddl");

/// The bound pack, reproduced from its inputs (the retained typed-failures
/// target-profile schema and the current Target IR schema) and checked
/// against its published bytes.
fn bound_pack() -> ProviderContractPack {
    let pack = pack_with(
        PRE_ARM_PAYLOAD_CORE_CDDL,
        PRE_EFFECT_COST_TARGET_PROFILE_CDDL,
        TARGET_IR_CDDL,
    );
    assert_eq!(
        pack.cddl_bytes(),
        BOUND_PACK_CDDL,
        "its inputs no longer reproduce the published typed-failures-bound-v1 schema"
    );
    assert_eq!(
        pack.manifest_bytes(),
        BOUND_PACK_MANIFEST,
        "its inputs no longer reproduce the published typed-failures-bound-v1 manifest"
    );
    pack
}

/// The lines `new` adds to `old`, in order, when `old` is a subsequence of
/// `new`'s lines. Panics when `new` removes or changes a line of `old`.
fn added_lines<'a>(old: &str, new: &'a str) -> Vec<&'a str> {
    let mut old_lines = old.lines().peekable();
    let mut added = Vec::new();
    for line in new.lines() {
        if old_lines.peek() == Some(&line) {
            old_lines.next();
        } else {
            added.push(line);
        }
    }
    assert_eq!(
        old_lines.next(),
        None,
        "the newer schema removes or changes a line"
    );
    added
}

fn utf8(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).expect("UTF-8 schema")
}

/// Oracle: the pack Echo `main` pins (`typed-failures-v1`, frozen; CDDL
/// `ed60e6ad…`) plus exactly the lines the Target IR schema gained with
/// `semanticBound` (the diff of the two Target IR schema fragments), and
/// nothing else; its manifest differs only in the embedded schema and its
/// digest. The two SHA-256 values were computed independently, by the
/// generator at compiler commit `da1574f1` with only the Target IR fragment
/// replaced by the bound's (Echo #1052 decision evidence, Fact 3).
#[test]
fn bound_pack_is_typed_failures_v1_plus_only_the_semantic_bound_arm() {
    use sha2::Digest as _;
    let pack = bound_pack();
    let typed_failures = typed_failures_pack();

    let schema_added = added_lines(
        utf8(PRE_SEMANTIC_BOUND_TARGET_IR_CDDL),
        utf8(TARGET_IR_CDDL),
    );
    assert_eq!(schema_added.len(), 16, "{schema_added:#?}");
    assert!(schema_added.contains(&"  ? semanticBound: semantic-bound,"));
    assert!(schema_added.contains(&"semantic-bound = {"));
    assert_eq!(
        added_lines(utf8(typed_failures.cddl_bytes()), utf8(pack.cddl_bytes())),
        schema_added
    );

    let strip = |manifest: &amblicit_provider_schema::ProviderContractPackManifest| {
        let mut manifest = manifest.clone();
        manifest.schema_bytes.clear();
        manifest.schema_sha256 = [0; 32];
        manifest
    };
    assert_eq!(strip(pack.manifest()), strip(typed_failures.manifest()));

    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(BOUND_PACK_CDDL)),
        "3eec1bffc4bd1533d25e12cf0bdb1d3a3393c2d402ea66ff5f0ab0d6fa0bfb4d"
    );
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(BOUND_PACK_MANIFEST)),
        "f81f529c4abaf20e383b7158b049cce918cb933543a4335917d9f6f4c94daaf2"
    );
}

/// The bound pack admits a typed read with `semanticBound` (the retained
/// in-domain golden) and the same intent without it (the shape of a graph
/// read or a program outside the domain, which carry none), and an effect
/// program, which carries none; it refuses a malformed bound.
#[test]
fn bound_pack_admits_intents_with_and_without_the_semantic_bound() {
    let pack = bound_pack();
    let golden = decode_canonical_cbor(include_bytes!(
        "../../../fixtures/target-ir/canonical/echo-bounded-read.target-ir.cbor"
    ))
    .expect("canonical Target IR golden");
    pack.validate_domain(TARGET_IR_ARTIFACT_DIGEST_DOMAIN, &golden)
        .expect("the in-domain typed read with its bound");

    let mut without = golden.clone();
    remove_field(
        field_mut(field_mut(&mut without, "intents"), "replaceRange"),
        "semanticBound",
    );
    pack.validate_domain(TARGET_IR_ARTIFACT_DIGEST_DOMAIN, &without)
        .expect("the same intent without the field");

    let effectful = decode_canonical_cbor(include_bytes!(
        "../../../fixtures/target-ir/canonical/echo-effectful.target-ir.cbor"
    ))
    .expect("canonical Target IR golden");
    pack.validate_domain(TARGET_IR_ARTIFACT_DIGEST_DOMAIN, &effectful)
        .expect("an effect program carries no bound");

    let mut malformed = golden;
    *field_mut(
        field_mut(
            field_mut(field_mut(&mut malformed, "intents"), "replaceRange"),
            "semanticBound",
        ),
        "units",
    ) = text("1048584");
    assert_eq!(
        pack.validate_domain(TARGET_IR_ARTIFACT_DIGEST_DOMAIN, &malformed),
        Err(ProviderArtifactSchemaValidationErrorKind::SchemaMismatch)
    );
}

/// The bound pack decides every catalog exactly as `typed-failures-v1` does:
/// it admits a `/v2` catalog and refuses `/v1` and `/v3` ones.
#[test]
fn bound_pack_decides_catalogs_as_typed_failures_v1() {
    let pack = bound_pack();
    let typed_failures = typed_failures_pack();
    pack.validate_contract(CATALOG_CONTRACT, &catalog_v2())
        .expect("the bound pack admits a /v2 catalog");
    for (case, catalog) in [
        ("v1", catalog_v1()),
        ("v2", catalog_v2()),
        ("v3", catalog_v3()),
        ("Echo v3", echo_v3_catalog()),
    ] {
        assert_eq!(
            pack.validate_contract(CATALOG_CONTRACT, &catalog),
            typed_failures.validate_contract(CATALOG_CONTRACT, &catalog),
            "{case}"
        );
    }
    assert_eq!(
        pack.validate_contract(CATALOG_CONTRACT, &catalog_v3()),
        Err(ProviderContractInstanceValidationErrorKind::SchemaMismatch)
    );
}

/// The `catalog-v3-only-v1` publication stays an exact frozen pair after
/// `effect-key-templates-v1` adds `keyTemplates` to the adapter schema
/// (flyingrobots/amblicit#427): its inputs are today's sources with the
/// adapter schema from before that field.
#[test]
fn catalog_v3_only_publication_is_reproduced_from_frozen_adapter_inputs() {
    let pack = pack_with(
        PRE_ARM_PAYLOAD_CORE_CDDL,
        include_bytes!("../../../docs/abi/edict-target-profile.cddl"),
        TARGET_IR_CDDL,
    );
    assert_eq!(
        pack.cddl_bytes(),
        include_bytes!(
            "../../../fixtures/provider-contracts/catalog-v3-only-v1/edict-provider-contracts.cddl"
        )
        .as_slice()
    );
    assert_eq!(
        pack.manifest_bytes(),
        include_bytes!("../../../fixtures/provider-contracts/catalog-v3-only-v1/manifest.json")
            .as_slice()
    );
}

/// The `effect-key-templates-v1` publication stays an exact frozen pair after
/// `effect-bound-v1` adds `effectBound` and `effectKeys` to the Target IR
/// schema (#428): today's adapter schema with the Target IR schema before
/// those fields.
#[test]
fn effect_key_templates_publication_is_reproduced_from_frozen_target_ir() {
    let pack = pack_with_adapter(
        PRE_ARM_PAYLOAD_CORE_CDDL,
        include_bytes!("../../../docs/abi/edict-target-profile.cddl"),
        TARGET_IR_CDDL,
        include_bytes!("../../../docs/abi/edict-lawpack-adapter.cddl"),
    );
    assert_eq!(
        pack.cddl_bytes(),
        include_bytes!(
            "../../../fixtures/provider-contracts/effect-key-templates-v1/edict-provider-contracts.cddl"
        )
        .as_slice()
    );
    assert_eq!(
        pack.manifest_bytes(),
        include_bytes!(
            "../../../fixtures/provider-contracts/effect-key-templates-v1/manifest.json"
        )
        .as_slice()
    );
}

/// The `effect-bound-v1` publication stays an exact frozen pair after
/// `arm-payloads-v1` adds the obstruction arm's `payload` to the Core schema
/// (#452): today's adapter and Target IR schemas with the Core schema before
/// that field.
#[test]
fn effect_bound_publication_is_reproduced_from_frozen_core() {
    let pack = pack_with_adapter(
        PRE_ARM_PAYLOAD_CORE_CDDL,
        include_bytes!("../../../docs/abi/edict-target-profile.cddl"),
        include_bytes!("../../../docs/abi/edict-target-ir.cddl"),
        include_bytes!("../../../docs/abi/edict-lawpack-adapter.cddl"),
    );
    assert_eq!(
        pack.cddl_bytes(),
        include_bytes!(
            "../../../fixtures/provider-contracts/effect-bound-v1/edict-provider-contracts.cddl"
        )
        .as_slice()
    );
    assert_eq!(
        pack.manifest_bytes(),
        include_bytes!("../../../fixtures/provider-contracts/effect-bound-v1/manifest.json")
            .as_slice()
    );
}
