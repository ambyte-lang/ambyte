//! Synthetic offers for the traversal compiler tests, never a published target.
use super::{bounded, input, lower, observation, scan, Compiled, Traversal};
use ambyte_syntax::collections_lowering::traversal::{Offer, OfferError};
use ambyte_syntax::{
    bind_target_provider_manifest, ProviderArtifactKind, ProviderArtifactRef,
    ProviderArtifactSource, ResourceRef, TargetProviderManifest, TrustedCapabilityOffer,
};
use sha2::{Digest, Sha256};

fn fixture(
    program: &Compiled,
    features: &[&str],
    profile: &str,
) -> (TargetProviderManifest, TrustedCapabilityOffer, Vec<u8>) {
    let mut manifest: TargetProviderManifest = serde_json::from_str(include_str!(
        "../../../../fixtures/providers/echo-generated/provider-manifest.json"
    ))
    .unwrap();
    let target = ResourceRef {
        coordinate: super::ECHO_PROFILE.into(),
        digest: Some(super::ECHO_PROFILE_DIGEST.into()),
    };
    let slot = manifest
        .artifacts
        .iter_mut()
        .find(|a| a.artifact_kind == ProviderArtifactKind::TargetProfile)
        .unwrap();
    slot.resource = target;
    let bytes = serde_json::to_vec(&serde_json::json!({
        "apiVersion":"ambyte.collections.artifact/v1",
        "semantics":{"id":"ambyte.collections/v1","digest":program.manifest_digest},
        "features":features,
        "targetProfile":{"id":profile,"digest":super::ECHO_PROFILE_DIGEST}
    }))
    .unwrap();
    let offer = ResourceRef {
        coordinate: "echo.collections-offer@1".into(),
        digest: Some(format!("sha256:{:x}", Sha256::digest(&bytes))),
    };
    let contract = ResourceRef {
        coordinate: "echo.semantic-schema@1".into(),
        digest: Some(format!("sha256:{}", "a".repeat(64))),
    };
    let trust = TrustedCapabilityOffer {
        target: manifest.provider.clone(),
        contract: contract.clone(),
        offer: offer.clone(),
    };
    manifest.artifacts.push(ProviderArtifactRef {
        role: "capability-offer.echo-collections".into(),
        artifact_kind: ProviderArtifactKind::CapabilityOffer,
        resource: offer,
        source: ProviderArtifactSource::Generated {
            semantic_source: contract,
            generator: ResourceRef {
                coordinate: "echo.generator@1".into(),
                digest: Some(format!("sha256:{}", "b".repeat(64))),
            },
        },
    });
    (manifest, trust, bytes)
}

pub(super) fn compatible(p: &Compiled, features: &[&str]) -> Offer {
    let (manifest, trust, bytes) = fixture(p, features, super::ECHO_PROFILE);
    Offer::bind(
        &bind_target_provider_manifest(&manifest).unwrap(),
        &trust,
        &bytes,
    )
    .unwrap()
}

#[test]
fn refuses_untrusted_or_foreign_offers() {
    let p = scan();
    let plan: Traversal = lower(&p, &bounded(&input()), &observation(&p, &[])).unwrap();
    let (manifest, trust, bytes) = fixture(&p, &["slot", "traversal"], "other@1");
    let validated = bind_target_provider_manifest(&manifest).unwrap();
    assert_eq!(
        Offer::bind(&validated, &trust, &bytes).unwrap_err(),
        OfferError::ProfileMismatch
    );
    let (manifest, mut trust, mut bytes) = fixture(&p, &["slot", "traversal"], super::ECHO_PROFILE);
    let validated = bind_target_provider_manifest(&manifest).unwrap();
    bytes.push(b' ');
    assert_eq!(
        Offer::bind(&validated, &trust, &bytes).unwrap_err(),
        OfferError::DigestMismatch
    );
    trust.contract.coordinate = "other@1".into();
    assert!(matches!(
        Offer::bind(&validated, &trust, &bytes),
        Err(OfferError::Provider(_))
    ));
    plan.admit(Some(&compatible(&p, &["slot", "traversal"])))
        .unwrap();
}

#[test]
fn admission_distinguishes_foreign_profiles_from_missing_features() {
    let p = scan();
    let data = input();
    let offer = compatible(&p, &["slot", "traversal"]);
    let expected = bounded(&data).basis.root.target_profile;
    let mut foreign_id = expected.clone();
    foreign_id.id = "other@1".into();
    let mut foreign_digest = expected;
    foreign_digest.digest[0] ^= 1;
    for profile in [foreign_id, foreign_digest] {
        let mut binding = bounded(&data);
        binding.basis.root.target_profile = profile;
        let mut snapshot = observation(&p, &[]);
        snapshot.basis = binding.basis.clone();
        snapshot.collection.root = binding.basis.root.clone();
        let plan = lower(&p, &binding, &snapshot).unwrap();
        let refusal = plan.admit(Some(&offer)).unwrap_err();
        assert_eq!(refusal.side(), Some(super::ContractSide::Offer));
        assert_eq!(refusal.feature(), None);
        assert_eq!(
            refusal.kind(),
            super::CollectionsCapabilityFailureKind::ProfileMismatch
        );
    }
}
