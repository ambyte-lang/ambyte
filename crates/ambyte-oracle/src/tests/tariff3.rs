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

fn i8c(site: u32, name: &str, v: i8) -> crate::ir::Step {
    step(site, name, Op::Const(Value::I8(v)))
}

/// A comparison of `r` with an `i8` constant, after `steps` produced `r`.
fn compare_result(name: &str, mut steps: Vec<crate::ir::Step>) -> Program {
    steps.push(i8c(90, "k", 1));
    steps.push(step(91, "eq", Op::Cmp(CmpOp::Eq, n("r"), n("k"))));
    program(name, &[], region(steps, Some("eq")))
}

#[test]
fn a_call_branch_or_fold_result_counts_its_type_width() {
    // A value is sized by its type wherever it was produced (Table 1): an `i8` returned by a call, a
    // branch or a fold is 1 byte, not 8, in the events that touch it.
    let callee = std::rc::Rc::new(crate::ir::Function {
        params: vec![],
        body: region(vec![i8c(1, "b", 1)], Some("b")),
    });
    let call = compare_result("call_i8", vec![step(2, "r", Op::Call(callee, vec![]))]);
    // call 5, callee const 5+1 = 6, const 6, compare 5 + 1 + 1 + 1 = 8: 25
    assert_eq!((run_charge(&call), bound(&call)), (25, Ok(25)));
    let branch = compare_result(
        "branch_i8",
        vec![
            step(1, "c", Op::Const(Value::Bool(true))),
            step(
                2,
                "r",
                Op::If(
                    n("c"),
                    region(vec![i8c(3, "one", 1)], Some("one")),
                    region(vec![i8c(4, "two", 2)], Some("two")),
                ),
            ),
        ],
    );
    // const Bool 6, selection 6, arm const 6, const 6, compare 8: 32
    assert_eq!((run_charge(&branch), bound(&branch)), (32, Ok(32)));
    let fold = compare_result(
        "fold_i8",
        vec![
            i8c(1, "init", 1),
            step(
                2,
                "r",
                Op::Loop {
                    rounds: 2,
                    index: n("i"),
                    body: region(vec![i8c(3, "next", 1)], Some("next")),
                    fold: Some(crate::ir::Fold {
                        acc: n("acc"),
                        init: n("init"),
                    }),
                },
            ),
        ],
    );
    // const 6, two rounds of 5 + body const 6 = 22, const 6, compare 8: 42
    assert_eq!((run_charge(&fold), bound(&fold)), (42, Ok(42)));
}

/// A `require` whose failing path builds a reason payload `{ at: n, k: 3u64 }` (flyingrobots/amblicit#446).
/// The oracle has no reason payloads, so this is an arithmetic cross-check of an equivalent program, not
/// oracle confirmation of the payload rule: the payload's one constant is an ordinary step before the
/// guard (it runs on every path here); the local `at: n` costs nothing. The bound and the failing run's
/// charge are both 67, the compiler's `U` increase for the same `let`, `require` and reason in
/// `crates/amblicit-syntax/tests/effect_bound_helpers.rs` (2,741 - 2,674).
#[test]
fn a_failing_require_charges_its_reason_payload_at_the_compiler_bound() {
    let plan = program(
        "reason",
        &[],
        region(
            vec![
                u64c(1, "n", 10),
                u64c(2, "nine", 9),
                step(3, "e", Op::Cmp(CmpOp::Lt, n("n"), n("nine"))),
                u64c(4, "k", 3),
                step(5, "", Op::Require(n("e"))),
            ],
            Some("e"),
        ),
    );
    // consts 13 + 13, compare 5 + 8 + 8 + 1 = 22, payload const 13, require 5 + 1 = 6: 67
    let want = Expected {
        outcome: Outcome::Failures(vec![occ(&[], 5, &[], FailureCode::Require)]),
        proposal: vec![],
        reads: vec![],
        charge: 67,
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
    assert_eq!(bound(&plan), Ok(67));
}

/// A read whose failure arm builds `fx.Counted({ k: 3u64 })` (flyingrobots/amblicit#448). The oracle has
/// no payloads, so this is an arithmetic cross-check of an equivalent program, as for #446: the payload's
/// one constant is an ordinary step (here before the read, so it runs on every path). The bound rises by
/// 13 over `read_plan`, the compiler's `U` increase for the same arm in
/// `crates/amblicit-syntax/tests/obstruction_payloads.rs` (`the_costliest_arm_payload_is_priced`), and
/// the failing run charges the constant and the lookup.
#[test]
fn a_failing_read_arm_charges_its_payload_at_the_compiler_bound() {
    let plan = program(
        "arm",
        &[],
        region(
            vec![
                u64c(1, "k", 3),
                step(2, "v", Op::Read(vec![text("a")], Ty::Int(IntTy::U64))),
            ],
            Some("v"),
        ),
    );
    // payload const 13, then a missing read's lookup 5: 18
    let want = Expected {
        outcome: Outcome::Failures(vec![occ(&[], 2, &[], FailureCode::Missing)]),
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
            &want
        ),
        Ok(())
    );
    assert_eq!(bound(&plan), Ok(13 + 13));
    assert_eq!(bound(&plan).unwrap() - bound(&read_plan()).unwrap(), 13);
}

/// Runs a plan admitted under the effect profile (which holds `ListAt`): its observation.
fn run_effects(plan: &Program) -> crate::observation::Observation {
    let versions = crate::profile::Profile::Effects
        .versions()
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
    let ctx = AdmittedContext::admit(plan, all_capabilities(), versions, Tariff::ambyte_v3())
        .expect("admits under the effect profile");
    crate::evaluate(
        plan,
        &invocation(&[], 0),
        &ctx,
        &memory(0, &[]),
        &crate::harness::MemoryIntrinsics,
        &mut crate::schedule::Standard::Source,
    )
}

fn rec1(field: &str, v: Value) -> Value {
    Value::Record([(n(field), v)].into_iter().collect())
}

/// The value a plan delivers under the effect profile, and its charge; panics on a failure or violation.
fn delivered(plan: &Program) -> (Value, u64) {
    let obs = run_effects(plan);
    match obs.outcome() {
        crate::observation::Outcome::Value(v) => (v.clone(), obs.charge()),
        other => panic!("expected a value, got {other:?}"),
    }
}

/// `ambyte-lang/ambyte#467`: indexing a constant list is bounded. `[7u64]` const 5 + 8 = 13, `0u64` 13,
/// `ListAt` 5 + 8 (index) + 8 (item) = 21: charge and bound 47.
#[test]
fn indexing_a_constant_list_is_bounded() {
    let plan = program(
        "const-list",
        &[],
        region(
            vec![
                step(1, "xs", Op::Const(Value::List(vec![Value::U64(7)]))),
                u64c(2, "i", 0),
                step(3, "x", Op::ListAt(n("xs"), n("i"))),
            ],
            Some("x"),
        ),
    );
    assert_eq!(delivered(&plan), (Value::U64(7), 47));
    assert_eq!(bound(&plan), Ok(47));
}

/// A list nested in a record constant keeps its list shape; indexing its largest item stays in bound.
#[test]
fn indexing_a_list_nested_in_a_record_constant_is_bounded() {
    let plan = program(
        "nested-const-list",
        &[],
        region(
            vec![
                step(
                    1,
                    "r",
                    Op::Const(rec1(
                        "xs",
                        Value::List(vec![Value::Bool(true), Value::U64(7)]),
                    )),
                ),
                step(2, "xs", Op::Project(n("r"), n("xs"))),
                u64c(3, "i", 1),
                step(4, "x", Op::ListAt(n("xs"), n("i"))),
            ],
            Some("x"),
        ),
    );
    let (v, charge) = delivered(&plan);
    assert_eq!(v, Value::U64(7));
    let b = bound(&plan).expect("a nested constant list keeps its list shape");
    assert!(charge <= b, "{charge} > {b}");
}

/// Items of lists and records keep their structure: `[[7u64]][0][0]` and `[{x: 7u64}][0].x` are bounded.
#[test]
fn indexing_into_a_constant_lists_structured_items_is_bounded() {
    let nested = program(
        "list-of-lists",
        &[],
        region(
            vec![
                step(
                    1,
                    "xss",
                    Op::Const(Value::List(vec![Value::List(vec![Value::U64(7)])])),
                ),
                u64c(2, "i", 0),
                step(3, "xs", Op::ListAt(n("xss"), n("i"))),
                step(4, "x", Op::ListAt(n("xs"), n("i"))),
            ],
            Some("x"),
        ),
    );
    let (v, charge) = delivered(&nested);
    assert_eq!(v, Value::U64(7));
    let b = bound(&nested).expect("an item list keeps its list shape");
    assert!(charge <= b, "{charge} > {b}");
    let records = program(
        "list-of-records",
        &[],
        region(
            vec![
                step(
                    1,
                    "rs",
                    Op::Const(Value::List(vec![rec1("x", Value::U64(7))])),
                ),
                u64c(2, "i", 0),
                step(3, "r", Op::ListAt(n("rs"), n("i"))),
                step(4, "x", Op::Project(n("r"), n("x"))),
            ],
            Some("x"),
        ),
    );
    let (v, charge) = delivered(&records);
    assert_eq!(v, Value::U64(7));
    let b = bound(&records).expect("an item record keeps its fields");
    assert!(charge <= b, "{charge} > {b}");
}

/// `ambyte-lang/ambyte#467`: a zero-round collecting loop is an empty list; indexing it is bounded and
/// fails `Missing`: the loop 0, `0u64` 13, the failed `ListAt` 5 + 8 = 13: charge and bound 26.
#[test]
fn indexing_a_zero_round_collecting_loop_is_bounded() {
    let plan = program(
        "zero-collect",
        &[],
        region(
            vec![
                step(
                    1,
                    "xs",
                    Op::Loop {
                        rounds: 0,
                        index: n("j"),
                        body: region(vec![u64c(2, "b", 1)], Some("b")),
                        fold: None,
                    },
                ),
                u64c(3, "i", 0),
                step(4, "x", Op::ListAt(n("xs"), n("i"))),
            ],
            Some("x"),
        ),
    );
    let obs = run_effects(&plan);
    assert!(
        matches!(obs.outcome(), crate::observation::Outcome::Failures(f) if f[0].code == crate::observation::FailureCode::Missing),
        "{:?}",
        obs.outcome()
    );
    assert_eq!((obs.charge(), bound(&plan)), (26, Ok(26)));
}

/// A fold whose constant list accumulator is replaced by a longer list of smaller items stays admitted
/// by its byte bound, as before list constants had a list shape.
#[test]
fn a_fold_over_constant_lists_keeps_its_byte_bound() {
    let plan = program(
        "fold-lists",
        &[],
        region(
            vec![
                step(1, "init", Op::Const(Value::List(vec![Value::U64(7)]))),
                step(
                    2,
                    "out",
                    Op::Loop {
                        rounds: 1,
                        index: n("j"),
                        body: region(
                            vec![step(
                                3,
                                "next",
                                Op::Const(Value::List(vec![Value::Bool(true), Value::Bool(false)])),
                            )],
                            Some("next"),
                        ),
                        fold: Some(crate::ir::Fold {
                            acc: n("acc"),
                            init: n("init"),
                        }),
                    },
                ),
                step(4, "len", Op::ListLen(n("out"))),
            ],
            Some("len"),
        ),
    );
    let (_, charge) = delivered(&plan);
    let b = bound(&plan).expect("the fold keeps its byte bound");
    assert!(charge <= b, "{charge} > {b}");
}

/// A heterogeneous list constant is charged its logical bytes, not its item count times its largest
/// item: `[true, 7u64]` is 1 + 8 = 9 bytes, const 5 + 9 = 14: charge and bound 14.
#[test]
fn a_heterogeneous_list_constant_is_bounded_by_its_logical_bytes() {
    let plan = program(
        "mixed-const-list",
        &[],
        region(
            vec![step(
                1,
                "xs",
                Op::Const(Value::List(vec![Value::Bool(true), Value::U64(7)])),
            )],
            Some("xs"),
        ),
    );
    assert_eq!(delivered(&plan).1, 14);
    assert_eq!(bound(&plan), Ok(14));
}

fn mixed() -> Value {
    Value::List(vec![Value::Bool(true), Value::U64(7)])
}

/// Every later event over a heterogeneous list constant is charged and bounded by its logical bytes (9),
/// as on `main` before list constants had a list shape: writing `{xs: [true, 7u64]}` is const 5 + 9 = 14
/// and write 5 + 9 = 14: 28.
#[test]
fn writing_a_heterogeneous_list_constant_keeps_main_s_bound() {
    let plan = program(
        "write-mixed",
        &[],
        region(
            vec![
                step(1, "r", Op::Const(rec1("xs", mixed()))),
                step(
                    2,
                    "w",
                    Op::Write {
                        key: vec![text("b")],
                        value: n("r"),
                        ty: Ty::Record,
                        after: vec![],
                    },
                ),
            ],
            None,
        ),
    );
    assert_eq!(run_effects(&plan).charge(), 28);
    assert_eq!(bound(&plan), Ok(28));
}

/// Projecting the list out of `{xs: [true, 7u64]}`: const 14, project 5 + 9 (whole) + 9 (field) = 23: 37.
#[test]
fn projecting_a_heterogeneous_list_constant_keeps_main_s_bound() {
    let plan = program(
        "project-mixed",
        &[],
        region(
            vec![
                step(1, "r", Op::Const(rec1("xs", mixed()))),
                step(2, "xs", Op::Project(n("r"), n("xs"))),
            ],
            Some("xs"),
        ),
    );
    assert_eq!(delivered(&plan), (mixed(), 37));
    assert_eq!(bound(&plan), Ok(37));
}

/// A branch whose arms are heterogeneous list constants, wrapped in a record: condition 6, select
/// 5 + 1 = 6, arm 14, record 5 + 9 = 14: 40.
#[test]
fn a_branch_over_heterogeneous_list_constants_keeps_main_s_bound() {
    let arm = || region(vec![step(3, "a", Op::Const(mixed()))], Some("a"));
    let plan = program(
        "branch-mixed",
        &[],
        region(
            vec![
                step(1, "c", Op::Const(Value::Bool(true))),
                step(2, "l", Op::If(n("c"), arm(), arm())),
                step(4, "r", Op::RecordLit(vec![(n("xs"), n("l"))])),
            ],
            Some("r"),
        ),
    );
    assert_eq!(delivered(&plan), (rec1("xs", mixed()), 40));
    assert_eq!(bound(&plan), Ok(40));
}

/// A branch joining a heterogeneous list constant with an uncapped empty collecting loop keeps the
/// constant's logical bytes: condition 6, select 6, the costlier arm (the constant) 14, record 5 + 9 = 14
/// and write 5 + 9 = 14: 54, as on `main`.
#[test]
fn a_branch_joining_a_list_constant_with_a_collecting_loop_keeps_main_s_bound() {
    let then_arm = region(vec![step(3, "a", Op::Const(mixed()))], Some("a"));
    let else_arm = region(
        vec![step(
            4,
            "e",
            Op::Loop {
                rounds: 0,
                index: n("j"),
                body: region(vec![step(5, "b", Op::Const(Value::Bool(true)))], Some("b")),
                fold: None,
            },
        )],
        Some("e"),
    );
    let plan = program(
        "branch-collect",
        &[],
        region(
            vec![
                step(1, "c", Op::Const(Value::Bool(true))),
                step(2, "l", Op::If(n("c"), then_arm, else_arm)),
                step(6, "r", Op::RecordLit(vec![(n("xs"), n("l"))])),
                step(
                    7,
                    "w",
                    Op::Write {
                        key: vec![text("b")],
                        value: n("r"),
                        ty: Ty::Record,
                        after: vec![],
                    },
                ),
            ],
            None,
        ),
    );
    assert_eq!(run_effects(&plan).charge(), 54);
    assert_eq!(bound(&plan), Ok(54));
}

/// Run under the eight standard schedules, require one observation, and return its outcome and charge.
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

fn read_u64(site: u32, name: &str, key: &str) -> crate::ir::Step {
    step(site, name, Op::Read(vec![text(key)], Ty::Int(IntTy::U64)))
}

/// A read of the slot `a` (missing in every basis below) at site 1, then `rest`.
fn after_missing(rest: Vec<crate::ir::Step>) -> Program {
    let mut steps = vec![read_u64(1, "v", "a")];
    steps.extend(rest);
    program("continue", &[], region(steps, None))
}

fn missing_a_only() -> Outcome {
    Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::Missing)])
}

#[test]
fn a_failed_read_still_charges_an_independent_read() {
    let plan = after_missing(vec![read_u64(2, "w", "b")]);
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

#[test]
fn an_i8_add_charges_one_byte_per_operand_and_result() {
    let plan = program(
        "i8_add",
        &[],
        region(
            vec![
                i8c(1, "x", 2),
                i8c(2, "y", 3),
                step(3, "z", Op::Arith(ArithOp::Add, IntTy::I8, n("x"), n("y"))),
            ],
            Some("z"),
        ),
    );
    // consts 5 + 1 = 6 each; add 5 + 1 + 1 + 1 = 8: 20 (the u64 add is 55, arithmetic_charges_...)
    assert_eq!(
        run_all(&plan, &memory(0, &[])),
        (Outcome::Value(Value::I8(5)), 20)
    );
    assert_eq!(bound(&plan), Ok(20));
}
