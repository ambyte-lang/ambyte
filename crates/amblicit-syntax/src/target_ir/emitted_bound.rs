//! This module owns the typed read's emitted bound: the `semanticBound` value
//! of a Target IR intent (Echo's ruling C008, "The two fields", Table 55), and
//! the decision, by Echo's ruling C012, of which intents carry it.
//!
//! The value is computed by `typed_read_semantic_bound` and is never an input
//! to that calculation. It is tagged with the one tariff the calculation
//! prices, [`SemanticBoundTariff::AmbyteTariff2`]; no compiler input selects a
//! tariff.
//!
//! # Which intents carry it (ruling C012)
//!
//! The kind of an intent is a value of the lowering configuration, not a
//! property of the program: Echo's lowerer dispatches on the configuration's
//! `apiVersion` and `programKind` before it reads the program, and an authored
//! effect program under `echo.dpo@1` may contain the same
//! `echo.dpo@1.node-atom-read` step as a bounded read. So the application
//! build classifies the configuration it selected and digest-checked
//! ([`classify_lowering_configuration`]) and passes the resulting
//! [`ProgramKindFact`] to emission. Paths without a configuration pass
//! [`ProgramKindFact::NoConfiguration`]; that never certifies another kind.
//!
//! An intent that need not carry the field gets none, and the calculation is
//! not run on it. An intent that must carry it gets the computed bound, or
//! lowering refuses with `InvalidBound` and no artifact: never an omission
//! and never zero units. A bounded read whose configuration declares
//! `graphReads` carries no bound (the owner's decision on proposal N2,
//! flyingrobots/echo#1097). The decision is made in one place,
//! `requires_semantic_bound`.
//!
//! The lowering ceilings `maxReads`, `maxReadBytes` and `graphReads` are not
//! inputs of the calculation, and none of them enters `U`. The lowerer
//! validates them; only the presence of `graphReads` is read here.

use std::fmt;

use crate::canonical::{decode_canonical_cbor, CanonicalValue};
use crate::core_ir::{CoreModule, CoreType};
use crate::ECHO_DPO_TARGET_PROFILE;

use super::semantic_bound::{
    bound_read_definition, typed_read_semantic_bound, BoundDomainRule, SemanticBoundError,
};
use super::TargetIrIntent;

/// The `apiVersion` of Echo's lowering configurations.
const ECHO_LOWERING_CONFIGURATION_API: &str = "echo.operation-lowering-configuration/v1";
/// The `programKind` of Echo's bounded-read kind.
const BOUNDED_READ_PROGRAM_KIND: &str = "compiler-produced-bounded-read/v1";

/// What the selected lowering configuration says about the bounded-read kind.
/// A fact of one build and its one selected configuration (ruling C012,
/// rule 1); it is never cached, defaulted from another build or derived from
/// the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgramKindFact {
    /// This path has no configuration (projection, the configuration-free
    /// goldens, direct library lowering). It does not certify that the
    /// program is of another kind.
    NoConfiguration,
    /// The selected configuration establishes a kind other than the bounded
    /// read, or the target profile is not `echo.dpo@1`.
    OtherKind,
    /// `programKind` `compiler-produced-bounded-read/v1` under `echo.dpo@1`.
    BoundedRead {
        /// The configuration has a `graphReads` key, whatever its value.
        declares_graph_reads: bool,
    },
}

/// Why a selected configuration acquires no classification; the build fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoweringConfigurationError {
    /// The bytes do not decode as canonical CBOR.
    NotCanonicalCbor,
    /// The value is not a map.
    NotAMap,
    /// There is no text `apiVersion`.
    MissingApiVersion,
    /// An Echo lowering configuration has no text `programKind`.
    MissingProgramKind,
}

impl fmt::Display for LoweringConfigurationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotCanonicalCbor => "the target configuration is not canonical CBOR",
            Self::NotAMap => "the target configuration is not a map",
            Self::MissingApiVersion => "the target configuration has no text `apiVersion`",
            Self::MissingProgramKind => "the Echo lowering configuration has no text `programKind`",
        })
    }
}

impl std::error::Error for LoweringConfigurationError {}

/// Classify the configuration a build selected and digest-checked, with the
/// predicate of Echo's lowerer (ruling C012, rule 1): the bounded-read kind
/// exactly when the target profile is `echo.dpo@1`, `apiVersion` is
/// `echo.operation-lowering-configuration/v1` and `programKind` is
/// `compiler-produced-bounded-read/v1`. Only the classification is
/// established; every other validation stays the lowerer's.
///
/// Under any other target profile the kind cannot occur, so the bytes are not
/// read. Under `echo.dpo@1` a configuration with another text `apiVersion`
/// (such as a workspace request profile, which has no `programKind`) is
/// another kind.
///
/// # Errors
/// [`LoweringConfigurationError`] under `echo.dpo@1` when the bytes are not a
/// canonical CBOR map with a text `apiVersion`, or when an Echo lowering
/// configuration has no text `programKind`.
pub fn classify_lowering_configuration(
    target_profile: &str,
    configuration: &[u8],
) -> Result<ProgramKindFact, LoweringConfigurationError> {
    if target_profile != ECHO_DPO_TARGET_PROFILE {
        return Ok(ProgramKindFact::OtherKind);
    }
    let value = decode_canonical_cbor(configuration)
        .map_err(|_| LoweringConfigurationError::NotCanonicalCbor)?;
    let CanonicalValue::Map(entries) = value else {
        return Err(LoweringConfigurationError::NotAMap);
    };
    let text = |key: &str| {
        entries
            .iter()
            .find_map(|(name, value)| match (name, value) {
                (CanonicalValue::Text(name), CanonicalValue::Text(value)) if name == key => {
                    Some(value.as_str())
                }
                _ => None,
            })
    };
    let api_version = text("apiVersion").ok_or(LoweringConfigurationError::MissingApiVersion)?;
    if api_version != ECHO_LOWERING_CONFIGURATION_API {
        return Ok(ProgramKindFact::OtherKind);
    }
    let program_kind = text("programKind").ok_or(LoweringConfigurationError::MissingProgramKind)?;
    if program_kind != BOUNDED_READ_PROGRAM_KIND {
        return Ok(ProgramKindFact::OtherKind);
    }
    let declares_graph_reads = entries
        .iter()
        .any(|(name, _)| *name == CanonicalValue::Text("graphReads".to_owned()));
    Ok(ProgramKindFact::BoundedRead {
        declares_graph_reads,
    })
}

/// The one decision point of Echo ruling C012: whether an intent of a build's
/// kind must carry `semanticBound`. Only a bounded read without `graphReads`
/// must. A bounded read whose configuration declares `graphReads` carries no
/// bound, as the owner decided proposal N2 on flyingrobots/echo#1097 (it has
/// neither the intent field nor the package field, and every consumer refuses
/// either one). Every other kind, and every path without a configuration,
/// carries none. When this returns `false` the calculation is not run.
fn requires_semantic_bound(kind: ProgramKindFact) -> bool {
    match kind {
        ProgramKindFact::BoundedRead {
            declares_graph_reads,
        } => !declares_graph_reads,
        ProgramKindFact::NoConfiguration | ProgramKindFact::OtherKind => false,
    }
}

/// The tariff a [`SemanticBound`] is counted in. Closed: the compiler prices
/// exactly one tariff, so every value of this type is supported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemanticBoundTariff {
    /// `ambyte-tariff/2` (`docs/design/ambyte-tariff-2-decision.md`).
    AmbyteTariff2,
}

impl SemanticBoundTariff {
    /// The tariff identifier written as the bound's `tariff` text.
    #[must_use]
    pub const fn identifier(self) -> &'static str {
        match self {
            Self::AmbyteTariff2 => "ambyte-tariff/2",
        }
    }

    /// Read a tariff identifier.
    ///
    /// # Errors
    /// [`UnsupportedTariff`] for any identifier other than `ambyte-tariff/2`,
    /// including `ambyte-oracle-tariff/1`, the oracle's test tariff.
    pub fn from_identifier(identifier: &str) -> Result<Self, UnsupportedTariff> {
        if identifier == Self::AmbyteTariff2.identifier() {
            Ok(Self::AmbyteTariff2)
        } else {
            Err(UnsupportedTariff {
                identifier: identifier.to_owned(),
            })
        }
    }
}

/// A tariff identifier the compiler does not price.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsupportedTariff {
    /// The refused identifier, as given.
    pub identifier: String,
}

impl fmt::Display for UnsupportedTariff {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "unsupported tariff `{}`; only `{}` is supported",
            self.identifier,
            SemanticBoundTariff::AmbyteTariff2.identifier()
        )
    }
}

impl std::error::Error for UnsupportedTariff {}

/// The bound `U` of a typed read, as the intent's `semanticBound` carries it:
/// the tariff and the units counted in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SemanticBound {
    /// The tariff `units` is counted in.
    pub tariff: SemanticBoundTariff,
    /// `U` in tariff units.
    pub units: u64,
}

/// The bound an intent must carry: `None`, without running the calculation,
/// when the build's kind does not require it; otherwise the computed bound.
pub(super) fn intent_semantic_bound(
    core: &CoreModule,
    intent: &TargetIrIntent,
    kind: ProgramKindFact,
) -> Result<Option<SemanticBound>, SemanticBoundError> {
    if !requires_semantic_bound(kind) {
        return Ok(None);
    }
    let units = typed_read_semantic_bound(core, intent)?;
    if !read_maximum_in_domain(core, intent) {
        return Err(SemanticBoundError::UnsupportedConstruct {
            rule: BoundDomainRule::OneRead,
        });
    }
    Ok(Some(SemanticBound {
        tariff: SemanticBoundTariff::AmbyteTariff2,
        units,
    }))
}

/// The largest read maximum `M` of ruling C008's domain.
const READ_MAXIMUM_LIMIT: u64 = 67_108_864;

/// Ruling C008, D3: the read's `Bytes` maximum `M` lies in
/// `1 ..= 67,108,864`, the limit of Echo's read decoder that D3 inherits.
/// This is a limit of the domain, checked at emission, so the calculation
/// itself keeps the calculator-level vectors of C008's Table 53 outside it.
/// It is not an operational ceiling: `maxReadBytes` stays the lowerer's.
/// Called only after the calculation accepted the intent, which established
/// that it has exactly one read, bound to a `Bytes` type.
fn read_maximum_in_domain(core: &CoreModule, intent: &TargetIrIntent) -> bool {
    intent.steps.first().is_some_and(|read| {
        matches!(
            bound_read_definition(core, &read.binding.ty),
            Some(CoreType::Bytes { max, .. }) if (1..=READ_MAXIMUM_LIMIT).contains(max)
        )
    })
}
