//! Collections slot capability admission (issue #495).
//!
//! A package's collection artifacts are admitted for a target only when the
//! package's declared requirement equals the features its artifacts use and
//! the target offers them. Nothing is emitted before admission.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code fails loudly"
)]

use amblicit_syntax::canonical::CanonicalValue;
use amblicit_syntax::collections_artifact::{
    ArtifactBody, Basis, Candidate, Collection, CollectionsArtifact, CollectionsFeature,
    Description, Limits, Operation, Permit, Place, Request, ResourceRef, RootOccurrence,
    SupportFact, SupportKind, SupportSubject, TypedValue,
};
use amblicit_syntax::collections_capability::{
    admit_collections_package, CollectionsCapabilityFailureKind as K, CollectionsContractHeader,
    ContractSide,
};

const DIGEST: [u8; 32] = [0x5a; 32];

fn header(features: &[&str]) -> CollectionsContractHeader {
    CollectionsContractHeader {
        api_version: "ambyte.collections.artifact/v1".to_owned(),
        semantics_id: "ambyte.collections/v1".to_owned(),
        semantics_digest: DIGEST.to_vec(),
        features: features.iter().map(|f| (*f).to_owned()).collect(),
    }
}

fn rref(id: &str) -> ResourceRef {
    ResourceRef {
        id: id.to_owned(),
        digest: [1; 32],
    }
}
fn typed(value: u64) -> TypedValue {
    TypedValue {
        ty: rref("key"),
        value: CanonicalValue::Integer(i128::from(value)),
    }
}
fn root() -> RootOccurrence {
    RootOccurrence {
        target_profile: rref("profile"),
        world: b"w".to_vec(),
        root: b"r".to_vec(),
    }
}
fn place() -> Place {
    Place {
        collection: Collection {
            namespace: rref("ns"),
            root: root(),
            owner: vec![],
            field: "docs".to_owned(),
        },
        key: typed(1),
    }
}
fn limits() -> Limits {
    Limits {
        work: 64,
        scan: 8,
        results: 8,
        requests: 8,
        owner_depth: 4,
        group_depth: 4,
        content_nodes: 0,
        content_links: 0,
    }
}

/// A root-collection replace: owner-free, so its support is the slot alone.
fn slot_candidate() -> CollectionsArtifact {
    let replace = Request::Replace(place(), typed(2));
    CollectionsArtifact {
        semantics_digest: DIGEST,
        features: vec![CollectionsFeature::Slot],
        body: ArtifactBody::Candidate(Candidate {
            operation: Operation {
                source_core: rref("core"),
                intent: "edit".to_owned(),
            },
            basis: Basis {
                root: root(),
                snapshot: b"s".to_vec(),
                evidence: typed(0),
            },
            limits: limits(),
            requests: vec![replace.clone()],
            support: vec![SupportFact {
                kind: SupportKind::Slot,
                subject: SupportSubject::Place(place()),
                evidence: typed(0),
            }],
            mutations: vec![replace],
            work_used: 4,
        }),
    }
}

/// An inert description: storing it uses no feature.
fn description() -> CollectionsArtifact {
    CollectionsArtifact {
        semantics_digest: DIGEST,
        features: vec![],
        body: ArtifactBody::Description(Description {
            place: place(),
            permits: vec![Permit::Replace],
            limits: limits(),
        }),
    }
}

fn refusal(
    requirement: &CollectionsContractHeader,
    artifacts: &[CollectionsArtifact],
    offer: Option<&CollectionsContractHeader>,
) -> (Option<ContractSide>, K) {
    let failure =
        admit_collections_package(requirement, artifacts, offer).expect_err("package must refuse");
    (failure.side(), failure.kind())
}

#[test]
fn a_target_without_the_capability_refuses_a_slot_package_before_emission() {
    assert_eq!(
        refusal(&header(&["slot"]), &[slot_candidate()], None),
        (Some(ContractSide::Offer), K::UnsupportedFeature)
    );
}

#[test]
fn a_target_without_the_capability_still_admits_a_package_that_uses_no_feature() {
    let admitted = admit_collections_package(&header(&[]), &[description()], None)
        .expect("inert description needs no capability");
    assert_eq!(admitted.features(), &[] as &[CollectionsFeature]);
    assert_eq!(admitted.encode().expect("emits").len(), 1);
}

#[test]
fn a_target_offering_slot_admits_and_only_then_emits_bytes() {
    let artifacts = [slot_candidate(), description()];
    let admitted =
        admit_collections_package(&header(&["slot"]), &artifacts, Some(&header(&["slot"])))
            .expect("slot offered");
    assert_eq!(admitted.features(), &[CollectionsFeature::Slot]);
    let emitted = admitted.encode().expect("emits");
    assert_eq!(emitted.len(), 2);
    assert_eq!(emitted[0], slot_candidate().encode().expect("encodes"));
}

#[test]
fn a_target_may_offer_more_known_features_than_the_package_uses() {
    let offer = header(&["content", "slot", "traversal"]);
    let admitted = admit_collections_package(&header(&["slot"]), &[slot_candidate()], Some(&offer))
        .expect("superset offer admits");
    assert_eq!(admitted.features(), &[CollectionsFeature::Slot]);
}

#[test]
fn a_different_semantic_digest_refuses() {
    let mut offer = header(&["slot"]);
    offer.semantics_digest = vec![0x11; 32];
    assert_eq!(
        refusal(&header(&["slot"]), &[slot_candidate()], Some(&offer)),
        (Some(ContractSide::Offer), K::SemanticsMismatch)
    );
}

#[test]
fn unknown_versions_refuse_even_when_both_sides_agree() {
    let mut requirement = header(&["slot"]);
    requirement.api_version = "ambyte.collections.artifact/v2".to_owned();
    let offer = requirement.clone();
    assert_eq!(
        refusal(&requirement, &[slot_candidate()], Some(&offer)),
        (Some(ContractSide::Requirement), K::UnsupportedVersion)
    );
    let mut offer = header(&["slot"]);
    offer.api_version = "ambyte.collections.artifact/v2".to_owned();
    assert_eq!(
        refusal(&header(&["slot"]), &[slot_candidate()], Some(&offer)),
        (Some(ContractSide::Offer), K::UnsupportedVersion)
    );
}

#[test]
fn malformed_headers_use_their_contract_codes_requirement_first() {
    let cases: [(&[&str], K); 4] = [
        (
            &["content", "slot", "slot", "traversal"],
            K::TooManyFeatures,
        ),
        (&["slot", "zz"], K::UnknownFeature),
        (&["slot", "content"], K::NonCanonicalFeatures),
        (&["traversal"], K::TraversalNeedsSlot),
    ];
    for (features, kind) in cases {
        let bad = header(features);
        // A malformed requirement is reported before a malformed offer.
        assert_eq!(
            refusal(&bad, &[slot_candidate()], Some(&bad)),
            (Some(ContractSide::Requirement), kind)
        );
        assert_eq!(
            refusal(&header(&["slot"]), &[slot_candidate()], Some(&bad)),
            (Some(ContractSide::Offer), kind)
        );
    }
    let mut short = header(&["slot"]);
    short.semantics_digest = vec![1; 31];
    assert_eq!(
        refusal(&short, &[slot_candidate()], None),
        (Some(ContractSide::Requirement), K::InvalidDigestLength)
    );
    let mut unknown = header(&["slot"]);
    unknown.semantics_id = "ambyte.collections/v2".to_owned();
    assert_eq!(
        refusal(&unknown, &[slot_candidate()], None),
        (Some(ContractSide::Requirement), K::UnknownSemantics)
    );
}

#[test]
fn feature_use_is_derived_from_the_artifacts_not_the_declaration() {
    // A missing declaration cannot hide slot use from a target without slot.
    assert_eq!(
        refusal(&header(&[]), &[slot_candidate()], None),
        (None, K::UndeclaredFeature)
    );
    // Declaring a feature nothing uses is also refused: requirement equals use.
    assert_eq!(
        refusal(
            &header(&["slot"]),
            &[description()],
            Some(&header(&["slot"]))
        ),
        (None, K::OverdeclaredFeature)
    );
}

#[test]
fn each_artifact_must_bind_the_package_semantics() {
    let mut other = slot_candidate();
    other.semantics_digest = [0x22; 32];
    assert_eq!(
        refusal(&header(&["slot"]), &[other], Some(&header(&["slot"]))),
        (None, K::ArtifactSemanticsMismatch)
    );
}

#[test]
fn feature_order_and_recognition_are_checked_entry_by_entry() {
    // The reference negotiator meets the out-of-order `content` before `bogus`.
    assert_eq!(
        refusal(
            &header(&["slot", "content", "bogus"]),
            &[slot_candidate()],
            None
        ),
        (Some(ContractSide::Requirement), K::NonCanonicalFeatures)
    );
}

#[test]
fn an_artifact_cannot_claim_a_feature_the_package_did_not_declare() {
    let mut claiming = description();
    claiming.features = vec![CollectionsFeature::Slot];
    assert_eq!(
        refusal(&header(&[]), &[claiming], None),
        (None, K::UndeclaredFeature)
    );
}

#[test]
fn an_unknown_name_is_reported_before_its_order() {
    // `bogus` also sorts before `slot`; the reference rejects the name first.
    assert_eq!(
        refusal(&header(&["slot", "bogus"]), &[slot_candidate()], None),
        (Some(ContractSide::Requirement), K::UnknownFeature)
    );
}
