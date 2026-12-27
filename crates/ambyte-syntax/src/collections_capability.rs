//! This module owns admission of a package's collections artifacts against a target's capability offer.
//!
//! A target declares the `ambyte.collections/v1` capability with an offer
//! header: artifact version, semantic coordinate, semantic digest and offered
//! features. The consumer supplies that offer from a digest-locked target
//! resource it already trusts; the offer never authenticates itself, and the
//! v1 target-profile manifest is unchanged. A target with no offer supports no
//! collection feature.
//!
//! Admission follows `docs/design/collections-wire-v1.md` § Capability
//! agreement: the requirement header is checked first, then the use derived
//! from every artifact must equal the declared requirement, then the offer is
//! checked, the semantic digests must match, and every required feature must
//! be offered. An [`AdmittedCollectionsPackage`] is the intended emission
//! path, and a refusal returns no bytes. The plain artifact encoder stays
//! public, so this is a gate for callers, not an enforced one. Source
//! lowering (`crate::collections_lowering`, #293) emits only through it and
//! derives the requirement from the lowered program; this module checks that
//! requirement against the artifacts. Admission grants no runtime authority.

use std::fmt;

use crate::collections_artifact::{
    ArtifactBody, CollectionsArtifact, CollectionsArtifactErrorKind, CollectionsFeature, Request,
    COLLECTIONS_ARTIFACT_API_VERSION, COLLECTIONS_SEMANTICS_ID,
};

/// An untrusted contract header: a package requirement or a target offer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionsContractHeader {
    /// Expected `ambyte.collections.artifact/v1`.
    pub api_version: String,
    /// Expected `ambyte.collections/v1`.
    pub semantics_id: String,
    /// Expected 32 SHA-256 bytes.
    pub semantics_digest: Vec<u8>,
    /// Expected sorted, unique, known feature names.
    pub features: Vec<String>,
}

/// Which header a contract failure belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractSide {
    /// The package's declared requirement.
    Requirement,
    /// The target's capability offer.
    Offer,
}

/// Stable reasons a package is refused for a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectionsCapabilityFailureKind {
    /// Wire code `unsupportedVersion`.
    UnsupportedVersion,
    /// Wire code `unknownSemantics`.
    UnknownSemantics,
    /// Wire code `invalidDigestLength`.
    InvalidDigestLength,
    /// Wire code `tooManyFeatures`.
    TooManyFeatures,
    /// Wire code `unknownFeature`.
    UnknownFeature,
    /// Wire code `nonCanonicalFeatures`.
    NonCanonicalFeatures,
    /// Wire code `traversalNeedsSlot`.
    TraversalNeedsSlot,
    /// Wire code `semanticsMismatch`.
    SemanticsMismatch,
    /// The bound offer targets a different profile than the operation basis.
    ProfileMismatch,
    /// Wire code `unsupportedFeature`: the target does not offer a required feature.
    UnsupportedFeature,
    /// An artifact uses a feature the requirement does not declare.
    UndeclaredFeature,
    /// The requirement declares a feature no artifact uses.
    OverdeclaredFeature,
    /// An artifact binds a different semantic digest than the requirement.
    ArtifactSemanticsMismatch,
    /// An artifact breaks the wire contract.
    InvalidArtifact(CollectionsArtifactErrorKind),
}

/// A refused package. Nothing was emitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollectionsCapabilityFailure {
    side: Option<ContractSide>,
    kind: CollectionsCapabilityFailureKind,
    feature: Option<CollectionsFeature>,
}

impl CollectionsCapabilityFailure {
    const fn new(side: Option<ContractSide>, kind: CollectionsCapabilityFailureKind) -> Self {
        Self {
            side,
            kind,
            feature: None,
        }
    }

    pub(crate) const fn profile_mismatch() -> Self {
        Self::new(
            Some(ContractSide::Offer),
            CollectionsCapabilityFailureKind::ProfileMismatch,
        )
    }

    /// The header at fault, or `None` for a package-level failure.
    #[must_use]
    pub const fn side(&self) -> Option<ContractSide> {
        self.side
    }

    /// The stable refusal kind.
    #[must_use]
    pub const fn kind(&self) -> CollectionsCapabilityFailureKind {
        self.kind
    }

    /// The first offending feature in canonical order, where one applies.
    #[must_use]
    pub const fn feature(&self) -> Option<CollectionsFeature> {
        self.feature
    }
}

impl fmt::Display for CollectionsCapabilityFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} ({:?}", self.kind, self.side)?;
        if let Some(feature) = self.feature {
            write!(f, ", {feature:?}")?;
        }
        f.write_str(")")
    }
}

impl std::error::Error for CollectionsCapabilityFailure {}

/// A package admitted for one target. Only this value can emit artifact bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct AdmittedCollectionsPackage {
    features: Vec<CollectionsFeature>,
    artifacts: Vec<CollectionsArtifact>,
}

impl AdmittedCollectionsPackage {
    /// The agreed features: exactly the features the package uses.
    #[must_use]
    pub fn features(&self) -> &[CollectionsFeature] {
        &self.features
    }

    /// Encode every artifact in package order.
    ///
    /// # Errors
    ///
    /// Returns the codec failure of the first artifact that does not encode.
    pub fn encode(
        &self,
    ) -> Result<Vec<Vec<u8>>, crate::collections_artifact::CollectionsArtifactError> {
        self.artifacts
            .iter()
            .map(CollectionsArtifact::encode)
            .collect()
    }
}

const FEATURES: [(CollectionsFeature, &str); 3] = [
    (CollectionsFeature::Content, "content"),
    (CollectionsFeature::Slot, "slot"),
    (CollectionsFeature::Traversal, "traversal"),
];

struct CheckedHeader {
    digest: [u8; 32],
    features: Vec<CollectionsFeature>,
}

fn check_header(
    header: &CollectionsContractHeader,
    side: ContractSide,
) -> Result<CheckedHeader, CollectionsCapabilityFailure> {
    use CollectionsCapabilityFailureKind as K;
    let fail = |kind| CollectionsCapabilityFailure::new(Some(side), kind);
    if header.api_version != COLLECTIONS_ARTIFACT_API_VERSION {
        return Err(fail(K::UnsupportedVersion));
    }
    if header.semantics_id != COLLECTIONS_SEMANTICS_ID {
        return Err(fail(K::UnknownSemantics));
    }
    let digest = <[u8; 32]>::try_from(header.semantics_digest.as_slice())
        .map_err(|_| fail(K::InvalidDigestLength))?;
    if header.features.len() > FEATURES.len() {
        return Err(fail(K::TooManyFeatures));
    }
    // Entry by entry, as the reference negotiator does: recognize the name,
    // then require it to follow the previous feature strictly.
    let mut features: Vec<CollectionsFeature> = Vec::with_capacity(header.features.len());
    for name in &header.features {
        let feature = FEATURES
            .iter()
            .find(|(_, known)| known == name)
            .map(|(feature, _)| *feature)
            .ok_or_else(|| fail(K::UnknownFeature))?;
        if features.last().is_some_and(|prior| *prior >= feature) {
            return Err(fail(K::NonCanonicalFeatures));
        }
        features.push(feature);
    }
    if features.contains(&CollectionsFeature::Traversal)
        && !features.contains(&CollectionsFeature::Slot)
    {
        return Err(fail(K::TraversalNeedsSlot));
    }
    Ok(CheckedHeader { digest, features })
}

/// Features an artifact actually uses. Storing a description or an outcome is inert.
fn used_features(artifact: &CollectionsArtifact) -> Vec<CollectionsFeature> {
    let uses_slot = match &artifact.body {
        ArtifactBody::Reading(_) => true,
        ArtifactBody::Candidate(candidate) => has_leaf(&candidate.requests),
        ArtifactBody::Description(_) | ArtifactBody::Outcome(_) => false,
    };
    if uses_slot {
        vec![CollectionsFeature::Slot]
    } else {
        vec![]
    }
}

fn has_leaf(requests: &[Request]) -> bool {
    requests.iter().any(|request| match request {
        Request::Group(children) => has_leaf(children),
        Request::Get(_) | Request::Add(..) | Request::Replace(..) | Request::Remove(_) => true,
    })
}

/// Admit a package's artifacts for a target, or refuse before anything is emitted.
///
/// `offer` is the target's capability offer, or `None` when the target does
/// not declare the collections capability.
///
/// # Errors
///
/// Returns the first failure in contract order: requirement header, artifact
/// validity and semantic binding, use against declaration, offer presence,
/// offer header, semantic digest, offered features.
pub fn admit_collections_package(
    requirement: &CollectionsContractHeader,
    artifacts: &[CollectionsArtifact],
    offer: Option<&CollectionsContractHeader>,
) -> Result<AdmittedCollectionsPackage, CollectionsCapabilityFailure> {
    use CollectionsCapabilityFailureKind as K;
    let required = check_header(requirement, ContractSide::Requirement)?;

    let mut used: Vec<CollectionsFeature> = Vec::new();
    for artifact in artifacts {
        artifact.encode().map_err(|error| {
            CollectionsCapabilityFailure::new(None, K::InvalidArtifact(error.kind()))
        })?;
        if artifact.semantics_digest != required.digest {
            return Err(CollectionsCapabilityFailure::new(
                None,
                K::ArtifactSemanticsMismatch,
            ));
        }
        // An artifact's own header claims must stay within the agreement too.
        if let Some(feature) = artifact
            .features
            .iter()
            .find(|f| !required.features.contains(f))
        {
            return Err(CollectionsCapabilityFailure {
                feature: Some(*feature),
                ..CollectionsCapabilityFailure::new(None, K::UndeclaredFeature)
            });
        }
        for feature in used_features(artifact) {
            if !used.contains(&feature) {
                used.push(feature);
            }
        }
    }
    used.sort();
    if let Some(feature) = used.iter().find(|f| !required.features.contains(f)) {
        return Err(CollectionsCapabilityFailure {
            feature: Some(*feature),
            ..CollectionsCapabilityFailure::new(None, K::UndeclaredFeature)
        });
    }
    if let Some(feature) = required.features.iter().find(|f| !used.contains(f)) {
        return Err(CollectionsCapabilityFailure {
            feature: Some(*feature),
            ..CollectionsCapabilityFailure::new(None, K::OverdeclaredFeature)
        });
    }

    check_offer(&required, offer)?;
    Ok(AdmittedCollectionsPackage {
        features: required.features,
        artifacts: artifacts.to_vec(),
    })
}

pub(crate) fn check_traversal_offer(
    requirement: &CollectionsContractHeader,
    offer: Option<&CollectionsContractHeader>,
) -> Result<(), CollectionsCapabilityFailure> {
    check_offer(
        &check_header(requirement, ContractSide::Requirement)?,
        offer,
    )
}

fn check_offer(
    required: &CheckedHeader,
    offer: Option<&CollectionsContractHeader>,
) -> Result<(), CollectionsCapabilityFailure> {
    use CollectionsCapabilityFailureKind as K;
    if !required.features.is_empty() {
        let Some(offer) = offer else {
            return Err(CollectionsCapabilityFailure {
                feature: required.features.first().copied(),
                ..CollectionsCapabilityFailure::new(
                    Some(ContractSide::Offer),
                    K::UnsupportedFeature,
                )
            });
        };
        let offered = check_header(offer, ContractSide::Offer)?;
        if offered.digest != required.digest {
            return Err(CollectionsCapabilityFailure::new(
                Some(ContractSide::Offer),
                K::SemanticsMismatch,
            ));
        }
        if let Some(feature) = required
            .features
            .iter()
            .find(|f| !offered.features.contains(f))
        {
            return Err(CollectionsCapabilityFailure {
                feature: Some(*feature),
                ..CollectionsCapabilityFailure::new(
                    Some(ContractSide::Offer),
                    K::UnsupportedFeature,
                )
            });
        }
    } else if let Some(offer) = offer {
        // A malformed offer is still refused, even for a package that needs nothing.
        let offered = check_header(offer, ContractSide::Offer)?;
        if offered.digest != required.digest {
            return Err(CollectionsCapabilityFailure::new(
                Some(ContractSide::Offer),
                K::SemanticsMismatch,
            ));
        }
    }

    Ok(())
}
