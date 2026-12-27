//! This module owns the link from the trusted provider resource to a traversal offer.
use super::{parse_sha256, CollectionsContractHeader, ResourceRef};
use crate::{
    select_capability_offer, CapabilityOfferRefusalKind, ProviderArtifactKind,
    TrustedCapabilityOffer, ValidatedTargetProviderManifest,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};

/// An offer selected against an independently trusted provider binding.
#[derive(Debug, Clone)]
pub struct Offer {
    pub(super) profile: ResourceRef,
    pub(super) header: CollectionsContractHeader,
}

/// Stable failures before feature negotiation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfferError {
    /// The trusted record did not select the provider's offer.
    Provider(CapabilityOfferRefusalKind),
    /// The supplied bytes differ from the selected resource.
    DigestMismatch,
    /// The offer is malformed.
    Malformed,
    /// The provider has no profile with this coordinate and digest.
    ProfileMismatch,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity {
    id: String,
    digest: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Document {
    api_version: String,
    semantics: Identity,
    features: Vec<String>,
    target_profile: Identity,
}

impl Offer {
    /// Bind exact JSON bytes to a trusted target, contract and offered profile.
    /// The consumer supplies its trust record independently of the manifest.
    ///
    /// # Errors
    /// Returns the provider refusal or the first resource, format or profile mismatch.
    pub fn bind(
        provider: &ValidatedTargetProviderManifest<'_>,
        trusted: &TrustedCapabilityOffer,
        bytes: &[u8],
    ) -> Result<Self, OfferError> {
        let selected =
            select_capability_offer(provider, trusted).map_err(|e| OfferError::Provider(e.kind))?;
        let hash = crate::canonical::sha256_review_string(&Sha256::digest(bytes));
        if selected.resource.digest.as_ref() != Some(&hash) {
            return Err(OfferError::DigestMismatch);
        }
        let doc: Document = serde_json::from_slice(bytes).map_err(|_| OfferError::Malformed)?;
        if !provider.manifest().artifacts.iter().any(|a| {
            a.artifact_kind == ProviderArtifactKind::TargetProfile
                && a.resource.coordinate == doc.target_profile.id
                && a.resource.digest.as_ref() == Some(&doc.target_profile.digest)
        }) {
            return Err(OfferError::ProfileMismatch);
        }
        Ok(Self {
            profile: ResourceRef {
                id: doc.target_profile.id,
                digest: parse_sha256(&doc.target_profile.digest).ok_or(OfferError::Malformed)?,
            },
            header: CollectionsContractHeader {
                api_version: doc.api_version,
                semantics_id: doc.semantics.id,
                semantics_digest: parse_sha256(&doc.semantics.digest)
                    .ok_or(OfferError::Malformed)?
                    .to_vec(),
                features: doc.features,
            },
        })
    }
}
