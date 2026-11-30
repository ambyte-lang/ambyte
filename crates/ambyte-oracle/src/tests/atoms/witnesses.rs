//! The discriminating witnesses of the W9 read pricing decision, Table 4, under the published
//! `ambyte-tariff/2`.
//!
//! Oracle: Tables 1 and 4 of `docs/design/ambyte-tariff-2-decision.md`. Every charge and bound is summed by
//! hand from the full event inventory under a = 5, b = 1 and the carried prices cmp 2 and require 1. The
//! inventory of the guarded read is three events: the read at site 1, the comparison at site 2 and the
//! guard at site 3; arguments and the returned binding are not events. Its bound is the read at its
//! declared maximum M plus the same comparison and guard: (5 + M) + 2 + 1.
//!
//! Known limit: under these prices the empty-value charge (8) equals the charge of the flat reading of
//! tariff 1 (read 5, cmp 2, require 1). The one-byte and five-byte witnesses tell the two apart.

use super::{
    address, admit, atoms, bytes, compare, observe, published, read_guard, read_guard_args, Want,
    DOCUMENT,
};
use crate::atom::{NodeId, TypedAddress};
use crate::context::Invocation;
use crate::harness::MemoryBasis;
use crate::ir::{CmpOp, Op, Program, Site};
use crate::observation::{FailureCode, Outcome, ReadDep, Violation};
use crate::tests::{n, occ, program, region, step, witness_tests};

fn at() -> TypedAddress {
    address(1, 2, DOCUMENT)
}

/// The node whose identity differs from `of` in its last bit only.
fn neighbour(of: TypedAddress) -> TypedAddress {
    let mut node = of.node.0;
    node[31] ^= 1;
    TypedAddress {
        node: NodeId(node),
        ..of
    }
}

/// Admit under the published tariff, require the literal bound, then the literal observation.
fn witness(
    plan: &Program,
    basis: &MemoryBasis,
    inv: &Invocation,
    bound: u64,
    want: &Want,
) -> Result<(), String> {
    let ctx = admit(plan, published());
    if ctx.static_bound() != bound {
        let got = ctx.static_bound();
        return Err(format!(
            "mismatch in [\"bound\"]; bound: expected {bound}, got {got}"
        ));
    }
    compare(&plan.name, &observe(plan, &ctx, basis, inv)?, want)
}

/// The guarded read of `stored` at [`at`] with declared maximum `max`, expecting `expected`.
fn guarded(
    max: u64,
    stored: &[u8],
    expected: &[u8],
    bound: u64,
    want: &Want,
) -> Result<(), String> {
    let basis = atoms(&[(at(), stored)]);
    witness(
        &read_guard(max),
        &basis,
        &read_guard_args(at(), expected),
        bound,
        want,
    )
}

fn delivered(payload: &[u8], charge: u64) -> Want {
    Want {
        outcome: Outcome::Value(bytes(payload)),
        reads: vec![ReadDep::Atom(at())],
        charge,
    }
}

pub(crate) fn one_byte_under_maximum_8_costs_9() -> Result<(), String> {
    // charge: read 5 + 1*1 = 6, cmp 2, require 1: 9. bound: (5 + 8*1) + 2 + 1 = 16
    guarded(8, b"a", b"a", 16, &delivered(b"a", 9))
}

pub(crate) fn five_bytes_under_maximum_8_cost_13() -> Result<(), String> {
    // charge: read 5 + 5*1 = 10, cmp 2, require 1: 13, which is 4b = 4 above the one-byte case.
    // bound: (5 + 8*1) + 2 + 1 = 16, the same as for one byte.
    guarded(8, b"alpha", b"alpha", 16, &delivered(b"alpha", 13))
}

pub(crate) fn five_bytes_under_maximum_16_cost_13_with_bound_24() -> Result<(), String> {
    // charge: read 5 + 5*1 = 10, cmp 2, require 1: 13, the same as under maximum 8.
    // bound: (5 + 16*1) + 2 + 1 = 24
    guarded(16, b"alpha", b"alpha", 24, &delivered(b"alpha", 13))
}

pub(crate) fn empty_value_costs_the_lookup() -> Result<(), String> {
    // charge: read 5 + 0*1 = 5, cmp 2, require 1: 8. bound 16
    guarded(8, b"", b"", 16, &delivered(b"", 8))
}

pub(crate) fn missing_atom_costs_the_lookup_and_stops_its_dependents() -> Result<(), String> {
    // charge: read attempt 5. The comparison and the guard consume the read, so both are inactive: 5.
    // bound 16
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::Missing)]),
        reads: vec![ReadDep::AtomAbsent(at())],
        charge: 5,
    };
    witness(
        &read_guard(8),
        &atoms(&[]),
        &read_guard_args(at(), b"alpha"),
        16,
        &want,
    )
}

pub(crate) fn wrong_type_costs_the_lookup_and_stops_its_dependents() -> Result<(), String> {
    // charge: read attempt 5; comparison and guard inactive: 5. bound 16
    let asked = address(1, 2, 0xEE);
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::WrongType)]),
        reads: vec![ReadDep::Atom(asked)],
        charge: 5,
    };
    let basis = atoms(&[(at(), b"alpha")]);
    witness(
        &read_guard(8),
        &basis,
        &read_guard_args(asked, b"alpha"),
        16,
        &want,
    )
}

pub(crate) fn value_of_exactly_the_maximum_reaches_the_bound() -> Result<(), String> {
    // charge: read 5 + 8*1 = 13, cmp 2, require 1: 16. bound 16: no slack
    guarded(8, b"12345678", b"12345678", 16, &delivered(b"12345678", 16))
}

pub(crate) fn value_over_the_maximum_is_a_violation() -> Result<(), String> {
    // 9 stored bytes under maximum 8: never a successful read. A violation that stops a run reports no
    // reads and a charge of 0. bound 16
    let violation = Violation::AtomExceedsBound {
        site: Site(1),
        max_bytes: 8,
    };
    let want = Want {
        outcome: Outcome::Violation(violation),
        reads: vec![],
        charge: 0,
    };
    guarded(8, b"123456789", b"123456789", 16, &want)
}

pub(crate) fn two_reads_of_one_atom_are_charged_twice_with_one_dependency() -> Result<(), String> {
    let read = || Op::ReadAtom {
        address: n("address"),
        max_bytes: 8,
    };
    let plan = program(
        "atom-read-twice",
        &["address", "expected"],
        region(
            vec![
                step(1, "first", read()),
                step(2, "second", read()),
                step(3, "same", Op::Cmp(CmpOp::Eq, n("first"), n("second"))),
                step(4, "", Op::Require(n("same"))),
            ],
            Some("second"),
        ),
    );
    // charge: two reads of 5 bytes, 2 * (5 + 5*1) = 20, cmp 2, require 1: 23. One dependency.
    // bound: 2 * (5 + 8*1) + 2 + 1 = 29
    let basis = atoms(&[(at(), b"alpha")]);
    witness(
        &plan,
        &basis,
        &read_guard_args(at(), b"alpha"),
        29,
        &delivered(b"alpha", 23),
    )
}

pub(crate) fn failed_guard_after_a_read_refunds_nothing() -> Result<(), String> {
    // charge: read 5 + 5*1 = 10, cmp 2, require 1 (it runs and fails): 13, as when the guard passes.
    // bound 16
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 3, &[], FailureCode::Require)]),
        reads: vec![ReadDep::Atom(at())],
        charge: 13,
    };
    guarded(8, b"alpha", b"bravo", 16, &want)
}

pub(crate) fn dependency_names_the_address_read_among_identical_payloads() -> Result<(), String> {
    // Two nodes hold the same five bytes. charge: read 10, cmp 2, require 1: 13. bound 16.
    // Only the dependency says which node was read.
    let basis = atoms(&[(at(), b"alpha"), (neighbour(at()), b"alpha")]);
    let inv = read_guard_args(at(), b"alpha");
    witness(&read_guard(8), &basis, &inv, 16, &delivered(b"alpha", 13))
}

mod run {
    super::witness_tests!(
        one_byte_under_maximum_8_costs_9,
        five_bytes_under_maximum_8_cost_13,
        five_bytes_under_maximum_16_cost_13_with_bound_24,
        empty_value_costs_the_lookup,
        missing_atom_costs_the_lookup_and_stops_its_dependents,
        wrong_type_costs_the_lookup_and_stops_its_dependents,
        value_of_exactly_the_maximum_reaches_the_bound,
        value_over_the_maximum_is_a_violation,
        two_reads_of_one_atom_are_charged_twice_with_one_dependency,
        failed_guard_after_a_read_refunds_nothing,
        dependency_names_the_address_read_among_identical_payloads,
    );
}
