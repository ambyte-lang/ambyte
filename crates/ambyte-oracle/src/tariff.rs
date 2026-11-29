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
    /// A typed atom read (typed-atom profile). Its price is an [`AtomReadPrice`], never a table entry.
    ReadAtom,
}

/// How a tariff prices one typed atom read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtomReadPrice {
    /// One price for every attempt, whatever it delivers.
    Flat(u64),
}

/// Why a typed atom read has no charge or bound under a tariff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtomPriceError {
    /// The tariff does not price typed atom reads.
    Unpriced,
    /// The price does not fit a `u64`.
    Overflow,
}

/// A versioned price table. Immutable once built; adapters never choose prices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tariff {
    version: String,
    prices: BTreeMap<Primitive, u64>,
    atom_read: Option<AtomReadPrice>,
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
            atom_read: None,
        }
    }

    /// A comparison reading of tariff 1, not tariff 1: its table, with a typed atom read priced as one
    /// `read.slot` event (5), whatever the read delivers.
    ///
    /// `ambyte-oracle-tariff/1` has no typed atom read, so a plan with one is not admissible under it. This
    /// value exists so that such a plan can be costed under the flat price the first tariff gives a read.
    #[must_use]
    pub fn oracle_v1_pricing_atom_reads_as_slot_reads() -> Self {
        let base = Self::oracle_v1();
        let flat = base.price(Primitive::ReadSlot).map(AtomReadPrice::Flat);
        Self {
            version: "ambyte-oracle-tariff/1+atom-read-as-read.slot".to_owned(),
            atom_read: flat,
            ..base
        }
    }

    /// This tariff with one primitive's price removed, to test what a plan needs priced.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn without(mut self, primitive: Primitive) -> Self {
        self.prices.remove(&primitive);
        if primitive == Primitive::ReadAtom {
            self.atom_read = None;
        }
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

    /// How this tariff prices a typed atom read; `None` if it does not.
    #[must_use]
    pub fn atom_read(&self) -> Option<AtomReadPrice> {
        self.atom_read
    }

    /// The charge of one typed atom read attempt. `delivered` is the payload length of a successful read,
    /// and `None` for an attempt that delivered no payload (a missing or wrongly typed atom).
    ///
    /// # Errors
    ///
    /// [`AtomPriceError`] if the tariff does not price typed atom reads or the charge overflows.
    pub fn atom_read_charge(&self, delivered: Option<u64>) -> Result<u64, AtomPriceError> {
        let _ = delivered;
        match self.atom_read.ok_or(AtomPriceError::Unpriced)? {
            AtomReadPrice::Flat(price) => Ok(price),
        }
    }

    /// The most one typed atom read with declared maximum `max_bytes` can be charged.
    ///
    /// # Errors
    ///
    /// [`AtomPriceError`] if the tariff does not price typed atom reads or the bound overflows.
    pub fn atom_read_bound(&self, max_bytes: u64) -> Result<u64, AtomPriceError> {
        let _ = max_bytes;
        match self.atom_read.ok_or(AtomPriceError::Unpriced)? {
            AtomReadPrice::Flat(price) => Ok(price),
        }
    }
}
