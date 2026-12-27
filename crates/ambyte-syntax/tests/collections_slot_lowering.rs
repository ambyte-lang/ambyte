//! Target IR checks, candidate lowering and admission of slot operations
//! (ambyte-lang/ambyte#293).
//!
//! The specimens in `fixtures/lang/collections-slot/` compile to Core (#499).
//! Here the Core slot effects lower to one `ambyte.collections.artifact/v1`
//! candidate, the feature requirement is derived from the lowered program, and
//! the candidate is admitted through `collections_capability` against Echo's
//! collections offer. Without that offer the package is refused.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code fails loudly"
)]

use ambyte_syntax::canonical::CanonicalValue;
use ambyte_syntax::collections_artifact::{
    ArtifactBody, Basis, CollectionsArtifactErrorKind, CollectionsFeature, Limits, Place, Request,
    ResourceRef, RootOccurrence, SupportKey, SupportKind, SupportSubject, TypedValue,
};
use ambyte_syntax::collections_capability::{
    CollectionsCapabilityFailureKind, CollectionsContractHeader, ContractSide,
};
use ambyte_syntax::collections_lowering::{
    collections_features_used, lower_slot_candidate, SlotCandidateBinding, SlotLoweringErrorKind,
};
use ambyte_syntax::{
    author_lawpack, compile_to_core, decode_lawpack_adapter, decode_lawpack_bundle, parse_module,
    prepare_lawpack_compilation, CompilerContext, CoreModule, LawpackArtifactKind,
    LawpackAuthoringDefinition,
};

const LAWPACK: &str =
    include_str!("../../../fixtures/lang/collections-slot/collections.lawpack.json");
const OFFER: &str =
    include_str!("../../../fixtures/lang/collections-slot/echo-collections-offer.json");
const OPERATIONS: &str =
    include_str!("../../../fixtures/lang/collections-slot/SlotOperations.ambyte");
const READ: &str = include_str!("../../../fixtures/lang/collections-slot/ReadSlot.ambyte");
/// Echo's effect profile and its pinned profile digest (as in `fixtures/lang/effect-link`).
const ECHO_PROFILE: &str = "echo.dpo@2";
const ECHO_PROFILE_DIGEST: &str =
    "sha256:4e60b1297d4d5e38bb9029d225a7074c9e0a7932792cb8644276cdf7ceeb173c";

struct Compiled {
    context: CompilerContext,
    core: CoreModule,
    manifest_digest: String,
}

fn definition() -> LawpackAuthoringDefinition {
    serde_json::from_str(LAWPACK).unwrap()
}

fn compile(source: &str) -> Compiled {
    compile_with(source, &definition())
}

fn compile_with(source: &str, definition: &LawpackAuthoringDefinition) -> Compiled {
    let authored = author_lawpack(definition, &[]).unwrap();
    let artifact = |kind| authored.artifact(kind).unwrap();
    let manifest = artifact(LawpackArtifactKind::Manifest);
    assert!(
        source.contains(&format!("digest \"{}\"", manifest.digest())),
        "the specimen pins the lawpack's digest {}",
        manifest.digest()
    );
    let bundle = decode_lawpack_bundle(
        manifest.bytes(),
        artifact(LawpackArtifactKind::Exports).bytes(),
    )
    .unwrap();
    let adapter = decode_lawpack_adapter(
        &bundle,
        ECHO_PROFILE,
        artifact(LawpackArtifactKind::Adapter).bytes(),
    )
    .unwrap();
    let module = parse_module(source).unwrap();
    let preparation = prepare_lawpack_compilation(&module, &bundle, &adapter).unwrap();
    let context = preparation.compiler_context().clone();
    let core = compile_to_core(&module, &context).expect("the specimen compiles to Core");
    Compiled {
        context,
        core,
        manifest_digest: manifest.digest().to_owned(),
    }
}

fn sha256_bytes(digest: &str) -> [u8; 32] {
    let hex = digest.strip_prefix("sha256:").unwrap();
    let mut out = [0; 32];
    for (index, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).unwrap();
    }
    out
}

/// Echo's collections offer, read from the checked-in offer resource.
fn echo_offer() -> CollectionsContractHeader {
    let offer: serde_json::Value = serde_json::from_str(OFFER).unwrap();
    CollectionsContractHeader {
        api_version: offer["apiVersion"].as_str().unwrap().to_owned(),
        semantics_id: offer["semantics"]["id"].as_str().unwrap().to_owned(),
        semantics_digest: sha256_bytes(offer["semantics"]["digest"].as_str().unwrap()).to_vec(),
        features: offer["features"]
            .as_array()
            .unwrap()
            .iter()
            .map(|feature| feature.as_str().unwrap().to_owned())
            .collect(),
    }
}

fn bytes(value: &[u8]) -> CanonicalValue {
    CanonicalValue::Bytes(value.to_vec())
}

fn record(fields: &[(&str, CanonicalValue)]) -> CanonicalValue {
    CanonicalValue::Map(
        fields
            .iter()
            .map(|(name, value)| (CanonicalValue::Text((*name).to_owned()), value.clone()))
            .collect(),
    )
}

/// The shelf `s1` in the root collection `shelves`.
fn shelf() -> CanonicalValue {
    CanonicalValue::Array(vec![record(&[
        ("field", CanonicalValue::Text("shelves".to_owned())),
        ("key", bytes(b"s1")),
    ])])
}

fn restock_input() -> CanonicalValue {
    record(&[
        ("anchor", bytes(&[7; 32])),
        ("shelf", shelf()),
        ("fresh", bytes(b"fresh")),
        ("kept", bytes(b"kept")),
        ("gone", bytes(b"gone")),
        ("payload", bytes(b"apples")),
    ])
}

fn root() -> RootOccurrence {
    RootOccurrence {
        target_profile: ResourceRef {
            id: ECHO_PROFILE.to_owned(),
            digest: sha256_bytes(ECHO_PROFILE_DIGEST),
        },
        world: b"world".to_vec(),
        root: b"root".to_vec(),
    }
}

fn evidence_type() -> ResourceRef {
    ResourceRef {
        id: "echo.collections.support-evidence/v1".to_owned(),
        digest: [3; 32],
    }
}

fn limits() -> Limits {
    Limits {
        work: 64,
        scan: 0,
        results: 0,
        requests: 16,
        owner_depth: 4,
        group_depth: 4,
        content_nodes: 0,
        content_links: 0,
    }
}

/// Target-typed evidence naming the support kind. The target verifies it; the
/// compiler only places it.
fn evidence(key: &SupportKey) -> TypedValue {
    TypedValue {
        ty: evidence_type(),
        value: CanonicalValue::Text(format!("{:?}", key.kind)),
    }
}

fn binding(input: &CanonicalValue, limits: Limits) -> SlotCandidateBinding<'_> {
    SlotCandidateBinding {
        basis: Basis {
            root: root(),
            snapshot: b"snapshot-1".to_vec(),
            evidence: TypedValue {
                ty: evidence_type(),
                // The authored basis `input.anchor`; the target resolved it to this snapshot.
                value: input_field(input, "anchor"),
            },
        },
        limits,
        input,
        evidence: &evidence,
    }
}

fn input_field(input: &CanonicalValue, name: &str) -> CanonicalValue {
    let CanonicalValue::Map(entries) = input else {
        panic!("an input record");
    };
    entries
        .iter()
        .find(|(key, _)| *key == CanonicalValue::Text(name.to_owned()))
        .map_or(CanonicalValue::Null, |(_, value)| value.clone())
}

fn kinds_and_keys(support: &[(SupportKind, &SupportSubject)]) -> Vec<(SupportKind, Vec<u8>)> {
    support
        .iter()
        .map(|(kind, subject)| {
            let key = match subject {
                SupportSubject::Place(place) => match &place.key.value {
                    CanonicalValue::Bytes(key) => key.clone(),
                    other => panic!("unexpected key {other:?}"),
                },
                SupportSubject::Collection(collection) => collection.field.as_bytes().to_vec(),
            };
            (*kind, key)
        })
        .collect()
}

fn key_of(place: &Place) -> &[u8] {
    match &place.key.value {
        CanonicalValue::Bytes(key) => key,
        other => panic!("unexpected key {other:?}"),
    }
}

#[test]
fn the_adapter_targets_echo_and_no_placeholder_target_remains() {
    assert!(!LAWPACK.contains("collections-fixture"));
    let definition: serde_json::Value = serde_json::from_str(LAWPACK).unwrap();
    let adapters = definition["targetAdapters"].as_array().unwrap();
    assert_eq!(adapters.len(), 1);
    assert_eq!(adapters[0]["acceptedTargetProfile"]["id"], ECHO_PROFILE);
    assert_eq!(
        adapters[0]["acceptedTargetProfile"]["digest"],
        ECHO_PROFILE_DIGEST
    );
    assert_eq!(
        adapters[0]["acceptedTargetIr"]["id"],
        "ambyte.collections.artifact/v1"
    );
}

#[test]
fn the_echo_offer_names_the_lawpack_semantics_and_the_slot_feature() {
    let compiled = compile(READ);
    let offer = echo_offer();
    assert_eq!(offer.api_version, "ambyte.collections.artifact/v1");
    assert_eq!(offer.semantics_id, "ambyte.collections/v1");
    assert_eq!(
        offer.semantics_digest,
        sha256_bytes(&compiled.manifest_digest).to_vec(),
        "the offer binds the semantic contract the sources pin"
    );
    assert_eq!(offer.features, ["slot"]);
    let raw: serde_json::Value = serde_json::from_str(OFFER).unwrap();
    assert_eq!(raw["targetProfile"]["id"], ECHO_PROFILE);
    assert_eq!(raw["targetProfile"]["digest"], ECHO_PROFILE_DIGEST);
}

#[test]
fn restock_lowers_to_one_candidate_in_authored_request_order() {
    let compiled = compile(OPERATIONS);
    let input = restock_input();
    let lowered = lower_slot_candidate(
        &compiled.context,
        &compiled.core,
        "restock",
        &binding(&input, limits()),
    )
    .expect("restock lowers");
    let ArtifactBody::Candidate(candidate) = &lowered.artifact().body else {
        panic!("a candidate");
    };
    let leaves: Vec<(&str, &[u8])> = candidate
        .requests
        .iter()
        .map(|request| match request {
            Request::Get(p) => ("get", key_of(p)),
            Request::Add(p, _) => ("add", key_of(p)),
            Request::Replace(p, _) => ("replace", key_of(p)),
            Request::Remove(p) => ("remove", key_of(p)),
            Request::Group(_) => ("group", &[][..]),
        })
        .collect();
    assert_eq!(
        leaves,
        [
            ("get", &b"fresh"[..]),
            ("get", b"kept"),
            ("get", b"gone"),
            ("add", b"fresh"),
            ("replace", b"kept"),
            ("remove", b"gone"),
        ]
    );
    assert_eq!(candidate.operation.intent, "restock");
    assert_eq!(candidate.basis.snapshot, b"snapshot-1");
    // Every place sits under the shelf's owner path, in the authored field.
    let Request::Add(place, value) = &candidate.requests[3] else {
        panic!("an add");
    };
    assert_eq!(place.collection.field, "items");
    assert_eq!(place.collection.owner.len(), 1);
    assert_eq!(place.collection.owner[0].field, "shelves");
    assert_eq!(place.collection.root, root());
    assert_eq!(value.value, bytes(b"apples"));
    lowered.artifact().encode().expect("the candidate encodes");
}

#[test]
fn candidate_support_is_exactly_what_the_requests_observe() {
    let compiled = compile(OPERATIONS);
    let input = restock_input();
    let lowered = lower_slot_candidate(
        &compiled.context,
        &compiled.core,
        "restock",
        &binding(&input, limits()),
    )
    .unwrap();
    let ArtifactBody::Candidate(candidate) = &lowered.artifact().body else {
        panic!("a candidate");
    };
    let support: Vec<_> = candidate
        .support
        .iter()
        .map(|fact| (fact.kind, &fact.subject))
        .collect();
    // Oracle: ruling W2. Each leaf observes its owner and slot; add adds the
    // range of `items`; remove adds the range and the children of `gone`.
    // The one shared owner is the shelf `s1`.
    let mut expected = vec![
        (SupportKind::Slot, b"fresh".to_vec()),
        (SupportKind::Slot, b"gone".to_vec()),
        (SupportKind::Slot, b"kept".to_vec()),
        (SupportKind::Range, b"items".to_vec()),
        (SupportKind::Owner, b"s1".to_vec()),
        (SupportKind::Children, b"gone".to_vec()),
    ];
    let mut actual = kinds_and_keys(&support);
    expected.sort();
    actual.sort();
    assert_eq!(actual, expected);
    // Evidence comes from the binding, keyed by the support it covers.
    assert!(candidate
        .support
        .iter()
        .all(|fact| fact.evidence.value == CanonicalValue::Text(format!("{:?}", fact.kind))));
}

#[test]
fn candidate_work_follows_the_reference_preparation_schedule() {
    let compiled = compile(OPERATIONS);
    let input = restock_input();
    let lowered = lower_slot_candidate(
        &compiled.context,
        &compiled.core,
        "restock",
        &binding(&input, limits()),
    )
    .unwrap();
    let ArtifactBody::Candidate(candidate) = &lowered.artifact().body else {
        panic!("a candidate");
    };
    // Oracle: collections-reference-v1 § Reference work units. One unit per
    // request visit (6), per support observation including repeats (gets 3x2,
    // add 3, replace 2, remove 4 = 15) and per exclusive normalization (3).
    assert_eq!(candidate.work_used, 24);
    assert_eq!(candidate.mutations.len(), 3);
}

#[test]
fn a_read_only_operation_lowers_to_a_get_candidate() {
    let compiled = compile(READ);
    let input = record(&[
        ("anchor", bytes(&[7; 32])),
        ("shelf", shelf()),
        ("key", bytes(b"k")),
        ("fallback", bytes(b"none")),
    ]);
    let lowered = lower_slot_candidate(
        &compiled.context,
        &compiled.core,
        "peek",
        &binding(&input, limits()),
    )
    .unwrap();
    let ArtifactBody::Candidate(candidate) = &lowered.artifact().body else {
        panic!("a candidate");
    };
    assert_eq!(candidate.requests.len(), 1);
    assert!(matches!(candidate.requests[0], Request::Get(_)));
    assert_eq!(candidate.mutations, [] as [Request; 0]);
    // Request, owner and slot observations: 3 units.
    assert_eq!(candidate.work_used, 3);
}

#[test]
fn feature_use_is_derived_from_the_lowered_program() {
    let compiled = compile(OPERATIONS);
    assert_eq!(
        collections_features_used(&compiled.context, &compiled.core),
        [CollectionsFeature::Slot]
    );
    let input = restock_input();
    let lowered = lower_slot_candidate(
        &compiled.context,
        &compiled.core,
        "restock",
        &binding(&input, limits()),
    )
    .unwrap();
    assert_eq!(lowered.requirement().features, ["slot"]);
    assert_eq!(
        lowered.requirement().semantics_digest,
        sha256_bytes(&compiled.manifest_digest).to_vec()
    );
    assert_eq!(lowered.artifact().features, [CollectionsFeature::Slot]);
}

#[test]
fn a_slot_effect_under_an_unexecuted_branch_still_counts_as_use() {
    let source = READ.replacen(
        "  let read: coll.Reading = coll.get(slot)\n    else {\n      ownerMissing(place) => coll.OwnerUnavailable,\n      unavailable(place) => coll.Unavailable,\n      incomplete(place) => coll.Incomplete,\n    };\n  let value: Option<coll.Payload> = read.value;\n  return if isSome(value) then unwrap(value) else input.fallback;",
        "  if false {\n    let read: coll.Reading = coll.get(slot)\n      else {\n        ownerMissing(place) => coll.OwnerUnavailable,\n        unavailable(place) => coll.Unavailable,\n        incomplete(place) => coll.Incomplete,\n      };\n  }\n  return input.fallback;",
        1,
    );
    assert_ne!(source, READ, "edit anchor");
    let compiled = compile(&source);
    assert_eq!(
        collections_features_used(&compiled.context, &compiled.core),
        [CollectionsFeature::Slot]
    );
    let input = record(&[
        ("anchor", bytes(&[7; 32])),
        ("shelf", shelf()),
        ("key", bytes(b"k")),
        ("fallback", bytes(b"none")),
    ]);
    let refused = lower_slot_candidate(
        &compiled.context,
        &compiled.core,
        "peek",
        &binding(&input, limits()),
    )
    .expect_err("a guarded slot effect has no single-candidate lowering");
    assert_eq!(
        refused.kind(),
        SlotLoweringErrorKind::SlotEffectUnderControl
    );
}

#[test]
fn echo_with_the_collections_offer_admits_the_candidate() {
    let compiled = compile(OPERATIONS);
    let input = restock_input();
    let lowered = lower_slot_candidate(
        &compiled.context,
        &compiled.core,
        "restock",
        &binding(&input, limits()),
    )
    .unwrap();
    let admitted = lowered.admit(Some(&echo_offer())).expect("admitted");
    assert_eq!(admitted.features(), [CollectionsFeature::Slot]);
    let bytes = admitted.encode().unwrap();
    assert_eq!(bytes, [lowered.artifact().encode().unwrap()]);
}

#[test]
fn a_target_without_the_slot_capability_refuses_the_package() {
    let compiled = compile(OPERATIONS);
    let input = restock_input();
    let lowered = lower_slot_candidate(
        &compiled.context,
        &compiled.core,
        "restock",
        &binding(&input, limits()),
    )
    .unwrap();
    let refused = lowered.admit(None).expect_err("no offer, no slot");
    assert_eq!(
        refused.kind(),
        CollectionsCapabilityFailureKind::UnsupportedFeature
    );
    assert_eq!(refused.side(), Some(ContractSide::Offer));
    assert_eq!(refused.feature(), Some(CollectionsFeature::Slot));

    let mut content_only = echo_offer();
    content_only.features = vec!["content".to_owned()];
    let refused = lowered
        .admit(Some(&content_only))
        .expect_err("the offer lacks slot");
    assert_eq!(
        refused.kind(),
        CollectionsCapabilityFailureKind::UnsupportedFeature
    );
}

#[test]
fn an_offer_for_other_semantics_is_refused() {
    let compiled = compile(OPERATIONS);
    let input = restock_input();
    let lowered = lower_slot_candidate(
        &compiled.context,
        &compiled.core,
        "restock",
        &binding(&input, limits()),
    )
    .unwrap();
    let mut other = echo_offer();
    other.semantics_digest = vec![0; 32];
    let refused = lowered.admit(Some(&other)).expect_err("digest mismatch");
    assert_eq!(
        refused.kind(),
        CollectionsCapabilityFailureKind::SemanticsMismatch
    );
}

#[test]
fn a_field_that_is_not_a_literal_is_refused() {
    let source = OPERATIONS
        .replacen(
            "payload: Bytes<max=256> };",
            "payload: Bytes<max=256>, which: coll.Field };",
            1,
        )
        .replacen(
            "{ owner: input.shelf, field: \"items\", key: input.gone }",
            "{ owner: input.shelf, field: input.which, key: input.gone }",
            1,
        );
    let compiled = compile(&source);
    let input = restock_input();
    let refused = lower_slot_candidate(
        &compiled.context,
        &compiled.core,
        "restock",
        &binding(&input, limits()),
    )
    .expect_err("a computed field is not a static collection");
    assert_eq!(refused.kind(), SlotLoweringErrorKind::UnloweredPlace);
}

#[test]
fn an_input_that_does_not_bind_a_place_is_refused() {
    let compiled = compile(OPERATIONS);
    let input = record(&[("anchor", bytes(&[7; 32])), ("shelf", shelf())]);
    let refused = lower_slot_candidate(
        &compiled.context,
        &compiled.core,
        "restock",
        &binding(&input, limits()),
    )
    .expect_err("the keys are missing");
    assert_eq!(refused.kind(), SlotLoweringErrorKind::InputMismatch);
}

#[test]
fn an_owner_that_is_not_an_owner_path_is_refused() {
    let compiled = compile(OPERATIONS);
    let input = record(&[
        ("anchor", bytes(&[7; 32])),
        ("shelf", bytes(b"not-a-path")),
        ("fresh", bytes(b"fresh")),
        ("kept", bytes(b"kept")),
        ("gone", bytes(b"gone")),
        ("payload", bytes(b"apples")),
    ]);
    let refused = lower_slot_candidate(
        &compiled.context,
        &compiled.core,
        "restock",
        &binding(&input, limits()),
    )
    .expect_err("an owner is a path");
    assert_eq!(refused.kind(), SlotLoweringErrorKind::InputMismatch);
}

#[test]
fn bound_values_that_alias_one_place_are_refused_by_normalization() {
    let compiled = compile(OPERATIONS);
    let input = record(&[
        ("anchor", bytes(&[7; 32])),
        ("shelf", shelf()),
        ("fresh", bytes(b"same")),
        ("kept", bytes(b"same")),
        ("gone", bytes(b"gone")),
        ("payload", bytes(b"apples")),
    ]);
    let refused = lower_slot_candidate(
        &compiled.context,
        &compiled.core,
        "restock",
        &binding(&input, limits()),
    )
    .expect_err("two mutations of one place");
    assert_eq!(
        refused.kind(),
        SlotLoweringErrorKind::Artifact(CollectionsArtifactErrorKind::DuplicateMutation)
    );
}

#[test]
fn a_request_limit_below_the_operation_is_refused() {
    let compiled = compile(OPERATIONS);
    let input = restock_input();
    let tight = Limits {
        requests: 5,
        ..limits()
    };
    let refused = lower_slot_candidate(
        &compiled.context,
        &compiled.core,
        "restock",
        &binding(&input, tight),
    )
    .expect_err("six requests exceed five");
    assert_eq!(
        refused.kind(),
        SlotLoweringErrorKind::Artifact(CollectionsArtifactErrorKind::BoundExceeded)
    );
}

#[test]
fn an_unknown_intent_is_refused() {
    let compiled = compile(OPERATIONS);
    let input = restock_input();
    let refused = lower_slot_candidate(
        &compiled.context,
        &compiled.core,
        "nope",
        &binding(&input, limits()),
    )
    .expect_err("no such intent");
    assert_eq!(refused.kind(), SlotLoweringErrorKind::UnknownIntent);
}

fn lower_with(
    source: &str,
    intent: &str,
    input: &CanonicalValue,
    basis_value: Option<CanonicalValue>,
) -> SlotLoweringErrorKind {
    let compiled = compile(source);
    let mut bound = binding(input, limits());
    if let Some(value) = basis_value {
        bound.basis.evidence.value = value;
    }
    lower_slot_candidate(&compiled.context, &compiled.core, intent, &bound)
        .expect_err("refused")
        .kind()
}

#[test]
fn a_basis_other_than_the_authored_basis_is_refused() {
    // The program declares `basis input.anchor`; a target basis resolved from
    // another anchor must not stand in for it.
    let kind = lower_with(
        OPERATIONS,
        "restock",
        &restock_input(),
        Some(bytes(&[8; 32])),
    );
    assert_eq!(kind, SlotLoweringErrorKind::BasisMismatch);
}

#[test]
fn a_read_after_commit_is_refused() {
    let source = OPERATIONS.replacen(
        "  return settled;",
        "  let late: coll.Reading = coll.get(keptSlot)\n    else {\n      ownerMissing(place) => coll.OwnerUnavailable,\n      unavailable(place) => coll.Unavailable,\n      incomplete(place) => coll.Incomplete,\n    };\n  return settled;",
        1,
    );
    assert_ne!(source, OPERATIONS, "edit anchor");
    let kind = lower_with(&source, "restock", &restock_input(), None);
    assert_eq!(kind, SlotLoweringErrorKind::AfterCommit);
}

#[test]
fn an_intent_without_slot_effects_is_refused() {
    let source = READ.replacen(
        "  let read: coll.Reading = coll.get(slot)\n    else {\n      ownerMissing(place) => coll.OwnerUnavailable,\n      unavailable(place) => coll.Unavailable,\n      incomplete(place) => coll.Incomplete,\n    };\n  let value: Option<coll.Payload> = read.value;\n  return if isSome(value) then unwrap(value) else input.fallback;",
        "  return input.fallback;",
        1,
    );
    assert_ne!(source, READ, "edit anchor");
    let input = record(&[
        ("anchor", bytes(&[7; 32])),
        ("shelf", shelf()),
        ("key", bytes(b"k")),
        ("fallback", bytes(b"none")),
    ]);
    assert_eq!(
        lower_with(&source, "peek", &input, None),
        SlotLoweringErrorKind::NoSlotOperation
    );
}

#[test]
fn a_guard_in_a_slot_operation_is_refused() {
    // The candidate has no conditional request, so a guard the program checks
    // would be dropped: the target would apply mutations the source guards.
    let source = OPERATIONS.replacen(
        "  let settled: coll.Done",
        "  require input.fresh == input.kept else coll.NotFound;\n  let settled: coll.Done",
        1,
    );
    assert_ne!(source, OPERATIONS, "edit anchor");
    assert_eq!(
        lower_with(&source, "restock", &restock_input(), None),
        SlotLoweringErrorKind::UnloweredGuard
    );
}

#[test]
fn a_guard_nested_in_a_branch_is_refused() {
    let source = OPERATIONS.replacen(
        "  let settled: coll.Done",
        "  if input.fresh == input.kept {\n    require false else coll.NotFound;\n  }\n  let settled: coll.Done",
        1,
    );
    assert_ne!(source, OPERATIONS, "edit anchor");
    assert_eq!(
        lower_with(&source, "restock", &restock_input(), None),
        SlotLoweringErrorKind::UnloweredGuard
    );
}

const GET_ELSE: &str = "else {\n      ownerMissing(place) => coll.OwnerUnavailable,\n      unavailable(place) => coll.Unavailable,\n      incomplete(place) => coll.Incomplete,\n    }";

/// `peek` with its read moved under a branch whose condition depends on the input.
fn branched_read() -> String {
    let source = READ.replacen(
        "  let read: coll.Reading = coll.get(slot)\n    else {\n      ownerMissing(place) => coll.OwnerUnavailable,\n      unavailable(place) => coll.Unavailable,\n      incomplete(place) => coll.Incomplete,\n    };\n  let value: Option<coll.Payload> = read.value;\n  return if isSome(value) then unwrap(value) else input.fallback;",
        &format!(
            "  if input.key == input.fallback {{\n    let read: coll.Reading = coll.get(slot)\n      {GET_ELSE};\n  }}\n  return input.fallback;"
        ),
        1,
    );
    assert_ne!(source, READ, "edit anchor");
    source
}

/// `peek` with its read inside a bounded loop over an input list.
fn looped_read() -> String {
    let source = READ
        .replacen(
            "fallback: Bytes<max=256> }",
            "fallback: Bytes<max=256>, keys: List<Bytes<max=32>, max=2> }",
            1,
        )
        .replacen(
            "  let slot: coll.Place = { owner: input.shelf, field: \"items\", key: input.key };\n  let read: coll.Reading = coll.get(slot)\n    else {\n      ownerMissing(place) => coll.OwnerUnavailable,\n      unavailable(place) => coll.Unavailable,\n      incomplete(place) => coll.Incomplete,\n    };\n  let value: Option<coll.Payload> = read.value;\n  return if isSome(value) then unwrap(value) else input.fallback;",
            &format!(
                "  for each in input.keys bounded 2 {{\n    let slot: coll.Place = {{ owner: input.shelf, field: \"items\", key: each }};\n    let read: coll.Reading = coll.get(slot)\n      {GET_ELSE};\n  }}\n  return input.fallback;"
            ),
            1,
        );
    assert_ne!(source, READ, "edit anchor");
    source
}

fn peek_input(key: &[u8]) -> CanonicalValue {
    record(&[
        ("anchor", bytes(&[7; 32])),
        ("shelf", shelf()),
        ("key", bytes(key)),
        (
            "keys",
            CanonicalValue::Array(vec![bytes(b"a"), bytes(b"b")]),
        ),
        ("fallback", bytes(b"none")),
    ])
}

fn refusal(
    source: &str,
    input: &CanonicalValue,
) -> ambyte_syntax::collections_lowering::SlotLoweringError {
    let compiled = compile(source);
    lower_slot_candidate(
        &compiled.context,
        &compiled.core,
        "peek",
        &binding(input, limits()),
    )
    .expect_err("control flow around a slot effect has no single-candidate form")
}

#[test]
fn unsupported_control_flow_is_a_typed_refusal_of_the_current_lowering() {
    // Owner rulings 2026-12-07, W6: straight-line-only lowering is a limitation
    // of the current lowering, not a language law. The refusal is typed and
    // says so; it never depends on what the program would do when run.
    for (what, source) in [("branch", branched_read()), ("loop", looped_read())] {
        let refused = refusal(&source, &peek_input(b"k"));
        assert_eq!(
            refused.kind(),
            SlotLoweringErrorKind::SlotEffectUnderControl,
            "{what}"
        );
        let message = refused.to_string();
        assert!(
            message.contains("current lowering"),
            "{what}: the refusal names the current lowering as the limit: {message}"
        );
        assert!(
            !message.to_lowercase().contains("law"),
            "{what}: no language law is claimed: {message}"
        );
    }
}

#[test]
fn control_flow_is_refused_before_any_input_is_read() {
    // The branch condition is true for one input and false for the other, and a
    // third input binds nothing at all. Lowering never executes the program, so
    // all three refuse identically, and before input binding could fail.
    let source = branched_read();
    let taken = refusal(&source, &peek_input(b"none"));
    let skipped = refusal(&source, &peek_input(b"k"));
    let unbound = refusal(&source, &record(&[]));
    assert_eq!(taken, skipped);
    assert_eq!(taken, unbound);
    assert_eq!(taken.kind(), SlotLoweringErrorKind::SlotEffectUnderControl);
}

fn rename_effects(block: &mut ambyte_syntax::CoreBlock, name: &str) -> usize {
    use ambyte_syntax::CoreNode;
    let mut renamed = 0;
    for node in &mut block.nodes {
        match node {
            CoreNode::Effect { effect, .. } => {
                name.clone_into(effect);
                renamed += 1;
            }
            CoreNode::For { body, .. } => renamed += rename_effects(body, name),
            CoreNode::Branch {
                then_block,
                else_block,
                ..
            } => {
                renamed += rename_effects(then_block, name);
                renamed += rename_effects(else_block, name);
            }
            _ => {}
        }
    }
    renamed
}

#[test]
fn an_effect_outside_the_collections_lawpack_is_refused_top_level_and_nested() {
    // A foreign effect is never dropped from the candidate silently.
    for (what, source) in [("top level", READ.to_owned()), ("nested", branched_read())] {
        let mut compiled = compile(&source);
        let intent = compiled.core.intents.get_mut("peek").unwrap();
        assert_eq!(rename_effects(&mut intent.body, "other.lawpack@1.read"), 1);
        let input = peek_input(b"k");
        let refused = lower_slot_candidate(
            &compiled.context,
            &compiled.core,
            "peek",
            &binding(&input, limits()),
        )
        .expect_err("a foreign effect has no place in a collections candidate");
        assert_eq!(
            refused.kind(),
            SlotLoweringErrorKind::MixedEffects,
            "{what}"
        );
    }
}

#[test]
fn a_written_value_that_is_neither_literal_nor_input_is_refused() {
    let source = OPERATIONS.replacen(
        "value: input.payload })\n    else {\n      ownerMissing(place) => coll.OwnerUnavailable,\n      alreadyPresent",
        "value: if input.fresh == input.kept then input.payload else input.kept })\n    else {\n      ownerMissing(place) => coll.OwnerUnavailable,\n      alreadyPresent",
        1,
    );
    assert_ne!(source, OPERATIONS, "edit anchor");
    assert_eq!(
        lower_with(&source, "restock", &restock_input(), None),
        SlotLoweringErrorKind::UnloweredValue
    );
}

#[test]
fn an_intent_without_an_authored_basis_has_no_basis_to_bind() {
    // The surface refuses an intent with no `basis` clause, so strip it from Core.
    let mut compiled = compile(OPERATIONS);
    compiled.core.intents.get_mut("restock").unwrap().basis = None;
    let input = restock_input();
    let refused = lower_slot_candidate(
        &compiled.context,
        &compiled.core,
        "restock",
        &binding(&input, limits()),
    )
    .expect_err("no basis to bind");
    assert_eq!(refused.kind(), SlotLoweringErrorKind::BasisMismatch);
}

#[test]
fn a_collections_intent_that_breaks_source_law_is_refused_as_source_law() {
    // Two mutations of one statically equal place: `compile_to_core` accepts
    // the module (the check runs at lowering), lowering reports the law.
    let mut compiled = compile(OPERATIONS);
    let intent = compiled.core.intents.get("restock").unwrap().clone();
    let mut body = intent.body.clone();
    let mut nodes = body.nodes.clone();
    nodes.extend(
        body.nodes
            .iter()
            .filter(|n| matches!(n, ambyte_syntax::CoreNode::Effect { .. }))
            .cloned(),
    );
    body.nodes = nodes;
    compiled.core.intents.get_mut("restock").unwrap().body = body;
    let input = restock_input();
    let refused = lower_slot_candidate(
        &compiled.context,
        &compiled.core,
        "restock",
        &binding(&input, limits()),
    )
    .expect_err("source law");
    assert_eq!(refused.kind(), SlotLoweringErrorKind::SourceLaw);
}

#[path = "collections_slot_lowering/traversal.rs"]
mod traversal;

#[path = "collections_slot_lowering/membership.rs"]
mod membership;
