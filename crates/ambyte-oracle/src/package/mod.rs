//! This module owns the narrow translator from one retained compiler package to an oracle plan.
//!
//! The package is Echo's retained `node-atom-read` executable operation package: canonical CBOR with further
//! CBOR artifacts embedded as byte strings. The translator reads it with its own small decoder and depends
//! on no compiler or Echo crate, so the oracle stays an independent implementation. It handles exactly the
//! constructs of that program (typed node-atom read steps, `==` requirements over read results and fields
//! of the input, a read result as the operation result) and returns an error for anything else.
//!
//! A local operand names the binding of an earlier read step and nothing else. In particular it may not name
//! an earlier requirement's result: a target IR requirement has an `id`, a `predicate` and an `onFailure`
//! but no `binding` (`docs/abi/edict-target-ir.cddl`), so it introduces no local. The plan name
//! `<id>/predicate` is this translator's own, and an artifact operand that spells it is refused (#377).
//!
//! Nothing is normalised away. Every site of the plan records the artifact occurrence it came from, each
//! read keeps its declared maximum and authored failure coordinates, and the declared budget ceiling and
//! version identifiers are carried as found. What the oracle has no event for is listed, not dropped: the
//! field projections that became parameters and the application basis expression.

mod artifact;
mod cbor;
mod translate;

use crate::ir::{Program, Site};
use crate::static_bound::{program_bound, BoundError};
use crate::tariff::Tariff;

#[cfg(test)]
pub(crate) use cbor::encode_in_order;
pub use cbor::CborError;
#[cfg(test)]
pub(crate) use cbor::{decode, encode, Cbor};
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
    /// A refusal with a stable, structured reason.
    Refused(Refusal),
}

/// A structured refusal reason, for callers and tests that must not depend on diagnostic text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A map does not have exactly the expected fields. `found` and `expected` are the field counts.
    FieldSet {
        /// The map, named as the translator names it (`package`, `target intent`, `semantic_bound`, ...).
        map: String,
        /// Expected fields that are absent, in expected order.
        missing: Vec<String>,
        /// Fields that are not expected, in encoded order.
        extra: Vec<String>,
        /// The number of fields found.
        found: usize,
        /// The number of fields expected.
        expected: usize,
    },
    /// A carried bound names a tariff other than `ambyte-tariff/2`.
    UnsupportedTariff {
        /// The field.
        field: BoundField,
        /// The tariff text found.
        found: String,
    },
    /// A carried bound's part has the wrong kind of value.
    MalformedBound {
        /// The field.
        field: BoundField,
        /// The part: `units` or `tariff`.
        part: String,
    },
    /// A package whose configuration declares `graphReads` carries these bound fields (Echo amendment A1).
    GraphReadCarriesBound {
        /// The bound fields present, in field order.
        fields: Vec<BoundField>,
    },
    /// The configuration's `graphReads` declaration is not the declaration record.
    MalformedGraphReads,
    /// A valid graph-read package with no bound: outside the one translated program.
    GraphReads,
    /// An artifact binding takes a name the translator generates for a parameter or a predicate, so the
    /// plan would shadow one with the other (#465).
    NameCollision {
        /// The name both would take.
        name: String,
    },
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
    /// The bound the package claims, as found. The oracle never reads it to compute its own bound.
    pub claimed_bound: ClaimedBound,
}

/// One carried bound field: `{ units, tariff }` (Echo ruling C008).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarriedBound {
    /// The claimed bound `U`, in tariff units.
    pub units: u64,
    /// The tariff the claim is priced under.
    pub tariff: String,
}

/// The two bound fields a bounded-read package carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimedBound {
    /// The package's top-level `semantic_bound`.
    pub package: CarriedBound,
    /// The target IR intent's `semanticBound`.
    pub target_ir: CarriedBound,
}

/// Which carried bound field a difference concerns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundField {
    /// The package's top-level `semantic_bound`.
    Package,
    /// The target IR intent's `semanticBound`.
    TargetIr,
}

/// The package's claimed bound beside the oracle's own `U`, computed from the plan alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundReport {
    /// The oracle's `U` for the translated plan under the tariff.
    pub computed: CarriedBound,
    /// What the package claims.
    pub claimed: ClaimedBound,
    /// Each carried field whose units or tariff differ from the oracle's, in field order.
    pub differences: Vec<BoundField>,
}

impl BoundReport {
    /// Whether both carried fields equal the oracle's `U`.
    #[must_use]
    pub fn agrees(&self) -> bool {
        self.differences.is_empty()
    }
}

impl Translation {
    /// Compute the oracle's own `U` for the plan under `tariff` and report it beside the package's claim.
    /// The claim is never an input to the computation: a difference is reported, not resolved.
    ///
    /// # Errors
    ///
    /// [`BoundError`] if the oracle cannot bound the plan under `tariff`.
    pub fn bound_report(&self, tariff: &Tariff) -> Result<BoundReport, BoundError> {
        let computed = CarriedBound {
            units: program_bound(&self.plan, tariff)?.charge,
            tariff: tariff.version().to_owned(),
        };
        let differences = [
            (BoundField::Package, &self.claimed_bound.package),
            (BoundField::TargetIr, &self.claimed_bound.target_ir),
        ]
        .into_iter()
        .filter(|(_, claim)| **claim != computed)
        .map(|(field, _)| field)
        .collect();
        Ok(BoundReport {
            computed,
            claimed: self.claimed_bound.clone(),
            differences,
        })
    }
}
