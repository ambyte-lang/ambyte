//! The structure of the adopted read price: `a + b*n` delivered, `a` for an attempt without payload, nothing
//! for an inactive read, and a bound of `a + b*M`.
//!
//! Oracle: Table 1 of the W9 read pricing decision. Charges use the test coefficients a = 7, b = 3 and the
//! prices carried from tariff 1 (const 1, cmp 2, require 1), summed by hand in each comment.

use super::{
    address, admit, atoms, bytes, check_fields, grant, observe, read_guard, read_only, test_tariff,
    typed_atom_versions, Want, DOCUMENT,
};
use crate::atom::TypedAddress;
use crate::context::{AdmissionError, AdmittedContext};
use crate::ir::{Op, Site, Value};
use crate::observation::{FailureCode, Outcome, ReadDep, Violation};
use crate::ports::{AtomRead, Basis, BasisId, SlotRead};
use crate::static_bound::{program_bound, Bound, BoundError};
use crate::tariff::{ReadCoefficients, Tariff, ZeroCoefficient};
use crate::tests::{invocation, n, occ, program, region, step};

fn at() -> TypedAddress {
    address(1, 2, DOCUMENT)
}

fn read_at(target: TypedAddress) -> crate::Invocation {
    invocation(&[("address", Value::Address(target))], 0)
}

#[test]
fn successful_read_costs_the_lookup_plus_each_delivered_byte() {
    let plan = read_only(8);
    // charge: one read of 5 bytes, a + 5b = 7 + 15 = 22
    let want = Want {
        outcome: Outcome::Value(bytes(b"alpha")),
        reads: vec![ReadDep::Atom(at())],
        charge: 22,
    };
    let basis = atoms(&[(at(), b"alpha")]);
    let got = check_fields(
        &plan,
        &admit(&plan, test_tariff()),
        &basis,
        &read_at(at()),
        &want,
    );
    assert_eq!(got, Ok(()));
}

#[test]
fn missing_read_costs_the_lookup_only() {
    let plan = read_only(8);
    // charge: one attempt that delivered nothing, a = 7
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::Missing)]),
        reads: vec![ReadDep::AtomAbsent(at())],
        charge: 7,
    };
    let got = check_fields(
        &plan,
        &admit(&plan, test_tariff()),
        &atoms(&[]),
        &read_at(at()),
        &want,
    );
    assert_eq!(got, Ok(()));
}

#[test]
fn wrong_type_read_costs_the_lookup_only() {
    let asked = address(1, 2, 0xEE);
    let plan = read_only(8);
    // charge: one attempt that delivered nothing, a = 7; the 5 stored bytes are not charged
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::WrongType)]),
        reads: vec![ReadDep::Atom(asked)],
        charge: 7,
    };
    let basis = atoms(&[(at(), b"alpha")]);
    let got = check_fields(
        &plan,
        &admit(&plan, test_tariff()),
        &basis,
        &read_at(asked),
        &want,
    );
    assert_eq!(got, Ok(()));
}

#[test]
fn inactive_read_costs_nothing_and_records_no_dependency() {
    let read = Op::ReadAtom {
        address: n("address"),
        max_bytes: 8,
    };
    let plan = program(
        "guarded-atom-read",
        &["address"],
        region(
            vec![
                step(1, "no", Op::Const(Value::Bool(false))),
                step(2, "", Op::Require(n("no"))),
                step(3, "actual", read),
            ],
            Some("actual"),
        ),
    );
    // charge: const 1 + require 1 = 2; the read at site 3 is inactive, so no lookup fee
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 2, &[], FailureCode::Require)]),
        reads: vec![],
        charge: 2,
    };
    let basis = atoms(&[(at(), b"alpha")]);
    let got = check_fields(
        &plan,
        &admit(&plan, test_tariff()),
        &basis,
        &read_at(at()),
        &want,
    );
    assert_eq!(got, Ok(()));
}

#[test]
fn bound_prices_a_read_at_its_declared_maximum() {
    // bound, M = 8: read a + 8b = 7 + 24 = 31, cmp 2, require 1: 34. Three steps can fail.
    // bound, M = 16: read 7 + 48 = 55, cmp 2, require 1: 58.
    let bound = |max| program_bound(&read_guard(max), &test_tariff());
    let expect = |charge| {
        Ok(Bound {
            charge,
            failures: 3,
        })
    };
    assert_eq!((bound(8), bound(16)), (expect(34), expect(58)));
}

#[test]
fn bound_that_overflows_is_refused_at_admission() {
    let plan = read_only(u64::MAX);
    assert_eq!(
        AdmittedContext::admit(&plan, grant(), typed_atom_versions(), test_tariff()),
        Err(AdmissionError::Bound(BoundError::Overflow))
    );
}

#[test]
fn coefficients_must_both_be_positive() {
    let zero = |a, b| ReadCoefficients::new(a, b).map(|_| ());
    assert_eq!(
        (zero(0, 3), zero(7, 0), zero(7, 3)),
        (Err(ZeroCoefficient), Err(ZeroCoefficient), Ok(()))
    );
}

#[test]
fn draft_tariff_names_itself_a_draft_with_its_coefficients() {
    assert_eq!(
        test_tariff().version(),
        "ambyte-oracle-tariff/2-draft(a=7,b=3)"
    );
    let other = ReadCoefficients::new(11, 2).expect("positive");
    assert_ne!(Tariff::draft_v2(other), test_tariff());
}

/// An adapter that breaks the port's rule: it delivers every stored byte, whatever the bound.
#[derive(Debug)]
struct Unbounded(Vec<u8>);

impl Basis for Unbounded {
    fn id(&self) -> BasisId {
        BasisId(0)
    }
    fn read_slot(&self, _key: &str) -> SlotRead {
        SlotRead::Absent
    }
    fn read_atom(&self, _address: &TypedAddress, _max_bytes: u64) -> AtomRead {
        AtomRead::Payload(self.0.clone())
    }
}

#[test]
fn payload_longer_than_the_maximum_is_never_a_successful_read() {
    let plan = read_only(8);
    let basis = Unbounded(b"nine byte".to_vec());
    let got = observe(&plan, &admit(&plan, test_tariff()), &basis, &read_at(at()))
        .expect("one observation");
    let violation = Violation::AtomExceedsBound {
        site: Site(1),
        max_bytes: 8,
    };
    // A violation that stops a run reports no charge and no reads.
    assert_eq!(
        (got.outcome(), got.reads(), got.charge()),
        (&Outcome::Violation(violation), [].as_slice(), 0)
    );
}
