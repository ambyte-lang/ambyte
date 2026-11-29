//! This module owns the narrow translator from one retained compiler package to an oracle plan.
//!
//! The package is Echo's retained `node-atom-read` executable operation package: canonical CBOR with further
//! CBOR artifacts embedded as byte strings. The translator reads it with its own small decoder and depends
//! on no compiler or Echo crate, so the oracle stays an independent implementation. It handles exactly the
//! constructs of that program (typed node-atom read steps, `==` requirements over read results and fields
//! of the input, a read result as the operation result) and returns an error for anything else.
//!
//! Nothing is normalised away. Every site of the plan records the artifact occurrence it came from, each
//! read keeps its declared maximum and authored failure coordinates, and the declared budget ceiling and
//! version identifiers are carried as found. What the oracle has no event for is listed, not dropped: the
//! field projections that became parameters and the application basis expression.

mod artifact;
mod cbor;
mod translate;

use crate::ir::{Program, Site};

pub use cbor::CborError;
pub use translate::{package_digest, translate};

/// Why a package was not translated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TranslateError {
    /// The package's digest is not the pin the caller gave.
    NotThePinnedPackage,
    /// The bytes are not the canonical CBOR subset the package uses.
    Cbor(CborError),
    /// The package is not shaped as the package format requires; the text says where.
    Malformed(String),
    /// The package is well shaped but uses a construct outside the one translated program; the text names it.
    Unsupported(String),
}

/// The semantic event a plan site stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A typed node-atom read step.
    AtomRead,
    /// The comparison that is a requirement's predicate.
    Comparison,
    /// The requirement itself.
    Guard,
}

/// Where a plan site came from: the artifact's own occurrence identifier and the event at it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    /// The plan site.
    pub site: Site,
    /// The occurrence identifier in the target IR (`executionOrder`).
    pub artifact_id: String,
    /// The event.
    pub event: Event,
}

/// A plan parameter and the field path of the operation input it stands for. The artifact's field
/// projection has no oracle event, so each projected field is a parameter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parameter {
    /// The plan parameter name.
    pub name: String,
    /// The projected field path of the input local, outermost first.
    pub path: Vec<String>,
}

/// What the artifact declares about one read step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadSite {
    /// The plan site.
    pub site: Site,
    /// The declared maximum payload length `M`, from the binding's `Bytes` type.
    pub max_bytes: u64,
    /// The authored coordinate for a missing atom.
    pub missing: String,
    /// The authored coordinate for an attachment that is not an atom. The oracle has no such case.
    pub not_atom: String,
    /// The authored coordinate for an atom of another type.
    pub type_mismatch: String,
    /// The authored coordinate for an atom longer than the maximum.
    pub too_large: String,
}

/// What the artifact declares about one requirement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardSite {
    /// The plan site of the guard.
    pub site: Site,
    /// The authored failure coordinate.
    pub reason: String,
}

/// The declared ceilings of the package. They are limits the author declared, not a computed bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeclaredCeilings {
    /// `budget_ceiling.max_steps`.
    pub max_steps: u64,
    /// `budget_ceiling.max_allocated_bytes`.
    pub max_allocated_bytes: u64,
    /// `budget_ceiling.max_output_bytes`.
    pub max_output_bytes: u64,
    /// The target configuration's `maxReads`.
    pub max_reads: u64,
    /// The target configuration's `maxReadBytes`.
    pub max_read_bytes: u64,
}

/// The version identifiers found in the package, as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactVersions {
    /// The package schema.
    pub package: String,
    /// The package kind.
    pub kind: String,
    /// The core artifact's API version.
    pub core: String,
    /// The target IR domain.
    pub target_ir: String,
    /// The target intrinsic every read step names.
    pub read_intrinsic: String,
}

/// An oracle plan with everything the artifact said about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Translation {
    /// The plan. Its name is the package's operation coordinate.
    pub plan: Program,
    /// The package's domain-framed digest (`echo.operation-package/v1`).
    pub package_digest: [u8; 32],
    /// One origin per plan site, in site order.
    pub origins: Vec<Origin>,
    /// The plan parameters, in plan order.
    pub parameters: Vec<Parameter>,
    /// The read steps.
    pub reads: Vec<ReadSite>,
    /// The requirements.
    pub guards: Vec<GuardSite>,
    /// The field path of the application basis expression. The oracle does not evaluate it.
    pub application_basis: Vec<String>,
    /// The declared ceilings.
    pub ceilings: DeclaredCeilings,
    /// The version identifiers.
    pub versions: ArtifactVersions,
}
