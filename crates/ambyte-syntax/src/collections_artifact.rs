//! Slot-feature collections artifacts (`ambyte.collections.artifact/v1`).
//!
//! This module owns the production codec for the artifact shapes fixed by
//! `docs/design/collections-wire-v1.md`: encoding, decoding, digesting, and the
//! shape and reconstruction checks that need no target state. It carries the
//! `slot` feature only. Traversal (`entries` focus, `iter` requests) and
//! content (`ensure` requests, content subjects) refuse with
//! [`CollectionsArtifactErrorKind::UnsupportedFeature`].
//!
//! Decoding is data validation, never authority. A decoded reading does not
//! make its observations current, and a decoded candidate or `admitted`
//! outcome is not admission evidence: the target verifies support evidence
//! against its own state. No target profile advertises this contract yet.

mod decode;
mod encode;
pub(crate) use encode::encode_traversal;
mod error;
mod model;
pub(crate) mod order;
mod validate;

pub use error::{CollectionsArtifactError, CollectionsArtifactErrorKind};
pub use model::{
    ArtifactBody, Basis, Candidate, Collection, CollectionsArtifact, CollectionsFeature,
    Description, FailureCategory, FailureCode, Limits, Operation, Outcome, OutcomeStatus,
    OwnerComponent, Permit, Place, Reading, ReadingStatus, Request, ResourceRef, RootOccurrence,
    Subject, SupportFact, SupportKey, SupportKind, SupportSubject, TypedValue,
};

/// Exact artifact version and digest domain of every collections artifact.
pub const COLLECTIONS_ARTIFACT_API_VERSION: &str = "ambyte.collections.artifact/v1";

/// Semantic contract coordinate that every collections artifact names.
pub const COLLECTIONS_SEMANTICS_ID: &str = "ambyte.collections/v1";

impl CollectionsArtifact {
    /// Validate and encode as `edict.canonical-cbor/v1`.
    ///
    /// # Errors
    ///
    /// Refuses an artifact that breaks the wire contract, with the same kind
    /// decoding would report.
    pub fn encode(&self) -> Result<Vec<u8>, CollectionsArtifactError> {
        validate::artifact(self)?;
        Ok(crate::canonical::encode_canonical_cbor(&encode::artifact(
            self,
        ))?)
    }

    /// Decode and validate canonical bytes no longer than `max_bytes`.
    ///
    /// The result is data. It confers no observation or admission authority.
    ///
    /// # Errors
    ///
    /// Refuses oversized input before decoding, then noncanonical CBOR, then
    /// contract, shape and cross-field violations with stable kinds.
    pub fn decode(bytes: &[u8], max_bytes: usize) -> Result<Self, CollectionsArtifactError> {
        if bytes.len() > max_bytes {
            return Err(CollectionsArtifactError::new(
                CollectionsArtifactErrorKind::TooLarge,
                format!("{} bytes exceed the {max_bytes}-byte limit", bytes.len()),
            ));
        }
        let value = crate::canonical::decode_canonical_cbor(bytes)?;
        let artifact = decode::artifact(&value)?;
        validate::artifact(&artifact)?;
        Ok(artifact)
    }

    /// The normalized mutations and sorted support keys that a candidate
    /// with `requests` must carry (ruling W2), by the rules the codec checks.
    ///
    /// # Errors
    ///
    /// Refuses two exclusive requests on one place (`DuplicateMutation`) and
    /// values that do not encode canonically.
    pub fn candidate_closure(
        requests: &[Request],
    ) -> Result<(Vec<Request>, Vec<SupportKey>), CollectionsArtifactError> {
        validate::candidate_closure(requests)
    }

    /// Artifact identity: SHA-256 over
    /// `["edict.digest/v1", "ambyte.collections.artifact/v1", artifact]`.
    ///
    /// A digest establishes byte identity only.
    ///
    /// # Errors
    ///
    /// Refuses an invalid artifact, as [`Self::encode`] does.
    pub fn digest(&self) -> Result<crate::canonical::CoreDigest, CollectionsArtifactError> {
        let bytes = self.encode()?;
        Ok(crate::canonical::digest_canonical_artifact(
            COLLECTIONS_ARTIFACT_API_VERSION,
            &bytes,
        )?)
    }
}
