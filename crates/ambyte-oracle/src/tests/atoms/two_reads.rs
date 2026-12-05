//! The two-read program of the W9 widening: two typed-atom reads of distinct declared atoms, each
//! compared with `==` against a plan argument and guarded, in the order read, comparison, guard, read,
//! comparison, guard (sites 1 to 6). The shape is the compiler's `fixtures/lang/bounded-two-reads/`
//! program; the vectors here are the oracle's own, summed by hand under `ambyte-tariff/2`.
//!
//! Oracle: `docs/design/ambyte-tariff-2-decision.md` (Tables 1 and 4). A read costs `5 + n` for a
//! delivered payload of `n` bytes and 5 when it fails, a comparison 2 and a guard 1; a comparison and a
//! guard that consume a failed read are inactive and cost nothing. The bound is the sum of each read's
//! `5 + M` and of each comparison and guard: `2 * (5 + M) + 2 * (2 + 1)`, which for
//! `M = 1,048,576` is `2,097,162 + 6 = 2,097,168`.

use super::{address, admit, atoms, bytes, compare, observe, published, Want, DOCUMENT};
use crate::atom::TypedAddress;
use crate::ir::{CmpOp, Op, Program, Value};
use crate::observation::{FailureCode, Outcome, ReadDep};
use crate::ports::Basis;
use crate::tests::{invocation, n, occ, program, region, step, witness_tests};

/// The declared maximum of both reads.
const M: u64 = 1_048_576;
/// `2 * (5 + 1,048,576) + 2 * (2 + 1)`.
const BOUND: u64 = 2_097_168;

fn first() -> TypedAddress {
    address(1, 2, DOCUMENT)
}

fn second() -> TypedAddress {
    address(1, 3, DOCUMENT)
}

fn two_reads() -> Program {
    let read = |address: &str| Op::ReadAtom {
        address: n(address),
        max_bytes: M,
    };
    program(
        "two-typed-reads",
        &["first", "firstExpected", "second", "secondExpected"],
        region(
            vec![
                step(1, "a", read("first")),
                step(2, "sameA", Op::Cmp(CmpOp::Eq, n("a"), n("firstExpected"))),
                step(3, "", Op::Require(n("sameA"))),
                step(4, "b", read("second")),
                step(5, "sameB", Op::Cmp(CmpOp::Eq, n("b"), n("secondExpected"))),
                step(6, "", Op::Require(n("sameB"))),
            ],
            Some("b"),
        ),
    )
}

fn run(basis: &impl Basis, expected: (&[u8], &[u8]), want: &Want) -> Result<(), String> {
    let plan = two_reads();
    let ctx = admit(&plan, published());
    if ctx.static_bound() != BOUND {
        return Err(format!(
            "bound: expected {BOUND}, got {}",
            ctx.static_bound()
        ));
    }
    let inv = invocation(
        &[
            ("first", Value::Address(first())),
            ("firstExpected", bytes(expected.0)),
            ("second", Value::Address(second())),
            ("secondExpected", bytes(expected.1)),
        ],
        0,
    );
    compare(&plan.name, &observe(&plan, &ctx, basis, &inv)?, want)
}

pub(crate) fn both_succeed() -> Result<(), String> {
    // first: read 5 + 5 = 10, cmp 2, require 1 = 13. second: read 5 + 3 = 8, cmp 2, require 1 = 11. 24.
    let basis = atoms(&[(first(), b"alpha"), (second(), b"abc")]);
    let want = Want {
        outcome: Outcome::Value(bytes(b"abc")),
        reads: vec![ReadDep::Atom(first()), ReadDep::Atom(second())],
        charge: 24,
    };
    run(&basis, (b"alpha", b"abc"), &want)
}

pub(crate) fn first_succeeds_and_second_is_missing() -> Result<(), String> {
    // first: 13. second: the read attempt 5; its comparison and guard are inactive. 18.
    let basis = atoms(&[(first(), b"alpha")]);
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 4, &[], FailureCode::Missing)]),
        reads: vec![ReadDep::Atom(first()), ReadDep::AtomAbsent(second())],
        charge: 18,
    };
    run(&basis, (b"alpha", b"abc"), &want)
}

pub(crate) fn first_succeeds_and_second_has_the_wrong_type() -> Result<(), String> {
    // The node at `second` holds an atom of another type, so the read of `second` as a document is wrong_type.
    // first: 13. second: the read attempt 5; its comparison and guard are inactive. 18.
    let held = address(1, 3, 0xEE);
    let basis = atoms(&[(first(), b"alpha"), (held, b"abc")]);
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 4, &[], FailureCode::WrongType)]),
        reads: vec![ReadDep::Atom(first()), ReadDep::Atom(second())],
        charge: 18,
    };
    run(&basis, (b"alpha", b"abc"), &want)
}

pub(crate) fn both_empty() -> Result<(), String> {
    // first: read 5 + 0, cmp 2, require 1 = 8. second: the same, 8. 16.
    let basis = atoms(&[(first(), b""), (second(), b"")]);
    let want = Want {
        outcome: Outcome::Value(bytes(b"")),
        reads: vec![ReadDep::Atom(first()), ReadDep::Atom(second())],
        charge: 16,
    };
    run(&basis, (b"", b""), &want)
}

pub(crate) fn a_failed_first_guard_stops_before_the_second_read() -> Result<(), String> {
    // first: read 10, cmp 2, require 1 (it runs and fails) = 13. A failed guard ends the evaluation (the
    // specification's rule for `require`, as in Table 12's "Read, then a failed guard"), so the second read
    // never runs and is neither charged nor recorded. 13.
    let basis = atoms(&[(first(), b"alpha"), (second(), b"abc")]);
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 3, &[], FailureCode::Require)]),
        reads: vec![ReadDep::Atom(first())],
        charge: 13,
    };
    run(&basis, (b"bravo", b"abc"), &want)
}

pub(crate) fn both_at_the_maximum_reach_the_bound() -> Result<(), String> {
    // Both payloads are M bytes: each side is (5 + M) + 2 + 1, so the charge is the bound, 2,097,168.
    let payload = vec![7u8; usize::try_from(M).map_err(|e| e.to_string())?];
    let basis = atoms(&[(first(), &payload), (second(), &payload)]);
    let want = Want {
        outcome: Outcome::Value(bytes(&payload)),
        reads: vec![ReadDep::Atom(first()), ReadDep::Atom(second())],
        charge: BOUND,
    };
    run(&basis, (&payload, &payload), &want)
}

mod cases {
    super::witness_tests!(
        both_succeed,
        first_succeeds_and_second_is_missing,
        first_succeeds_and_second_has_the_wrong_type,
        both_empty,
        a_failed_first_guard_stops_before_the_second_read,
        both_at_the_maximum_reach_the_bound,
    );
}
