//! Rule P7 of the specification (Section 1.5): an atom dependency is covered exactly when its (warp, node)
//! pair is one of the candidate's atom-read declarations; slot keys cover slots only; the declarations reserve
//! nothing under D3; and the host records the uncovered atom dependencies of every complete observation
//! beside its disposition, keeping them when a peer's violation aborts the tick.
//!
//! Oracle: the text of rule P7 and Table 8 of `docs/SPEC_ambyte-core-semantics-v0.md`, by hand. Each tick is
//! run through `run_tick` with no slot keys unless a test says otherwise, so that only the declarations
//! decide atom coverage. The in-memory store holds no atoms, so each evaluation is given a snapshot of the
//! same parent (basis 0) that has them, as the older P7 witnesses do.

use std::collections::{BTreeMap, BTreeSet};

use super::{address, admit, atoms, bytes, published, read_only, typed_atom_versions, DOCUMENT};
use crate::atom::{NodeId, TypedAddress, WarpId};
use crate::context::{AdmittedContext, Capability};
use crate::evaluate;
use crate::harness::{
    no_atom_reads, run_tick, CompletionOrder, Decision, InfrastructureFault, Intent, MemoryBasis,
    MemoryIntrinsics, MemoryStore, Operation, Status, TickError, TickReport,
};
use crate::ir::{IntTy, Op, Program, Ty, Value};
use crate::observation::{FailureCode, Outcome, ReadDep};
use crate::ports::{AtomRead, Basis, BasisId, SlotRead};
use crate::schedule::Standard;
use crate::tests::{invocation, n, program, region, step, text};

/// The address every test reads: warp 1, node 2, type `DOCUMENT`.
fn at() -> TypedAddress {
    address(1, 2, DOCUMENT)
}

/// Declares the pair (warp 1, node 2), which `at()` falls under.
fn declares_at(_: &BTreeMap<String, Value>) -> BTreeSet<(WarpId, NodeId)> {
    [(WarpId([1; 32]), NodeId([2; 32]))].into()
}

/// Declares node 2 under warp 9 only: the same node identity in a different warp.
fn declares_other_warp(_: &BTreeMap<String, Value>) -> BTreeSet<(WarpId, NodeId)> {
    [(WarpId([9; 32]), NodeId([2; 32]))].into()
}

/// `read_atom(address, 8)` under `ambyte-tariff/2`, with no slot keys and the given declarations.
fn reader(atom_reads: crate::harness::AtomReadsFn) -> Operation {
    let plan = read_only(8);
    Operation {
        context: admit(&plan, published()),
        plan,
        keys: |_| BTreeSet::new(),
        atom_reads,
    }
}

fn reading(seq: u64, op: &Operation) -> Intent<'_> {
    Intent {
        seq,
        op,
        invocation: invocation(&[("address", Value::Address(at()))], 0),
    }
}

/// An adapter that breaks the port's rule: it delivers 9 bytes under any maximum, the violation
/// `AdapterExceededBound` for a read whose maximum is 8.
#[derive(Debug)]
struct Unbounded;

impl Basis for Unbounded {
    fn id(&self) -> BasisId {
        BasisId(0)
    }
    fn read_slot(&self, _key: &str) -> SlotRead {
        SlotRead::Absent
    }
    fn read_atom(&self, _address: &TypedAddress, _max_bytes: u64) -> AtomRead {
        AtomRead::Payload(b"123456789".to_vec())
    }
}

/// Run one tick at parent 0 with capacity 8. Every intent is evaluated against `basis`, except that the
/// sequence numbers in `violating` read through `Unbounded` and those in `void` fail in infrastructure.
fn tick(
    store: &mut MemoryStore,
    ingress: &[Intent<'_>],
    status: &mut BTreeMap<u64, Status>,
    basis: &MemoryBasis,
    violating: &[u64],
    void: &[u64],
) -> TickReport {
    let mut evaluator = |intent: &Intent<'_>, _: &MemoryBasis| {
        if void.contains(&intent.seq) {
            return Err(InfrastructureFault);
        }
        let (plan, args, ctx) = (&intent.op.plan, &intent.invocation, &intent.op.context);
        let (intrinsics, schedule) = (&MemoryIntrinsics, &mut Standard::Source);
        Ok(if violating.contains(&intent.seq) {
            evaluate(plan, args, ctx, &Unbounded, intrinsics, schedule)
        } else {
            evaluate(plan, args, ctx, basis, intrinsics, schedule)
        })
    };
    run_tick(
        store,
        ingress,
        status,
        8,
        CompletionOrder::Ingress,
        &mut evaluator,
    )
    .expect("distinct ingress sequences")
}

/// P7: a successful read whose (warp, node) is declared is covered. Its proposal is empty, so D8 and D4
/// pass, it settles `Committed`, and the commit advances the parent from 0 to 1 (O11). No evidence entry.
#[test]
fn a_successful_read_whose_warp_and_node_are_declared_commits() {
    let op = reader(declares_at);
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status = BTreeMap::new();
    let basis = atoms(&[(at(), b"alpha")]);
    let report = tick(
        &mut store,
        &[reading(0, &op)],
        &mut status,
        &basis,
        &[],
        &[],
    );
    let observed = report.observations.get(&0).map(|o| o.outcome().clone());
    assert_eq!(
        (
            report.decisions,
            status,
            store.parent(),
            report.uncovered,
            observed
        ),
        (
            [(0, Decision::Committed)].into(),
            [(0, Status::Committed)].into(),
            BasisId(1),
            BTreeMap::new(),
            Some(Outcome::Value(bytes(b"alpha"))),
        )
    );
}

/// P7: with no declaration, or with node 2 declared only under another warp, the same successful read is
/// uncovered: `RefusedOutsideKeys`, terminal, the parent stays 0, and the uncovered dependency `atom(at)` is
/// recorded beside the refusal (every complete observation's coverage is validated, O2).
#[test]
fn a_successful_read_with_no_declaration_or_another_warps_declaration_is_refused() {
    for (name, declares) in [
        ("empty", no_atom_reads as crate::harness::AtomReadsFn),
        ("other warp", declares_other_warp),
    ] {
        let op = reader(declares);
        let mut store = MemoryStore::new(BTreeMap::new());
        let mut status = BTreeMap::new();
        let basis = atoms(&[(at(), b"alpha")]);
        let report = tick(
            &mut store,
            &[reading(0, &op)],
            &mut status,
            &basis,
            &[],
            &[],
        );
        let refused = matches!(
            report.decisions.get(&0),
            Some(Decision::RefusedOutsideKeys(_))
        );
        assert_eq!(
            (refused, status, store.parent(), report.uncovered),
            (
                true,
                [(0, Status::RefusedOutsideKeys)].into(),
                BasisId(0),
                [(0, vec![ReadDep::Atom(at())])].into(),
            ),
            "declaration: {name}"
        );
    }
}

/// P7: `atom_absent` is covered by the same rule. A missing read is the language failure `missing` with
/// the dependency `atom_absent(at)` (E-ReadAtom), so it is `Failed` either way; declared, it has no
/// evidence entry; declared only under another warp, `atom_absent(at)` is recorded beside `Failed`.
#[test]
fn a_missing_read_is_covered_by_its_warp_and_node() {
    for (declares, evidence) in [
        (declares_at as crate::harness::AtomReadsFn, BTreeMap::new()),
        (
            declares_other_warp,
            [(0, vec![ReadDep::AtomAbsent(at())])].into(),
        ),
    ] {
        let op = reader(declares);
        let mut store = MemoryStore::new(BTreeMap::new());
        let mut status = BTreeMap::new();
        let basis = atoms(&[]);
        let report = tick(
            &mut store,
            &[reading(0, &op)],
            &mut status,
            &basis,
            &[],
            &[],
        );
        let reads = report.observations.get(&0).map(|o| o.reads().to_vec());
        assert_eq!(
            (report.decisions, status, reads, report.uncovered),
            (
                [(0, Decision::Failed)].into(),
                [(0, Status::Failed)].into(),
                Some(vec![ReadDep::AtomAbsent(at())]),
                evidence,
            )
        );
    }
}

/// P7: a failed observation keeps `Failed` as its disposition, and its uncovered atom dependency is
/// recorded beside it. Nine stored bytes under maximum 8 are `too_large` with the dependency `atom(at)`.
#[test]
fn a_failed_read_outside_its_declarations_is_failed_with_the_uncovered_dependency() {
    let op = reader(no_atom_reads);
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status = BTreeMap::new();
    let basis = atoms(&[(at(), b"123456789")]);
    let report = tick(
        &mut store,
        &[reading(0, &op)],
        &mut status,
        &basis,
        &[],
        &[],
    );
    let outcome = report.observations.get(&0).map(|o| o.outcome().clone());
    let too_large = matches!(outcome, Some(Outcome::Failures(ref f)) if f.iter().any(|x| x.code == FailureCode::TooLarge));
    assert_eq!(
        (too_large, report.decisions, status, report.uncovered),
        (
            true,
            [(0, Decision::Failed)].into(),
            [(0, Status::Failed)].into(),
            [(0, vec![ReadDep::Atom(at())])].into(),
        )
    );
}

/// P7 and Table 8's Violation row: seq 0 violates (`AdapterExceededBound`), seq 1 is the same failed read as
/// above, seq 2 is void. The violator is `RefusedViolation`, terminal; the failed peer is `Aborted`,
/// pending, with its observation and its uncovered `atom(at)` kept; the void peer keeps `Void` with no
/// observation. Nothing settles: the parent stays 0.
#[test]
fn a_violating_peer_aborts_a_failed_read_and_keeps_its_observation_and_evidence() {
    let op = reader(no_atom_reads);
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status = BTreeMap::new();
    let basis = atoms(&[(at(), b"123456789")]);
    let ingress = [reading(0, &op), reading(1, &op), reading(2, &op)];
    let report = tick(&mut store, &ingress, &mut status, &basis, &[0], &[2]);
    let kept = report.observations.get(&1).map(|o| {
        (
            matches!(o.outcome(), Outcome::Failures(_)),
            o.reads().to_vec(),
        )
    });
    assert_eq!(
        (
            report.decisions,
            status,
            store.parent(),
            kept,
            report.observations.contains_key(&2),
            report.uncovered,
        ),
        (
            [
                (0, Decision::RefusedViolation),
                (1, Decision::Aborted),
                (2, Decision::Void),
            ]
            .into(),
            [
                (0, Status::RefusedViolation),
                (1, Status::Pending),
                (2, Status::Pending),
            ]
            .into(),
            BasisId(0),
            Some((true, vec![ReadDep::Atom(at())])),
            false,
            [(1, vec![ReadDep::Atom(at())])].into(),
        )
    );
}

/// P7: the declarations reserve nothing under D3, so two reads of the same atom in one tick are both
/// selected and both commit; the tick commits once, parent 0 to 1.
#[test]
fn two_reads_of_one_atom_in_one_tick_both_commit() {
    let op = reader(declares_at);
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status = BTreeMap::new();
    let basis = atoms(&[(at(), b"alpha")]);
    let ingress = [reading(0, &op), reading(1, &op)];
    let report = tick(&mut store, &ingress, &mut status, &basis, &[], &[]);
    assert_eq!(
        (report.decisions, status, store.parent()),
        (
            [(0, Decision::Committed), (1, Decision::Committed)].into(),
            [(0, Status::Committed), (1, Status::Committed)].into(),
            BasisId(1),
        )
    );
}

/// P7 and D3: a covered read beside a slot writer in one tick. The writer's key `x` and the read's
/// declaration do not interact; both commit and the parent advances once, to 1. The read is evaluated against
/// this file's fixture snapshot, not the basis `run_tick` supplies, so this does not witness which snapshot
/// the harness gives an evaluation.
#[test]
fn a_read_beside_a_slot_writer_both_commit() {
    let read = reader(declares_at);
    let set_x: Program = program(
        "set-x",
        &[],
        region(
            vec![
                step(1, "v", Op::Const(Value::U64(1))),
                step(
                    2,
                    "w",
                    Op::Write {
                        key: vec![text("x")],
                        value: n("v"),
                        ty: Ty::Int(IntTy::U64),
                        after: vec![],
                    },
                ),
            ],
            Some("v"),
        ),
    );
    let writer = Operation {
        context: AdmittedContext::admit(
            &set_x,
            [Capability::ReadAtoms, Capability::WriteSlots].into(),
            typed_atom_versions(),
            published(),
        )
        .expect("a slot writer admits under the typed-atom profile"),
        plan: set_x,
        keys: |_| ["x".to_owned()].into(),
        atom_reads: no_atom_reads,
    };
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status = BTreeMap::new();
    let basis = atoms(&[(at(), b"alpha")]);
    let ingress = [
        reading(0, &read),
        Intent {
            seq: 1,
            op: &writer,
            invocation: invocation(&[], 0),
        },
    ];
    let report = tick(&mut store, &ingress, &mut status, &basis, &[], &[]);
    let observed = report
        .observations
        .get(&0)
        .map(|o| (o.outcome().clone(), o.reads().to_vec()));
    assert_eq!(
        (report.decisions, store.parent(), observed),
        (
            [(0, Decision::Committed), (1, Decision::Committed)].into(),
            BasisId(1),
            Some((Outcome::Value(bytes(b"alpha")), vec![ReadDep::Atom(at())])),
        )
    );
}

/// The key-soundness helper is the first profile's L3 witness only: the typed-atom profile claims no
/// conflict-key property (Table 1b, rule P7). Given the covered reader that `run_tick` commits, it refuses
/// the pair as `NotFirstProfile` for side A, instead of reporting the read outside keys.
#[test]
fn key_soundness_refuses_a_typed_atom_operation() {
    let op = reader(declares_at);
    let basis = atoms(&[(at(), b"alpha")]);
    assert_eq!(
        crate::harness::key_soundness(&reading(0, &op), &reading(1, &op), &basis),
        Err(crate::harness::NotFirstProfile { side: 'A' })
    );
}

/// P7 and D3: sharing an atom declaration cannot itself defer a candidate, but ordinary D3 selection still
/// applies. Two reads of one declared atom whose slot keys are both `k` overlap on `k`: the first commits,
/// the second is `DeferredKeys`, pending, with no observation.
#[test]
fn two_reads_of_one_atom_with_the_same_slot_key_defer_the_second() {
    let plan = read_only(8);
    let op = Operation {
        context: admit(&plan, published()),
        plan,
        keys: |_| ["k".to_owned()].into(),
        atom_reads: declares_at,
    };
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status = BTreeMap::new();
    let basis = atoms(&[(at(), b"alpha")]);
    let ingress = [reading(0, &op), reading(1, &op)];
    let report = tick(&mut store, &ingress, &mut status, &basis, &[], &[]);
    assert_eq!(
        (
            report.decisions,
            status,
            store.parent(),
            report.observations.contains_key(&1)
        ),
        (
            [(0, Decision::Committed), (1, Decision::DeferredKeys)].into(),
            [(0, Status::Committed), (1, Status::Pending)].into(),
            BasisId(1),
            false,
        )
    );
}

/// A declared read of `at` that also writes `x := 1`, with no slot keys.
fn read_and_set_x() -> Operation {
    let plan = program(
        "read-and-set-x",
        &["address"],
        region(
            vec![
                step(
                    1,
                    "actual",
                    Op::ReadAtom {
                        address: n("address"),
                        max_bytes: 8,
                    },
                ),
                step(2, "v", Op::Const(Value::U64(1))),
                step(
                    3,
                    "w",
                    Op::Write {
                        key: vec![text("x")],
                        value: n("v"),
                        ty: Ty::Int(IntTy::U64),
                        after: vec![],
                    },
                ),
            ],
            Some("actual"),
        ),
    );
    Operation {
        context: AdmittedContext::admit(
            &plan,
            [Capability::ReadAtoms, Capability::WriteSlots].into(),
            typed_atom_versions(),
            published(),
        )
        .expect("a read and a slot write admit under the typed-atom profile"),
        plan,
        keys: |_| BTreeSet::new(),
        atom_reads: declares_at,
    }
}

/// Characterization (the behaviour existed before this test): the declarations satisfy only the atom
/// portion of the coverage check. A declared read that also writes the slot `x`, with no slot key, is
/// `RefusedOutsideKeys("x")` for the slot write, and no atom dependency is recorded as uncovered.
#[test]
fn a_covered_read_with_an_uncovered_slot_write_is_refused_for_the_slot() {
    let op = read_and_set_x();
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status = BTreeMap::new();
    let basis = atoms(&[(at(), b"alpha")]);
    let report = tick(
        &mut store,
        &[reading(0, &op)],
        &mut status,
        &basis,
        &[],
        &[],
    );
    assert_eq!(
        (report.decisions, status, store.parent(), report.uncovered),
        (
            [(0, Decision::RefusedOutsideKeys("x".to_owned()))].into(),
            [(0, Status::RefusedOutsideKeys)].into(),
            BasisId(0),
            BTreeMap::new(),
        )
    );
}

/// Run one tick at parent 0 whose evaluator makes `void` void and reads through `Unbounded` for
/// `violating`, and return the harness's result, the status map and how many times the evaluator was called.
fn duplicate_tick(
    ingress: &[Intent<'_>],
    violating: Option<&Operation>,
    void: Option<&Operation>,
    order: CompletionOrder,
) -> (Result<TickReport, TickError>, BTreeMap<u64, Status>, u32) {
    let mut calls = 0;
    let basis = atoms(&[(at(), b"123456789")]);
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status = BTreeMap::new();
    let is = |op: &Operation, which: Option<&Operation>| which.is_some_and(|w| std::ptr::eq(op, w));
    let mut evaluator = |intent: &Intent<'_>, _: &MemoryBasis| {
        calls += 1;
        if is(intent.op, void) {
            return Err(InfrastructureFault);
        }
        let (plan, args, ctx) = (&intent.op.plan, &intent.invocation, &intent.op.context);
        let (intrinsics, schedule) = (&MemoryIntrinsics, &mut Standard::Source);
        Ok(if is(intent.op, violating) {
            evaluate(plan, args, ctx, &Unbounded, intrinsics, schedule)
        } else {
            evaluate(plan, args, ctx, &basis, intrinsics, schedule)
        })
    };
    let report = run_tick(&mut store, ingress, &mut status, 8, order, &mut evaluator);
    (report, status, calls)
}

const REFUSED: Result<(), TickError> = Err(TickError::DuplicateSequence { sequence: 0 });

/// The harness requires distinct ingress sequences in a tick with a typed-atom candidate (its report is
/// keyed by sequence, and rule P7 binds a declaration to the candidate that produced the observation).
/// An undeclared reader and a declared void reader under sequence 0: refused before evaluation, no status.
#[test]
fn a_typed_atom_tick_with_a_repeated_sequence_is_refused() {
    let (undeclared, declared) = (reader(no_atom_reads), reader(declares_at));
    let ingress = [reading(0, &undeclared), reading(0, &declared)];
    let (got, status, calls) =
        duplicate_tick(&ingress, None, Some(&declared), CompletionOrder::Ingress);
    assert_eq!(
        (got.map(|_| ()), status, calls),
        (REFUSED, BTreeMap::new(), 0)
    );
}

/// The same for a declared read with an unkeyed write of `x` beside a void candidate keyed `x`: refused, so
/// no candidate's key can cover another's write.
#[test]
fn a_typed_atom_tick_whose_void_duplicate_holds_a_key_is_refused() {
    let writer = read_and_set_x();
    let plan = read_only(8);
    let keyed = Operation {
        context: admit(&plan, published()),
        plan,
        keys: |_| ["x".to_owned()].into(),
        atom_reads: no_atom_reads,
    };
    let ingress = [reading(0, &writer), reading(0, &keyed)];
    let (got, status, calls) =
        duplicate_tick(&ingress, None, Some(&keyed), CompletionOrder::Ingress);
    assert_eq!(
        (got.map(|_| ()), status, calls),
        (REFUSED, BTreeMap::new(), 0)
    );
}

/// A mixed-profile tick: a first-profile constant and a typed-atom reader under sequence 0. One typed-atom
/// candidate is enough for the precondition: refused.
#[test]
fn a_mixed_profile_tick_with_a_repeated_sequence_is_refused() {
    let constant = crate::tests::program(
        "constant",
        &[],
        region(vec![step(1, "one", Op::Const(Value::U64(1)))], Some("one")),
    );
    let first = Operation {
        context: crate::tests::context(&constant),
        plan: constant,
        keys: |_| BTreeSet::new(),
        atom_reads: no_atom_reads,
    };
    let typed = reader(declares_at);
    let ingress = [
        Intent {
            seq: 0,
            op: &first,
            invocation: invocation(&[], 0),
        },
        reading(0, &typed),
    ];
    let (got, status, calls) = duplicate_tick(&ingress, None, None, CompletionOrder::Ingress);
    assert_eq!(
        (got.map(|_| ()), status, calls),
        (REFUSED, BTreeMap::new(), 0)
    );
}

/// A violating read and a failed (`too_large`) read under sequence 0, in both completion orders: refused,
/// so the report never gives one sequence both a terminal refusal and `Aborted`.
#[test]
fn a_violating_and_a_failed_read_under_one_sequence_are_refused_in_either_order() {
    let (violator, failing) = (reader(no_atom_reads), reader(no_atom_reads));
    let ingress = [reading(0, &violator), reading(0, &failing)];
    for order in [CompletionOrder::Ingress, CompletionOrder::Reversed] {
        let (got, status, calls) = duplicate_tick(&ingress, Some(&violator), None, order);
        assert_eq!(
            (got.map(|_| ()), status, calls),
            (REFUSED, BTreeMap::new(), 0),
            "{order:?}"
        );
    }
}

/// The precondition is tick-wide: two first-profile candidates under sequence 0 and a typed-atom reader under
/// sequence 1. The repeated sequence belongs to first-profile candidates, but the tick holds a typed-atom
/// candidate, so it is refused before selection and evaluation: no evaluator call, no status.
#[test]
fn a_first_profile_duplicate_in_a_tick_with_a_typed_atom_candidate_is_refused() {
    let constant = crate::tests::program(
        "constant",
        &[],
        region(vec![step(1, "one", Op::Const(Value::U64(1)))], Some("one")),
    );
    let first = Operation {
        context: crate::tests::context(&constant),
        plan: constant,
        keys: |_| BTreeSet::new(),
        atom_reads: no_atom_reads,
    };
    let typed = reader(declares_at);
    let plain = |seq| Intent {
        seq,
        op: &first,
        invocation: invocation(&[], 0),
    };
    let ingress = [plain(0), plain(0), reading(1, &typed)];
    let (got, status, calls) = duplicate_tick(&ingress, None, None, CompletionOrder::Ingress);
    assert_eq!(
        (got.map(|_| ()), status, calls),
        (REFUSED, BTreeMap::new(), 0)
    );
}
