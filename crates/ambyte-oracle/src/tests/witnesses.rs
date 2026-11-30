//! Witnesses W1 to W5 and the prototype's single-evaluation extra cases.
//!
//! Oracle: each expectation is written from the contract (Tables 5, 7, 8, Listing 2) and each charge is
//! summed by hand in a comment from the README tariff table; neither the tariff code nor the bound is called.

use std::collections::BTreeMap;

use super::{
    check, check_plan, context, declared, invocation, memory, occ, programs, slot, Expected,
};
use crate::context::AdmittedContext;
use crate::harness::{MemoryBasis, MemoryIntrinsics};
use crate::ir::{IntTy, Ty, Value};
use crate::observation::{FailureCode, Outcome, Violation};
use crate::schedule::Standard;
use crate::tariff::Tariff;
use crate::{evaluate, Capability};

const U64: Ty = Ty::Int(IntTy::U64);

fn empty() -> MemoryBasis {
    memory(0, &[])
}

fn buf() -> MemoryBasis {
    memory(
        0,
        &[
            ("buf/0", U64, Value::U64(10)),
            ("buf/1", U64, Value::U64(11)),
            ("buf/2", U64, Value::U64(12)),
        ],
    )
}

pub(crate) fn w1_both_failures_in_source_order() -> Result<(), String> {
    // charge: fail 1 + fail 1 = 2
    let outcome = Outcome::Failures(vec![
        occ(&[], 1, &[], declared("A")),
        occ(&[], 2, &[], declared("B")),
    ]);
    check_plan(
        &programs::w1(),
        &empty(),
        &invocation(&[], 0),
        &Expected {
            outcome,
            proposal: vec![],
            reads: vec![],
            charge: 2,
        },
    )
}

pub(crate) fn w2_strict_unused_failure_fails() -> Result<(), String> {
    // charge: fail 1 + const 1 = 2
    let outcome = Outcome::Failures(vec![occ(&[], 1, &[], declared("A"))]);
    check_plan(
        &programs::w2(),
        &empty(),
        &invocation(&[], 0),
        &Expected {
            outcome,
            proposal: vec![],
            reads: vec![],
            charge: 2,
        },
    )
}

pub(crate) fn w3_failed_guard_stops_the_read() -> Result<(), String> {
    // charge: cmp 2 + require 1 = 3; the read (5) is inactive (A2), and buf/3 is not a dependency
    let inv = invocation(&[("i", Value::U64(3)), ("len", Value::U64(3))], 0);
    let outcome = Outcome::Failures(vec![occ(&[], 2, &[], FailureCode::Require)]);
    check_plan(
        &programs::w3(),
        &buf(),
        &inv,
        &Expected {
            outcome,
            proposal: vec![],
            reads: vec![],
            charge: 3,
        },
    )
}

pub(crate) fn w3_passing_guard_reads_the_element() -> Result<(), String> {
    // charge: cmp 2 + require 1 + read.slot 5 = 8
    let inv = invocation(&[("i", Value::U64(1)), ("len", Value::U64(3))], 0);
    let want = Expected {
        outcome: Outcome::Value(Value::U64(11)),
        proposal: vec![],
        reads: vec![slot("buf/1")],
        charge: 8,
    };
    check_plan(&programs::w3(), &buf(), &inv, &want)
}

pub(crate) fn w4_unselected_arm_is_inactive() -> Result<(), String> {
    // charge: const 1 + branch 2 + const 1 (else arm) = 4; the then arm's fail is neither counted nor charged
    let want = Expected {
        outcome: Outcome::Value(Value::U64(1)),
        proposal: vec![],
        reads: vec![],
        charge: 4,
    };
    check_plan(&programs::w4(), &empty(), &invocation(&[], 0), &want)
}

pub(crate) fn w5_loop_failures_are_two_occurrences() -> Result<(), String> {
    // charge per round: loop.round 1 + const 1 + cmp 2 + branch 2 + (fail 1 | const 1) = 7; 3 rounds = 21
    let outcome = Outcome::Failures(vec![
        occ(&[], 5, &[0], declared("E")),
        occ(&[], 5, &[2], declared("E")),
    ]);
    check_plan(
        &programs::w5(),
        &empty(),
        &invocation(&[], 0),
        &Expected {
            outcome,
            proposal: vec![],
            reads: vec![],
            charge: 21,
        },
    )
}

pub(crate) fn w5b_two_calls_are_two_occurrences() -> Result<(), String> {
    // charge: const 1 + 2 × (call 4 + fail 1) = 11
    let outcome = Outcome::Failures(vec![
        occ(&[2], 1, &[], declared("E")),
        occ(&[3], 1, &[], declared("E")),
    ]);
    check_plan(
        &programs::w5b(),
        &empty(),
        &invocation(&[], 0),
        &Expected {
            outcome,
            proposal: vec![],
            reads: vec![],
            charge: 11,
        },
    )
}

pub(crate) fn listing2_left_grouped_sum_overflows() -> Result<(), String> {
    // charge: const 1 × 3 + arith.I8 2 (127 + 1 overflows; the outer add is inactive by A3) = 5
    let outcome = Outcome::Failures(vec![occ(&[], 4, &[], FailureCode::Overflow)]);
    check_plan(
        &programs::group_left(),
        &empty(),
        &invocation(&[], 0),
        &Expected {
            outcome,
            proposal: vec![],
            reads: vec![],
            charge: 5,
        },
    )
}

pub(crate) fn listing2_right_grouped_sum_is_127() -> Result<(), String> {
    // charge: const 1 × 3 + arith.I8 2 × 2 = 7
    let want = Expected {
        outcome: Outcome::Value(Value::I8(127)),
        proposal: vec![],
        reads: vec![],
        charge: 7,
    };
    check_plan(
        &programs::group_right(),
        &empty(),
        &invocation(&[], 0),
        &want,
    )
}

pub(crate) fn f5_charge_above_bound_is_reported_alone() -> Result<(), String> {
    // W1 charges 2 (fail 1 + fail 1); an admitted bound of 1 is broken, so the violation replaces the outcome
    let plan = programs::w1();
    let ctx = AdmittedContext::with_bound_unchecked(
        super::all_capabilities(),
        super::versions(),
        Tariff::oracle_v1(),
        1,
    );
    let outcome = Outcome::Violation(Violation::ChargeExceedsBound {
        charge: 2,
        bound: 1,
    });
    check(
        &plan,
        &ctx,
        &empty(),
        &invocation(&[], 0),
        &Expected {
            outcome,
            proposal: vec![],
            reads: vec![],
            charge: 2,
        },
    )
}

pub(crate) fn f5_bound_violation_clears_reads_and_effects() -> Result<(), String> {
    // read.slot 5 + write 6 = 11; an admitted bound of 10 is broken. The violation keeps the whole charge
    // and reports no reads and no proposal, although the run read `buf/0` and staged a write to `out`.
    use crate::ir::{KeyPart, Op};
    let plan = super::program(
        "read-then-write-over-bound",
        &[],
        super::region(
            vec![
                super::step(
                    1,
                    "v",
                    Op::Read(vec![KeyPart::Text("buf/0".to_owned())], U64),
                ),
                super::step(
                    2,
                    "w",
                    Op::Write {
                        key: vec![KeyPart::Text("out".to_owned())],
                        value: "v".to_owned(),
                        ty: U64,
                        after: vec![],
                    },
                ),
            ],
            Some("w"),
        ),
    );
    let ctx = AdmittedContext::with_bound_unchecked(
        super::all_capabilities(),
        super::versions(),
        Tariff::oracle_v1(),
        10,
    );
    check(
        &plan,
        &ctx,
        &buf(),
        &invocation(&[], 0),
        &Expected {
            outcome: Outcome::Violation(Violation::ChargeExceedsBound {
                charge: 11,
                bound: 10,
            }),
            proposal: vec![],
            reads: vec![],
            charge: 11,
        },
    )
}

pub(crate) fn ungranted_capability_is_a_violation() -> Result<(), String> {
    // the core rechecks the grant before any step runs: nothing is charged
    let plan = programs::edit();
    let ctx = AdmittedContext::with_bound_unchecked(
        [Capability::ReadSlots].into_iter().collect(),
        BTreeMap::new(),
        Tariff::oracle_v1(),
        100,
    );
    let outcome = Outcome::Violation(Violation::CapabilityNotGranted(Capability::WriteSlots));
    let inv = invocation(&[("text", Value::Str("one".to_owned()))], 0);
    check(
        &plan,
        &ctx,
        &empty(),
        &inv,
        &Expected {
            outcome,
            proposal: vec![],
            reads: vec![],
            charge: 0,
        },
    )
}

pub(crate) fn basis_other_than_named_is_a_violation() -> Result<(), String> {
    let outcome = Outcome::Violation(Violation::BasisMismatch);
    check_plan(
        &programs::w2(),
        &memory(7, &[]),
        &invocation(&[], 0),
        &Expected {
            outcome,
            proposal: vec![],
            reads: vec![],
            charge: 0,
        },
    )
}

pub(crate) fn digest_distinguishes_observations() -> Result<(), String> {
    let run = |p: &crate::ir::Program| {
        evaluate(
            p,
            &invocation(&[], 0),
            &context(p),
            &empty(),
            &MemoryIntrinsics,
            &mut Standard::Source,
        )
        .observation_digest()
    };
    if run(&programs::group_left()) == run(&programs::group_right()) {
        return Err("different observations share a digest".to_owned());
    }
    Ok(())
}

mod run {
    #[test]
    fn f5_bound_violation_clears_reads_and_effects() {
        assert_eq!(super::f5_bound_violation_clears_reads_and_effects(), Ok(()));
    }

    super::super::witness_tests!(
        w1_both_failures_in_source_order,
        w2_strict_unused_failure_fails,
        w3_failed_guard_stops_the_read,
        w3_passing_guard_reads_the_element,
        w4_unselected_arm_is_inactive,
        w5_loop_failures_are_two_occurrences,
        w5b_two_calls_are_two_occurrences,
        listing2_left_grouped_sum_overflows,
        listing2_right_grouped_sum_is_127,
        f5_charge_above_bound_is_reported_alone,
        ungranted_capability_is_a_violation,
        basis_other_than_named_is_a_violation,
        digest_distinguishes_observations,
    );
}
