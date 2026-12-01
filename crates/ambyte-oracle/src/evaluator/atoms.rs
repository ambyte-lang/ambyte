//! This module owns the typed-atom steps of the core. For a typed atom read the core takes the address from
//! the plan's own binding, asks the `Basis` port for that one atom under the declared maximum, charges the
//! read from the pinned tariff by what was delivered, and records the dependency itself. It also decides
//! which comparisons the typed-atom profile defines (rule P2).

use super::Core;
use crate::atom::{NodeId, TypedAddress};
use crate::fault::{self, Fault};
use crate::ir::{CmpOp, Op, Step, Value};
use crate::observation::{FailureCode, ReadDep, Violation};
use crate::ports::{AtomRead, Basis, Intrinsics};
use crate::profile::Profile;
use crate::tariff::{AtomPriceError, Primitive};

impl<B: Basis, I: Intrinsics> Core<'_, '_, B, I> {
    /// One typed atom read: the value or the language failure, after charging and recording the dependency.
    ///
    /// A read that delivers nothing is a language failure charged the lookup fee, checked in order: missing,
    /// not an atom (`wrong_type`), wrong type, too large (a stored value of the right type longer than the
    /// declared maximum). An adapter that delivers a payload longer than the maximum has broken its port
    /// contract: that is the violation `AdapterExceededBound`, reported alone.
    pub(super) fn atom_read(
        &mut self,
        step: &Step,
        args: &[Value],
    ) -> Result<Result<Value, FailureCode>, Violation> {
        let site = step.site;
        let (Op::ReadAtom { max_bytes, .. }, Some(Value::Address(address))) =
            (&step.op, args.first())
        else {
            return Err(Violation::MalformedPlan(format!(
                "operand of the atom read at site {} is not a typed address",
                site.0
            )));
        };
        let address = &read_address(*address);
        let exceeds = Violation::AdapterExceededBound {
            site,
            max_bytes: *max_bytes,
        };
        let (delivered, dependency, result) = match self.basis.read_atom(address, *max_bytes) {
            AtomRead::Absent if fault::active(Fault::AtomMissingAsWrongType) => (
                None,
                ReadDep::AtomAbsent(*address),
                Err(FailureCode::WrongType),
            ),
            AtomRead::Absent => (
                None,
                ReadDep::AtomAbsent(*address),
                Err(FailureCode::Missing),
            ),
            AtomRead::NotAtom | AtomRead::OtherType => {
                (None, ReadDep::Atom(*address), Err(FailureCode::WrongType))
            }
            AtomRead::Exceeds => (None, ReadDep::Atom(*address), Err(FailureCode::TooLarge)),
            AtomRead::Payload(payload) => {
                // The adapter is not trusted to have applied the bound: a longer payload is never a value.
                let length = match u64::try_from(payload.len()) {
                    Ok(length) if length <= *max_bytes => length,
                    _ => return Err(exceeds),
                };
                (
                    Some(length),
                    ReadDep::Atom(*address),
                    Ok(Value::Bytes(payload)),
                )
            }
        };
        let priced = if fault::active(Fault::AtomChargeDeclaredMax) {
            delivered.map(|_| *max_bytes)
        } else {
            delivered
        };
        let cost = self.tariff.atom_read_charge(priced).map_err(|e| match e {
            AtomPriceError::Unpriced => Violation::Unpriced(Primitive::ReadAtom),
            AtomPriceError::Overflow => Violation::ChargeOverflow,
        })?;
        self.charge = self
            .charge
            .checked_add(cost)
            .ok_or(Violation::ChargeOverflow)?;
        self.reads.push(dependency);
        Ok(result)
    }
}

/// The address a read uses: the operand, or under fault `AtomWrongAddress` its neighbouring node.
fn read_address(address: TypedAddress) -> TypedAddress {
    if !fault::active(Fault::AtomWrongAddress) {
        return address;
    }
    let mut node = address.node.0;
    if let Some(last) = node.last_mut() {
        *last ^= 1;
    }
    TypedAddress {
        node: NodeId(node),
        ..address
    }
}

impl<B: Basis, I: Intrinsics> Core<'_, '_, B, I> {
    /// Under the first profile, refuse an ordering comparison of `Bytes` or typed addresses as a violation,
    /// as the core always has. A first-profile plan meets such a value only through a mistagged slot.
    /// Under the typed-atom profile rule P2 decides instead, in `execute`.
    pub(super) fn first_profile_ordering(
        &self,
        op: CmpOp,
        step: &Step,
        args: &[Value],
    ) -> Result<&Self, Violation> {
        let unordered = |v: &Value| matches!(v, Value::Bytes(_) | Value::Address(_));
        let ordering = matches!(op, CmpOp::Lt | CmpOp::Le);
        if self.profile == Profile::First && ordering && args.iter().any(unordered) {
            return Err(Violation::MalformedPlan(format!(
                "comparison at site {} orders Bytes or addresses, which this profile does not define",
                step.site.0
            )));
        }
        Ok(self)
    }
}

/// Whether a comparison is outside rule P2: an ordering comparison with a `Bytes` operand, or any comparison
/// with a typed-address operand. Such a comparison that reaches firing is the language failure
/// `operand_type`, as E-Cmp gives for operands it does not compare.
pub(super) fn unsupported_comparison(op: CmpOp, args: &[Value]) -> bool {
    let ordering = matches!(op, CmpOp::Lt | CmpOp::Le);
    args.iter().any(|v| match v {
        Value::Address(_) => true,
        Value::Bytes(_) => ordering,
        _ => false,
    })
}
