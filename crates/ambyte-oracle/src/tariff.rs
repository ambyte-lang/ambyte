//! This module owns the versioned tariffs (contract C1, C2). Tariff 1 gives one price per charged event, by
//! static type only. The published `ambyte-tariff/2` (`docs/design/ambyte-tariff-2-decision.md`) carries
//! those twelve prices and prices a typed atom read by the payload bytes it delivers: `5 + n`.
//!
//! Charged events (ruling #9, 2026-11-27): every executed primitive step, including one that ends in failure;
//! one branch-selection event per branch whose condition was available; one event per executed loop round;
//! one call-overhead event per call, separate from the callee body. Inactive arms and blocked dependents
//! incur nothing. The static bound counts the same events at their admitted maximum multiplicities.

use std::collections::BTreeMap;

use crate::ir::{IntTy, Value};

/// A priced primitive. The vocabulary is fixed (C2). A price depends only on the primitive, the static facts
/// of its site and the logical measures the tariff names (C1): `ambyte-oracle-tariff/1` names none, and
/// `ambyte-tariff/2` names one, the payload bytes a typed atom read delivers.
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
    /// A record literal (effect profile; priced only by `ambyte-tariff/3`).
    Record,
    /// A field projection (effect profile).
    Project,
    /// A list length (effect profile).
    ListLen,
    /// A list index (effect profile).
    ListAt,
    /// An edge scan (effect profile).
    ScanEdges,
}

/// How a tariff prices one typed atom read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtomReadPrice {
    /// One price for every attempt, whatever it delivers.
    Flat(u64),
    /// The adopted pricing basis (W9 read pricing decision): a lookup fee plus a price per payload byte.
    LookupAndPayload(ReadCoefficients),
}

/// The coefficients of the adopted read pricing basis: `a`, the lookup fee of every attempt, and `b`, the
/// price of each payload byte a read delivers. Both are positive.
///
/// `ambyte-tariff/2` uses `a = 5` and `b = 1`. Any other pair is a parameter of the test-only draft, used
/// by discriminating tests that are labelled as not the published tariff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadCoefficients {
    lookup: u64,
    per_byte: u64,
}

/// Coefficients the pricing basis does not allow: the lookup fee and the byte price must both be positive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZeroCoefficient;

impl ReadCoefficients {
    /// Coefficients `a = lookup` and `b = per_byte`.
    ///
    /// # Errors
    ///
    /// [`ZeroCoefficient`] if either is zero.
    pub fn new(lookup: u64, per_byte: u64) -> Result<Self, ZeroCoefficient> {
        if lookup == 0 || per_byte == 0 {
            return Err(ZeroCoefficient);
        }
        Ok(Self { lookup, per_byte })
    }

    /// `a + b * bytes`, checked.
    pub(crate) fn price(self, bytes: u64) -> Result<u64, AtomPriceError> {
        self.per_byte
            .checked_mul(bytes)
            .and_then(|payload| self.lookup.checked_add(payload))
            .ok_or(AtomPriceError::Overflow)
    }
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
    touched: Option<ReadCoefficients>,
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
            touched: None,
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

    /// The published tariff `ambyte-tariff/2` (Table 1 of `docs/design/ambyte-tariff-2-decision.md`): the
    /// twelve prices of `ambyte-oracle-tariff/1` unchanged, and a typed atom read that costs `5 + n` for `n`
    /// payload bytes delivered, 5 for an attempt that delivers nothing, nothing when inactive, with the
    /// bound `5 + M` for declared maximum `M`.
    #[must_use]
    pub fn ambyte_v2() -> Self {
        Self {
            version: "ambyte-tariff/2".to_owned(),
            atom_read: Some(AtomReadPrice::LookupAndPayload(ReadCoefficients {
                lookup: 5,
                per_byte: 1,
            })),
            ..Self::oracle_v1()
        }
    }

    /// The published tariff `ambyte-tariff/3` (`docs/design/ambyte-tariff-3-decision.md`): every charged
    /// event costs `a + b*t` for the `t` logical bytes it touches, with `a = 5` and `b = 1`. It has no
    /// per-primitive table: [`Tariff::price`] returns `None` for every primitive, and callers price events
    /// through [`Tariff::touched`]. A typed atom read is `5 + n`, as under `ambyte-tariff/2`.
    #[must_use]
    pub fn ambyte_v3() -> Self {
        let coefficients = ReadCoefficients {
            lookup: 5,
            per_byte: 1,
        };
        Self {
            version: "ambyte-tariff/3".to_owned(),
            prices: BTreeMap::new(),
            atom_read: Some(AtomReadPrice::LookupAndPayload(coefficients)),
            touched: Some(coefficients),
        }
    }

    /// The coefficients of a tariff that prices every event by the logical bytes it touches
    /// (`ambyte-tariff/3`); `None` for a table tariff.
    #[must_use]
    pub fn touched(&self) -> Option<ReadCoefficients> {
        self.touched
    }

    /// NOT the published tariff: the structure of `ambyte-tariff/2` under the caller's coefficients, for
    /// discriminating tests only. The coefficients appear in the version text.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn draft_v2(read: ReadCoefficients) -> Self {
        Self {
            version: format!(
                "ambyte-oracle-tariff/2-draft(a={},b={})",
                read.lookup, read.per_byte
            ),
            atom_read: Some(AtomReadPrice::LookupAndPayload(read)),
            ..Self::oracle_v1()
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
    /// and `None` for an attempt that delivered no payload (missing, not an atom, wrong type or too large).
    ///
    /// # Errors
    ///
    /// [`AtomPriceError`] if the tariff does not price typed atom reads or the charge overflows.
    pub fn atom_read_charge(&self, delivered: Option<u64>) -> Result<u64, AtomPriceError> {
        match self.atom_read.ok_or(AtomPriceError::Unpriced)? {
            AtomReadPrice::Flat(price) => Ok(price),
            AtomReadPrice::LookupAndPayload(read) => read.price(delivered.unwrap_or(0)),
        }
    }

    /// The most one typed atom read with declared maximum `max_bytes` can be charged.
    ///
    /// # Errors
    ///
    /// [`AtomPriceError`] if the tariff does not price typed atom reads or the bound overflows.
    pub fn atom_read_bound(&self, max_bytes: u64) -> Result<u64, AtomPriceError> {
        match self.atom_read.ok_or(AtomPriceError::Unpriced)? {
            AtomReadPrice::Flat(price) => Ok(price),
            AtomReadPrice::LookupAndPayload(read) => read.price(max_bytes),
        }
    }
}

/// The logical size of a value in bytes (Table 1 of `docs/design/ambyte-tariff-3-decision.md`): Unit 0, Bool
/// 1, an integer its width, bytes and text their length, a typed address 32 (a fixed identifier), a list the
/// sum of its elements. Encodings and framing never count.
#[must_use]
pub fn logical_size(value: &Value) -> u64 {
    let len = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
    match value {
        Value::Unit => 0,
        Value::Bool(_) | Value::I8(_) => 1,
        Value::U64(_) => 8,
        Value::Str(s) => len(s.len()),
        Value::Bytes(b) => len(b.len()),
        Value::Address(_) => 32,
        Value::List(items) => items.iter().map(logical_size).fold(0, u64::saturating_add),
        Value::Record(fields) => fields
            .values()
            .map(logical_size)
            .fold(0, u64::saturating_add),
    }
}

/// The logical size of a value of integer type `ty`.
#[must_use]
pub fn int_size(ty: IntTy) -> u64 {
    match ty {
        IntTy::I8 => 1,
        IntTy::U64 => 8,
    }
}
