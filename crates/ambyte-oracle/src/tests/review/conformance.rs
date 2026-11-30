//! Witnesses that bring the oracle to the specification after the 2026-11-29 reviews: well-formedness rules
//! 6 and 7, scalar key parts and call arguments, canonical slots (Section 2.8), and the price of a loop of
//! zero rounds.
//!
//! Oracle: Sections 2.2, 2.8, 3.4 and 4.3 of the specification, by hand. A violation reports a charge of 0.

use std::rc::Rc;

use super::{c, empty, ensure, none, want, write};
use crate::context::AdmittedContext;
use crate::ir::{Fold, Function, Op, Value};
use crate::observation::{Outcome, Violation};
use crate::tariff::{Primitive, Tariff};
use crate::tests::{
    all_capabilities, check, check_plan, invocation, memory, n, program, region, step, text, var,
    versions,
};

fn malformed(why: &str) -> Outcome {
    Outcome::Violation(Violation::MalformedPlan(n(why)))
}

/// A loop of one round whose result is the list `[1]`, bound to `xs` at site 1.
fn list_step() -> crate::ir::Step {
    let lp = Op::Loop {
        rounds: 1,
        index: n("i"),
        body: region(vec![step(2, "k", c(1))], Some("k")),
        fold: None,
    };
    step(1, "xs", lp)
}

/// Section 3.4: a `List` value is not a key fragment. The oracle rendered it as the empty string.
pub(crate) fn non_scalar_key_part_is_a_violation() -> Result<(), String> {
    let body = vec![
        list_step(),
        step(3, "h", Op::Has(vec![text("slot/"), var("xs")])),
    ];
    let plan = program("list-in-key", &[], region(body, Some("h")));
    check_plan(
        &plan,
        &empty(),
        &none(),
        &want(malformed("key part at site 3 is not a scalar"), 0),
    )
}

/// Section 3.4: a call argument is a scalar. The oracle passed a `List` into the callee.
pub(crate) fn non_scalar_call_argument_is_a_violation() -> Result<(), String> {
    let identity = Rc::new(Function {
        params: vec![n("p")],
        body: region(vec![], Some("p")),
    });
    let body = vec![list_step(), step(3, "r", Op::Call(identity, vec![n("xs")]))];
    let plan = program("list-as-argument", &[], region(body, Some("r")));
    check_plan(
        &plan,
        &empty(),
        &none(),
        &want(malformed("call argument at site 3 is not a scalar"), 0),
    )
}

/// Rule 7 of Section 2.2: a key made only of literal text spells a canonical slot. `buf//head` does not.
/// Nothing runs: the write to `buf/head` is not staged either.
pub(crate) fn non_canonical_literal_key_is_not_well_formed() -> Result<(), String> {
    let body = vec![
        step(1, "one", c(1)),
        step(2, "w1", write(vec![text("buf/head")], "one", &[])),
        step(3, "w2", write(vec![text("buf//head")], "one", &[])),
    ];
    let plan = program("two-spellings", &[], region(body, Some("one")));
    check_plan(
        &plan,
        &empty(),
        &none(),
        &want(malformed("key at site 3 is not a canonical slot"), 0),
    )
}

/// Section 2.8: a key rendered from a value must also be canonical. The empty string after `buf/` gives
/// `buf/`, and a `Str` read from the basis that starts with `/` gives `buf//bad`.
pub(crate) fn non_canonical_rendered_key_is_a_violation() -> Result<(), String> {
    let by_argument = program(
        "key-from-argument",
        &["s"],
        region(
            vec![step(1, "h", Op::Has(vec![text("buf/"), var("s")]))],
            Some("h"),
        ),
    );
    let expected = want(malformed("key at site 1 is not a canonical slot"), 0);
    check_plan(
        &by_argument,
        &empty(),
        &invocation(&[("s", Value::Str(String::new()))], 0),
        &expected,
    )?;
    let by_read = program(
        "key-from-basis",
        &[],
        region(
            vec![
                step(1, "v", Op::Read(vec![text("x")], crate::ir::Ty::Str)),
                step(2, "h", Op::Has(vec![text("buf/"), var("v")])),
            ],
            Some("h"),
        ),
    );
    let basis = memory(0, &[("x", crate::ir::Ty::Str, Value::Str(n("/bad")))]);
    check_plan(
        &by_read,
        &basis,
        &none(),
        &want(malformed("key at site 2 is not a canonical slot"), 0),
    )
}

/// Two independent steps that each render a non-canonical key: every schedule reports the violation at the
/// earlier site, because a violation is chosen by occurrence order, not by which step ran first.
pub(crate) fn first_violation_in_site_order_under_every_schedule() -> Result<(), String> {
    let plan = program(
        "two-bad-keys",
        &["s"],
        region(
            vec![
                step(1, "a", Op::Has(vec![text("buf/"), var("s")])),
                step(2, "b", Op::Has(vec![text("buf/"), var("s")])),
            ],
            Some("a"),
        ),
    );
    check_plan(
        &plan,
        &empty(),
        &invocation(&[("s", Value::Str(String::new()))], 0),
        &want(malformed("key at site 1 is not a canonical slot"), 0),
    )
}

/// Rule 6 of Section 2.2: parameter names are distinct. The oracle let the later binding win.
pub(crate) fn duplicate_parameter_names_are_not_well_formed() -> Result<(), String> {
    let plan = program(
        "duplicate-plan-parameter",
        &["a", "a"],
        region(vec![step(1, "x", c(1))], Some("x")),
    );
    check_plan(
        &plan,
        &empty(),
        &invocation(&[("a", Value::U64(1))], 0),
        &want(malformed("duplicate parameter a"), 0),
    )?;
    let twice = Rc::new(Function {
        params: vec![n("p"), n("p")],
        body: region(vec![], Some("p")),
    });
    let body = vec![
        step(1, "one", c(1)),
        step(2, "r", Op::Call(twice, vec![n("one"), n("one")])),
    ];
    let plan = program("duplicate-function-parameter", &[], region(body, Some("r")));
    check_plan(
        &plan,
        &empty(),
        &none(),
        &want(malformed("duplicate parameter p"), 0),
    )
}

/// Rule 6 of Section 2.2: a fold's index name differs from its accumulator name.
pub(crate) fn fold_index_equal_to_its_accumulator_is_not_well_formed() -> Result<(), String> {
    let lp = Op::Loop {
        rounds: 2,
        index: n("i"),
        body: region(vec![step(3, "k", c(1))], Some("k")),
        fold: Some(Fold {
            acc: n("i"),
            init: n("zero"),
        }),
    };
    let body = vec![step(1, "zero", c(0)), step(2, "r", lp)];
    let plan = program("index-is-accumulator", &[], region(body, Some("r")));
    check_plan(
        &plan,
        &empty(),
        &none(),
        &want(
            malformed("loop at site 2 uses i as both index and accumulator"),
            0,
        ),
    )
}

/// A loop of zero rounds has no round entry, so it charges no round event and needs no round price: not at
/// admission (the bound) and not when its head fires. The oracle looked the price up in both places.
pub(crate) fn loop_of_zero_rounds_needs_no_round_price() -> Result<(), String> {
    let lp = Op::Loop {
        rounds: 0,
        index: n("i"),
        body: region(vec![step(3, "k", c(1))], Some("k")),
        fold: None,
    };
    let plan = program(
        "zero-rounds",
        &[],
        region(vec![step(1, "xs", lp)], Some("xs")),
    );
    let tariff = Tariff::oracle_v1().without(Primitive::LoopRound);
    let ctx = AdmittedContext::admit(&plan, all_capabilities(), versions(), tariff)
        .map_err(|e| format!("admission: {e:?}"))?;
    ensure(ctx.static_bound() == 0, "a loop of zero rounds has bound 0")?;
    // charge: nothing fires that is charged
    check(
        &plan,
        &ctx,
        &empty(),
        &none(),
        &want(Outcome::Value(Value::List(vec![])), 0),
    )
}

mod run {
    crate::tests::witness_tests!(
        non_scalar_key_part_is_a_violation,
        non_scalar_call_argument_is_a_violation,
        non_canonical_literal_key_is_not_well_formed,
        non_canonical_rendered_key_is_a_violation,
        first_violation_in_site_order_under_every_schedule,
        duplicate_parameter_names_are_not_well_formed,
        fold_index_equal_to_its_accumulator_is_not_well_formed,
        loop_of_zero_rounds_needs_no_round_price,
    );
}
