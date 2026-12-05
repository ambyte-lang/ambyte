//! This module owns the typed read's emitted bound: the `semanticBound` value
//! of a Target IR intent (Echo's ruling C008, "The two fields", Table 55), and
//! the decision, by Echo's ruling C012, of which intents carry it.
//!
//! The value (for N >= 1 typed reads, `sum(5 + M_i) + 3N`) is computed by `typed_read_semantic_bound` and is never an input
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
//! not run on it. A bounded read whose configuration declares `graphReads`
//! carries no bound (the owner's decision on proposal N2,
//! flyingrobots/echo#1097). That decision is made in one place,
//! `requires_semantic_bound`.
//!
//! For an intent of a kind that requires the field, presence follows the
//! domain (Echo ruling C015, which amends C012 rule 4): the calculation runs;
//! a program outside the domain (the domain check refuses with
//! `UnsupportedConstruct`) gets no field and the build proceeds; a program
//! inside it gets the computed bound, or, when its read maximum lies outside
//! D3's range (a validity condition) or the calculation refuses it
//! (`Overflow`, `MissingPrice`), lowering refuses with `InvalidBound` and no
//! artifact. A program inside the domain never lacks the field and never
//! carries zero units.
//!
//! The lowering ceilings `maxReads`, `maxReadBytes` and `graphReads` are not
//! inputs of the calculation, and none of them enters `U`. The lowerer
//! validates them; only the presence of `graphReads` is read here.

use std::fmt;

use crate::canonical::{decode_canonical_cbor, CanonicalValue};
use crate::core_ir::CoreModule;
use crate::ECHO_DPO_TARGET_PROFILE;

use super::semantic_bound::{
    node_atom_read_maxima, price_typed_reads, typed_read_domain, BoundDomainRule,
    SemanticBoundError,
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

/// The bound an intent carries (ruling C015 rule 3): `None`, without running
/// the calculation, when the build's kind does not require it; `None` when
/// the program is outside the domain; otherwise the computed bound.
///
/// # Errors
/// [`SemanticBoundError::UnsupportedConstruct`] (`OneRead`) when the read
/// maximum lies outside D3's range `1..=67,108,864`, a validity condition of
/// the program; [`SemanticBoundError::Overflow`] or
/// [`SemanticBoundError::MissingPrice`] when the calculation refuses a
/// program inside the domain. A domain refusal is not an error: it means the
/// program is outside the domain.
pub(super) fn intent_semantic_bound(
    core: &CoreModule,
    intent: &TargetIrIntent,
    kind: ProgramKindFact,
) -> Result<Option<SemanticBound>, SemanticBoundError> {
    if !requires_semantic_bound(kind) {
        return Ok(None);
    }
    // D3's range is a validity condition of the program, checked first, on
    // every read typed through C013 V2's two named-type cases, before
    // membership (C015 rule 3 and Table 56e): a read
    // maximum outside `1..=67,108,864` refuses with `InvalidBound` even when
    // the program is also outside the domain, so it is never emitted
    // without a bound. It precedes arithmetic (C008), so an out-of-range `M`
    // is never reported as `Overflow`.
    if node_atom_read_maxima(core, intent)
        .into_iter()
        .any(|max| !(1..=READ_MAXIMUM_LIMIT).contains(&max))
    {
        return Err(SemanticBoundError::UnsupportedConstruct {
            rule: BoundDomainRule::OneRead,
        });
    }
    // Membership (C015 rule 2) is the domain check alone (D1, D2, D3's type
    // shape as narrowed by C013 V2, D4 to D8), and it never reads the
    // intent's `semanticBound`.
    let maxima = match typed_read_domain(core, intent) {
        Ok(maxima) => maxima,
        Err(SemanticBoundError::UnsupportedConstruct { .. }) => return Ok(None),
        Err(error) => return Err(error),
    };
    let units = price_typed_reads(&maxima)?;
    Ok(Some(SemanticBound {
        tariff: SemanticBoundTariff::AmbyteTariff2,
        units,
    }))
}

/// The largest read maximum `M` of ruling C008's domain. D3 inherits Echo's
/// read decoder limit `1 <= M <= 67,108,864`. This is a limit of the domain,
/// checked at emission, so the calculation itself keeps the calculator-level
/// vectors of C008's Table 53 outside it. It is not an operational ceiling:
/// `maxReadBytes` stays the lowerer's.
const READ_MAXIMUM_LIMIT: u64 = 67_108_864;

#[cfg(test)]
mod tests {
    use super::{
        intent_semantic_bound, ProgramKindFact, SemanticBound, SemanticBoundTariff, TargetIrIntent,
    };
    use crate::core_ir::CoreType;
    use crate::BoundDomainRule;
    use crate::{
        author_lawpack, compile_to_core, decode_lawpack_adapter, decode_lawpack_bundle,
        lower_to_target_ir_for_program_kind, parse_module, prepare_lawpack_compilation,
        LawpackArtifactKind, LawpackAuthoringDefinition, SemanticBoundError,
    };

    const BOUNDED: ProgramKindFact = ProgramKindFact::BoundedRead {
        declares_graph_reads: false,
    };

    /// The emission boundary, reached with a maximum that no public entry
    /// admits: the retained program is compiled and lowered, then its Core's
    /// read type gets `max`, and `intent_semantic_bound` runs on that pair.
    /// (Source compilation and Target IR validation refuse such a maximum
    /// earlier, so only this boundary shows the order of the checks.)
    fn emit_with_read_maximum(
        max: u64,
    ) -> Result<Option<super::SemanticBound>, SemanticBoundError> {
        let (core, intent) = retained_with_read_maximum(max);
        intent_semantic_bound(&core, &intent, BOUNDED)
    }

    /// The retained program's Core, with read type maximum `max`, and its
    /// lowered intent.
    fn retained_with_read_maximum(max: u64) -> (crate::core_ir::CoreModule, TargetIrIntent) {
        retained_source_with_read_maximum(
            include_str!("../../../../fixtures/lang/bounded-read/ReplaceRange.amblicit"),
            max,
        )
    }

    /// `source`, compiled under the retained lawpack and lowered, with its
    /// read type's maximum then set to `max` in Core.
    fn retained_source_with_read_maximum(
        source: &str,
        max: u64,
    ) -> (crate::core_ir::CoreModule, TargetIrIntent) {
        let build: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../fixtures/lang/bounded-read/edict.lawpack.json"
        ))
        .unwrap();
        let definition: LawpackAuthoringDefinition =
            serde_json::from_value(build["lawpack"].clone()).unwrap();
        let authored = author_lawpack(&definition, &[]).unwrap();
        let artifact = |kind| authored.artifact(kind).unwrap();
        let bundle = decode_lawpack_bundle(
            artifact(LawpackArtifactKind::Manifest).bytes(),
            artifact(LawpackArtifactKind::Exports).bytes(),
        )
        .unwrap();
        let adapter = decode_lawpack_adapter(
            &bundle,
            "echo.dpo@1",
            artifact(LawpackArtifactKind::Adapter).bytes(),
        )
        .unwrap();
        let module = parse_module(source).unwrap();
        let preparation = prepare_lawpack_compilation(&module, &bundle, &adapter).unwrap();
        let mut core = compile_to_core(&module, preparation.compiler_context()).unwrap();
        let report =
            lower_to_target_ir_for_program_kind(&core, preparation.target_ir_facts(), BOUNDED);
        let intent = report.artifact.unwrap().intents["replaceRange"].clone();
        core.types.insert(
            "jedit.text@1.FactBytes".to_owned(),
            CoreType::Bytes { min: None, max },
        );
        (core, intent)
    }

    /// C008 fixes the whole domain before arithmetic, and D3's range is part
    /// of the domain: a maximum outside `1..=67,108,864` is refused as
    /// `UnsupportedConstruct`, never reported as `Overflow`, even when the
    /// arithmetic on it would overflow.
    #[test]
    fn a_read_maximum_outside_the_domain_is_refused_before_arithmetic() {
        let refused = Err(SemanticBoundError::UnsupportedConstruct {
            rule: BoundDomainRule::OneRead,
        });
        assert_eq!(emit_with_read_maximum(u64::MAX), refused, "M = u64::MAX");
        assert_eq!(
            emit_with_read_maximum(67_108_865),
            refused,
            "M = 67,108,865"
        );
        assert_eq!(emit_with_read_maximum(0), refused, "M = 0");
    }

    /// Ruling C015: an intent outside the domain carries no field whatever it
    /// was given. A valid two-read program (`M` = 1,048,576 on both reads,
    /// inside D3's range, outside the domain: the second read is compared by no requirement) gives
    /// `Ok(None)` with and without a supplied `semanticBound`.
    #[test]
    fn a_valid_program_outside_the_domain_never_keeps_a_supplied_bound() {
        let source = include_str!("../../../../fixtures/lang/bounded-read/ReplaceRange.amblicit")
            .replace(
                "  require actual",
                "  let again: text.FactBytes = text.readFact(input.address)\n    else {\n      missing(address) => text.FactMissing,\n      typeMismatch(address) => text.FactMalformed,\n      notAtom(address) => text.FactMalformed,\n      tooLarge(address) => text.FactMalformed,\n    };\n  require actual",
            );
        let (core, mut intent) = retained_source_with_read_maximum(&source, 1_048_576);
        assert_eq!(intent.steps.len(), 2, "two reads");
        intent.semantic_bound = None;
        assert_eq!(intent_semantic_bound(&core, &intent, BOUNDED), Ok(None));
        intent.semantic_bound = Some(SemanticBound {
            tariff: SemanticBoundTariff::AmbyteTariff2,
            units: 1_048_584,
        });
        assert_eq!(intent_semantic_bound(&core, &intent, BOUNDED), Ok(None));
    }

    /// Ruling C015 rule 2 and C008's D1: membership is decided from the
    /// program, never from the presence of a field. The same intent, inside
    /// the domain (M = 1,048,576) and invalid (M = 0), gives the same result
    /// with and without a carried `semanticBound`.
    #[test]
    fn membership_does_not_depend_on_a_carried_bound() {
        let carried = Some(SemanticBound {
            tariff: SemanticBoundTariff::AmbyteTariff2,
            units: 1,
        });
        for max in [1_048_576, 0] {
            let (core, mut intent) = retained_with_read_maximum(max);
            intent.semantic_bound = None;
            let without = intent_semantic_bound(&core, &intent, BOUNDED);
            intent.semantic_bound = carried;
            let with = intent_semantic_bound(&core, &intent, BOUNDED);
            assert_eq!(with, without, "M = {max}");
        }
    }
}
