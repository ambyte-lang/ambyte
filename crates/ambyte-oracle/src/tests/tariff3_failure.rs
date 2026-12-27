//! Failure and continuation vectors for Tables 1 and 2 of `ambyte-tariff/3`.

use super::{
    all_capabilities, check, invocation, memory, n, occ, program, region, step, text, versions,
    Expected,
};
use crate::context::AdmittedContext;
use crate::ir::{IntTy, Op, Step, Ty, Value};
use crate::observation::{FailureCode, Outcome, ReadDep};
use crate::tariff::Tariff;

fn check_failure(steps: Vec<Step>, want: &Expected) {
    let plan = program("failure", &[], region(steps, None));
    let context =
        AdmittedContext::admit(&plan, all_capabilities(), versions(), Tariff::ambyte_v3())
            .expect("admit tariff/3 failure vector");
    assert_eq!(
        check(&plan, &context, &memory(0, &[]), &invocation(&[], 0), want),
        Ok(())
    );
}

#[test]
fn explicit_failure_has_no_reason_size_surcharge() {
    for reason in ["x", "insufficient_capacity"] {
        check_failure(
            vec![
                step(1, "failed", Op::Fail(n(reason))),
                step(2, "independent", Op::Const(Value::Bool(true))),
            ],
            &Expected {
                outcome: Outcome::Failures(vec![occ(
                    &[],
                    1,
                    &[],
                    FailureCode::Declared(n(reason)),
                )]),
                reads: vec![],
                proposal: vec![],
                // Explicit fail 5, independent Bool 5 + 1, envelope 0.
                charge: 11,
            },
        );
    }
}

#[test]
fn a_false_guard_stops_the_continuation_in_its_region() {
    check_failure(
        vec![
            step(1, "read", Op::Read(vec![text("a")], Ty::Int(IntTy::U64))),
            step(2, "condition", Op::Const(Value::Bool(false))),
            step(3, "", Op::Require(n("condition"))),
            step(4, "blocked", Op::Const(Value::U64(7))),
        ],
        &Expected {
            outcome: Outcome::Failures(vec![
                occ(&[], 1, &[], FailureCode::Missing),
                occ(&[], 3, &[], FailureCode::Require),
            ]),
            reads: vec![ReadDep::Absent(n("a"))],
            proposal: vec![],
            // Failed read 5, Bool 6, require 6, blocked constant 0, envelopes 0.
            charge: 17,
        },
    );
}
