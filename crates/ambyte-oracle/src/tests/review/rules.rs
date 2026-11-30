//! Stronger witnesses for existing rule records: activity (A1 to A3), occurrence order, read dependencies,
//! calls, loops, capabilities, D8, the F4 bound and violations.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use super::{c, empty, ensure, fail, flag, intent, key, none, operation, tick, want, write, U64};
use crate::context::AdmittedContext;
use crate::harness::{Decision, MemoryStore};
use crate::ir::{ArithOp, CmpOp, Fold, Function, IntTy, Op, Program, Value};
use crate::observation::{FailureCode, Outcome, ReadDep, Violation};
use crate::tariff::Tariff;
use crate::tests::{
    check, check_plan, declared, invocation, n, occ, program, programs, region, step, text,
    versions, Expected,
};
use crate::Capability;

/// `if c then 1 else fail(A)`, with `c` true.
pub(super) fn then_selected() -> Program {
    let then = region(vec![step(3, "one", c(1))], Some("one"));
    let orelse = region(vec![step(4, "a", fail("A"))], Some("a"));
    let body = vec![
        step(1, "c", flag(true)),
        step(2, "r", Op::If(n("c"), then, orelse)),
    ];
    program("then-selected", &[], region(body, Some("r")))
}

/// A1, the other direction from W4. W4 alone passes an evaluator that always takes the `else` arm.
pub(crate) fn a1_then_arm_runs_when_the_condition_is_true() -> Result<(), String> {
    // charge: const 1 + branch 2 + const 1 (then arm) = 4; the else arm's fail is inactive
    check_plan(
        &then_selected(),
        &empty(),
        &none(),
        &want(Outcome::Value(Value::U64(1)), 4),
    )
}

/// `x = fail(A); k = 1; ok = x < k; require ok; y = 7`.
pub(super) fn inactive_guard() -> Program {
    let body = vec![
        step(1, "x", fail("A")),
        step(2, "k", c(1)),
        step(3, "ok", Op::Cmp(CmpOp::Lt, n("x"), n("k"))),
        step(4, "", Op::Require(n("ok"))),
        step(5, "y", c(7)),
    ];
    program("inactive-guard", &[], region(body, Some("y")))
}

/// A2, second half: a guard that is inactive (not failed) also deactivates what follows. W3 only has a
/// failed guard, so it passes an evaluator that treats "did not fail" as "passed".
pub(crate) fn a2_inactive_guard_deactivates_what_follows() -> Result<(), String> {
    // charge: fail 1 + const 1 (k) = 2; the cmp is inactive (A3), the guard is inactive (A3), and so `y`
    // (const 1) is inactive (A2). One occurrence: the guard is not a failure of its own.
    let outcome = Outcome::Failures(vec![occ(&[], 1, &[], declared("A"))]);
    check_plan(&inactive_guard(), &empty(), &none(), &want(outcome, 2))
}

/// `x = fail(A); one = 1; w1 = write X x; w2 = write Y one after w1`.
pub(super) fn effect_after_inactive() -> Program {
    let body = vec![
        step(1, "x", fail("A")),
        step(2, "one", c(1)),
        step(3, "w1", write(vec![text("X")], "x", &[])),
        step(4, "w2", write(vec![text("Y")], "one", &["w1"])),
    ];
    program("effect-after-inactive", &[], region(body, Some("one")))
}

/// A3, the effect edge (README ambiguity 5): a write after an inactive write is inactive. No other test has
/// an effect predecessor that is not done.
pub(crate) fn a3_effect_after_an_inactive_write_is_inactive() -> Result<(), String> {
    // charge: fail 1 + const 1 = 2; w1 is inactive (its value failed), so w2 is inactive and Y is not proposed
    let outcome = Outcome::Failures(vec![occ(&[], 1, &[], declared("A"))]);
    check_plan(
        &effect_after_inactive(),
        &empty(),
        &none(),
        &want(outcome, 2),
    )
}

/// A loop of 2 rounds whose body fails at two sites.
pub(super) fn two_sites_two_rounds() -> Program {
    let body = region(
        vec![step(2, "a", fail("A")), step(3, "b", fail("B"))],
        Some("b"),
    );
    let lp = Op::Loop {
        rounds: 2,
        index: n("i"),
        body,
        fold: None,
    };
    program(
        "two-sites-two-rounds",
        &[],
        region(vec![step(1, "xs", lp)], Some("xs")),
    )
}

/// Occurrence order across rounds is site-major: position first, then round (contract: "by call path and
/// source position, then by iteration index"). W5 has one failing site, so it cannot tell site-major from
/// round-major order.
pub(crate) fn order_is_by_site_before_round() -> Result<(), String> {
    // charge: loop.round 1 × 2 + (fail 1 + fail 1) × 2 = 6
    let outcome = Outcome::Failures(vec![
        occ(&[], 2, &[0], declared("A")),
        occ(&[], 2, &[1], declared("A")),
        occ(&[], 3, &[0], declared("B")),
        occ(&[], 3, &[1], declared("B")),
    ]);
    check_plan(
        &two_sites_two_rounds(),
        &empty(),
        &none(),
        &want(outcome, 6),
    )
}

/// `a = 0; p = f(a); q = fail(T)`, where `f` fails at its own site 9.
pub(super) fn call_then_fail() -> Program {
    let failer = Rc::new(Function {
        params: vec![n("x")],
        body: region(vec![step(9, "f", fail("E"))], Some("f")),
    });
    let body = vec![
        step(1, "a", c(0)),
        step(2, "p", Op::Call(failer, vec![n("a")])),
        step(3, "q", fail("T")),
    ];
    program("call-then-fail", &[], region(body, Some("q")))
}

/// Occurrence order compares the call path followed by the site as one position: a failure inside the call
/// at site 2 precedes a top-level failure at site 3. Comparing the call path first and the site second would
/// put the top-level failure (empty path) first.
pub(crate) fn order_places_a_call_body_at_its_call_site() -> Result<(), String> {
    // charge: const 1 + call 4 + fail 1 (callee) + fail 1 = 7
    let outcome = Outcome::Failures(vec![
        occ(&[2], 9, &[], declared("E")),
        occ(&[], 3, &[], declared("T")),
    ]);
    check_plan(&call_then_fail(), &empty(), &none(), &want(outcome, 7))
}

/// A typed read of an absent slot fails with `missing` and records an absence dependency, not a slot
/// dependency. No other witness reads an absent slot.
pub(crate) fn missing_read_records_an_absence_dependency() -> Result<(), String> {
    // charge: read.slot 5
    let plan = program(
        "missing-read",
        &[],
        region(
            vec![step(1, "v", Op::Read(vec![text("nope")], U64))],
            Some("v"),
        ),
    );
    let expected = Expected {
        outcome: Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::Missing)]),
        proposal: vec![],
        reads: vec![ReadDep::Absent(n("nope"))],
        charge: 5,
    };
    check_plan(&plan, &empty(), &none(), &expected)
}

/// A basis adapter that tags a slot `U64` but holds a string. A read of that slot as `U64` must not
/// deliver the string: the oracle checks the value against the tag and fails with `wrong_type`.
pub(crate) fn read_of_a_mistagged_slot_is_wrong_type() -> Result<(), String> {
    // charge: read.slot 5
    let plan = program(
        "mistagged-read",
        &[],
        region(
            vec![step(1, "v", Op::Read(vec![text("x")], U64))],
            Some("v"),
        ),
    );
    let basis = crate::tests::memory(0, &[("x", U64, Value::Str(n("not a number")))]);
    let expected = Expected {
        outcome: Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::WrongType)]),
        proposal: vec![],
        reads: vec![ReadDep::Slot(n("x"))],
        charge: 5,
    };
    check_plan(&plan, &basis, &none(), &expected)
}

/// `a = fail(A); p = f(a)`, where `f` ignores its parameter and fails.
pub(super) fn call_with_failed_argument() -> Program {
    let failer = Rc::new(Function {
        params: vec![n("x")],
        body: region(vec![step(9, "f", fail("Q"))], Some("f")),
    });
    let body = vec![
        step(1, "a", fail("A")),
        step(2, "p", Op::Call(failer, vec![n("a")])),
    ];
    program("call-with-failed-argument", &[], region(body, Some("p")))
}

/// A call whose argument failed is inactive as a whole: no call overhead, and no step of the callee runs,
/// even one that does not use the parameter. The callee's steps depend on the call, not only on the names
/// they consume.
pub(crate) fn call_with_a_failed_argument_runs_no_callee_step() -> Result<(), String> {
    // charge: fail 1; the call (4) and the callee's fail (1) are inactive
    let outcome = Outcome::Failures(vec![occ(&[], 1, &[], declared("A"))]);
    check_plan(
        &call_with_failed_argument(),
        &empty(),
        &none(),
        &want(outcome, 1),
    )
}

/// `zero = 0; r = fold 3 rounds from zero { k = 1; z = acc - k; u = 5; z }`.
pub(super) fn failing_fold() -> Program {
    let body = region(
        vec![
            step(2, "k", c(1)),
            step(
                3,
                "z",
                Op::Arith(ArithOp::Sub, IntTy::U64, n("acc"), n("k")),
            ),
            step(4, "u", c(5)),
        ],
        Some("z"),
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
    let steps = vec![step(1, "zero", c(0)), step(5, "r", lp)];
    program("failing-fold", &[], region(steps, Some("r")))
}

/// A fold whose first round fails: the later rounds are never entered, so they are not charged and none of
/// their steps runs, including steps that do not consume the accumulator (owner ruling 2026-11-29, decision
/// 3: a loop round is charged once per active round, and a fold round is active only if the previous round's
/// result is done).
pub(crate) fn fold_rounds_after_a_failed_round_are_not_entered() -> Result<(), String> {
    // charge: const 1 (zero)
    //   + round 0: loop.round 1 + const 1 + arith.U64 3 (0 - 1 overflows) + const 1 = 6
    //   + rounds 1 and 2: not entered = 0
    //   = 7
    let outcome = Outcome::Failures(vec![occ(&[], 3, &[0], FailureCode::Overflow)]);
    check_plan(&failing_fold(), &empty(), &none(), &want(outcome, 7))
}

fn counting_loop(rounds: u32, fold: bool) -> Program {
    let body = region(vec![step(3, "k", c(1))], Some("k"));
    let lp = Op::Loop {
        rounds,
        index: n("i"),
        body,
        fold: fold.then(|| Fold {
            acc: n("acc"),
            init: n("s"),
        }),
    };
    let steps = vec![step(1, "s", c(42)), step(2, "xs", lp)];
    program("counting-loop", &[], region(steps, Some("xs")))
}

/// The value of a loop: the list of round results without a fold; the last round's result with one; and for
/// zero rounds the empty list, or the initial accumulator. A loop of zero rounds charges nothing.
pub(crate) fn loop_values_are_the_round_list_or_the_last_accumulator() -> Result<(), String> {
    let one = Value::U64(1);
    // charge: const 1 (s) + loop.round 1 × 2 + const 1 × 2 = 5
    let list = Outcome::Value(Value::List(vec![one.clone(), one.clone()]));
    check_plan(&counting_loop(2, false), &empty(), &none(), &want(list, 5))?;
    // charge: the same 5; a fold's value is its last round's result
    check_plan(
        &counting_loop(2, true),
        &empty(),
        &none(),
        &want(Outcome::Value(one), 5),
    )?;
    // charge: const 1 (s); zero rounds charge nothing
    let nil = Outcome::Value(Value::List(vec![]));
    check_plan(&counting_loop(0, false), &empty(), &none(), &want(nil, 1))?;
    let init = Outcome::Value(Value::U64(42));
    check_plan(&counting_loop(0, true), &empty(), &none(), &want(init, 1))
}

/// `if false then { one = 1; write X one } else 0`.
pub(super) fn write_in_unselected_arm() -> Program {
    let then = region(
        vec![
            step(3, "one", c(1)),
            step(4, "w", write(vec![text("X")], "one", &[])),
        ],
        Some("one"),
    );
    let orelse = region(vec![step(5, "z", c(0))], Some("z"));
    let body = vec![
        step(1, "c", flag(false)),
        step(2, "r", Op::If(n("c"), then, orelse)),
    ];
    program("write-in-unselected-arm", &[], region(body, Some("r")))
}

/// The capability check is a property of the plan and the grant, made before any step runs: a write in an
/// arm that would not be selected still needs `WriteSlots`.
pub(crate) fn capability_is_checked_for_the_whole_plan_before_any_step() -> Result<(), String> {
    let ctx = AdmittedContext::with_bound(BTreeSet::new(), versions(), Tariff::oracle_v1(), 100);
    let outcome = Outcome::Violation(Violation::CapabilityNotGranted(Capability::WriteSlots));
    check(
        &write_in_unselected_arm(),
        &ctx,
        &empty(),
        &none(),
        &want(outcome, 0),
    )
}

/// Two intents in one batch that share a sequence number. The report must not depend on completion order:
/// the first in ingress order is the one the tick settles, and the later duplicate is ignored.
pub(crate) fn repeated_sequence_number_settles_the_first_intent() -> Result<(), String> {
    use crate::harness::{run_tick, CompletionOrder};
    let ok = operation(
        program("ok", &[], region(vec![step(1, "v", c(1))], Some("v"))),
        |_| key("A"),
    );
    let failing = operation(
        program(
            "failing",
            &[],
            region(vec![step(1, "f", fail("Q"))], Some("f")),
        ),
        |_| key("B"),
    );
    let ingress = [intent(0, &ok, &[]), intent(0, &failing, &[])];
    let mut reports = Vec::new();
    for order in [CompletionOrder::Ingress, CompletionOrder::Reversed] {
        let mut store = MemoryStore::new(BTreeMap::new());
        reports.push(
            run_tick(
                &mut store,
                &ingress,
                &mut BTreeMap::new(),
                8,
                order,
                &mut crate::harness::default_evaluate,
            )
            .decisions,
        );
    }
    let want: BTreeMap<u64, Decision> = [(0, Decision::Committed)].into_iter().collect();
    ensure(
        reports.iter().all(|r| *r == want),
        &format!("decisions by completion order: {reports:?}"),
    )
}

/// D8: the duplicate-target refusal comes before capacity. With capacity for one effect, a proposal of two
/// effects on one target is refused terminally, not deferred. The existing test has spare capacity, so it
/// passes a host that checks capacity first.
pub(crate) fn duplicate_target_is_refused_before_capacity() -> Result<(), String> {
    let double = operation(programs::double_write(), |_| key("X"));
    let mut store = MemoryStore::new(BTreeMap::new());
    let got = tick(&mut store, &[intent(0, &double, &[])], 1);
    let expected: BTreeMap<u64, Decision> = [(0, Decision::RefusedDuplicateTarget(n("X")))].into();
    ensure(got == expected, &format!("capacity 1: {got:?}"))
}

/// F4: a comparison of operands of different types fails with `operand_type`, so the static failure bound
/// must count comparisons. The plan's parameters are untyped, so admission cannot rule the failure out.
pub(crate) fn f4_bound_counts_a_comparison_that_can_fail() -> Result<(), String> {
    let plan = program(
        "mixed-compare",
        &["a", "b"],
        region(
            vec![step(1, "v", Op::Cmp(CmpOp::Lt, n("a"), n("b")))],
            Some("v"),
        ),
    );
    let inv = invocation(&[("a", Value::U64(1)), ("b", Value::Bool(true))], 0);
    // charge: cmp 2
    let outcome = Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::OperandType)]);
    check_plan(&plan, &empty(), &inv, &want(outcome, 2))?;
    let bound = crate::static_bound::program_bound(&plan, &Tariff::oracle_v1())
        .map_err(|e| format!("{e:?}"))?;
    ensure(
        bound.failures >= 1,
        &format!("1 failure exceeds the F4 bound of {}", bound.failures),
    )
}

/// A violation that stops a run part-way must not carry the charge reached: that charge depends on which
/// steps the schedule fired first, and it would make the observation, and its digest, depend on the schedule.
/// Here a guard on a non-boolean is a malformed plan; `x` and `y` are independent of it.
pub(crate) fn violation_observation_does_not_depend_on_the_schedule() -> Result<(), String> {
    let body = vec![
        step(1, "x", c(1)),
        step(2, "", Op::Require(n("a"))),
        step(3, "y", c(1)),
    ];
    let plan = program("guard-on-a-number", &["a"], region(body, Some("x")));
    let inv = invocation(&[("a", Value::U64(1))], 0);
    let outcome = Outcome::Violation(Violation::MalformedPlan(n("operands at site 2")));
    check_plan(&plan, &empty(), &inv, &want(outcome, 0))
}

/// Reviewer Neon's P0: a callee whose result is its own parameter. In the written model the callee's result
/// had no predecessor, so it could settle before the call started and become inactive. The result must wait
/// for the call's head (Section 2.4). The oracle creates the callee body only when the call fires, so every
/// schedule gives one observation.
pub(crate) fn callee_returning_its_parameter_waits_for_the_call() -> Result<(), String> {
    let identity = Rc::new(Function {
        params: vec![n("p")],
        body: region(vec![step(10, "u", c(1))], Some("p")),
    });
    let body = vec![
        step(1, "a", c(5)),
        step(2, "r", Op::Call(identity, vec![n("a")])),
        step(3, "z", Op::Arith(ArithOp::Add, IntTy::U64, n("r"), n("a"))),
    ];
    let plan = program("call-returns-parameter", &[], region(body, Some("z")));
    // charge: const 1 (a) + call 4 + const 1 (u) + arith.U64 3 = 9
    check_plan(
        &plan,
        &empty(),
        &none(),
        &want(Outcome::Value(Value::U64(10)), 9),
    )
}

mod run {
    crate::tests::witness_tests!(
        repeated_sequence_number_settles_the_first_intent,
        read_of_a_mistagged_slot_is_wrong_type,
        a1_then_arm_runs_when_the_condition_is_true,
        a2_inactive_guard_deactivates_what_follows,
        a3_effect_after_an_inactive_write_is_inactive,
        order_is_by_site_before_round,
        order_places_a_call_body_at_its_call_site,
        missing_read_records_an_absence_dependency,
        call_with_a_failed_argument_runs_no_callee_step,
        fold_rounds_after_a_failed_round_are_not_entered,
        loop_values_are_the_round_list_or_the_last_accumulator,
        capability_is_checked_for_the_whole_plan_before_any_step,
        duplicate_target_is_refused_before_capacity,
        f4_bound_counts_a_comparison_that_can_fail,
        callee_returning_its_parameter_waits_for_the_call,
        violation_observation_does_not_depend_on_the_schedule,
    );
}
