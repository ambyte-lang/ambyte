//! This module owns the typed read's emitted bound: the `semanticBound` value
//! of a Target IR intent (Echo's ruling C008, "The two fields", Table 55) and
//! the rule that decides which intents carry it.
//!
//! The value is computed by `typed_read_semantic_bound` and is never an input
//! to that calculation. It is tagged with the one tariff the calculation
//! prices, [`SemanticBoundTariff::AmbyteTariff2`]; no compiler input selects a
//! tariff.
//!
//! # Which intents carry it
//!
//! An intent carries `semanticBound` exactly when one of its target steps
//! calls `echo.dpo@1.node-atom-read`. The compiler does not read the lowering
//! configuration that names Echo's program kind; under `echo.dpo@1` that read
//! intrinsic belongs to the bounded-read kind alone, and `echo.dpo@2` (whose
//! read intrinsic is `echo.dpo@2.node-atom-read`) admits only authored effect
//! programs. Such an intent must lie in the bound's domain: a calculation
//! failure refuses lowering with `InvalidBound` and no artifact, never an
//! intent without the field or with zero units. Every other intent, including
//! every `echo.dpo@2` intent, carries no field.
//!
//! The lowering ceilings `maxReads`, `maxReadBytes` and `graphReads` live in
//! the lowering configuration, which the compiler does not see; the lowerer
//! and Echo's admission enforce them, and none of them enters `U`.

use std::fmt;

use crate::core_ir::CoreModule;

use super::semantic_bound::{typed_read_semantic_bound, SemanticBoundError, NODE_ATOM_READ};
use super::TargetIrIntent;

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

/// The bound an intent must carry: `None` for an intent without an
/// `echo.dpo@1.node-atom-read` step, otherwise the computed bound.
pub(super) fn intent_semantic_bound(
    core: &CoreModule,
    intent: &TargetIrIntent,
) -> Result<Option<SemanticBound>, SemanticBoundError> {
    if !intent
        .steps
        .iter()
        .any(|step| step.target_intrinsic == NODE_ATOM_READ)
    {
        return Ok(None);
    }
    typed_read_semantic_bound(core, intent).map(|units| {
        Some(SemanticBound {
            tariff: SemanticBoundTariff::AmbyteTariff2,
            units,
        })
    })
}
