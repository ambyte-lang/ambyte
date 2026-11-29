//! This module owns the versioned tariff (contract C1, C2): one price per charged event, by static type only.
//!
//! Charged events (ruling #9, 2026-11-27): every executed primitive step, including one that ends in failure;
//! one branch-selection event per branch whose condition was available; one event per executed loop round;
//! one call-overhead event per call, separate from the callee body. Inactive arms and blocked dependents
//! incur nothing. The static bound counts the same events at their admitted maximum multiplicities.

use std::collections::BTreeMap;

use crate::ir::IntTy;

/// A priced primitive. The vocabulary is fixed (C2); prices never depend on run-time sizes (C1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Primitive {
    /// A constant.
    Const,
    /// Checked arithmetic at a static integer type.
    Arith(IntTy),
    /// A comparison.
    Cmp,
    /// A declared failure.
    Fail,
    /// A guard.
    Require,
    /// A branch-selection event: a branch whose condition was available selects an arm.
    Branch,
    /// One executed loop round.
    LoopRound,
    /// Call overhead, separate from the callee body.
    Call,
    /// A typed slot read.
    ReadSlot,
    /// An absence check.
    Has,
    /// A staged write.
    Write,
}

/// A versioned price table. Immutable once built; adapters never choose prices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tariff {
    version: String,
    prices: BTreeMap<Primitive, u64>,
}

impl Tariff {
    /// The tariff `ambyte-oracle-tariff/1`, the prototype's `oracle-tariff/1` without node primitives.
    #[must_use]
    pub fn oracle_v1() -> Self {
        let prices = [
            (Primitive::Const, 1),
            (Primitive::Arith(IntTy::I8), 2),
            (Primitive::Arith(IntTy::U64), 3),
            (Primitive::Cmp, 2),
            (Primitive::Fail, 1),
            (Primitive::Require, 1),
            (Primitive::Branch, 2),
            (Primitive::LoopRound, 1),
            (Primitive::Call, 4),
            (Primitive::ReadSlot, 5),
            (Primitive::Has, 4),
            (Primitive::Write, 6),
        ];
        Self {
            version: "ambyte-oracle-tariff/1".to_owned(),
            prices: prices.into_iter().collect(),
        }
    }

    /// This tariff with one primitive's price removed, to test what a plan needs priced.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn without(mut self, primitive: Primitive) -> Self {
        self.prices.remove(&primitive);
        self
    }

    /// The tariff version.
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    /// The price of a primitive; `None` if the table has no entry (the plan is not admissible).
    #[must_use]
    pub fn price(&self, primitive: Primitive) -> Option<u64> {
        self.prices.get(&primitive).copied()
    }
}
