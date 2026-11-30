//! This module owns the typed-atom steps of the core. For a typed atom read the core takes the address from
//! the plan's own binding, asks the `Basis` port for that one atom under the declared maximum, charges the
//! read from the pinned tariff by what was delivered, and records the dependency itself. It also refuses to
//! order `Bytes` or addresses, which the typed-atom profile does not define for comparisons.

use super::Core;
use crate::atom::{NodeId, TypedAddress};
use crate::fault::{self, Fault};
use crate::ir::{CmpOp, Op, Step, Value};
use crate::observation::{FailureCode, ReadDep, Violation};
use crate::ports::{AtomRead, Basis, Intrinsics};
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

    /// Refuse an ordering comparison of `Bytes` or typed addresses; every other comparison passes through.
    pub(super) fn ordered(
        &self,
        op: CmpOp,
        step: &Step,
        args: &[Value],
    ) -> Result<&Self, Violation> {
        let unordered = |v: &Value| matches!(v, Value::Bytes(_) | Value::Address(_));
        if matches!(op, CmpOp::Lt | CmpOp::Le) && args.iter().any(unordered) {
            return Err(Violation::MalformedPlan(format!(
                "comparison at site {} orders Bytes or addresses, which this profile does not define",
                step.site.0
            )));
        }
        Ok(self)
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
