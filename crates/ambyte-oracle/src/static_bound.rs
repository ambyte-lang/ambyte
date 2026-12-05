//! This module owns the structural static bound on charge (C4) and on failure occurrences (F4).

use std::collections::{BTreeMap, BTreeSet};

use crate::context::Capability;
use crate::ir::{Op, Program, Region, Step};
use crate::tariff::{AtomPriceError, Primitive, Tariff};

mod touched;

/// A static bound: the most charge and the most failure occurrences any basis and invocation can give.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bound {
    /// Upper bound on the semantic charge.
    pub charge: u64,
    /// Upper bound on the number of failure occurrences.
    pub failures: u64,
}

/// Why a bound could not be computed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoundError {
    /// The tariff has no price for a primitive the plan uses.
    Unpriced(Primitive),
    /// The bound overflowed `u64`.
    Overflow,
    /// Under `ambyte-tariff/3`, the named binding has no static maximum size (a parameter, or text read
    /// from a slot), so the events that touch it have no bound.
    Unsized(String),
}

/// The primitive a non-structured step, a branch, a loop round or a call is priced as.
pub(crate) fn primitive(op: &Op) -> Primitive {
    match op {
        Op::Const(_) => Primitive::Const,
        Op::Arith(_, ty, _, _) => Primitive::Arith(*ty),
        Op::Cmp(..) => Primitive::Cmp,
        Op::Fail(_) => Primitive::Fail,
        Op::Require(_) => Primitive::Require,
        Op::If(..) => Primitive::Branch,
        Op::Loop { .. } => Primitive::LoopRound,
        Op::Call(..) => Primitive::Call,
        Op::Read(..) => Primitive::ReadSlot,
        Op::Has(_) => Primitive::Has,
        Op::ReadAtom { .. } => Primitive::ReadAtom,
        Op::Write { .. } => Primitive::Write,
        Op::RecordLit(_) => Primitive::Record,
        Op::Project(..) => Primitive::Project,
        Op::ListLen(_) => Primitive::ListLen,
        Op::ListAt(..) => Primitive::ListAt,
        Op::ScanEdges { .. } => Primitive::ScanEdges,
    }
}

/// The bound of a plan under a tariff (strict evaluation: every step of a region counts).
///
/// # Errors
///
/// [`BoundError`] if a primitive is unpriced or the sum overflows.
pub fn program_bound(plan: &Program, tariff: &Tariff) -> Result<Bound, BoundError> {
    program_bound_with_inputs(plan, tariff, &BTreeMap::new())
}

/// [`program_bound`] with the maximum logical size of each invocation parameter, which
/// `ambyte-tariff/3` needs for any event that touches a parameter (table tariffs ignore it).
///
/// # Errors
///
/// [`BoundError`] if a primitive is unpriced, a touched value has no static size, or the sum overflows.
pub fn program_bound_with_inputs(
    plan: &Program,
    tariff: &Tariff,
    inputs: &BTreeMap<String, crate::ir::Shape>,
) -> Result<Bound, BoundError> {
    match tariff.touched() {
        Some(price) => touched::region(&plan.body, inputs, price).map(|(b, _)| b),
        None => region_bound(&plan.body, tariff),
    }
}

fn region_bound(region: &Region, tariff: &Tariff) -> Result<Bound, BoundError> {
    region.steps.iter().try_fold(
        Bound {
            charge: 0,
            failures: 0,
        },
        |acc, step| {
            let b = step_bound(step, tariff)?;
            Ok(Bound {
                charge: acc
                    .charge
                    .checked_add(b.charge)
                    .ok_or(BoundError::Overflow)?,
                failures: acc
                    .failures
                    .checked_add(b.failures)
                    .ok_or(BoundError::Overflow)?,
            })
        },
    )
}

fn step_bound(step: &Step, tariff: &Tariff) -> Result<Bound, BoundError> {
    // A loop of zero rounds has no round entry: it bounds nothing and needs no round price.
    if let Op::Loop { rounds: 0, .. } = &step.op {
        return Ok(Bound {
            charge: 0,
            failures: 0,
        });
    }
    // A typed atom read is bounded at its declared maximum, not by a table entry. It can fail.
    if let Op::ReadAtom { max_bytes, .. } = &step.op {
        let charge = tariff.atom_read_bound(*max_bytes).map_err(|e| match e {
            AtomPriceError::Unpriced => BoundError::Unpriced(Primitive::ReadAtom),
            AtomPriceError::Overflow => BoundError::Overflow,
        })?;
        return Ok(Bound {
            charge,
            failures: 1,
        });
    }
    let kind = primitive(&step.op);
    let price = tariff.price(kind).ok_or(BoundError::Unpriced(kind))?;
    let add = |a: u64, b: u64| a.checked_add(b).ok_or(BoundError::Overflow);
    match &step.op {
        Op::If(_, then, orelse) => {
            let (t, e) = (region_bound(then, tariff)?, region_bound(orelse, tariff)?);
            Ok(Bound {
                charge: add(price, t.charge.max(e.charge))?,
                failures: t.failures.max(e.failures),
            })
        }
        Op::Loop { rounds, body, .. } => {
            let b = region_bound(body, tariff)?;
            let per_round = add(price, b.charge)?;
            let mul = |a: u64| {
                a.checked_mul(u64::from(*rounds))
                    .ok_or(BoundError::Overflow)
            };
            Ok(Bound {
                charge: mul(per_round)?,
                failures: mul(b.failures)?,
            })
        }
        Op::Call(function, _) => {
            let b = region_bound(&function.body, tariff)?;
            Ok(Bound {
                charge: add(price, b.charge)?,
                failures: b.failures,
            })
        }
        // A comparison can fail with `operand_type`: parameters and slots are typed only at run time.
        Op::Arith(..)
        | Op::Cmp(..)
        | Op::Fail(_)
        | Op::Require(_)
        | Op::Read(..)
        | Op::ReadAtom { .. }
        // Only `ambyte-tariff/3` prices these, so a table tariff refuses them above as unpriced.
        | Op::ListAt(..)
        | Op::ScanEdges { .. } => Ok(Bound {
            charge: price,
            failures: 1,
        }),
        Op::Const(_)
        | Op::Has(_)
        | Op::Write { .. }
        | Op::RecordLit(_)
        | Op::Project(..)
        | Op::ListLen(_) => Ok(Bound {
            charge: price,
            failures: 0,
        }),
    }
}

/// The capabilities a plan needs.
pub(crate) fn needed_capabilities(plan: &Program) -> BTreeSet<Capability> {
    let mut out = BTreeSet::new();
    collect_capabilities(&plan.body, &mut out);
    out
}

fn collect_capabilities(region: &Region, out: &mut BTreeSet<Capability>) {
    for step in &region.steps {
        match &step.op {
            Op::Read(..) | Op::Has(_) | Op::ScanEdges { .. } => {
                out.insert(Capability::ReadSlots);
            }
            Op::Write { .. } => {
                out.insert(Capability::WriteSlots);
            }
            Op::ReadAtom { .. } => {
                out.insert(Capability::ReadAtoms);
            }
            Op::If(_, a, b) => {
                collect_capabilities(a, out);
                collect_capabilities(b, out);
            }
            Op::Loop { body, .. } => collect_capabilities(body, out),
            Op::Call(f, _) => collect_capabilities(&f.body, out),
            Op::Const(_)
            | Op::Arith(..)
            | Op::Cmp(..)
            | Op::Fail(_)
            | Op::Require(_)
            | Op::RecordLit(_)
            | Op::Project(..)
            | Op::ListLen(_)
            | Op::ListAt(..) => {}
        }
    }
}
