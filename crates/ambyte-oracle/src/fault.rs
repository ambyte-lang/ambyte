//! This module owns the deliberate defects used to show the witness suite detects them.
//!
//! Outside `cfg(test)` every fault is inactive: [`active`] is a constant `false`, so the defect branches are
//! dead code in any non-test build. Tests switch one fault on for the current thread with `with_fault`.

use std::collections::BTreeSet;

use crate::ir::{ArithOp, Op, Region};

/// A deliberate defect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// Cancel every pending step once the first failure is recorded (breaks A5).
    CancelSiblings,
    /// Honour a schedule's stop and charge only what physically ran (breaks A6, C3).
    ChargePhysical,
    /// Regroup `(a + b) + c` as `a + (b + c)` (breaks Joining operands).
    Regroup,
    /// Allocate tick capacity in completion order rather than ingress order (breaks D4).
    CapacityByCompletion,
    /// Demand-driven evaluation: skip bindings nothing uses (the rejected A4 alternative).
    DemandDriven,
    /// Charge a successful typed atom read at its declared maximum instead of the bytes delivered (the
    /// rejected pricing option). Changes the charge only.
    AtomChargeDeclaredMax,
    /// Read the atom at a neighbouring node (the last bit of the node identity flipped) and record that
    /// address as the dependency.
    AtomWrongAddress,
    /// Report an absent atom with the wrong-type failure code.
    AtomMissingAsWrongType,
}

#[cfg(test)]
thread_local! {
    static ACTIVE: std::cell::Cell<Option<Fault>> = const { std::cell::Cell::new(None) };
}

/// Whether a fault is switched on for this thread. Always `false` outside tests.
#[cfg(test)]
pub(crate) fn active(fault: Fault) -> bool {
    ACTIVE.with(|a| a.get() == Some(fault))
}

/// Whether a fault is switched on for this thread. Always `false` outside tests.
#[cfg(not(test))]
pub(crate) const fn active(_fault: Fault) -> bool {
    false
}

/// Run `body` with one fault switched on for this thread.
#[cfg(test)]
pub(crate) fn with_fault<R>(fault: Fault, body: impl FnOnce() -> R) -> R {
    ACTIVE.with(|a| a.set(Some(fault)));
    let out = body();
    ACTIVE.with(|a| a.set(None));
    out
}

/// Fault `Regroup`: rewrite `x = a + b; …; r = x + c` to `x = b + c; …; r = a + x` when `c` precedes `x`.
pub(crate) fn regroup(region: &Region) -> Region {
    let mut out = region.clone();
    let def = |steps: &[crate::ir::Step], n: &str| steps.iter().position(|s| s.name == n);
    for outer_at in 0..out.steps.len() {
        let Some(Op::Arith(ArithOp::Add, ty, inner, rhs)) =
            out.steps.get(outer_at).map(|s| s.op.clone())
        else {
            continue;
        };
        let Some(inner_at) = def(&out.steps, &inner).filter(|at| *at < outer_at) else {
            continue;
        };
        let Some(Op::Arith(ArithOp::Add, inner_ty, left, middle)) =
            out.steps.get(inner_at).map(|s| s.op.clone())
        else {
            continue;
        };
        if inner_ty != ty || def(&out.steps, &rhs).is_some_and(|at| at >= inner_at) {
            continue;
        }
        if let Some(s) = out.steps.get_mut(inner_at) {
            s.op = Op::Arith(ArithOp::Add, ty, middle, rhs);
        }
        if let Some(s) = out.steps.get_mut(outer_at) {
            s.op = Op::Arith(ArithOp::Add, ty, left, inner);
        }
    }
    for step in &mut out.steps {
        match &mut step.op {
            Op::If(_, t, e) => {
                *t = regroup(t);
                *e = regroup(e);
            }
            Op::Loop { body, .. } => *body = regroup(body),
            _ => {}
        }
    }
    out
}

/// Fault `DemandDriven`: the sites a region keeps, namely guards, writes, structured steps whose names are
/// needed, and whatever those consume (approximate: nested regions count every name they mention).
pub(crate) fn demanded(region: &Region) -> BTreeSet<crate::ir::Site> {
    let mut need: BTreeSet<String> = region.result.iter().cloned().collect();
    let mut keep = BTreeSet::new();
    for step in region.steps.iter().rev() {
        if has_effect(&step.op) || need.contains(&step.name) {
            keep.insert(step.site);
            mentioned(&step.op, &mut need);
        }
    }
    keep
}

fn mentioned(op: &Op, out: &mut BTreeSet<String>) {
    out.extend(op.inputs().into_iter().map(str::to_owned));
    let mut region = |r: &Region| {
        out.extend(r.result.iter().cloned());
        for s in &r.steps {
            mentioned(&s.op, out);
        }
    };
    match op {
        Op::If(_, t, e) => {
            region(t);
            region(e);
        }
        Op::Loop { body, .. } => region(body),
        _ => {}
    }
}

/// Whether an operation is, or contains, a guard or a write: demand-driven evaluation keeps those.
fn has_effect(op: &Op) -> bool {
    let any = |r: &Region| r.steps.iter().any(|s| has_effect(&s.op));
    match op {
        Op::Require(_) | Op::Write { .. } => true,
        Op::If(_, t, e) => any(t) || any(e),
        Op::Loop { body, .. } => any(body),
        Op::Call(f, _) => any(&f.body),
        _ => false,
    }
}
