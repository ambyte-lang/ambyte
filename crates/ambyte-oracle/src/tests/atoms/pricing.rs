//! The read price of the published `ambyte-tariff/2`: `5 + n` delivered, 5 for an attempt without payload,
//! nothing for an inactive read, and a bound of `5 + M`; and the published table itself.
//!
//! Oracle: Table 1 of `docs/design/ambyte-tariff-2-decision.md`. Charges use a = 5, b = 1 and the prices
//! carried from tariff 1 (const 1, cmp 2, require 1), summed by hand in each comment. Tests that use the
//! draft under the test coefficients a = 7, b = 3 say so in their name: they are not the published tariff.

use super::{
    address, admit, atoms, bytes, check_fields, grant, observe, published, read_guard, read_only,
    test_tariff, typed_atom_versions, Want, DOCUMENT,
};
use crate::atom::TypedAddress;
use crate::context::{AdmissionError, AdmittedContext};
use crate::ir::IntTy;
use crate::ir::{Op, Site, Value};
use crate::observation::{FailureCode, Outcome, ReadDep, Violation};
use crate::ports::{AtomRead, Basis, BasisId, SlotRead};
use crate::static_bound::{program_bound, Bound, BoundError};
use crate::tariff::{AtomReadPrice, Primitive, ReadCoefficients, Tariff, ZeroCoefficient};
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
    // charge: one read of 5 bytes, a + 5b = 5 + 5 = 10
    let want = Want {
        outcome: Outcome::Value(bytes(b"alpha")),
        reads: vec![ReadDep::Atom(at())],
        charge: 10,
    };
    let basis = atoms(&[(at(), b"alpha")]);
    let got = check_fields(
        &plan,
        &admit(&plan, published()),
        &basis,
        &read_at(at()),
        &want,
    );
    assert_eq!(got, Ok(()));
}

#[test]
fn missing_read_costs_the_lookup_only() {
    let plan = read_only(8);
    // charge: one attempt that delivered nothing, a = 5
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::Missing)]),
        reads: vec![ReadDep::AtomAbsent(at())],
        charge: 5,
    };
    let got = check_fields(
        &plan,
        &admit(&plan, published()),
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
    // charge: one attempt that delivered nothing, a = 5; the 5 stored bytes are not charged
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::WrongType)]),
        reads: vec![ReadDep::Atom(asked)],
        charge: 5,
    };
    let basis = atoms(&[(at(), b"alpha")]);
    let got = check_fields(
        &plan,
        &admit(&plan, published()),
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
        &admit(&plan, published()),
        &basis,
        &read_at(at()),
        &want,
    );
    assert_eq!(got, Ok(()));
}

#[test]
fn bound_prices_a_read_at_its_declared_maximum() {
    // bound, M = 8: read a + 8b = 5 + 8 = 13, cmp 2, require 1: 16. Three steps can fail.
    // bound, M = 16: read 5 + 16 = 21, cmp 2, require 1: 24.
    let bound = |max| program_bound(&read_guard(max), &published());
    let expect = |charge| {
        Ok(Bound {
            charge,
            failures: 3,
        })
    };
    assert_eq!((bound(8), bound(16)), (expect(16), expect(24)));
}

#[test]
fn bound_that_overflows_is_refused_at_admission() {
    let plan = read_only(u64::MAX);
    assert_eq!(
        AdmittedContext::admit(&plan, grant(), typed_atom_versions(), published()),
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

/// NOT THE PUBLISHED TARIFF. Under a = 7, b = 3 a five-byte read costs 22, which neither a swapped pair
/// (3 + 7*5 = 38) nor a flat price gives: the lookup fee and the byte price are applied apart.
#[test]
fn draft_under_test_coefficients_prices_the_lookup_and_the_bytes_apart() {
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
    let got = observe(&plan, &admit(&plan, published()), &basis, &read_at(at()))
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

/// Every primitive of the vocabulary. The match has no wildcard, so a new primitive does not compile until
/// it is listed here and the coverage test below sees it.
fn every_primitive() -> Vec<Primitive> {
    let listed = |p: Primitive| match p {
        Primitive::Const
        | Primitive::Arith(IntTy::I8 | IntTy::U64)
        | Primitive::Cmp
        | Primitive::Fail
        | Primitive::Require
        | Primitive::Branch
        | Primitive::LoopRound
        | Primitive::Call
        | Primitive::ReadSlot
        | Primitive::Has
        | Primitive::Write
        | Primitive::ReadAtom => p,
    };
    [
        Primitive::Const,
        Primitive::Arith(IntTy::I8),
        Primitive::Arith(IntTy::U64),
        Primitive::Cmp,
        Primitive::Fail,
        Primitive::Require,
        Primitive::Branch,
        Primitive::LoopRound,
        Primitive::Call,
        Primitive::ReadSlot,
        Primitive::Has,
        Primitive::Write,
        Primitive::ReadAtom,
    ]
    .into_iter()
    .map(listed)
    .collect()
}

#[test]
fn published_tariff_2_is_named_ambyte_tariff_2() {
    assert_eq!(Tariff::ambyte_v2().version(), "ambyte-tariff/2");
}

#[test]
fn published_tariff_2_leaves_no_primitive_unpriced() {
    let tariff = Tariff::ambyte_v2();
    let unpriced: Vec<Primitive> = every_primitive()
        .into_iter()
        .filter(|p| match p {
            Primitive::ReadAtom => tariff.atom_read().is_none(),
            _ => tariff.price(*p).is_none(),
        })
        .collect();
    assert_eq!(unpriced, []);
}

/// Oracle: Table 1 of `docs/design/ambyte-tariff-2-decision.md`, copied by hand.
#[test]
fn published_tariff_2_carries_the_twelve_prices_of_tariff_1_and_reads_at_5_plus_1_per_byte() {
    let tariff = Tariff::ambyte_v2();
    let table = [
        (Primitive::Const, 1),
        (Primitive::Arith(IntTy::I8), 2),
        (Primitive::Arith(IntTy::U64), 3),
        (Primitive::Cmp, 2),
        (Primitive::Fail, 1),
        (Primitive::Require, 1),
        (Primitive::Branch, 2),
        (Primitive::LoopRound, 1),
        (Primitive::Call, 4),
        (Primitive::ReadSlot, 5),
        (Primitive::Has, 4),
        (Primitive::Write, 6),
    ];
    assert_eq!(
        table.map(|(p, _)| tariff.price(p)),
        table.map(|(_, price)| Some(price))
    );
    let read = ReadCoefficients::new(5, 1).expect("positive");
    assert_eq!(
        tariff.atom_read(),
        Some(AtomReadPrice::LookupAndPayload(read))
    );
}
