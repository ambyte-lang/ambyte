//! This module owns the two driven ports: `Basis` (bounded reads of one pinned snapshot) and `Intrinsics`.
//!
//! Traits do not enforce purity, and purity alone does not make two adapters agree. The conformance claim is
//! narrower: conforming adapters, given the same pinned inputs, produce the same canonical observation. Key
//! construction, traversal and charging stay in the core, so an adapter can only answer the primitive asked.

use crate::ir::{ArithOp, CmpOp, IntTy, Ty, Value};

/// The identity of one exact basis (a commit parent). Exact-basis validity compares these (W1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BasisId(pub u64);

/// The answer to one bounded slot read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlotRead {
    /// The slot holds a typed value.
    Present(Ty, Value),
    /// The slot is absent. The core records this as an absence dependency.
    Absent,
}

/// Bounded reads from one pinned snapshot. One call reads one slot; the core decides which.
pub trait Basis {
    /// The snapshot this basis pins.
    fn id(&self) -> BasisId;
    /// Read one slot by its fully rendered key.
    fn read_slot(&self, key: &str) -> SlotRead;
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
