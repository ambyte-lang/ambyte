//! This module owns the five-part observation (contract Table 2), occurrence identity (Table 7) and the observation digest.
//!
//! The observation digest is SHA-256 over a canonical byte encoding of the other four parts. It binds the
//! outcome, effects, reads and charge only: it does not identify which plan, invocation, basis or context
//! ran. Contextual evaluation evidence (this digest with plan, invocation, basis and pinned-context digests)
//! is an obligation at the host integration boundary, owned by Echo; this crate builds no receipt. The encoding writes one tag
//! byte per variant, every integer as 8 big-endian bytes, every string and sequence as an 8-byte big-endian
//! length followed by its items. Sequences are written in their canonical order, never in run order.

use std::cmp::Ordering;

use sha2::{Digest, Sha256};

use crate::context::Capability;
use crate::ir::{IntTy, Site, Ty, Value};
use crate::ports::IntrinsicFailure;
use crate::tariff::Primitive;

/// The identity of a step occurrence: call path, site and iteration coordinates.
///
/// Order (F2): the position vector (call sites, then the site) lexicographically, then the iteration vector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    /// The call sites from the operation body to this occurrence.
    pub path: Vec<Site>,
    /// The source site.
    pub site: Site,
    /// The index of each enclosing loop round.
    pub iters: Vec<u32>,
}

impl Ord for Identity {
    fn cmp(&self, other: &Self) -> Ordering {
        let pos = |i: &Self| {
            i.path
                .iter()
                .copied()
                .chain(std::iter::once(i.site))
                .collect::<Vec<_>>()
        };
        pos(self)
            .cmp(&pos(other))
            .then_with(|| self.iters.cmp(&other.iters))
    }
}

impl PartialOrd for Identity {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// What a failure occurrence reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FailureCode {
    /// A `fail(code)` step.
    Declared(String),
    /// A guard that did not pass.
    Require,
    /// Checked arithmetic overflow.
    Overflow,
    /// A read of an absent slot.
    Missing,
    /// A read of a slot holding another type.
    WrongType,
    /// An intrinsic given operands of the wrong type.
    OperandType,
}

impl From<IntrinsicFailure> for FailureCode {
    fn from(f: IntrinsicFailure) -> Self {
        match f {
            IntrinsicFailure::Overflow => FailureCode::Overflow,
            IntrinsicFailure::OperandType => FailureCode::OperandType,
        }
    }
}

/// One failure occurrence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Occurrence {
    /// Its identity, which orders occurrences.
    pub id: Identity,
    /// What failed.
    pub code: FailureCode,
}

/// One staged effect occurrence. Two effects on one target are both kept; settlement refuses them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Effect {
    /// The stable semantic identity of the write step occurrence.
    pub id: Identity,
    /// The target slot.
    pub target: String,
    /// The declared type.
    pub ty: Ty,
    /// The written value.
    pub value: Value,
}

/// One semantic read dependency.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReadDep {
    /// The slot was present when read.
    Slot(String),
    /// The slot was absent: an absence dependency.
    Absent(String),
}

/// An invariant violation (F5): reported alone, never merged into the failure set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Violation {
    /// The charge exceeded the admitted static bound.
    ChargeExceedsBound {
        /// The charge reached.
        charge: u64,
        /// The admitted bound.
        bound: u64,
    },
    /// The charge overflowed `u64`.
    ChargeOverflow,
    /// The plan needs a capability the admitted grant lacks.
    CapabilityNotGranted(Capability),
    /// The basis handed to the evaluator is not the one the invocation names.
    BasisMismatch,
    /// The pinned tariff has no price for a primitive the plan uses.
    Unpriced(Primitive),
    /// The plan is malformed (an unbound name, a non-boolean condition).
    MalformedPlan(String),
}

/// The outcome: a value, the ordered failure occurrences, or an invariant violation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// No active step failed (F1).
    Value(Value),
    /// Every failure occurrence among active steps, in identity order (F2); the first is primary (F3).
    Failures(Vec<Occurrence>),
    /// An invariant violation (F5).
    Violation(Violation),
}

/// The observation of one evaluation, as owned data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    outcome: Outcome,
    proposal: Vec<Effect>,
    reads: Vec<ReadDep>,
    charge: u64,
    digest: [u8; 32],
}

impl Observation {
    /// Build a canonical observation: sorts the proposal by identity (keeping duplicates) and the reads.
    pub(crate) fn new(
        outcome: Outcome,
        mut proposal: Vec<Effect>,
        mut reads: Vec<ReadDep>,
        charge: u64,
    ) -> Self {
        proposal.sort_by(|a, b| a.id.cmp(&b.id));
        reads.sort();
        reads.dedup();
        let mut enc = Encoder(Vec::new());
        enc.outcome(&outcome);
        enc.seq(&proposal, Encoder::effect);
        enc.seq(&reads, Encoder::read);
        enc.u64(charge);
        let digest = Sha256::digest(&enc.0).into();
        Self {
            outcome,
            proposal,
            reads,
            charge,
            digest,
        }
    }

    /// The outcome.
    #[must_use]
    pub fn outcome(&self) -> &Outcome {
        &self.outcome
    }

    /// Every staged effect occurrence in canonical identity order, duplicates preserved.
    #[must_use]
    pub fn proposal(&self) -> &[Effect] {
        &self.proposal
    }

    /// The semantic read dependencies, sorted and deduplicated.
    #[must_use]
    pub fn reads(&self) -> &[ReadDep] {
        &self.reads
    }

    /// The semantic charge.
    #[must_use]
    pub fn charge(&self) -> u64 {
        self.charge
    }

    /// The observation digest over the canonical encoding of the other four parts (not contextual evidence).
    #[must_use]
    pub fn observation_digest(&self) -> [u8; 32] {
        self.digest
    }
}

struct Encoder(Vec<u8>);

impl Encoder {
    fn tag(&mut self, t: u8) {
        self.0.push(t);
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }
    fn len(&mut self, n: usize) {
        // A usize always fits in u64 on supported targets; saturate rather than truncate otherwise.
        self.u64(u64::try_from(n).unwrap_or(u64::MAX));
    }
    fn str(&mut self, s: &str) {
        self.len(s.len());
        self.0.extend_from_slice(s.as_bytes());
    }
    fn seq<T>(&mut self, items: &[T], f: fn(&mut Self, &T)) {
        self.len(items.len());
        for item in items {
            f(self, item);
        }
    }
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "matches the `seq` item callback shape"
    )]
    fn site(&mut self, s: &Site) {
        self.u64(u64::from(s.0));
    }
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "matches the `seq` item callback shape"
    )]
    fn iteration(&mut self, i: &u32) {
        self.u64(u64::from(*i));
    }
    fn identity(&mut self, id: &Identity) {
        self.seq(&id.path, Self::site);
        self.site(&id.site);
        self.seq(&id.iters, Self::iteration);
    }
    fn ty(&mut self, ty: Ty) {
        self.tag(match ty {
            Ty::Int(IntTy::I8) => 0,
            Ty::Int(IntTy::U64) => 1,
            Ty::Bool => 2,
            Ty::Str => 3,
        });
    }
    fn value(&mut self, v: &Value) {
        match v {
            Value::Unit => self.tag(0),
            Value::I8(x) => {
                self.tag(1);
                self.0.extend_from_slice(&x.to_be_bytes());
            }
            Value::U64(x) => {
                self.tag(2);
                self.u64(*x);
            }
            Value::Bool(b) => {
                self.tag(3);
                self.tag(u8::from(*b));
            }
            Value::Str(s) => {
                self.tag(4);
                self.str(s);
            }
            Value::List(xs) => {
                self.tag(5);
                self.seq(xs, Self::value);
            }
        }
    }
    fn occurrence(&mut self, o: &Occurrence) {
        self.identity(&o.id);
        match &o.code {
            FailureCode::Declared(c) => {
                self.tag(0);
                self.str(c);
            }
            FailureCode::Require => self.tag(1),
            FailureCode::Overflow => self.tag(2),
            FailureCode::Missing => self.tag(3),
            FailureCode::WrongType => self.tag(4),
            FailureCode::OperandType => self.tag(5),
        }
    }
    fn effect(&mut self, e: &Effect) {
        self.identity(&e.id);
        self.str(&e.target);
        self.ty(e.ty);
        self.value(&e.value);
    }
    fn read(&mut self, r: &ReadDep) {
        let (t, k) = match r {
            ReadDep::Slot(k) => (0, k),
            ReadDep::Absent(k) => (1, k),
        };
        self.tag(t);
        self.str(k);
    }
    fn outcome(&mut self, o: &Outcome) {
        match o {
            Outcome::Value(v) => {
                self.tag(0);
                self.value(v);
            }
            Outcome::Failures(fs) => {
                self.tag(1);
                self.seq(fs, Self::occurrence);
            }
            Outcome::Violation(v) => {
                self.tag(2);
                // Violations are rare and diagnostic; their Debug form is stable within this crate version.
                self.str(&format!("{v:?}"));
            }
        }
    }
}
