//! `ambyte-tariff/3` (`docs/design/ambyte-tariff-3-decision.md`): every event costs `a + b*t` for the `t`
//! logical bytes it touches, with `a = 5` and `b = 1`.
//!
//! Oracle: Tables 1 and 2 of the decision, summed by hand in each comment. A `u64` is 8 bytes, a Bool 1.

use super::{
    all_capabilities, check, invocation, memory, n, occ, program, region, slot, step, text,
};
use super::{effect, versions, Expected};
use crate::context::{AdmissionError, AdmittedContext};
use crate::ir::{ArithOp, CmpOp, IntTy, Op, Program, Ty, Value};
use crate::observation::{FailureCode, Outcome};
use crate::static_bound::{program_bound, BoundError};
use crate::tariff::Tariff;

fn admit(plan: &Program) -> AdmittedContext {
    AdmittedContext::admit(plan, all_capabilities(), versions(), Tariff::ambyte_v3())
        .expect("tariff/3 plans admit")
}

fn bound(plan: &Program) -> Result<u64, BoundError> {
    program_bound(plan, &Tariff::ambyte_v3()).map(|b| b.charge)
}

fn u64c(site: u32, name: &str, v: u64) -> crate::ir::Step {
    step(site, name, Op::Const(Value::U64(v)))
}

#[test]
fn the_published_tariff_three_is_named_and_keeps_tariff_two() {
    assert_eq!(Tariff::ambyte_v3().version(), "ambyte-tariff/3");
    assert_eq!(Tariff::ambyte_v2().version(), "ambyte-tariff/2");
    // tariff/2 keeps its table: a constant still costs 1 there.
    assert_eq!(
        Tariff::ambyte_v2().price(crate::tariff::Primitive::Const),
        Some(1)
    );
}

#[test]
fn arithmetic_charges_its_operands_and_result() {
    let plan = program(
        "add",
        &[],
        region(
            vec![
                u64c(1, "x", 7),
                u64c(2, "y", 9),
                step(3, "z", Op::Arith(ArithOp::Add, IntTy::U64, n("x"), n("y"))),
            ],
            Some("z"),
        ),
    );
    // const 5+8 = 13, const 13, add 5 + 8 + 8 + 8 = 29: 55
    let want = Expected {
        outcome: Outcome::Value(Value::U64(16)),
        proposal: vec![],
        reads: vec![],
        charge: 55,
    };
    assert_eq!(
        check(
            &plan,
            &admit(&plan),
            &memory(0, &[]),
            &invocation(&[], 0),
            &want
        ),
        Ok(())
    );
    assert_eq!(bound(&plan), Ok(55));
}

fn read_plan() -> Program {
    program(
        "read",
        &[],
        region(
            vec![step(1, "v", Op::Read(vec![text("a")], Ty::Int(IntTy::U64)))],
            Some("v"),
        ),
    )
}

#[test]
fn a_delivered_read_charges_what_it_delivers() {
    let plan = read_plan();
    // read of a u64: 5 + 8 = 13
    let want = Expected {
        outcome: Outcome::Value(Value::U64(4)),
        proposal: vec![],
        reads: vec![slot("a")],
        charge: 13,
    };
    let basis = memory(0, &[("a", Ty::Int(IntTy::U64), Value::U64(4))]);
    assert_eq!(
        check(&plan, &admit(&plan), &basis, &invocation(&[], 0), &want),
        Ok(())
    );
    assert_eq!(bound(&plan), Ok(13));
}

#[test]
fn a_missing_read_costs_the_lookup_only() {
    let plan = read_plan();
    // a missing read delivers nothing: a = 5
    let want = Expected {
        outcome: Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::Missing)]),
        proposal: vec![],
        reads: vec![crate::observation::ReadDep::Absent(n("a"))],
        charge: 5,
    };
    assert_eq!(
        check(
            &plan,
            &admit(&plan),
            &memory(0, &[]),
            &invocation(&[], 0),
            &want
        ),
        Ok(())
    );
}

fn branch_plan() -> Program {
    program(
        "branch",
        &[],
        region(
            vec![
                step(1, "h", Op::Has(vec![text("a")])),
                step(
                    2,
                    "r",
                    Op::If(
                        n("h"),
                        region(vec![u64c(3, "one", 1)], Some("one")),
                        region(
                            vec![step(4, "no", Op::Const(Value::Bool(false)))],
                            Some("no"),
                        ),
                    ),
                ),
            ],
            Some("r"),
        ),
    )
}

#[test]
fn a_branch_charges_its_condition_and_only_the_arm_taken() {
    let plan = branch_plan();
    // has 5+1 = 6, selection 5+1 = 6, inactive arm 0; then-arm const 13: 25; else-arm const Bool 6: 18
    let present = memory(0, &[("a", Ty::Bool, Value::Bool(true))]);
    let taken = Expected {
        outcome: Outcome::Value(Value::U64(1)),
        proposal: vec![],
        reads: vec![slot("a")],
        charge: 25,
    };
    assert_eq!(
        check(&plan, &admit(&plan), &present, &invocation(&[], 0), &taken),
        Ok(())
    );
    let other = Expected {
        outcome: Outcome::Value(Value::Bool(false)),
        proposal: vec![],
        reads: vec![crate::observation::ReadDep::Absent(n("a"))],
        charge: 18,
    };
    assert_eq!(
        check(
            &plan,
            &admit(&plan),
            &memory(0, &[]),
            &invocation(&[], 0),
            &other
        ),
        Ok(())
    );
    // bound: 6 + 6 + max(13, 6) = 25
    assert_eq!(bound(&plan), Ok(25));
}

#[test]
fn a_write_charges_the_payload_written() {
    let plan = program(
        "write",
        &[],
        region(
            vec![
                u64c(1, "v", 3),
                step(
                    2,
                    "w",
                    Op::Write {
                        key: vec![text("b")],
                        value: n("v"),
                        ty: Ty::Int(IntTy::U64),
                        after: vec![],
                    },
                ),
            ],
            None,
        ),
    );
    // const 13, write 5 + 8 = 13: 26
    let want = Expected {
        outcome: Outcome::Value(Value::Unit),
        proposal: vec![effect(2, &[], "b", Ty::Int(IntTy::U64), Value::U64(3))],
        reads: vec![],
        charge: 26,
    };
    assert_eq!(
        check(
            &plan,
            &admit(&plan),
            &memory(0, &[]),
            &invocation(&[], 0),
            &want
        ),
        Ok(())
    );
    assert_eq!(bound(&plan), Ok(26));
}

#[test]
fn a_loop_charges_each_entered_round() {
    let plan = program(
        "loop",
        &[],
        region(
            vec![step(
                1,
                "l",
                Op::Loop {
                    rounds: 3,
                    index: n("i"),
                    body: region(vec![step(2, "b", Op::Const(Value::Bool(true)))], None),
                    fold: None,
                },
            )],
            None,
        ),
    );
    // per round: round 5 + const Bool 6 = 11; three rounds 33
    let want = Expected {
        outcome: Outcome::Value(Value::Unit),
        proposal: vec![],
        reads: vec![],
        charge: 33,
    };
    assert_eq!(
        check(
            &plan,
            &admit(&plan),
            &memory(0, &[]),
            &invocation(&[], 0),
            &want
        ),
        Ok(())
    );
    assert_eq!(bound(&plan), Ok(33));
}

#[test]
fn a_comparison_and_guard_charge_operands_and_condition() {
    let plan = program(
        "guard",
        &[],
        region(
            vec![
                u64c(1, "x", 2),
                u64c(2, "y", 2),
                step(3, "e", Op::Cmp(CmpOp::Eq, n("x"), n("y"))),
                step(4, "", Op::Require(n("e"))),
            ],
            Some("e"),
        ),
    );
    // consts 13 + 13, compare 5 + 8 + 8 + 1 = 22, require 5 + 1 = 6: 54
    let want = Expected {
        outcome: Outcome::Value(Value::Bool(true)),
        proposal: vec![],
        reads: vec![],
        charge: 54,
    };
    assert_eq!(
        check(
            &plan,
            &admit(&plan),
            &memory(0, &[]),
            &invocation(&[], 0),
            &want
        ),
        Ok(())
    );
    assert_eq!(bound(&plan), Ok(54));
}

#[test]
fn an_operand_without_a_static_size_has_no_bound() {
    let plan = program(
        "param",
        &["p"],
        region(
            vec![
                u64c(1, "x", 2),
                step(2, "e", Op::Cmp(CmpOp::Eq, n("p"), n("x"))),
            ],
            Some("e"),
        ),
    );
    assert_eq!(bound(&plan), Err(BoundError::Unsized(n("p"))));
    assert_eq!(
        AdmittedContext::admit(&plan, all_capabilities(), versions(), Tariff::ambyte_v3()).err(),
        Some(AdmissionError::Bound(BoundError::Unsized(n("p"))))
    );
}

fn run_charge(plan: &Program) -> u64 {
    crate::evaluate(
        plan,
        &invocation(&[], 0),
        &admit(plan),
        &memory(0, &[]),
        &crate::harness::MemoryIntrinsics,
        &mut crate::schedule::Standard::Source,
    )
    .charge()
}

#[test]
fn failed_arithmetic_charges_its_operands_only() {
    let plan = program(
        "overflow",
        &[],
        region(
            vec![
                u64c(1, "x", u64::MAX),
                u64c(2, "y", 1),
                step(3, "z", Op::Arith(ArithOp::Add, IntTy::U64, n("x"), n("y"))),
            ],
            Some("z"),
        ),
    );
    // consts 13 + 13, the failed add 5 + 8 + 8 = 21: 47; the bound counts the result too (55)
    assert_eq!(run_charge(&plan), 47);
    assert_eq!(bound(&plan), Ok(55));
}

#[test]
fn a_zero_round_loop_and_a_failure_and_a_call() {
    let zero = program(
        "zero",
        &[],
        region(
            vec![step(
                1,
                "l",
                Op::Loop {
                    rounds: 0,
                    index: n("i"),
                    body: region(vec![step(2, "b", Op::Const(Value::Bool(true)))], None),
                    fold: None,
                },
            )],
            None,
        ),
    );
    assert_eq!((run_charge(&zero), bound(&zero)), (0, Ok(0)));
    let fail = program(
        "fail",
        &[],
        region(vec![step(1, "f", Op::Fail(n("nope")))], None),
    );
    assert_eq!((run_charge(&fail), bound(&fail)), (5, Ok(5)));
    let callee = std::rc::Rc::new(crate::ir::Function {
        params: vec![],
        body: region(vec![step(1, "b", Op::Const(Value::Bool(true)))], Some("b")),
    });
    let call = program(
        "call",
        &[],
        region(vec![step(1, "c", Op::Call(callee, vec![]))], Some("c")),
    );
    // call overhead 5 + the callee's const Bool 6
    assert_eq!((run_charge(&call), bound(&call)), (11, Ok(11)));
}

#[test]
fn text_read_from_a_slot_has_no_bound() {
    let plan = program(
        "text",
        &[],
        region(
            vec![step(1, "s", Op::Read(vec![text("a")], Ty::Str))],
            Some("s"),
        ),
    );
    assert!(matches!(bound(&plan), Err(BoundError::Unsized(_))));
}

/// A fold accumulator must stay within its initial shape field by field (`Shape::covers`), not only in
/// total bytes.
#[test]
fn shapes_cover_field_by_field() {
    use crate::ir::Shape;
    let rec = |a: u64, b: u64| {
        Shape::Record(
            [(n("a"), Shape::Leaf(a)), (n("b"), Shape::Leaf(b))]
                .into_iter()
                .collect(),
        )
    };
    assert!(rec(8, 8).covers(&rec(8, 1)));
    assert!(!rec(8, 8).covers(&rec(16, 0)), "same total, a field grew");
    assert!(Shape::Leaf(16).covers(&rec(8, 8)));
}

/// Run under the eight schedules, require one observation, and return its outcome and charge.
fn run_all(plan: &Program, basis: &crate::harness::MemoryBasis) -> (Outcome, u64) {
    let runs: Vec<_> = crate::schedule::Standard::eight()
        .into_iter()
        .map(|(_, mut s)| {
            crate::evaluate(
                plan,
                &invocation(&[], 0),
                &admit(plan),
                basis,
                &crate::harness::MemoryIntrinsics,
                &mut s,
            )
        })
        .collect();
    let first = runs.first().expect("eight schedules");
    assert!(runs.iter().all(|o| o == first), "schedules disagree");
    (first.outcome().clone(), first.charge())
}

fn missing_u64(site: u32, name: &str, key: &str) -> crate::ir::Step {
    step(site, name, Op::Read(vec![text(key)], Ty::Int(IntTy::U64)))
}

fn after_missing(rest: Vec<crate::ir::Step>) -> Program {
    let mut steps = vec![missing_u64(1, "v", "a")];
    steps.extend(rest);
    program("continue", &[], region(steps, None))
}

fn missing_a_only() -> Outcome {
    Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::Missing)])
}

#[test]
fn a_failed_read_still_charges_an_independent_read() {
    let plan = after_missing(vec![missing_u64(2, "w", "b")]);
    let basis = memory(0, &[("b", Ty::Int(IntTy::U64), Value::U64(9))]);
    // missing read of a: 5 + 0 = 5; independent read of b delivers a u64: 5 + 8 = 13: 18
    assert_eq!(run_all(&plan, &basis), (missing_a_only(), 18));
}

#[test]
fn a_failed_read_still_charges_an_independent_branch() {
    let plan = after_missing(vec![
        step(2, "c", Op::Const(Value::Bool(true))),
        step(
            3,
            "r",
            Op::If(
                n("c"),
                region(vec![u64c(4, "one", 1)], Some("one")),
                region(
                    vec![step(5, "no", Op::Const(Value::Bool(false)))],
                    Some("no"),
                ),
            ),
        ),
    ]);
    // missing read 5; const Bool 5 + 1 = 6; selection 5 + 1 = 6; then-arm const u64 5 + 8 = 13,
    // else-arm inactive 0: 30
    assert_eq!(run_all(&plan, &memory(0, &[])), (missing_a_only(), 30));
}

#[test]
fn a_failed_read_still_charges_an_independent_loop() {
    let plan = after_missing(vec![step(
        2,
        "l",
        Op::Loop {
            rounds: 3,
            index: n("i"),
            body: region(vec![step(3, "b", Op::Const(Value::Bool(true)))], None),
            fold: None,
        },
    )]);
    // missing read 5; k = 3 rounds of (round 5 + 0 = 5, const Bool 5 + 1 = 6) = 33: 38
    assert_eq!(run_all(&plan, &memory(0, &[])), (missing_a_only(), 38));
}

#[test]
fn a_read_keyed_by_a_failed_read_is_inactive_and_free() {
    let plan = after_missing(vec![step(
        2,
        "d",
        Op::Read(vec![super::var("v")], Ty::Int(IntTy::U64)),
    )]);
    let basis = memory(0, &[("9", Ty::Int(IntTy::U64), Value::U64(1))]);
    // missing read 5; the dependent read never runs (its key input failed): 0: 5
    assert_eq!(run_all(&plan, &basis), (missing_a_only(), 5));
}

fn two_ints_then(x: Value, y: Value, op: Op) -> Program {
    program(
        "width",
        &[],
        region(
            vec![
                step(1, "x", Op::Const(x)),
                step(2, "y", Op::Const(y)),
                step(3, "z", op),
            ],
            Some("z"),
        ),
    )
}

#[test]
fn integer_events_charge_the_integer_width() {
    let add = |ty, x, y| two_ints_then(x, y, Op::Arith(ArithOp::Add, ty, n("x"), n("y")));
    let i8_add = add(IntTy::I8, Value::I8(2), Value::I8(3));
    // i8: consts 5 + 1 = 6 each; add 5 + 1 + 1 + 1 = 8: 20
    assert_eq!(run_all(&i8_add, &memory(0, &[])).1, 20);
    assert_eq!(bound(&i8_add), Ok(20));
    let u64_add = add(IntTy::U64, Value::U64(2), Value::U64(3));
    // u64: consts 5 + 8 = 13 each; add 5 + 8 + 8 + 8 = 29: 55
    assert_eq!(run_all(&u64_add, &memory(0, &[])).1, 55);
    assert_eq!(bound(&u64_add), Ok(55));

    let cmp = |x, y| two_ints_then(x, y, Op::Cmp(CmpOp::Lt, n("x"), n("y")));
    let i8_cmp = cmp(Value::I8(2), Value::I8(3));
    // i8: consts 6 + 6; compare 5 + 1 + 1 + Bool 1 = 8: 20
    assert_eq!(
        run_all(&i8_cmp, &memory(0, &[])),
        (Outcome::Value(Value::Bool(true)), 20)
    );
    assert_eq!(bound(&i8_cmp), Ok(20));
    let u64_cmp = cmp(Value::U64(2), Value::U64(3));
    // u64: consts 13 + 13; compare 5 + 8 + 8 + Bool 1 = 22: 48
    assert_eq!(
        run_all(&u64_cmp, &memory(0, &[])),
        (Outcome::Value(Value::Bool(true)), 48)
    );
    assert_eq!(bound(&u64_cmp), Ok(48));
}
