//! Regression witnesses: the typed-atom profile's run-time rules do not change first-profile results.
//!
//! A first-profile plan can meet a `Bytes` value or a typed address only through a basis adapter that
//! mistags a slot, which the oracle trusts (`gap_a_mistagged_slot_delivers_its_value`). Each expectation is the
//! result of the oracle before the typed-atom rules of flyingrobots/amblicit#386: the call-argument check
//! that refused every non-scalar, the ordering guard that refused `<` and `<=` on `Bytes` or addresses as a
//! violation, and a loop join that collects whatever its rounds return. Charges are from Table 6.

use std::rc::Rc;

use crate::ir::{CmpOp, Function, IntTy, Op, Program, Ty, Value};
use crate::observation::{Outcome, ReadDep, Violation};
use crate::tests::{check_plan, invocation, memory, n, program, region, step, text, Expected};

const U64: Ty = Ty::Int(IntTy::U64);

/// `v = read_U64("x")` at site 1, then `use_step` at site 2, its result the plan's result.
fn after_mistagged_read(use_step: Op) -> Program {
    program(
        "mistagged",
        &[],
        region(
            vec![
                step(1, "v", Op::Read(vec![text("x")], U64)),
                step(2, "r", use_step),
            ],
            Some("r"),
        ),
    )
}

fn violation(why: &str) -> Expected {
    Expected {
        outcome: Outcome::Violation(Violation::MalformedPlan(why.to_owned())),
        proposal: vec![],
        reads: vec![],
        charge: 0,
    }
}

#[test]
fn first_profile_call_with_a_mistagged_address_is_still_a_violation() {
    let ignore = Rc::new(Function {
        params: vec![n("y")],
        body: region(vec![step(1, "one", Op::Const(Value::U64(1)))], Some("one")),
    });
    let plan = after_mistagged_read(Op::Call(ignore, vec![n("v")]));
    let at = crate::tests::atoms::address(1, 2, crate::tests::atoms::DOCUMENT);
    let basis = memory(0, &[("x", U64, Value::Address(at))]);
    let want = violation("call argument at site 2 is not a scalar");
    assert_eq!(
        check_plan(&plan, &basis, &invocation(&[], 0), &want),
        Ok(())
    );
}

#[test]
fn first_profile_ordering_of_a_mistagged_bytes_value_is_still_a_violation() {
    let plan = after_mistagged_read(Op::Cmp(CmpOp::Lt, n("v"), n("v")));
    let basis = memory(0, &[("x", U64, Value::Bytes(b"a".to_vec()))]);
    let want = violation(
        "comparison at site 2 orders Bytes or addresses, which this profile does not define",
    );
    assert_eq!(
        check_plan(&plan, &basis, &invocation(&[], 0), &want),
        Ok(())
    );
}

#[test]
fn first_profile_loop_collecting_a_mistagged_bytes_value_still_returns_the_list() {
    let plan = after_mistagged_read(Op::Loop {
        rounds: 1,
        index: n("i"),
        body: region(vec![], Some("v")),
        fold: None,
    });
    let basis = memory(0, &[("x", U64, Value::Bytes(b"a".to_vec()))]);
    let want = Expected {
        outcome: Outcome::Value(Value::List(vec![Value::Bytes(b"a".to_vec())])),
        proposal: vec![],
        reads: vec![ReadDep::Slot(n("x"))],
        // charge: slot read 5, one round 1: 6
        charge: 6,
    };
    assert_eq!(
        check_plan(&plan, &basis, &invocation(&[], 0), &want),
        Ok(())
    );
}
