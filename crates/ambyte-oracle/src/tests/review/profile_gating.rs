//! Regression witnesses: the typed-atom profile's run-time rules do not change first-profile results.
//!
//! A first-profile plan could meet a `Bytes` value or a typed address only through a basis adapter that
//! mistags a slot. Since the ruling of 2026-12-05 (ambyte-lang/ambyte#474) that read is the violation
//! `AdapterMistaggedSlot`, so the value never reaches the step that would use it: each witness now shows the
//! adapter fault at site 1, whatever site 2 would have done with the value. The typed-atom rules of
//! flyingrobots/amblicit#386 therefore cannot change a first-profile result along this path.

use std::rc::Rc;

use crate::ir::{CmpOp, Function, IntTy, Op, Program, Site, Ty, Value};
use crate::observation::{Outcome, Violation};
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

/// The adapter fault at the read of site 1 (ruling #474).
fn mistagged() -> Expected {
    Expected {
        outcome: Outcome::Violation(Violation::AdapterMistaggedSlot { site: Site(1) }),
        proposal: vec![],
        reads: vec![],
        charge: 0,
    }
}

#[test]
fn first_profile_call_with_a_mistagged_address_is_an_adapter_violation() {
    let ignore = Rc::new(Function {
        params: vec![n("y")],
        body: region(vec![step(1, "one", Op::Const(Value::U64(1)))], Some("one")),
    });
    let plan = after_mistagged_read(Op::Call(ignore, vec![n("v")]));
    let at = crate::tests::atoms::address(1, 2, crate::tests::atoms::DOCUMENT);
    let basis = memory(0, &[("x", U64, Value::Address(at))]);
    let want = mistagged();
    assert_eq!(
        check_plan(&plan, &basis, &invocation(&[], 0), &want),
        Ok(())
    );
}

#[test]
fn first_profile_ordering_of_a_mistagged_bytes_value_is_an_adapter_violation() {
    let plan = after_mistagged_read(Op::Cmp(CmpOp::Lt, n("v"), n("v")));
    let basis = memory(0, &[("x", U64, Value::Bytes(b"a".to_vec()))]);
    let want = mistagged();
    assert_eq!(
        check_plan(&plan, &basis, &invocation(&[], 0), &want),
        Ok(())
    );
}

#[test]
fn first_profile_loop_collecting_a_mistagged_bytes_value_is_an_adapter_violation() {
    let plan = after_mistagged_read(Op::Loop {
        rounds: 1,
        index: n("i"),
        body: region(vec![], Some("v")),
        fold: None,
    });
    let basis = memory(0, &[("x", U64, Value::Bytes(b"a".to_vec()))]);
    let want = mistagged();
    assert_eq!(
        check_plan(&plan, &basis, &invocation(&[], 0), &want),
        Ok(())
    );
}
