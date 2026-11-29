//! Behaviour the specification leaves open, pinned as the oracle has it today.

use std::collections::{BTreeMap, BTreeSet};

use super::{c, ensure, intent, key, operation, tick, write, U64};
use crate::context::AdmittedContext;
use crate::harness::{Decision, MemoryStore, Operation};
use crate::ir::{Op, Program, Value};
use crate::observation::{Outcome, ReadDep};
use crate::tariff::Tariff;
use crate::tests::{
    all_capabilities, check_plan, invocation, memory, n, program, programs, region, step, text,
    var, versions, Expected,
};

fn prefix_key(args: &BTreeMap<String, Value>) -> BTreeSet<String> {
    match args.get("prefix") {
        Some(Value::Str(p)) => key(p),
        _ => BTreeSet::new(),
    }
}

fn prefix(p: &str) -> [(&'static str, Value); 1] {
    [("prefix", Value::Str(n(p)))]
}

/// D4 says a candidate that does not fit is deferred; it does not say whether allocation then stops. The
/// oracle skips it and goes on: with capacity 128, A (80) commits, B (80) is deferred and C (40) commits. A
/// host that stops at the first candidate that does not fit would defer C too.
pub(crate) fn gap_capacity_skips_a_candidate_that_does_not_fit() -> Result<(), String> {
    let (big, small) = (
        operation(programs::fill80(), prefix_key),
        operation(programs::fill(40), prefix_key),
    );
    let ingress = [
        intent(0, &big, &prefix("a")),
        intent(1, &big, &prefix("b")),
        intent(2, &small, &prefix("c")),
    ];
    let mut store = MemoryStore::new(BTreeMap::new());
    let got = tick(&mut store, &ingress, 128);
    let expected: BTreeMap<u64, Decision> = [
        (0, Decision::Committed),
        (1, Decision::DeferredCapacity),
        (2, Decision::Committed),
    ]
    .into();
    ensure(got == expected, &format!("capacity: {got:?}"))
}

/// Echo design decision O11 (owner, 2026-11-29): a commit is receipt-bearing and advances the named parent
/// even when it has no effects. So a tick that commits only a read-only proposal produces a new parent, its
/// state is unchanged, and an intent that still names the old parent is then stale.
pub(crate) fn commit_without_effects_advances_the_parent() -> Result<(), String> {
    let pure = operation(programs::w4(), |_| BTreeSet::new());
    let mut store = MemoryStore::new(BTreeMap::new());
    let got = tick(&mut store, &[intent(0, &pure, &[])], 128);
    let expected: BTreeMap<u64, Decision> = [(0, Decision::Committed)].into();
    ensure(got == expected, &format!("pure commit: {got:?}"))?;
    ensure(
        store.parent().0 == 1,
        "a commit without effects advances the parent",
    )?;
    ensure(store.slots().is_empty(), "the state is unchanged")?;
    let later = tick(&mut store, &[intent(1, &pure, &[])], 128);
    let stale: BTreeMap<u64, Decision> = [(1, Decision::RefusedStale)].into();
    ensure(
        later == stale,
        &format!("an intent naming the old parent: {later:?}"),
    )
}

/// Echo design decision O10 (owner, 2026-11-29): an invariant violation aborts the affected settlement unit,
/// the whole tick. The violating intent is refused terminally; every other candidate of the tick settles
/// nothing and stays pending (`Aborted`), its observation kept; the parent does not advance. The violation
/// here is a static bound below the charge.
pub(crate) fn a_violation_aborts_the_whole_settlement() -> Result<(), String> {
    let broken_bound = Operation {
        context: AdmittedContext::with_bound(
            all_capabilities(),
            versions(),
            Tariff::oracle_v1(),
            1,
        ),
        plan: programs::w1(),
        keys: |_| BTreeSet::new(),
    };
    let peer = operation(set_x(1, "set-1"), |_| key("X"));
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status = BTreeMap::new();
    let report = crate::harness::run_tick(
        &mut store,
        &[intent(0, &peer, &[]), intent(1, &broken_bound, &[])],
        &mut status,
        128,
        crate::harness::CompletionOrder::Ingress,
        &mut crate::harness::default_evaluate,
    );
    let expected: BTreeMap<u64, Decision> =
        [(0, Decision::Aborted), (1, Decision::RefusedViolation)].into();
    ensure(
        report.decisions == expected,
        &format!("violation: {:?}", report.decisions),
    )?;
    ensure(
        store.slots().is_empty() && store.parent().0 == 0,
        "an aborted settlement changes nothing",
    )?;
    ensure(
        status.get(&0) == Some(&crate::harness::Status::Pending)
            && status.get(&1) == Some(&crate::harness::Status::RefusedViolation),
        &format!("states: {status:?}"),
    )?;
    ensure(
        report.observations.contains_key(&0),
        "the aborted peer keeps its observation",
    )
}

fn set_x(value: u64, name: &str) -> Program {
    let body = vec![
        step(1, "v", c(value)),
        step(2, "w", write(vec![text("X")], "v", &[])),
    ];
    program(name, &[], region(body, Some("v")))
}

/// Owner ruling 2026-11-29 (decision 4): the host refuses, terminally and before capacity, a proposal that
/// reads or writes a slot outside its keys. Without the check, two proposals whose keys do not cover `X` both
/// wrote `X` and the later one in ingress order silently won; L3 rested entirely on the compiler.
pub(crate) fn host_refuses_a_proposal_outside_its_keys() -> Result<(), String> {
    let (one, two) = (
        operation(set_x(1, "set-1"), |_| key("A")),
        operation(set_x(2, "set-2"), |_| key("B")),
    );
    for (first, second) in [(&one, &two), (&two, &one)] {
        let mut store = MemoryStore::new(BTreeMap::new());
        let got = tick(
            &mut store,
            &[intent(0, first, &[]), intent(1, second, &[])],
            128,
        );
        let refused = || Decision::RefusedOutsideKeys(n("X"));
        let expected: BTreeMap<u64, Decision> = [(0, refused()), (1, refused())].into();
        ensure(got == expected, &format!("uncovered writes: {got:?}"))?;
        ensure(
            store.slots().is_empty() && store.parent().0 == 0,
            "nothing settles when every proposal is refused",
        )?;
    }
    Ok(())
}

/// Section 2.5 makes a slot a path of components, and Table 4 renders a key "by putting the values of its
/// names in place". The oracle renders to a string, so a `Str` value that contains `/` adds components: the
/// key `buf/` + `id` with `id = "1/head"` reads the slot `buf/1/head`.
pub(crate) fn gap_a_key_value_can_add_path_components() -> Result<(), String> {
    let plan = program(
        "read-by-id",
        &["id"],
        region(
            vec![step(1, "v", Op::Read(vec![text("buf/"), var("id")], U64))],
            Some("v"),
        ),
    );
    let basis = memory(0, &[("buf/1/head", U64, Value::U64(9))]);
    let inv = invocation(&[("id", Value::Str(n("1/head")))], 0);
    // charge: read.slot 5
    let expected = Expected {
        outcome: Outcome::Value(Value::U64(9)),
        proposal: vec![],
        reads: vec![ReadDep::Slot(n("buf/1/head"))],
        charge: 5,
    };
    check_plan(&plan, &basis, &inv, &expected)
}

mod run {
    crate::tests::witness_tests!(
        gap_capacity_skips_a_candidate_that_does_not_fit,
        commit_without_effects_advances_the_parent,
        a_violation_aborts_the_whole_settlement,
        host_refuses_a_proposal_outside_its_keys,
        gap_a_key_value_can_add_path_components,
    );
}
