//! README ambiguity 3: the result of a region is unavailable when one of the region's guards did not pass.

use std::rc::Rc;

use super::{c, empty, flag, none, want, write};
use crate::ir::{ArithOp, CmpOp, Fold, Function, IntTy, Op, Program};
use crate::observation::{FailureCode, Outcome};
use crate::tests::{check_plan, n, occ, program, region, step, text};

/// The steps of a region whose guard fails after its result is bound: `x = 1; no = false; require no`.
fn guarded_after_result() -> crate::ir::Region {
    region(
        vec![
            step(3, "x", c(1)),
            step(4, "no", flag(false)),
            step(5, "", Op::Require(n("no"))),
        ],
        Some("x"),
    )
}

/// `t = true; r = if t { x = 1; no = false; require no; x } else { 0 }; w = write X r`.
pub(super) fn guard_after_result_in_arm() -> Program {
    let orelse = region(vec![step(6, "z", c(0))], Some("z"));
    let body = vec![
        step(1, "t", flag(true)),
        step(2, "r", Op::If(n("t"), guarded_after_result(), orelse)),
        step(7, "w", write(vec![text("X")], "r", &[])),
    ];
    program("guard-after-result-in-arm", &[], region(body, Some("r")))
}

/// `r = f(); w = write X r`, where `f` is `x = 1; no = false; require no; x`.
pub(super) fn guard_after_result_in_callee() -> Program {
    let callee = Rc::new(Function {
        params: vec![],
        body: guarded_after_result(),
    });
    let body = vec![
        step(2, "r", Op::Call(callee, vec![])),
        step(7, "w", write(vec![text("X")], "r", &[])),
    ];
    program("guard-after-result-in-callee", &[], region(body, Some("r")))
}

/// README ambiguity 3: a failed guard in an arm makes the arm's result unavailable. That must hold wherever
/// the result is bound, including before the guard: the result of a region follows every step of the region.
/// Otherwise the `if` (or call) yields a value and the write after it is staged and charged.
pub(crate) fn failed_guard_makes_the_region_result_unavailable() -> Result<(), String> {
    // arm. charge: const 1 (t) + branch 2 + const 1 (x) + const 1 (no) + require 1 = 6; the write is inactive
    let in_arm = Outcome::Failures(vec![occ(&[], 5, &[], FailureCode::Require)]);
    check_plan(
        &guard_after_result_in_arm(),
        &empty(),
        &none(),
        &want(in_arm, 6),
    )?;
    // callee. charge: call 4 + const 1 + const 1 + require 1 = 7; the write is inactive
    let in_callee = Outcome::Failures(vec![occ(&[2], 5, &[], FailureCode::Require)]);
    check_plan(
        &guard_after_result_in_callee(),
        &empty(),
        &none(),
        &want(in_callee, 7),
    )
}

/// `zero = 0; one = 1; r = fold 3 rounds from zero { s = acc + one; ok = i < one; require ok; s }`.
pub(super) fn guarded_fold() -> Program {
    let body = region(
        vec![
            step(
                4,
                "s",
                Op::Arith(ArithOp::Add, IntTy::U64, n("acc"), n("one")),
            ),
            step(5, "ok", Op::Cmp(CmpOp::Lt, n("i"), n("one"))),
            step(6, "", Op::Require(n("ok"))),
        ],
        Some("s"),
    );
    let lp = Op::Loop {
        rounds: 3,
        index: n("i"),
        body,
        fold: Some(Fold {
            acc: n("acc"),
            init: n("zero"),
        }),
    };
    let steps = vec![
        step(1, "zero", c(0)),
        step(2, "one", c(1)),
        step(3, "r", lp),
    ];
    program("guarded-fold", &[], region(steps, Some("r")))
}

/// The same rule in a fold: a round whose guard failed passes no accumulator to the next round, so the next
/// round is not entered (owner ruling 2026-11-29, decision 3) and nothing in it runs or is charged.
pub(crate) fn failed_guard_in_a_round_stops_the_accumulator() -> Result<(), String> {
    // charge: const 1 × 2
    //   + round 0: loop.round 1 + arith.U64 3 + cmp 2 + require 1 (0 < 1 passes) = 7
    //   + round 1: loop.round 1 + arith.U64 3 + cmp 2 + require 1 (1 < 1 fails) = 7
    //   + round 2: not entered, because round 1 has no result = 0
    //   = 2 + 7 + 7 = 16
    let outcome = Outcome::Failures(vec![occ(&[], 6, &[1], FailureCode::Require)]);
    check_plan(&guarded_fold(), &empty(), &none(), &want(outcome, 16))
}

mod run {
    crate::tests::witness_tests!(
        failed_guard_makes_the_region_result_unavailable,
        failed_guard_in_a_round_stops_the_accumulator,
    );
}
