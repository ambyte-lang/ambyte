//! This module owns the slot steps of the core: reads, absence checks and writes. The core renders each key,
//! asks the `Basis` port for one slot, and records the read dependency or the staged effect itself.

use super::{Core, InstId};
use crate::ir::{KeyPart, Op, Step, Value};
use crate::observation::{Effect, FailureCode, ReadDep, Violation};
use crate::ports::{Basis, Intrinsics, SlotRead};

impl<B: Basis, I: Intrinsics> Core<'_, '_, B, I> {
    /// Reads, absence checks and writes: the core renders the key and records the dependency or effect.
    pub(super) fn slot_op(
        &mut self,
        i: InstId,
        step: &Step,
        args: &[Value],
    ) -> Result<Result<Value, FailureCode>, Violation> {
        let malformed = || Violation::MalformedPlan(format!("operands at site {}", step.site.0));
        Ok(match &step.op {
            Op::Read(key, ty) => {
                let k = slot(step, key, args)?;
                match self.basis.read_slot(&k) {
                    SlotRead::Absent => {
                        self.reads.push(ReadDep::Absent(k));
                        Err(FailureCode::Missing)
                    }
                    SlotRead::Present(t, v) => {
                        // The adapter's pair must agree before the tag is trusted (#474).
                        if v.ty() != Some(t) {
                            return Err(Violation::AdapterMistaggedSlot { site: step.site });
                        }
                        self.reads.push(ReadDep::Slot(k));
                        if t == *ty {
                            Ok(v)
                        } else {
                            Err(FailureCode::WrongType)
                        }
                    }
                }
            }
            Op::Has(key) => {
                let k = slot(step, key, args)?;
                let present = matches!(self.basis.read_slot(&k), SlotRead::Present(..));
                self.reads.push(if present {
                    ReadDep::Slot(k)
                } else {
                    ReadDep::Absent(k)
                });
                Ok(Value::Bool(present))
            }
            Op::Write { key, ty, .. } => {
                let refs = key.iter().filter(|p| matches!(p, KeyPart::Ref(_))).count();
                let value = args.get(refs).ok_or_else(malformed)?.clone();
                if value.ty() != Some(*ty) {
                    return Err(malformed());
                }
                let target = slot(step, key, args)?;
                let id = self
                    .insts
                    .get(i)
                    .map(|x| x.id.clone())
                    .ok_or_else(malformed)?;
                self.proposal.push(Effect {
                    id,
                    target,
                    ty: *ty,
                    value,
                });
                // E-Write: a write is an effect, not data; its binding is `()` (owner ruling 2026-11-29).
                Ok(Value::Unit)
            }
            _ => return Err(malformed()),
        })
    }
}

/// Render a step's key to a slot. A non-scalar fragment or a non-canonical spelling is a violation
/// (Sections 2.8 and 3.4), whether the text came from a literal, an argument or a value read from the basis.
fn slot(step: &Step, key: &[KeyPart], args: &[Value]) -> Result<String, Violation> {
    let rendered = crate::ir::render_key(key, args).ok_or_else(|| {
        Violation::MalformedPlan(format!("key part at site {} is not a scalar", step.site.0))
    })?;
    if crate::ir::canonical_slot(&rendered) {
        Ok(rendered)
    } else {
        Err(Violation::MalformedPlan(format!(
            "key at site {} is not a canonical slot",
            step.site.0
        )))
    }
}
