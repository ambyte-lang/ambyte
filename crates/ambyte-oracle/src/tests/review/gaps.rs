//! Behaviour the specification leaves open, pinned as the oracle has it today.

use std::collections::{BTreeMap, BTreeSet};

use super::{c, empty, ensure, intent, key, none, operation, tick, write, U64};
use crate::context::AdmittedContext;
use crate::harness::{Decision, MemoryStore, Operation};
use crate::ir::{Op, Program, Value};
use crate::observation::{Outcome, ReadDep};
use crate::tariff::Tariff;
use crate::tests::{
    all_capabilities, check_plan, effect, invocation, memory, n, program, programs, region, step,
    text, var, versions, Expected,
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

/// L4 does not say whether a tick that commits only proposals with no effects produces a new parent. The
/// oracle keeps the parent, so intents that name it stay fresh. A host that advances the parent on every
/// commit would refuse them as stale.
pub(crate) fn gap_commit_without_effects_keeps_the_parent() -> Result<(), String> {
    let pure = operation(programs::w4(), |_| BTreeSet::new());
    let mut store = MemoryStore::new(BTreeMap::new());
    let got = tick(&mut store, &[intent(0, &pure, &[])], 128);
    let expected: BTreeMap<u64, Decision> = [(0, Decision::Committed)].into();
    ensure(got == expected, &format!("pure commit: {got:?}"))?;
    ensure(store.parent().0 == 0, "the parent advanced without a write")
}

/// Section 4.3 says a violation is not an outcome, and Table 7 has no layer for it. The oracle's host
/// settles a violation exactly like a language failure: terminal `Failed`.
pub(crate) fn gap_violation_settles_as_a_language_failure() -> Result<(), String> {
    let plan = programs::w1();
    let broken_bound = Operation {
        context: AdmittedContext::with_bound(
            all_capabilities(),
            versions(),
            Tariff::oracle_v1(),
            1,
        ),
        plan,
        keys: |_| BTreeSet::new(),
    };
    let mut store = MemoryStore::new(BTreeMap::new());
    let got = tick(&mut store, &[intent(0, &broken_bound, &[])], 128);
    let expected: BTreeMap<u64, Decision> = [(0, Decision::Failed)].into();
    ensure(got == expected, &format!("violation: {got:?}"))
}

fn set_x(value: u64, name: &str) -> Program {
    let body = vec![
        step(1, "v", c(value)),
        step(2, "w", write(vec![text("X")], "v", &[])),
    ];
    program(name, &[], region(body, Some("v")))
}

/// D8 leaves two proposals on one target to the keys (D3), and L4 takes the union of the selected proposals.
/// Both assume the keys cover the writes. The host does not check that: with keys that do not cover `X`, two
/// proposals that write `X` both commit, and the later one in ingress order silently wins.
pub(crate) fn gap_uncovered_writes_to_one_target_both_commit() -> Result<(), String> {
    let (one, two) = (
        operation(set_x(1, "set-1"), |_| key("A")),
        operation(set_x(2, "set-2"), |_| key("B")),
    );
    for (first, second, last) in [(&one, &two, 2), (&two, &one, 1)] {
        let mut store = MemoryStore::new(BTreeMap::new());
        let got = tick(
            &mut store,
            &[intent(0, first, &[]), intent(1, second, &[])],
            128,
        );
        let expected: BTreeMap<u64, Decision> =
            [(0, Decision::Committed), (1, Decision::Committed)].into();
        ensure(got == expected, &format!("uncovered writes: {got:?}"))?;
        let x = store.slots().get("X").cloned();
        ensure(
            x == Some((U64, Value::U64(last))),
            &format!("X after both commit: {x:?}"),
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

/// Key coverage compares components and drops empty ones, but targets are compared as strings. `buf/head`
/// and `buf//head` are one path to the keys and two targets to D8 and the store: a proposal that writes both
/// is not a duplicate, and both are stored.
pub(crate) fn gap_equal_component_paths_are_distinct_targets() -> Result<(), String> {
    let body = vec![
        step(1, "one", c(1)),
        step(2, "w1", write(vec![text("buf/head")], "one", &[])),
        step(3, "w2", write(vec![text("buf//head")], "one", &[])),
    ];
    let plan = program("two-spellings", &[], region(body, Some("one")));
    // charge: const 1 + write 6 × 2 = 13
    let expected = Expected {
        outcome: Outcome::Value(Value::U64(1)),
        proposal: vec![
            effect(2, &[], "buf/head", U64, Value::U64(1)),
            effect(3, &[], "buf//head", U64, Value::U64(1)),
        ],
        reads: vec![],
        charge: 13,
    };
    check_plan(&plan, &empty(), &none(), &expected)?;
    ensure(
        crate::harness::covers("buf/head", "buf//head")
            && crate::harness::covers("buf//head", "buf/head"),
        "the two spellings cover each other",
    )?;
    let op = operation(plan, |_| key("buf"));
    let mut store = MemoryStore::new(BTreeMap::new());
    let got = tick(&mut store, &[intent(0, &op, &[])], 128);
    let expected: BTreeMap<u64, Decision> = [(0, Decision::Committed)].into();
    ensure(got == expected, &format!("two spellings: {got:?}"))?;
    ensure(store.slots().len() == 2, "both spellings are stored")
}

mod run {
    crate::tests::witness_tests!(
        gap_capacity_skips_a_candidate_that_does_not_fit,
        gap_commit_without_effects_keeps_the_parent,
        gap_violation_settles_as_a_language_failure,
        gap_uncovered_writes_to_one_target_both_commit,
        gap_a_key_value_can_add_path_components,
        gap_equal_component_paths_are_distinct_targets,
    );
}
