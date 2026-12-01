//! Witnesses of rule TA-Cap (specification Section 1.4): the four cases its rule record owes, through the
//! evaluator with contexts built without the admission helper, so that the evaluator's own check decides.
//!
//! Oracle: TA-Cap's text. A plan with a typed atom read needs the atom-read capability wherever the read is;
//! without it the evaluation is a violation with charge 0, no reads and no proposal. A plan with no typed
//! atom read does not need it. Charges are summed by hand from Tables 6 and 6b.

use std::collections::BTreeSet;

use super::{address, atoms, bytes, observe, published, read_only, typed_atom_versions, DOCUMENT};
use crate::context::{AdmittedContext, Capability};
use crate::ir::{Op, Program, Value};
use crate::observation::{Outcome, ReadDep, Violation};
use crate::tests::{invocation, n, program, region, step};
use crate::Observation;

fn evaluate_with(plan: &Program, grant: &[Capability]) -> Observation {
    let grant: BTreeSet<Capability> = grant.iter().copied().collect();
    let ctx = AdmittedContext::with_bound_unchecked(grant, typed_atom_versions(), published(), 100);
    let at = address(1, 2, DOCUMENT);
    let inv = invocation(&[("address", Value::Address(at))], 0);
    observe(plan, &ctx, &atoms(&[(at, b"alpha")]), &inv).expect("one observation")
}

fn missing_atom_read(got: &Observation) -> (&Outcome, usize, usize, u64) {
    (
        got.outcome(),
        got.reads().len(),
        got.proposal().len(),
        got.charge(),
    )
}

#[test]
fn a_typed_read_with_an_empty_grant_is_a_violation() {
    let got = evaluate_with(&read_only(8), &[]);
    assert_eq!(
        missing_atom_read(&got),
        (
            &Outcome::Violation(Violation::CapabilityNotGranted(Capability::ReadAtoms)),
            0,
            0,
            0
        )
    );
}

#[test]
fn a_typed_read_granted_both_capabilities_is_evaluated() {
    let got = evaluate_with(
        &read_only(8),
        &[Capability::ReadSlots, Capability::ReadAtoms],
    );
    let at = address(1, 2, DOCUMENT);
    // charge: read 5 + 5 bytes: 10
    assert_eq!(
        (got.outcome(), got.reads(), got.charge()),
        (
            &Outcome::Value(bytes(b"alpha")),
            &[ReadDep::Atom(at)][..],
            10
        )
    );
}

#[test]
fn a_typed_atom_plan_without_a_typed_read_needs_no_capability() {
    let plan = program(
        "constant",
        &["address"],
        region(vec![step(1, "one", Op::Const(Value::U64(1)))], Some("one")),
    );
    let got = evaluate_with(&plan, &[]);
    // charge: one constant, 1
    assert_eq!(
        (got.outcome(), got.charge()),
        (&Outcome::Value(Value::U64(1)), 1)
    );
}

#[test]
fn a_typed_read_in_an_unselected_arm_still_needs_the_capability() {
    let read = Op::ReadAtom {
        address: n("address"),
        max_bytes: 8,
    };
    let plan = program(
        "unselected-read",
        &["address"],
        region(
            vec![
                step(1, "no", Op::Const(Value::Bool(false))),
                step(
                    2,
                    "picked",
                    Op::If(
                        n("no"),
                        region(vec![step(3, "y", read)], Some("y")),
                        region(vec![step(4, "z", Op::Const(Value::U64(0)))], Some("z")),
                    ),
                ),
            ],
            Some("picked"),
        ),
    );
    let got = evaluate_with(&plan, &[Capability::ReadSlots]);
    assert_eq!(
        missing_atom_read(&got),
        (
            &Outcome::Violation(Violation::CapabilityNotGranted(Capability::ReadAtoms)),
            0,
            0,
            0
        )
    );
}
