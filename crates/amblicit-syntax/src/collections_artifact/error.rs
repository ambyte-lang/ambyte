//! This module owns the collections artifact codec's failure kinds.

use std::fmt;

use crate::canonical::CanonicalErrorKind;

/// Stable reason a collections artifact was refused.
///
/// The variants from [`Self::UnsupportedVersion`] through
/// [`Self::TraversalNeedsSlot`] correspond to the wire contract's `contract`
/// failure codes of the same names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectionsArtifactErrorKind {
    /// The bytes are not canonical CBOR.
    Canonical(CanonicalErrorKind),
    /// The artifact exceeds the caller's byte limit; nothing was decoded.
    TooLarge,
    /// `apiVersion` is not `ambyte.collections.artifact/v1`.
    UnsupportedVersion,
    /// The semantic coordinate is not `ambyte.collections/v1`.
    UnknownSemantics,
    /// A digest is not `["sha256", 32 bytes]`.
    InvalidDigestLength,
    /// More than three features are listed.
    TooManyFeatures,
    /// A feature name is not `content`, `slot` or `traversal`.
    UnknownFeature,
    /// Features are not strictly increasing in UTF-8 text order.
    NonCanonicalFeatures,
    /// `traversal` is listed without `slot`.
    TraversalNeedsSlot,
    /// A known feature or body form that this slot-only codec does not carry.
    UnsupportedFeature,
    /// The body uses the slot feature but the envelope does not declare it.
    UndeclaredFeature,
    /// `kind` is not one of the four artifact kinds.
    UnknownKind,
    /// A record has a missing, unknown or mistyped field, or an out-of-range value.
    Shape,
    /// Permits or support facts are not strictly increasing.
    Unordered,
    /// Two exclusive requests name one canonical place.
    DuplicateMutation,
    /// The normalized mutations are not the candidate's exclusive requests in place order.
    MutationsMismatch,
    /// The support facts are not exactly the observations the requests require.
    SupportMismatch,
    /// A place, collection or subject belongs to a different root than the basis.
    ForeignRoot,
    /// A count, depth or work total exceeds the artifact's declared limits.
    BoundExceeded,
    /// A failure code is not in the closed v1 table.
    UnknownFailureCode,
    /// A failure code is paired with a category other than its own.
    FailureCategoryMismatch,
}

/// A refused collections artifact, with a stable kind and diagnostic detail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionsArtifactError {
    kind: CollectionsArtifactErrorKind,
    detail: String,
}

impl CollectionsArtifactError {
    pub(super) fn new(kind: CollectionsArtifactErrorKind, detail: impl Into<String>) -> Self {
        Self {
            kind,
            detail: detail.into(),
        }
    }

    /// Return the stable refusal kind.
    #[must_use]
    pub const fn kind(&self) -> CollectionsArtifactErrorKind {
        self.kind
    }
}

impl fmt::Display for CollectionsArtifactError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.kind, self.detail)
    }
}

impl std::error::Error for CollectionsArtifactError {}

impl From<crate::canonical::CanonicalError> for CollectionsArtifactError {
    fn from(error: crate::canonical::CanonicalError) -> Self {
        Self::new(
            CollectionsArtifactErrorKind::Canonical(error.kind()),
            error.to_string(),
        )
    }
}
