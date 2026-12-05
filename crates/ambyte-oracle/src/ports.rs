//! This module owns the two driven ports: `Basis` (bounded reads of one pinned snapshot) and `Intrinsics`.
//!
//! Traits do not enforce purity, and purity alone does not make two adapters agree. The conformance claim is
//! narrower: conforming adapters, given the same pinned inputs, produce the same canonical observation. Key
//! construction, traversal and charging stay in the core, so an adapter can only answer the primitive asked.

use crate::atom::TypedAddress;
use crate::ir::{ArithOp, CmpOp, IntTy, Ty, Value};

/// The identity of one exact basis (a commit parent). Exact-basis validity compares these (W1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BasisId(pub u64);

/// The answer to one bounded slot read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlotRead {
    /// The slot holds a typed value. The value must have the type of its tag: a read that receives a pair
    /// that disagrees is the violation `AdapterMistaggedSlot`. A presence check does not inspect the value.
    Present(Ty, Value),
    /// The slot is absent. The core records this as an absence dependency.
    Absent,
}

/// The answer to one bounded typed atom read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AtomRead {
    /// The warp has no atom at that node. The core records this as an absence dependency.
    Absent,
    /// The node holds an attachment that is not an atom.
    NotAtom,
    /// The node holds an atom of another type than the address asks for.
    OtherType,
    /// The node holds an atom of the asked type that is longer than the bound: the language failure
    /// `too_large`. Its bytes are not delivered.
    Exceeds,
    /// The atom's payload, no longer than the bound.
    Payload(Vec<u8>),
}

/// Bounded reads from one pinned snapshot. One call reads one slot or one atom; the core decides which.
pub trait Basis {
    /// The snapshot this basis pins.
    fn id(&self) -> BasisId;
    /// Read one slot by its fully rendered key.
    fn read_slot(&self, key: &str) -> SlotRead;
    /// Read the atom at one typed address, delivering at most `max_bytes` bytes of payload.
    ///
    /// An adapter checks in order: absent, not an atom, other type, longer than `max_bytes`. It must answer
    /// [`AtomRead::Exceeds`] without materialising a longer payload. The core checks the delivered length
    /// again: an adapter that delivers more is the violation `AdapterExceededBound`, never a read.
    fn read_atom(&self, address: &TypedAddress, max_bytes: u64) -> AtomRead;
    /// Scan the outgoing edges of the source a value names (effect profile): `None` when the source is
    /// absent, otherwise the delivered items in order. An adapter that holds no graph answers `None`.
    fn scan_edges(&self, source: &Value) -> Option<Vec<Value>> {
        let _ = source;
        None
    }
}

/// A precisely identified intrinsic operation. The core charges it; the adapter only computes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intrinsic {
    /// Checked arithmetic at a type.
    Arith(ArithOp, IntTy),
    /// Comparison of two values of one type.
    Cmp(CmpOp),
}

/// The declared failure an intrinsic may produce.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntrinsicFailure {
    /// Checked arithmetic overflowed its type.
    Overflow,
    /// The operands were not of the operation's type (a malformed plan).
    OperandType,
}

/// The intrinsic operations an evaluator may call.
pub trait Intrinsics {
    /// Apply an intrinsic to two operands.
    ///
    /// # Errors
    ///
    /// [`IntrinsicFailure`] for a declared failure such as overflow.
    fn apply(&self, op: Intrinsic, a: &Value, b: &Value) -> Result<Value, IntrinsicFailure>;
}
