//! This module owns the five-part observation (contract Table 2), occurrence identity (Table 7) and the observation digest.
//!
//! The observation digest is SHA-256 over a canonical byte encoding of the other four parts. It binds the
//! outcome, effects, reads and charge only: it does not identify which plan, invocation, basis or context
//! ran. Contextual evaluation evidence (this digest with plan, invocation, basis and pinned-context digests)
//! is an obligation at the host integration boundary, owned by Echo; this crate builds no receipt. The encoding writes one tag
//! byte per variant, every integer as 8 big-endian bytes except an `I8` value (one two's-complement byte) and a
//! `Bool` value (one byte, `00` or `01`), every string and sequence as an 8-byte big-endian
//! length followed by its items. Sequences are written in their canonical order, never in run order.
//!
//! That is encoding version 0, the first profile's. The typed-atom profile uses encoding version 1: the byte
//! `FF`, the version as 8 bytes, then the same layout with five more tags. A `Bytes` value is tag `06` and
//! its length-prefixed bytes; a typed address is tag `07` and its 96 bytes (warp, node, type); the `Bytes`
//! type is tag `04`; an atom dependency is tag `02` and an atom absence dependency tag `03`, each followed by
//! the 96 address bytes; the failure code `too_large` is tag `06`. No version-0 encoding contains `too_large`
//! or starts with `FF`, so the two versions never share a digest input. `Bytes` values are equal when their
//! bytes are equal and order as unsigned byte strings, a prefix first. Typed addresses are equal when all
//! three identities are equal and order by warp, node, then type (`crate::atom`). Read dependencies order by
//! kind (slot, absent, atom, atom absent) and then by key or address.

use std::cmp::Ordering;

use sha2::{Digest, Sha256};

use crate::atom::TypedAddress;
use crate::context::Capability;
use crate::ir::{IntTy, Site, Ty, Value};
use crate::ports::IntrinsicFailure;
use crate::profile::{Construct, Profile, UnknownVersions};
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
    /// A read of an absent slot, or of a typed address whose node holds no atom.
    Missing,
    /// A read of a slot holding another type, or of a node whose atom has another type than the address.
    WrongType,
    /// An intrinsic given operands of the wrong type.
    OperandType,
    /// A typed atom read of a stored atom of the right type that is longer than the declared maximum.
    /// Nothing is delivered. Only the typed-atom profile (encoding version 1) can contain it.
    TooLarge,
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
    /// The node at this typed address held an attachment when it was read as the address's type. This is
    /// recorded when the read succeeds and when it fails with `wrong_type` (an attachment that is not an
    /// atom, or an atom of another type) or `too_large`.
    Atom(TypedAddress),
    /// The node at this typed address held no atom: an absence dependency.
    AtomAbsent(TypedAddress),
}

impl ReadDep {
    /// The slot this dependency names; `None` for an atom dependency, which names no slot.
    #[must_use]
    pub fn slot(&self) -> Option<&str> {
        match self {
            ReadDep::Slot(key) | ReadDep::Absent(key) => Some(key),
            ReadDep::Atom(_) | ReadDep::AtomAbsent(_) => None,
        }
    }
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
    /// An argument lies outside the shape the plan was admitted with (effect profile): the admitted
    /// bound does not cover it.
    InputOutsideShape(String),
    /// The plan needs a capability the admitted grant lacks.
    CapabilityNotGranted(Capability),
    /// The basis handed to the evaluator is not the one the invocation names.
    BasisMismatch,
    /// The pinned tariff has no price for a primitive the plan uses.
    Unpriced(Primitive),
    /// The plan is malformed (an unbound name, a non-boolean condition).
    MalformedPlan(String),
    /// The context's semantic versions name no supported profile.
    UnknownVersions(UnknownVersions),
    /// The plan or an argument uses a construct the pinned profile does not have.
    NotInProfile(Construct),
    /// A basis adapter delivered a payload longer than the read's declared maximum: it broke its port
    /// contract. A stored value that is too long is the language failure `too_large`, not this.
    AdapterExceededBound {
        /// The site of the read.
        site: Site,
        /// The declared maximum, in bytes.
        max_bytes: u64,
    },
    /// A basis adapter delivered a slot value whose type is not its tag: it broke its port contract
    /// (ruling of 2026-12-05, ambyte-lang/ambyte#474). A consistent value of another type is the language
    /// failure `wrong_type`, not this.
    AdapterMistaggedSlot {
        /// The site of the read.
        site: Site,
    },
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
    /// The canonical bytes the digest is taken over, kept in test builds only so that tests can compare
    /// bytes with the specification's vectors, not only digests.
    #[cfg(test)]
    encoding: Vec<u8>,
}

impl Observation {
    /// Build a canonical observation: sorts the proposal by identity (keeping duplicates) and the reads, and
    /// encodes it under the profile's encoding version.
    pub(crate) fn new(
        profile: Profile,
        outcome: Outcome,
        mut proposal: Vec<Effect>,
        mut reads: Vec<ReadDep>,
        charge: u64,
    ) -> Self {
        proposal.sort_by(|a, b| a.id.cmp(&b.id));
        reads.sort();
        reads.dedup();
        let mut enc = Encoder(Vec::new());
        match profile {
            Profile::First => {}
            Profile::TypedAtoms => {
                enc.tag(0xFF);
                enc.u64(1);
            }
            Profile::Effects => {
                enc.tag(0xFF);
                enc.u64(2);
            }
        }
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
            #[cfg(test)]
            encoding: enc.0,
        }
    }

    /// The canonical encoding the digest is taken over (test builds only).
    #[cfg(test)]
    pub(crate) fn encoding(&self) -> &[u8] {
        &self.encoding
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
            Ty::Bytes => 4,
            Ty::Record => 5,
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
            Value::Bytes(bytes) => {
                self.tag(6);
                self.len(bytes.len());
                self.0.extend_from_slice(bytes);
            }
            Value::Address(address) => {
                self.tag(7);
                self.address(address);
            }
            Value::Record(fields) => {
                self.tag(8);
                self.len(fields.len());
                for (name, value) in fields {
                    self.str(name);
                    self.value(value);
                }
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
            FailureCode::TooLarge => self.tag(6),
        }
    }
    fn effect(&mut self, e: &Effect) {
        self.identity(&e.id);
        self.str(&e.target);
        self.ty(e.ty);
        self.value(&e.value);
    }
    fn address(&mut self, address: &TypedAddress) {
        self.0.extend_from_slice(&address.warp.0);
        self.0.extend_from_slice(&address.node.0);
        self.0.extend_from_slice(&address.ty.0);
    }
    fn read(&mut self, r: &ReadDep) {
        match r {
            ReadDep::Slot(k) => {
                self.tag(0);
                self.str(k);
            }
            ReadDep::Absent(k) => {
                self.tag(1);
                self.str(k);
            }
            ReadDep::Atom(a) => {
                self.tag(2);
                self.address(a);
            }
            ReadDep::AtomAbsent(a) => {
                self.tag(3);
                self.address(a);
            }
        }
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
