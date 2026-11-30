//! Witnesses of the typed-atom profile's value roles and version sets: rules P1, P2, P4 and P5 of the
//! specification's Section 1.5, the inherited named-`require` check and the shared binding rule, and the
//! boundary between checked admission and the unchecked interface.
//!
//! Oracle: the specification's rules P1 (Tables 1i and 1j, checks S1 to S8, the loop-join rule), P2 and P4,
//! written independently of the oracle. Every expected charge is summed by hand in a comment from Table 6
//! (`ambyte-oracle-tariff/1`, whose prices `ambyte-tariff/2` carries) and Table 6b.

use super::DOCUMENT;
use super::{
    address, admit, atoms, bytes, check_fields, grant, observe, published, read_only,
    typed_atom_versions, Want,
};
use crate::context::{AdmissionError, AdmittedContext, Capability};
use crate::ir::{ArithOp, CmpOp, IntTy, Op, Program, Region, Site, Ty, Value};
use crate::observation::{FailureCode, Outcome, ReadDep};
use crate::roles::{RoleCheck, RoleRefusal};
use crate::tariff::Tariff;
use crate::tests::{invocation, n, occ, program, region, step, text, var};

/// Admission of `plan` under the typed-atom profile and the published tariff.
fn admission(plan: &crate::ir::Program) -> Result<AdmittedContext, AdmissionError> {
    AdmittedContext::admit(plan, grant(), typed_atom_versions(), published())
}

fn refused(check: RoleCheck, site: u32) -> Result<AdmittedContext, AdmissionError> {
    Err(AdmissionError::Role(RoleRefusal {
        check,
        site: Site(site),
    }))
}

fn read_atom(address: &str) -> Op {
    Op::ReadAtom {
        address: n(address),
        max_bytes: 8,
    }
}

// P2: comparisons.

#[test]
fn ordering_comparison_of_two_address_arguments_fails_with_operand_type() {
    let plan = program(
        "address-less-than",
        &["a", "b"],
        region(
            vec![step(1, "lt", Op::Cmp(CmpOp::Lt, n("a"), n("b")))],
            Some("lt"),
        ),
    );
    let (a, b) = (address(1, 2, DOCUMENT), address(1, 3, DOCUMENT));
    let inv = invocation(&[("a", Value::Address(a)), ("b", Value::Address(b))], 0);
    // P2: no operator applies to a typed address; reaching firing, it is `operand_type`.
    // charge: one comparison, 2
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::OperandType)]),
        reads: vec![],
        charge: 2,
    };
    assert_eq!(
        check_fields(&plan, &admit(&plan, published()), &atoms(&[]), &inv, &want),
        Ok(())
    );
}

#[test]
fn ordering_a_typed_read_value_is_refused_at_admission() {
    let plan = program(
        "read-less-than-itself",
        &["address"],
        region(
            vec![
                step(1, "actual", read_atom("address")),
                step(2, "lt", Op::Cmp(CmpOp::Lt, n("actual"), n("actual"))),
            ],
            Some("lt"),
        ),
    );
    // S6: `actual` has evident kind `Bytes`, and `<` does not apply to `Bytes`.
    assert_eq!(
        admission(&plan),
        refused(RoleCheck::UnsupportedComparison, 2)
    );
}

#[test]
fn comparing_an_address_constant_is_refused_at_admission() {
    let at = address(1, 2, DOCUMENT);
    let plan = program(
        "address-equals-itself",
        &[],
        region(
            vec![
                step(1, "k", Op::Const(Value::Address(at))),
                step(2, "same", Op::Cmp(CmpOp::Eq, n("k"), n("k"))),
            ],
            Some("same"),
        ),
    );
    // S6: no comparison applies to an operand of evident kind typed address.
    assert_eq!(
        admission(&plan),
        refused(RoleCheck::UnsupportedComparison, 2)
    );
}

#[test]
fn equality_of_a_typed_read_value_is_admitted() {
    let plan = program(
        "read-equals-itself",
        &["address"],
        region(
            vec![
                step(1, "actual", read_atom("address")),
                step(2, "same", Op::Cmp(CmpOp::Eq, n("actual"), n("actual"))),
            ],
            Some("same"),
        ),
    );
    // Positive control for S6: `=` applies to `Bytes` (TA-Values). Bound: read 5 + 8, comparison 2: 15.
    assert_eq!(admission(&plan).map(|ctx| ctx.static_bound()), Ok(15));
    let at = address(1, 2, DOCUMENT);
    let want = Want {
        outcome: Outcome::Value(Value::Bool(true)),
        reads: vec![ReadDep::Atom(at)],
        // charge: read 5 + 5 bytes, comparison 2: 12
        charge: 12,
    };
    let inv = invocation(&[("address", Value::Address(at))], 0);
    assert_eq!(
        check_fields(
            &plan,
            &admit(&plan, published()),
            &atoms(&[(at, b"alpha")]),
            &inv,
            &want
        ),
        Ok(())
    );
}

// P4: a read operand that is not a typed address.

#[test]
fn a_u64_argument_as_the_read_operand_is_a_violation_reported_alone() {
    let plan = read_only(8);
    let inv = invocation(&[("address", Value::U64(3))], 0);
    let at = address(1, 2, DOCUMENT);
    let got = observe(
        &plan,
        &admit(&plan, published()),
        &atoms(&[(at, b"alpha")]),
        &inv,
    )
    .expect("one observation");
    // P4: a violation of Section 4.3, alone: no reads, no proposal, charge 0. Its name is not normative.
    assert!(
        matches!(got.outcome(), Outcome::Violation(_)),
        "got {:?}",
        got.outcome()
    );
    assert_eq!(
        (got.reads(), got.proposal().len(), got.charge()),
        (&[][..], 0, 0)
    );
}

#[test]
fn a_u64_constant_as_the_read_operand_is_refused_at_admission() {
    let plan = program(
        "read-a-number",
        &[],
        region(
            vec![
                step(1, "k", Op::Const(Value::U64(3))),
                step(2, "actual", read_atom("k")),
            ],
            Some("actual"),
        ),
    );
    // S5: the operand's evident kind is a first-profile value, not a typed address.
    assert_eq!(
        admission(&plan),
        refused(RoleCheck::NonAddressReadOperand, 2)
    );
}

#[test]
fn a_typed_read_value_as_the_read_operand_is_refused_at_admission() {
    let plan = program(
        "read-a-read",
        &["address"],
        region(
            vec![
                step(1, "first", read_atom("address")),
                step(2, "second", read_atom("first")),
            ],
            Some("second"),
        ),
    );
    // S5: `first` has evident kind `Bytes`.
    assert_eq!(
        admission(&plan),
        refused(RoleCheck::NonAddressReadOperand, 2)
    );
}

#[test]
fn an_address_constant_as_the_read_operand_is_admitted_and_read() {
    let at = address(1, 2, DOCUMENT);
    let plan = program(
        "read-a-constant-address",
        &[],
        region(
            vec![
                step(1, "k", Op::Const(Value::Address(at))),
                step(2, "actual", read_atom("k")),
            ],
            Some("actual"),
        ),
    );
    let want = Want {
        outcome: Outcome::Value(bytes(b"alpha")),
        reads: vec![ReadDep::Atom(at)],
        // charge: constant 1, read 5 + 5 bytes: 11
        charge: 11,
    };
    assert_eq!(
        check_fields(
            &plan,
            &admit(&plan, published()),
            &atoms(&[(at, b"alpha")]),
            &invocation(&[], 0),
            &want
        ),
        Ok(())
    );
}

// P1: checks S1 to S4, S7 and S8, and their run-time counterparts.

/// Every capability, so a refusal can only come from a role check.
fn all_capabilities() -> std::collections::BTreeSet<Capability> {
    [
        Capability::ReadSlots,
        Capability::WriteSlots,
        Capability::ReadAtoms,
    ]
    .into_iter()
    .collect()
}

fn admission_with_slots(plan: &Program) -> Result<AdmittedContext, AdmissionError> {
    AdmittedContext::admit(plan, all_capabilities(), typed_atom_versions(), published())
}

/// A plan whose step at site 2 uses `name`, after `name` is bound at site 1 by a typed read of `address`
/// (`from_read`), or with `name` a plan parameter.
fn using(name_from_read: bool, use_step: Op) -> Program {
    let mut steps = Vec::new();
    let params: &[&str] = if name_from_read {
        steps.push(step(1, "v", read_atom("address")));
        &["address"]
    } else {
        &["v"]
    };
    // Section 2.2: a `require` binds no name.
    let name = if use_step.binds_name() { "use" } else { "" };
    steps.push(step(2, name, use_step));
    program("role-use", params, region(steps, None))
}

fn key_use() -> Op {
    Op::Has(vec![text("buf/"), var("v")])
}

fn condition_use() -> Op {
    Op::Require(n("v"))
}

fn written_use() -> Op {
    Op::Write {
        key: vec![text("out")],
        value: n("v"),
        ty: Ty::Int(IntTy::U64),
        after: vec![],
    }
}

fn arithmetic_use() -> Op {
    Op::Arith(ArithOp::Add, IntTy::U64, n("v"), n("v"))
}

/// Evaluate a parameter-fed plan, admitted with every capability, with `v` a `Bytes` argument.
fn with_bytes_argument(plan: &Program) -> crate::Observation {
    let ctx = admission_with_slots(plan).expect("the parameter-fed plan is admitted");
    observe(
        plan,
        &ctx,
        &atoms(&[]),
        &invocation(&[("v", bytes(b"alpha"))], 0),
    )
    .expect("one observation")
}

/// A violation reported alone: no reads, no proposal, charge 0. Its name is not normative.
fn assert_violation_alone(got: &crate::Observation) {
    assert!(
        matches!(got.outcome(), Outcome::Violation(_)),
        "got {:?}",
        got.outcome()
    );
    assert_eq!(
        (got.reads(), got.proposal().len(), got.charge()),
        (&[][..], 0, 0)
    );
}

#[test]
fn a_bytes_slot_read_is_refused_at_admission() {
    let plan = program(
        "bytes-slot",
        &[],
        region(
            vec![step(1, "v", Op::Read(vec![text("x")], Ty::Bytes))],
            Some("v"),
        ),
    );
    assert_eq!(
        admission_with_slots(&plan),
        refused(RoleCheck::BytesSlotType, 1)
    );
}

#[test]
fn a_u64_slot_read_is_admitted() {
    let plan = program(
        "u64-slot",
        &[],
        region(
            vec![step(1, "v", Op::Read(vec![text("x")], Ty::Int(IntTy::U64)))],
            Some("v"),
        ),
    );
    // Positive control for S1 with a legal slot type. Bound: one slot read, 5.
    assert_eq!(admission_with_slots(&plan).map(|c| c.static_bound()), Ok(5));
}

#[test]
fn a_typed_read_value_in_a_key_is_refused_at_admission() {
    assert_eq!(
        admission_with_slots(&using(true, key_use())),
        refused(RoleCheck::NewKindInKey, 2)
    );
}

#[test]
fn a_typed_read_value_as_a_condition_is_refused_at_admission() {
    assert_eq!(
        admission_with_slots(&using(true, condition_use())),
        refused(RoleCheck::NewKindCondition, 2)
    );
}

#[test]
fn a_typed_read_value_as_a_written_value_is_refused_at_admission() {
    assert_eq!(
        admission_with_slots(&using(true, written_use())),
        refused(RoleCheck::NewKindWritten, 2)
    );
}

#[test]
fn a_typed_read_value_in_arithmetic_is_refused_at_admission() {
    assert_eq!(
        admission_with_slots(&using(true, arithmetic_use())),
        refused(RoleCheck::NewKindArithmetic, 2)
    );
}

#[test]
fn a_bytes_argument_in_a_key_is_a_violation_reported_alone() {
    assert_violation_alone(&with_bytes_argument(&using(false, key_use())));
}

#[test]
fn a_bytes_argument_as_a_condition_is_a_violation_reported_alone() {
    assert_violation_alone(&with_bytes_argument(&using(false, condition_use())));
}

#[test]
fn a_bytes_argument_as_a_written_value_is_a_violation_reported_alone() {
    assert_violation_alone(&with_bytes_argument(&using(false, written_use())));
}

#[test]
fn a_bytes_argument_in_arithmetic_fails_with_operand_type() {
    let got = with_bytes_argument(&using(false, arithmetic_use()));
    // E-Arith: an operand not of type U64 is `operand_type`. charge: one U64 addition, 3
    assert_eq!(
        (got.outcome(), got.charge()),
        (
            &Outcome::Failures(vec![occ(&[], 2, &[], FailureCode::OperandType)]),
            3
        )
    );
}

/// `L = loop_{rounds} i { body }` without a fold, its join the plan's result.
fn collecting(params: &[&str], rounds: u32, body: Region) -> Program {
    let lp = Op::Loop {
        rounds,
        index: n("i"),
        body,
        fold: None,
    };
    program(
        "collect",
        params,
        region(vec![step(1, "list", lp)], Some("list")),
    )
}

#[test]
fn a_loop_collecting_a_typed_read_value_is_refused_at_admission() {
    let body = region(vec![step(2, "y", read_atom("address"))], Some("y"));
    // S8: the round result `y` has evident kind `Bytes`.
    assert_eq!(
        admission(&collecting(&["address"], 1, body)),
        refused(RoleCheck::NewKindListElement, 1)
    );
}

#[test]
fn a_list_constant_holding_bytes_is_refused_at_admission() {
    let plan = program(
        "bytes-list",
        &[],
        region(
            vec![step(1, "k", Op::Const(Value::List(vec![bytes(b"a")])))],
            Some("k"),
        ),
    );
    assert_eq!(admission(&plan), refused(RoleCheck::NewKindListElement, 1));
}

#[test]
fn a_list_constant_of_u64_is_admitted() {
    let plan = program(
        "u64-list",
        &[],
        region(
            vec![step(1, "k", Op::Const(Value::List(vec![Value::U64(1)])))],
            Some("k"),
        ),
    );
    // Positive control for S8's literal case. Bound: one constant, 1.
    assert_eq!(admission(&plan).map(|c| c.static_bound()), Ok(1));
}

fn collect_argument(argument: Value) -> crate::Observation {
    let plan = collecting(&["p"], 1, region(vec![], Some("p")));
    let ctx = admission(&plan).expect("a parameter-fed loop is admitted");
    observe(&plan, &ctx, &atoms(&[]), &invocation(&[("p", argument)], 0)).expect("one observation")
}

#[test]
fn a_loop_collecting_a_bytes_argument_is_a_violation_reported_alone() {
    assert_violation_alone(&collect_argument(bytes(b"alpha")));
}

#[test]
fn a_loop_collecting_an_address_argument_is_a_violation_reported_alone() {
    assert_violation_alone(&collect_argument(Value::Address(address(1, 2, DOCUMENT))));
}

#[test]
fn a_loop_collecting_bytes_then_u64_is_a_violation_reported_alone() {
    // Round 0 returns the `Bytes` parameter `p`, round 1 the `U64` parameter `q`.
    let pick = Op::If(
        n("first"),
        region(vec![], Some("p")),
        region(vec![], Some("q")),
    );
    let body = region(
        vec![
            step(2, "zero", Op::Const(Value::U64(0))),
            step(3, "first", Op::Cmp(CmpOp::Eq, n("i"), n("zero"))),
            step(4, "round", pick),
        ],
        Some("round"),
    );
    let plan = collecting(&["p", "q"], 2, body);
    let ctx = admission(&plan).expect("admitted: no evident new kind");
    let inv = invocation(&[("p", bytes(b"a")), ("q", Value::U64(1))], 0);
    assert_violation_alone(&observe(&plan, &ctx, &atoms(&[]), &inv).expect("one observation"));
}

// P1, Table 1j: arguments of the new kinds in a call.

/// `f(x) { y = read_atom(x, 8); y }`, called at site 1 with `argument`.
fn read_in_callee(argument_step: Option<Value>) -> Program {
    let callee = std::rc::Rc::new(crate::ir::Function {
        params: vec![n("x")],
        body: region(vec![step(1, "y", read_atom("x"))], Some("y")),
    });
    let mut steps = Vec::new();
    let params: &[&str] = match argument_step {
        Some(v) => {
            steps.push(step(1, "k", Op::Const(v)));
            &[]
        }
        None => &["k"],
    };
    steps.push(step(2, "r", Op::Call(callee, vec![n("k")])));
    program("read-in-callee", params, region(steps, Some("r")))
}

#[test]
fn an_address_constant_passed_to_a_call_is_read_by_the_callee() {
    let at = address(1, 2, DOCUMENT);
    let plan = read_in_callee(Some(Value::Address(at)));
    let want = Want {
        outcome: Outcome::Value(bytes(b"alpha")),
        reads: vec![ReadDep::Atom(at)],
        // charge: constant 1, call 4, read 5 + 5 bytes: 15
        charge: 15,
    };
    assert_eq!(
        check_fields(
            &plan,
            &admit(&plan, published()),
            &atoms(&[(at, b"alpha")]),
            &invocation(&[], 0),
            &want
        ),
        Ok(())
    );
}

#[test]
fn an_address_argument_passed_to_a_call_is_read_by_the_callee() {
    let at = address(1, 2, DOCUMENT);
    let plan = read_in_callee(None);
    let want = Want {
        outcome: Outcome::Value(bytes(b"alpha")),
        reads: vec![ReadDep::Atom(at)],
        // charge: call 4, read 5 + 5 bytes: 14
        charge: 14,
    };
    let inv = invocation(&[("k", Value::Address(at))], 0);
    assert_eq!(
        check_fields(
            &plan,
            &admit(&plan, published()),
            &atoms(&[(at, b"alpha")]),
            &inv,
            &want
        ),
        Ok(())
    );
}

#[test]
fn a_bytes_argument_passed_to_a_call_is_returned() {
    let callee = std::rc::Rc::new(crate::ir::Function {
        params: vec![n("x")],
        body: region(vec![], Some("x")),
    });
    let plan = program(
        "return-bytes",
        &["p"],
        region(
            vec![step(1, "r", Op::Call(callee, vec![n("p")]))],
            Some("r"),
        ),
    );
    let want = Want {
        outcome: Outcome::Value(bytes(b"alpha")),
        reads: vec![],
        // charge: call 4
        charge: 4,
    };
    let inv = invocation(&[("p", bytes(b"alpha"))], 0);
    assert_eq!(
        check_fields(&plan, &admit(&plan, published()), &atoms(&[]), &inv, &want),
        Ok(())
    );
}

// P5: version sets.

#[test]
fn a_fully_pinned_mixed_version_set_without_a_typed_read_is_refused() {
    use crate::profile::{OBSERVATION_KEY, PLAN_KEY, PRIMITIVES_KEY};
    let plan = program(
        "constant",
        &[],
        region(vec![step(1, "one", Op::Const(Value::U64(1)))], Some("one")),
    );
    // Plan format 2 and primitives 2 are the typed-atom profile's; observation encoding 0 is the first's.
    let mixed = [
        (PLAN_KEY, "2"),
        (PRIMITIVES_KEY, "2"),
        (OBSERVATION_KEY, "0"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    let got = AdmittedContext::admit(&plan, grant(), mixed, published());
    assert!(
        matches!(got, Err(AdmissionError::Versions(_))),
        "got {got:?}"
    );
}

// The boundary between checked admission and the unchecked interface.

#[test]
fn the_unchecked_interface_evaluates_a_plan_that_admission_refuses() {
    let forbidden = region(
        vec![
            step(4, "a", Op::Const(bytes(b"a"))),
            step(5, "b", Op::Const(bytes(b"b"))),
            step(6, "lt", Op::Cmp(CmpOp::Lt, n("a"), n("b"))),
        ],
        Some("lt"),
    );
    let selected = region(vec![step(3, "one", Op::Const(Value::U64(1)))], Some("one"));
    let plan = program(
        "unselected-forbidden-arm",
        &[],
        region(
            vec![
                step(1, "yes", Op::Const(Value::Bool(true))),
                step(2, "picked", Op::If(n("yes"), selected, forbidden)),
            ],
            Some("picked"),
        ),
    );
    // Checked admission: S6 refuses the plan for the comparison in the arm that would not be selected.
    assert_eq!(
        admission(&plan),
        refused(RoleCheck::UnsupportedComparison, 6)
    );
    // Unchecked interface (specification Section 1.5, "Unchecked entry"): outside the admitted path; the
    // selected arm fires. charge: constant 1, branch 2, constant 1: 4
    let ctx =
        AdmittedContext::with_bound_unchecked(grant(), typed_atom_versions(), published(), 100);
    let got = observe(&plan, &ctx, &atoms(&[]), &invocation(&[], 0)).expect("one observation");
    assert_eq!(
        (got.outcome(), got.charge()),
        (&Outcome::Value(Value::U64(1)), 4)
    );
}

#[test]
fn a_typed_atom_context_with_tariff_1_is_refused() {
    let plan = program(
        "constant",
        &[],
        region(vec![step(1, "one", Op::Const(Value::U64(1)))], Some("one")),
    );
    // P5: the typed-atom version set pins `ambyte-tariff/2` (TA-Scope).
    let got = AdmittedContext::admit(&plan, grant(), typed_atom_versions(), Tariff::oracle_v1());
    assert_eq!(
        got,
        Err(AdmissionError::TariffNotInProfile(
            "ambyte-oracle-tariff/1".to_owned()
        ))
    );
}

#[test]
fn a_typed_atom_context_with_the_published_tariff_is_admitted() {
    let plan = program(
        "constant",
        &[],
        region(vec![step(1, "one", Op::Const(Value::U64(1)))], Some("one")),
    );
    // Positive control. Bound: one constant, 1.
    assert_eq!(admission(&plan).map(|c| c.static_bound()), Ok(1));
}

// The role walk binds names as the evaluator does.

#[test]
fn a_named_require_is_refused_at_admission() {
    let plan = program(
        "named-require",
        &[],
        region(
            vec![
                step(1, "x", Op::Const(bytes(b"a"))),
                step(2, "ok", Op::Const(Value::Bool(true))),
                // Section 2.2: a `require` binds no name. The evaluator does not bind this one.
                step(3, "x", Op::Require(n("ok"))),
                step(4, "lt", Op::Cmp(CmpOp::Lt, n("x"), n("x"))),
            ],
            Some("lt"),
        ),
    );
    assert_eq!(admission(&plan), refused(RoleCheck::NamedRequire, 3));
}

#[test]
fn an_empty_named_bytes_constant_keeps_its_evident_kind() {
    let plan = program(
        "empty-name",
        &[],
        region(
            vec![
                // The evaluator binds every step but a `require`, under its name, even an empty one.
                step(1, "", Op::Const(bytes(b"a"))),
                step(2, "lt", Op::Cmp(CmpOp::Lt, n(""), n(""))),
            ],
            Some("lt"),
        ),
    );
    assert_eq!(
        admission(&plan),
        refused(RoleCheck::UnsupportedComparison, 2)
    );
}

// Branch witnesses for S1 (write), S8 (an address in a list literal) and S3 (an `if` condition).

#[test]
fn a_bytes_slot_write_is_refused_at_admission() {
    let plan = program(
        "bytes-slot-write",
        &["v"],
        region(
            vec![step(
                1,
                "w",
                Op::Write {
                    key: vec![text("x")],
                    value: n("v"),
                    ty: Ty::Bytes,
                    after: vec![],
                },
            )],
            None,
        ),
    );
    assert_eq!(
        admission_with_slots(&plan),
        refused(RoleCheck::BytesSlotType, 1)
    );
}

#[test]
fn a_list_constant_holding_an_address_is_refused_at_admission() {
    let at = address(1, 2, DOCUMENT);
    let plan = program(
        "address-list",
        &[],
        region(
            vec![step(
                1,
                "k",
                Op::Const(Value::List(vec![Value::Address(at)])),
            )],
            Some("k"),
        ),
    );
    assert_eq!(admission(&plan), refused(RoleCheck::NewKindListElement, 1));
}

#[test]
fn a_typed_read_value_as_an_if_condition_is_refused_at_admission() {
    let arm = || region(vec![], None);
    let plan = program(
        "read-as-if-condition",
        &["address"],
        region(
            vec![
                step(1, "v", read_atom("address")),
                step(2, "picked", Op::If(n("v"), arm(), arm())),
            ],
            None,
        ),
    );
    assert_eq!(admission(&plan), refused(RoleCheck::NewKindCondition, 2));
}
