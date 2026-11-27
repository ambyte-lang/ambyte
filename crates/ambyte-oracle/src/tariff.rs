//! This module owns the versioned tariff (contract C1, C2): one price per primitive, by static type only.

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
    /// A branch whose condition was available.
    Branch,
    /// One loop round.
    LoopRound,
    /// A call.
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
