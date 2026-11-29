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
                let k = crate::ir::render_key(key, args);
                match self.basis.read_slot(&k) {
                    SlotRead::Absent => {
                        self.reads.push(ReadDep::Absent(k));
                        Err(FailureCode::Missing)
                    }
                    SlotRead::Present(t, v) => {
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
                let k = crate::ir::render_key(key, args);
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
                let id = self
                    .insts
                    .get(i)
                    .map(|x| x.id.clone())
                    .ok_or_else(malformed)?;
                self.proposal.push(Effect {
                    id,
                    target: crate::ir::render_key(key, args),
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
