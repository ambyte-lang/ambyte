//! Witnesses of the typed-atom profile's value roles: rules P1, P2 and P4 of the specification's Section 1.5.
//!
//! Oracle: the specification's rules P1 (Tables 1i and 1j, checks S1 to S8, the loop-join rule), P2 and P4,
//! written independently of the oracle. Every expected charge is summed by hand in a comment from Table 6
//! (`ambyte-oracle-tariff/1`, whose prices `ambyte-tariff/2` carries) and Table 6b.

use super::DOCUMENT;
use super::{
    address, admit, atoms, bytes, check_fields, grant, observe, published, read_only,
    typed_atom_versions, Want,
};
use crate::context::{AdmissionError, AdmittedContext};
use crate::ir::{CmpOp, Op, Site, Value};
use crate::observation::{FailureCode, Outcome, ReadDep};
use crate::roles::{RoleCheck, RoleRefusal};
use crate::tests::{invocation, n, occ, program, region, step};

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
