//! This module owns the well-formedness rules the core checks before any step runs: rules 6 and 7 of
//! Section 2.2. A plan that breaks one reached evaluation only because admission missed it, so the result is
//! a violation. Unbound names and operand types are still found where they are used.

use std::collections::BTreeSet;

use crate::ir::{canonical_slot, KeyPart, Op, Program, Region, Step, Ty};
use crate::observation::Violation;

/// Check rules 6 and 7 over the whole plan, in source order.
pub(super) fn check(plan: &Program) -> Result<(), Violation> {
    distinct(&plan.params)?;
    region(&plan.body)
}

fn malformed(why: String) -> Violation {
    Violation::MalformedPlan(why)
}

/// Rule 6: parameter names are distinct.
fn distinct(params: &[String]) -> Result<(), Violation> {
    let mut seen = BTreeSet::new();
    match params.iter().find(|p| !seen.insert(p.as_str())) {
        Some(p) => Err(malformed(format!("duplicate parameter {p}"))),
        None => Ok(()),
    }
}

fn region(r: &Region) -> Result<(), Violation> {
    r.steps.iter().try_for_each(step)
}

fn step(s: &Step) -> Result<(), Violation> {
    match &s.op {
        Op::If(_, then, orelse) => {
            region(then)?;
            region(orelse)
        }
        Op::Loop {
            index, body, fold, ..
        } => {
            // Rule 6: a fold's index name differs from its accumulator name.
            if fold.as_ref().is_some_and(|f| f.acc == *index) {
                return Err(malformed(format!(
                    "loop at site {} uses {index} as both index and accumulator",
                    s.site.0
                )));
            }
            region(body)
        }
        Op::Call(function, _) => {
            distinct(&function.params)?;
            region(&function.body)
        }
        // `Bytes` is not a slot type: such values come from arguments and typed atom reads only.
        Op::Read(_, Ty::Bytes) | Op::Write { ty: Ty::Bytes, .. } => Err(malformed(format!(
            "slot at site {} has type Bytes, which is not a slot type",
            s.site.0
        ))),
        Op::Read(key, _) | Op::Has(key) | Op::Write { key, .. } => literal_key(s, key),
        Op::Const(_)
        | Op::RecordLit(_)
        | Op::Project(..)
        | Op::ListLen(_)
        | Op::ListAt(..)
        | Op::ScanEdges { .. }
        | Op::Arith(..)
        | Op::Cmp(..)
        | Op::Fail(_)
        | Op::Require(_)
        | Op::ReadAtom { .. } => Ok(()),
    }
}

/// Rule 7: a key made only of literal text spells a canonical slot. A key with a name is checked when it
/// is rendered.
fn literal_key(s: &Step, key: &[KeyPart]) -> Result<(), Violation> {
    let mut text = String::new();
    for part in key {
        match part {
            KeyPart::Text(t) => text.push_str(t),
            KeyPart::Ref(_) => return Ok(()),
        }
    }
    if canonical_slot(&text) {
        Ok(())
    } else {
        Err(malformed(format!(
            "key at site {} is not a canonical slot",
            s.site.0
        )))
    }
}
