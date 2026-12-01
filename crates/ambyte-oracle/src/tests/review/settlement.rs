//! Witnesses for the host's settlement domain under Echo design decisions O10 (a violation aborts the
//! settlement) and O11 (every commit advances the parent), after the 2026-11-29 review of both.
//!
//! Oracle: Section 6.2 of the specification and L4, by hand. Each tick is one multistep protocol; every event
//! has its own assertion.

use std::collections::{BTreeMap, BTreeSet};

use super::{c, ensure, key, operation, write};
use crate::context::AdmittedContext;
use crate::harness::{
    default_evaluate, run_tick, CompletionOrder, Decision, InfrastructureFault, Intent,
    MemoryBasis, MemoryStore, Operation, Status,
};
use crate::ir::Program;
use crate::observation::Observation;
use crate::ports::BasisId;
use crate::tariff::Tariff;
use crate::tests::{all_capabilities, invocation, program, programs, region, step, versions};

const CAPACITY: u64 = 128;

fn at(seq: u64, op: &Operation, basis: u64) -> Intent<'_> {
    Intent {
        seq,
        op,
        invocation: invocation(&[], basis),
    }
}

/// W1 under a static bound of 1, below its charge of 2: a violation (F5). Keyed `V` plus `tag`.
fn violator(tag: &'static str) -> Operation {
    Operation {
        context: AdmittedContext::with_bound_unchecked(
            all_capabilities(),
            versions(),
            Tariff::oracle_v1(),
            1,
        ),
        plan: programs::w1(),
        keys: match tag {
            "1" => |_| key("V1"),
            _ => |_| key("V2"),
        },
        atom_reads: crate::harness::no_atom_reads,
    }
}

fn set(slot: &'static str) -> Program {
    let body = vec![
        step(1, "v", c(1)),
        step(2, "w", write(vec![crate::tests::text(slot)], "v", &[])),
    ];
    program(&format!("set-{slot}"), &[], region(body, Some("v")))
}

/// A read-only plan with no effects: `x = 1`.
fn pure() -> Program {
    program("pure", &[], region(vec![step(1, "x", c(1))], Some("x")))
}

fn run(
    store: &mut MemoryStore,
    ingress: &[Intent<'_>],
    status: &mut BTreeMap<u64, Status>,
    evaluator: &mut crate::harness::EvaluateFn<'_>,
) -> crate::harness::TickReport {
    run_tick(
        store,
        ingress,
        status,
        CAPACITY,
        CompletionOrder::Ingress,
        evaluator,
    )
    .expect("distinct ingress sequences")
}

/// O10's domain, one candidate in every position, with two violators. Expected dispositions:
/// - seq 0, already terminal (`Committed` in an earlier tick): not reconsidered, no new decision;
/// - seq 1, stale: refused before evaluation (`RefusedStale`, terminal), no observation;
/// - seq 2 and 3, two violators: both refused (`RefusedViolation`, terminal), whatever the completion order;
/// - seq 4, a value: `Aborted`, pending, observation kept;
/// - seq 5, a language failure: `Aborted`, pending, observation kept. The aborted settlement records no
///   outcome, so its failure is not yet terminal; it is decided again against the same parent;
/// - seq 6, key-deferred behind seq 4: `DeferredKeys`, pending, no observation;
/// - seq 7, infrastructure void: `Void`, pending, no observation.
///
/// Nothing settles and the parent does not advance.
fn violation_domain(order: CompletionOrder) -> Result<(), String> {
    let (v1, v2) = (violator("1"), violator("2"));
    let value = operation(set("A"), |_| key("A"));
    let failed = operation(programs::w1(), |_| key("F"));
    let deferred = operation(set("A"), |_| key("A"));
    let crashing = operation(set("C"), |_| key("C"));
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status: BTreeMap<u64, Status> = [(0, Status::Committed)].into();
    let done = operation(pure(), |_| BTreeSet::new());
    let ingress = vec![
        at(0, &done, 0),
        at(1, &value, 7),
        at(2, &v1, 0),
        at(3, &v2, 0),
        at(4, &value, 0),
        at(5, &failed, 0),
        at(6, &deferred, 0),
        at(7, &crashing, 0),
    ];
    let mut evaluator =
        |i: &Intent<'_>, b: &MemoryBasis| -> Result<Observation, InfrastructureFault> {
            if i.seq == 7 {
                Err(InfrastructureFault)
            } else {
                default_evaluate(i, b)
            }
        };
    let report = run_tick(
        &mut store,
        &ingress,
        &mut status,
        CAPACITY,
        order,
        &mut evaluator,
    )
    .expect("distinct ingress sequences");
    let expected: BTreeMap<u64, Decision> = [
        (1, Decision::RefusedStale),
        (2, Decision::RefusedViolation),
        (3, Decision::RefusedViolation),
        (4, Decision::Aborted),
        (5, Decision::Aborted),
        (6, Decision::DeferredKeys),
        (7, Decision::Void),
    ]
    .into();
    ensure(
        report.decisions == expected,
        &format!("{order:?} decisions: {:?}", report.decisions),
    )?;
    let want: BTreeMap<u64, Status> = [
        (0, Status::Committed),
        (1, Status::RefusedStale),
        (2, Status::RefusedViolation),
        (3, Status::RefusedViolation),
        (4, Status::Pending),
        (5, Status::Pending),
        (6, Status::Pending),
        (7, Status::Pending),
    ]
    .into();
    ensure(status == want, &format!("{order:?} statuses: {status:?}"))?;
    let observed: BTreeSet<u64> = report.observations.keys().copied().collect();
    ensure(
        observed == [2, 3, 4, 5].into(),
        &format!("{order:?} observations kept: {observed:?}"),
    )?;
    ensure(
        store.slots().is_empty() && store.parent().0 == 0,
        &format!("{order:?}: nothing settles and the parent stays"),
    )
}

pub(crate) fn o10_every_position_has_one_disposition() -> Result<(), String> {
    violation_domain(CompletionOrder::Ingress)?;
    violation_domain(CompletionOrder::Reversed)
}

/// O11 counts commits, not ticks: an idle tick, a tick where every candidate is deferred, and a tick
/// whose only attempt is void leave the parent where it is.
pub(crate) fn o11_only_a_commit_advances_the_parent() -> Result<(), String> {
    let a = operation(set("A"), |_| key("A"));
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status = BTreeMap::new();
    run(&mut store, &[], &mut status, &mut default_evaluate);
    ensure(
        store.parent().0 == 0,
        "an idle tick does not advance the parent",
    )?;
    let mut crash = |_: &Intent<'_>, _: &MemoryBasis| Err(InfrastructureFault);
    let r = run(&mut store, &[at(0, &a, 0)], &mut status, &mut crash);
    ensure(
        r.decisions == [(0, Decision::Void)].into() && store.parent().0 == 0,
        "a void-only tick does not advance the parent",
    )?;
    let r = run_tick(
        &mut store,
        &[at(0, &a, 0)],
        &mut status,
        0,
        CompletionOrder::Ingress,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences");
    ensure(
        r.decisions == [(0, Decision::DeferredCapacity)].into() && store.parent().0 == 0,
        &format!(
            "a capacity-deferred-only tick does not advance the parent: {:?}",
            r.decisions
        ),
    )
}

/// O11's consequence: one read-only success commits while a peer is key-deferred behind it. The commit
/// advances the parent and leaves the state unchanged, so on the next tick the deferred intent, which still
/// names the old parent, is refused stale before it reserves a key or is evaluated.
pub(crate) fn o11_read_only_commit_makes_a_deferred_peer_stale() -> Result<(), String> {
    let reader = operation(pure(), |_| key("K"));
    let writer = operation(set("K"), |_| key("K"));
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status = BTreeMap::new();
    let ingress = vec![at(0, &reader, 0), at(1, &writer, 0)];
    let t1 = run(&mut store, &ingress, &mut status, &mut default_evaluate);
    ensure(
        t1.decisions == [(0, Decision::Committed), (1, Decision::DeferredKeys)].into(),
        &format!("tick 1: {:?}", t1.decisions),
    )?;
    ensure(
        store.parent().0 == 1 && store.slots().is_empty(),
        "the read-only commit advanced the parent and changed no state",
    )?;
    let t2 = run(&mut store, &ingress, &mut status, &mut default_evaluate);
    ensure(
        t2.decisions == [(1, Decision::RefusedStale)].into(),
        &format!("tick 2: {:?}", t2.decisions),
    )?;
    ensure(
        !t2.observations.contains_key(&1),
        "the stale intent was not evaluated",
    )
}

/// The parent identity never wraps or saturates. At the last identity a commit is impossible, so the
/// settlement is aborted: nothing settles, the candidate stays pending, and the parent is unchanged.
pub(crate) fn parent_identity_never_wraps() -> Result<(), String> {
    let a = operation(set("A"), |_| key("A"));
    let mut store = MemoryStore::new(BTreeMap::new()).with_parent(BasisId(u64::MAX));
    let mut status = BTreeMap::new();
    let r = run(
        &mut store,
        &[at(0, &a, u64::MAX)],
        &mut status,
        &mut default_evaluate,
    );
    ensure(
        r.decisions == [(0, Decision::Aborted)].into(),
        &format!("exhausted identity: {:?}", r.decisions),
    )?;
    ensure(
        store.parent().0 == u64::MAX
            && store.slots().is_empty()
            && status.get(&0) == Some(&Status::Pending),
        "nothing settles at the last parent identity",
    )
}

std::thread_local! {
    static STALE_KEY_CALLS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Table 8, D2 and D7 (and rule P7 for the typed-atom profile): the stale check comes first, before keys are
/// considered. A first-profile tick at parent 1: seq 0 names basis 0 and is stale, with a key function that
/// counts its calls; seq 1 is fresh and writes `A`. The stale key function is never called. The decisions are
/// those the base gives (seq 0 `RefusedStale`, seq 1 `Committed`), the parent advances from 1 to 2, and the
/// first profile records no coverage evidence.
#[test]
fn a_stale_candidates_key_function_is_not_called() -> Result<(), String> {
    STALE_KEY_CALLS.with(|c| c.set(0));
    let stale = operation(set("S"), |_| {
        STALE_KEY_CALLS.with(|c| c.set(c.get() + 1));
        key("S")
    });
    let fresh = operation(set("A"), |_| key("A"));
    let mut store = MemoryStore::new(BTreeMap::new()).with_parent(BasisId(1));
    let mut status = BTreeMap::new();
    let r = run(
        &mut store,
        &[at(0, &stale, 0), at(1, &fresh, 1)],
        &mut status,
        &mut default_evaluate,
    );
    let calls = STALE_KEY_CALLS.with(std::cell::Cell::get);
    ensure(
        calls == 0,
        &format!("the stale candidate's key function was called {calls} times"),
    )?;
    ensure(
        r.decisions == [(0, Decision::RefusedStale), (1, Decision::Committed)].into()
            && status == [(0, Status::RefusedStale), (1, Status::Committed)].into()
            && store.parent() == BasisId(2)
            && r.uncovered.is_empty(),
        &format!(
            "first-profile results: {:?} {:?} {:?}",
            r.decisions, status, r.uncovered
        ),
    )
}

mod run {
    crate::tests::witness_tests!(
        o10_every_position_has_one_disposition,
        o11_only_a_commit_advances_the_parent,
        o11_read_only_commit_makes_a_deferred_peer_stale,
        parent_identity_never_wraps,
    );
}
