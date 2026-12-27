//! This module owns the typed records of the slot-feature collections artifacts.
//!
//! Field meanings are fixed by `docs/design/collections-wire-v1.md`. These
//! values are data: none of them carries observation or admission authority.

use crate::canonical::CanonicalValue;

/// A digest-locked resource: `{id, digest: ["sha256", bytes32]}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceRef {
    /// Nonempty resource coordinate.
    pub id: String,
    /// SHA-256 of the resource bytes.
    pub digest: [u8; 32],
}

/// Typed canonical data: `{type, value}`. The value is never code or authority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedValue {
    /// Schema resource that interprets `value`.
    pub ty: ResourceRef,
    /// Canonical scalar/array/map data.
    pub value: CanonicalValue,
}

/// The target-defined world and root a basis and its places belong to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootOccurrence {
    /// Target profile that fixes the opaque identifier encodings.
    pub target_profile: ResourceRef,
    /// Nonempty opaque world identifier.
    pub world: Vec<u8>,
    /// Nonempty opaque root identifier.
    pub root: Vec<u8>,
}

/// One step of an owner path: the owning field and the storage key within it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerComponent {
    /// Owning collection field in the preceding prefix.
    pub field: String,
    /// Canonical storage key of the owner in that field.
    pub key: TypedValue,
}

/// A collection: namespace, root occurrence, owner path and field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collection {
    /// Namespace resource that types the keys and payloads.
    pub namespace: ResourceRef,
    /// Root occurrence the collection belongs to.
    pub root: RootOccurrence,
    /// Structural owner path; empty for a root collection.
    pub owner: Vec<OwnerComponent>,
    /// Collection field name.
    pub field: String,
}

impl Collection {
    /// The place of this collection's immediate owner, or `None` for a root collection.
    #[must_use]
    pub fn owner_place(&self) -> Option<Place> {
        let (last, prefix) = self.owner.split_last()?;
        Some(Place {
            collection: Self {
                namespace: self.namespace.clone(),
                root: self.root.clone(),
                owner: prefix.to_vec(),
                field: last.field.clone(),
            },
            key: last.key.clone(),
        })
    }
}

/// A canonical place: one key in one collection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// Owning collection.
    pub collection: Collection,
    /// Canonical storage key.
    pub key: TypedValue,
}

/// The snapshot an observation or candidate is bound to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Basis {
    /// Root occurrence every subject must belong to.
    pub root: RootOccurrence,
    /// Nonempty opaque snapshot identifier.
    pub snapshot: Vec<u8>,
    /// Target-typed basis evidence.
    pub evidence: TypedValue,
}

/// Kind of observation a support fact records, in canonical support order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SupportKind {
    /// Presence, absence or payload at a place.
    Slot,
    /// Membership of a collection.
    Range,
    /// Lifetime of an owning place.
    Owner,
    /// Membership of the collections a place owns.
    Children,
}

/// The subject of a support fact: a collection for `range`, otherwise a place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SupportSubject {
    /// A place subject.
    Place(Place),
    /// A collection subject.
    Collection(Collection),
}

/// A support key: the observed subject without its evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupportKey {
    /// Observation kind.
    pub kind: SupportKind,
    /// Observed subject.
    pub subject: SupportSubject,
}

/// One recorded observation and its target-typed evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupportFact {
    /// Observation kind.
    pub kind: SupportKind,
    /// Observed subject.
    pub subject: SupportSubject,
    /// Evidence the target must verify against the basis.
    pub evidence: TypedValue,
}

/// The authenticated operation an artifact belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    /// Source Core module resource.
    pub source_core: ResourceRef,
    /// Nonempty intent name.
    pub intent: String,
}

/// Declared per-operation limits. None is implicitly infinite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Limits {
    pub work: u64,
    pub scan: u64,
    pub results: u64,
    pub requests: u64,
    pub owner_depth: u64,
    pub group_depth: u64,
    pub content_nodes: u64,
    pub content_links: u64,
}

/// A permitted interpretation of a slot focus. Permits grant no authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Permit {
    /// Fill an absent slot.
    Add,
    /// Observe the slot.
    Get,
    /// Remove the member.
    Remove,
    /// Replace the payload.
    Replace,
}

/// A description: a bounded slot focus and its permitted operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Description {
    /// The focused place.
    pub place: Place,
    /// Sorted unique permits.
    pub permits: Vec<Permit>,
    /// Declared limits.
    pub limits: Limits,
}

/// Outcome subject: the logical thing a status or failure is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    /// The whole operation.
    Operation,
    /// One place.
    Place(Place),
    /// One collection.
    Collection(Collection),
    /// One support fact.
    Support(SupportKey),
}

/// The status of a slot reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadingStatus {
    /// The slot holds this payload.
    Present(TypedValue),
    /// The slot is established absent under live owner support.
    Absent,
    /// Observation authority or the owner was unavailable. Never absence.
    Unavailable(Subject),
    /// Coverage ended early. Never absence.
    Incomplete(Subject),
}

/// A slot reading bound to a basis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// Operation that performed the observation.
    pub operation: Operation,
    /// Basis of the observation.
    pub basis: Basis,
    /// Described focus.
    pub description: Description,
    /// Observation result.
    pub status: ReadingStatus,
    /// Sorted support facts.
    pub support: Vec<SupportFact>,
    /// Work spent.
    pub work_used: u64,
}

/// A candidate request in authored order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Nested requests sharing the operation's basis and meters.
    Group(Vec<Request>),
    /// Observe one slot.
    Get(Place),
    /// Fill an absent slot.
    Add(Place, TypedValue),
    /// Replace a payload.
    Replace(Place, TypedValue),
    /// Remove a member.
    Remove(Place),
}

/// A slot candidate: requests, complete support and normalized mutations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// Operation that prepared the candidate.
    pub operation: Operation,
    /// Basis of every observation.
    pub basis: Basis,
    /// Declared limits.
    pub limits: Limits,
    /// Requests in authored group/leaf order.
    pub requests: Vec<Request>,
    /// Sorted, complete support.
    pub support: Vec<SupportFact>,
    /// Exclusive leaves sorted by place, one per place.
    pub mutations: Vec<Request>,
    /// Work spent.
    pub work_used: u64,
}

/// Failure category, fixed by the code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum FailureCategory {
    Domain,
    Conflict,
    Integrity,
    Resource,
    Unavailable,
    Contract,
}

/// The closed v1 failure codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum FailureCode {
    Capacity,
    DuplicateMutation,
    NotEmpty,
    OwnerMissing,
    OwnerSurvival,
    AlreadyPresent,
    NotFound,
    ContentMissing,
    Conflict,
    BasisMismatch,
    ContentIntegrity,
    ContentType,
    ContentCycle,
    ModelBound,
    WorkExhausted,
    Incomplete,
    Unavailable,
    UnsupportedVersion,
    UnknownSemantics,
    InvalidDigestLength,
    TooManyFeatures,
    UnknownFeature,
    NonCanonicalFeatures,
    TraversalNeedsSlot,
    SemanticsMismatch,
    UnsupportedFeature,
}

/// Every code with its wire name and category, in table order.
pub(super) const FAILURE_CODES: [(FailureCode, &str, FailureCategory); 26] = {
    use FailureCategory as C;
    use FailureCode as F;
    [
        (F::Capacity, "capacity", C::Domain),
        (F::DuplicateMutation, "duplicateMutation", C::Domain),
        (F::NotEmpty, "notEmpty", C::Domain),
        (F::OwnerMissing, "ownerMissing", C::Domain),
        (F::OwnerSurvival, "ownerSurvival", C::Domain),
        (F::AlreadyPresent, "alreadyPresent", C::Domain),
        (F::NotFound, "notFound", C::Domain),
        (F::ContentMissing, "contentMissing", C::Domain),
        (F::Conflict, "conflict", C::Conflict),
        (F::BasisMismatch, "basisMismatch", C::Integrity),
        (F::ContentIntegrity, "contentIntegrity", C::Integrity),
        (F::ContentType, "contentType", C::Integrity),
        (F::ContentCycle, "contentCycle", C::Integrity),
        (F::ModelBound, "modelBound", C::Resource),
        (F::WorkExhausted, "workExhausted", C::Resource),
        (F::Incomplete, "incomplete", C::Resource),
        (F::Unavailable, "unavailable", C::Unavailable),
        (F::UnsupportedVersion, "unsupportedVersion", C::Contract),
        (F::UnknownSemantics, "unknownSemantics", C::Contract),
        (F::InvalidDigestLength, "invalidDigestLength", C::Contract),
        (F::TooManyFeatures, "tooManyFeatures", C::Contract),
        (F::UnknownFeature, "unknownFeature", C::Contract),
        (F::NonCanonicalFeatures, "nonCanonicalFeatures", C::Contract),
        (F::TraversalNeedsSlot, "traversalNeedsSlot", C::Contract),
        (F::SemanticsMismatch, "semanticsMismatch", C::Contract),
        (F::UnsupportedFeature, "unsupportedFeature", C::Contract),
    ]
};

pub(super) const FAILURE_CATEGORIES: [(FailureCategory, &str); 6] = [
    (FailureCategory::Domain, "domain"),
    (FailureCategory::Conflict, "conflict"),
    (FailureCategory::Integrity, "integrity"),
    (FailureCategory::Resource, "resource"),
    (FailureCategory::Unavailable, "unavailable"),
    (FailureCategory::Contract, "contract"),
];

impl FailureCode {
    /// The category this code belongs to.
    #[must_use]
    pub fn category(self) -> FailureCategory {
        FAILURE_CODES
            .iter()
            .find(|(code, _, _)| *code == self)
            .map_or(FailureCategory::Contract, |(_, _, category)| *category)
    }
}

/// The status of an outcome. A serialized `Admitted` is not a receipt authority.
#[expect(
    clippy::large_enum_variant,
    reason = "artifacts are decoded once and moved, never stored in bulk"
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutcomeStatus {
    /// Admitted, with a target-typed receipt to verify.
    Admitted(TypedValue),
    /// Refused with a closed failure code; the category is derived from the code.
    Refused {
        /// Failure code.
        code: FailureCode,
        /// Logical subject the failure names.
        subject: Subject,
    },
}

/// An operation outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// Operation the outcome belongs to.
    pub operation: Operation,
    /// Basis the operation was evaluated against.
    pub basis: Basis,
    /// Admitted or refused.
    pub status: OutcomeStatus,
    /// Work spent.
    pub work_used: u64,
}

/// The four artifact bodies.
#[expect(
    clippy::large_enum_variant,
    reason = "artifacts are decoded once and moved, never stored in bulk"
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtifactBody {
    /// `kind: "description"`.
    Description(Description),
    /// `kind: "reading"`.
    Reading(Reading),
    /// `kind: "candidate"`.
    Candidate(Candidate),
    /// `kind: "outcome"`.
    Outcome(Outcome),
}

/// A collection feature, in canonical (UTF-8 text) order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CollectionsFeature {
    /// Typed immutable content (not carried by this codec).
    Content,
    /// Combined membership planning (compiler only).
    Membership,
    /// Witnessed slot get/add/remove/replace.
    Slot,
    /// Bounded entry scans (not carried by this codec).
    Traversal,
}

/// A complete collections artifact: envelope plus body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionsArtifact {
    /// SHA-256 of the semantic contract resource bytes.
    pub semantics_digest: [u8; 32],
    /// Declared features, strictly increasing.
    pub features: Vec<CollectionsFeature>,
    /// The body; its variant is the artifact `kind`.
    pub body: ArtifactBody,
}
