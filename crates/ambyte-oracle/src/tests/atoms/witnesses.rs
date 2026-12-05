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

use std::collections::{BTreeMap, BTreeSet};

use super::{
    address, admit, atoms, bytes, compare, observe, published, read_guard, read_guard_args,
    read_only, typed_atom_versions, Want, DOCUMENT,
};
use crate::atom::{NodeId, TypedAddress};
use crate::context::{AdmissionError, AdmittedContext, Capability, Invocation};
use crate::evaluate;
use crate::harness::{
    run_tick, CompletionOrder, Decision, Intent, MemoryBasis, MemoryIntrinsics, MemoryStore,
    Operation, Status,
};
use crate::ir::{CmpOp, Op, Program, Site, Value};
use crate::observation::{FailureCode, Outcome, ReadDep, Violation};
use crate::ports::{AtomRead, Basis, BasisId, SlotRead};
use crate::schedule::Standard;
use crate::tests::{invocation, n, occ, program, region, step, witness_tests};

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

pub(crate) fn stored_value_over_the_maximum_is_too_large() -> Result<(), String> {
    // 9 stored bytes of the right type under maximum 8: the language failure too_large at the read, which
    // delivers nothing. charge: read attempt 5; comparison and guard inactive: 5. bound 16
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::TooLarge)]),
        reads: vec![ReadDep::Atom(at())],
        charge: 5,
    };
    guarded(8, b"123456789", b"123456789", 16, &want)
}

pub(crate) fn wrong_type_and_over_the_maximum_is_wrong_type() -> Result<(), String> {
    // 9 stored bytes of another type under maximum 8: the type is checked before the size, so wrong_type.
    // charge: read attempt 5; comparison and guard inactive: 5. bound 16
    let asked = address(1, 2, 0xEE);
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::WrongType)]),
        reads: vec![ReadDep::Atom(asked)],
        charge: 5,
    };
    let basis = atoms(&[(at(), b"123456789")]);
    witness(
        &read_guard(8),
        &basis,
        &read_guard_args(asked, b"123456789"),
        16,
        &want,
    )
}

pub(crate) fn attachment_that_is_not_an_atom_is_wrong_type() -> Result<(), String> {
    // The node holds an attachment that is not an atom. charge: read attempt 5; comparison and guard
    // inactive: 5. bound 16
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::WrongType)]),
        reads: vec![ReadDep::Atom(at())],
        charge: 5,
    };
    let basis = atoms(&[]).with_non_atom_attachments([(at().warp, at().node)]);
    witness(
        &read_guard(8),
        &basis,
        &read_guard_args(at(), b"alpha"),
        16,
        &want,
    )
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

/// A typed read without the read capability is a violation, not an outcome. The plan has a constant at
/// site 1 and the read at site 2, and the grant holds only `ReadSlots`. The core checks the grant for the
/// whole plan before any step runs, so nothing is charged and no read is recorded even though a step
/// precedes the read. The context is built with `with_bound_unchecked`, as the missing-write witness builds its own
/// (`ungranted_capability_is_a_violation`), bypassing admission. Oracle: the specification's rule that an
/// ungranted capability is a violation, with charge 0, no reads and no proposal.
fn read_capability_witness() -> Result<(), String> {
    let plan = program(
        "const-then-atom-read",
        &["address"],
        region(
            vec![
                step(1, "one", Op::Const(Value::U64(1))),
                step(
                    2,
                    "actual",
                    Op::ReadAtom {
                        address: n("address"),
                        max_bytes: 8,
                    },
                ),
            ],
            Some("actual"),
        ),
    );
    let grant: BTreeSet<Capability> = [Capability::ReadSlots].into_iter().collect();
    let ctx = AdmittedContext::with_bound_unchecked(
        grant.clone(),
        typed_atom_versions(),
        published(),
        100,
    );
    let basis = atoms(&[(at(), b"alpha")]);
    let inv = invocation(&[("address", Value::Address(at()))], 0);
    let obs = observe(&plan, &ctx, &basis, &inv)?;
    let want = Want {
        outcome: Outcome::Violation(Violation::CapabilityNotGranted(Capability::ReadAtoms)),
        reads: vec![],
        charge: 0,
    };
    compare(&plan.name, &obs, &want)?;
    if !obs.proposal().is_empty() {
        return Err("a violation carries no proposal".to_owned());
    }
    // the admission helper rejects the same grant for the same plan
    let admitted = AdmittedContext::admit(&plan, grant, typed_atom_versions(), published());
    if admitted != Err(AdmissionError::CapabilityNotGranted(Capability::ReadAtoms)) {
        return Err(format!(
            "admission: expected CapabilityNotGranted(ReadAtoms), got {admitted:?}"
        ));
    }
    Ok(())
}

#[test]
fn typed_read_without_read_capability_is_a_violation() {
    assert_eq!(read_capability_witness(), Ok(()));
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
        stored_value_over_the_maximum_is_too_large,
        wrong_type_and_over_the_maximum_is_wrong_type,
        attachment_that_is_not_an_atom_is_wrong_type,
        two_reads_of_one_atom_are_charged_twice_with_one_dependency,
        failed_guard_after_a_read_refunds_nothing,
        dependency_names_the_address_read_among_identical_payloads,
    );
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

/// The adapter breach stays a violation, apart from the stored-data case `too_large`: an adapter that
/// delivers 9 bytes under maximum 8 has broken its port contract. A violation is reported alone, with no
/// reads and a charge of 0. bound 16.
#[test]
fn adapter_that_delivers_over_the_maximum_is_a_violation_reported_alone() {
    let plan = read_guard(8);
    let ctx = admit(&plan, published());
    let want = Want {
        outcome: Outcome::Violation(Violation::AdapterExceededBound {
            site: Site(1),
            max_bytes: 8,
        }),
        reads: vec![],
        charge: 0,
    };
    let basis = Unbounded(b"123456789".to_vec());
    let got = observe(&plan, &ctx, &basis, &read_guard_args(at(), b"123456789"))
        .and_then(|obs| compare(&plan.name, &obs, &want));
    assert_eq!((ctx.static_bound(), got), (16, Ok(())));
}

/// Two candidates in one tick: one reads a stored value over its maximum, the other is a constant plan with
/// no keys. The oversize read settles as a language failure (terminal `Failed`); it is not a violation, so
/// O10 does not abort the tick and the other candidate commits, advancing the parent from 0 to 1.
#[test]
fn oversize_failure_settles_as_a_failure_and_does_not_abort_another_candidate() {
    let read = read_only(8);
    let oversize = Operation {
        context: admit(&read, published()),
        plan: read,
        keys: |_| BTreeSet::new(),
        atom_reads: crate::harness::no_atom_reads,
    };
    let constant = program(
        "constant",
        &[],
        region(vec![step(1, "one", Op::Const(Value::U64(1)))], Some("one")),
    );
    let other = Operation {
        context: admit(&constant, published()),
        plan: constant,
        keys: |_| BTreeSet::new(),
        atom_reads: crate::harness::no_atom_reads,
    };
    let ingress = [
        Intent {
            seq: 0,
            op: &oversize,
            invocation: invocation(&[("address", Value::Address(at()))], 0),
        },
        Intent {
            seq: 1,
            op: &other,
            invocation: invocation(&[], 0),
        },
    ];
    // The store has no atoms, so each evaluation is given a snapshot of the same parent that has one.
    let basis = atoms(&[(at(), b"123456789")]);
    let mut with_atoms = |intent: &Intent<'_>, _: &MemoryBasis| {
        Ok(evaluate(
            &intent.op.plan,
            &intent.invocation,
            &intent.op.context,
            &basis,
            &MemoryIntrinsics,
            &mut Standard::Source,
        ))
    };
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status = BTreeMap::new();
    let report = run_tick(
        &mut store,
        &ingress,
        &mut status,
        8,
        CompletionOrder::Ingress,
        &mut with_atoms,
    )
    .expect("distinct ingress sequences");
    let decisions: BTreeMap<u64, Decision> =
        [(0, Decision::Failed), (1, Decision::Committed)].into();
    let statuses: BTreeMap<u64, Status> = [(0, Status::Failed), (1, Status::Committed)].into();
    assert_eq!(
        (report.decisions, status, store.parent()),
        (decisions, statuses, BasisId(1))
    );
}
