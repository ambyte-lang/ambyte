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
        context: AdmittedContext::with_bound_unchecked(
            all_capabilities(),
            versions(),
            Tariff::oracle_v1(),
            1,
        ),
        plan: programs::w1(),
        keys: |_| BTreeSet::new(),
        atom_reads: crate::harness::no_atom_reads,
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
    )
    .expect("distinct ingress sequences");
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

/// The observation an evaluation reports under the Source and the Reverse schedules.
fn under_both(
    plan: &Program,
    inv: &crate::context::Invocation,
    basis: &crate::harness::MemoryBasis,
) -> (Outcome, Outcome) {
    use crate::harness::MemoryIntrinsics;
    use crate::schedule::Standard;
    let ctx = crate::tests::context(plan);
    let run = |mut s: Standard| {
        crate::evaluate(plan, inv, &ctx, basis, &MemoryIntrinsics, &mut s)
            .outcome()
            .clone()
    };
    (run(Standard::Source), run(Standard::Reverse))
}

/// Decided 2026-12-05 (#474, was the gap `gap_violation_named_depends_on_the_schedule`): when several
/// instances cannot fire, the evaluator names the root violation of least instance identity, under every
/// schedule. Source and Reverse both name site 1.
pub(crate) fn violation_named_is_the_least_root_under_every_schedule() -> Result<(), String> {
    use crate::observation::Violation;
    let plan = program(
        "two-bad-keys",
        &["s"],
        region(
            vec![
                step(1, "a", Op::Has(vec![text("buf/"), var("s")])),
                step(2, "b", Op::Has(vec![text("buf/"), var("s")])),
            ],
            Some("a"),
        ),
    );
    let inv = invocation(&[("s", Value::Str(String::new()))], 0);
    let site1 = Outcome::Violation(Violation::MalformedPlan(n(
        "key at site 1 is not a canonical slot",
    )));
    let got = under_both(&plan, &inv, &memory(0, &[]));
    ensure(got == (site1.clone(), site1), &format!("{got:?}"))
}

/// Ruling #474, mixed kinds: site 1 reads a mistagged slot (an adapter fault) and site 2 renders a
/// non-canonical key. Both schedules name the adapter fault at site 1, so the kind does not depend on the
/// schedule either.
pub(crate) fn violation_of_another_kind_is_named_by_identity() -> Result<(), String> {
    use crate::ir::Site;
    use crate::observation::Violation;
    let plan = program(
        "mistag-then-bad-key",
        &["s"],
        region(
            vec![
                step(1, "a", Op::Read(vec![text("x")], U64)),
                step(2, "b", Op::Has(vec![text("buf/"), var("s")])),
            ],
            Some("a"),
        ),
    );
    let inv = invocation(&[("s", Value::Str(String::new()))], 0);
    let basis = memory(0, &[("x", U64, Value::Bool(true))]);
    let want = Outcome::Violation(Violation::AdapterMistaggedSlot { site: Site(1) });
    let got = under_both(&plan, &inv, &basis);
    ensure(got == (want.clone(), want), &format!("{got:?}"))
}

/// Ruling #474: an instance that awaits a violated instance is violated itself, not a second root and not
/// inactive. Site 2 consumes site 1's violated result and would itself be malformed; site 3 is an
/// independent root. Both schedules name site 1.
pub(crate) fn a_descendant_of_a_violation_is_not_a_second_root() -> Result<(), String> {
    use crate::observation::Violation;
    let plan = program(
        "violated-descendant",
        &["s"],
        region(
            vec![
                step(1, "a", Op::Has(vec![text("buf/"), var("s")])),
                step(2, "d", Op::Require(n("a"))),
                step(3, "b", Op::Has(vec![text("buf/"), var("s")])),
            ],
            Some("a"),
        ),
    );
    let inv = invocation(&[("s", Value::Str(String::new()))], 0);
    let site1 = Outcome::Violation(Violation::MalformedPlan(n(
        "key at site 1 is not a canonical slot",
    )));
    let got = under_both(&plan, &inv, &memory(0, &[]));
    ensure(got == (site1.clone(), site1), &format!("{got:?}"))
}

/// Decided 2026-12-05 (#474, was the gap `gap_a_mistagged_slot_delivers_its_value`): an adapter that tags a
/// slot `U64` but holds a string broke its port contract. The read is the violation `AdapterMistaggedSlot`,
/// reported alone with charge 0, no reads and no proposal.
pub(crate) fn a_mistagged_slot_is_an_adapter_violation() -> Result<(), String> {
    use crate::ir::Site;
    use crate::observation::Violation;
    let plan = program(
        "mistagged-read",
        &[],
        region(
            vec![step(1, "v", Op::Read(vec![text("x")], U64))],
            Some("v"),
        ),
    );
    let basis = memory(0, &[("x", U64, Value::Str(n("not a number")))]);
    let want = Expected {
        outcome: Outcome::Violation(Violation::AdapterMistaggedSlot { site: Site(1) }),
        proposal: vec![],
        reads: vec![],
        charge: 0,
    };
    check_plan(&plan, &basis, &invocation(&[], 0), &want)
}

/// Ruling #474: a consistent pair of another type is still the language failure `wrong_type`, and a presence
/// check does not inspect the value, so `has` of a mistagged slot is `true`.
pub(crate) fn a_consistent_pair_of_another_type_is_wrong_type_and_has_is_presence_only(
) -> Result<(), String> {
    use crate::observation::{FailureCode, Occurrence};
    let read = program(
        "wrong-type",
        &[],
        region(
            vec![step(1, "v", Op::Read(vec![text("x")], U64))],
            Some("v"),
        ),
    );
    let consistent = memory(0, &[("x", crate::ir::Ty::Bool, Value::Bool(true))]);
    let got = observe_outcome(&read, &consistent);
    let wrong_type = matches!(&got, Outcome::Failures(f) if f.iter().map(|o: &Occurrence| &o.code).eq([&FailureCode::WrongType]));
    let has = program(
        "has-mistagged",
        &[],
        region(vec![step(1, "h", Op::Has(vec![text("x")]))], Some("h")),
    );
    let mistagged = memory(0, &[("x", U64, Value::Str(n("not a number")))]);
    let present = observe_outcome(&has, &mistagged) == Outcome::Value(Value::Bool(true));
    ensure(wrong_type && present, &format!("{got:?} {present}"))
}

fn observe_outcome(plan: &Program, basis: &crate::harness::MemoryBasis) -> Outcome {
    super::observe(plan, basis, &invocation(&[], 0))
        .outcome()
        .clone()
}

/// Decided 2026-12-05 (#474, was the gap `gap_repeated_sequence_number_depends_on_completion_order`): a
/// tick whose batch repeats a sequence number is refused before selection, under every profile and every
/// completion order. Nothing is evaluated; the store and the status map are unchanged.
pub(crate) fn a_repeated_sequence_number_refuses_the_tick() -> Result<(), String> {
    use crate::harness::{default_evaluate, run_tick, CompletionOrder, TickError};
    let ok = operation(
        program("ok", &[], region(vec![step(1, "v", c(1))], Some("v"))),
        |_| key("A"),
    );
    let failing = operation(
        program(
            "failing",
            &[],
            region(vec![step(1, "f", Op::Fail(n("Q")))], Some("f")),
        ),
        |_| key("B"),
    );
    let ingress = [intent(0, &ok, &[]), intent(0, &failing, &[])];
    let mut results = Vec::new();
    for order in [CompletionOrder::Ingress, CompletionOrder::Reversed] {
        let mut store = MemoryStore::new(BTreeMap::new());
        let mut status = BTreeMap::new();
        let mut calls = 0_u32;
        let mut counting = |i: &crate::harness::Intent<'_>, b: &crate::harness::MemoryBasis| {
            calls += 1;
            default_evaluate(i, b)
        };
        let r = run_tick(&mut store, &ingress, &mut status, 8, order, &mut counting).err();
        results.push((r, calls, status.is_empty(), store.parent()));
    }
    let refused = (
        Some(TickError::DuplicateSequence { sequence: 0 }),
        0,
        true,
        crate::ports::BasisId(0),
    );
    ensure(results == [refused, refused], &format!("{results:?}"))
}

/// Ruling #474, first-profile differential (was the gap `gap_a_void_duplicate_lends_its_keys_under_the_first_profile`):
/// two intents share sequence 0; the first writes `x` holding no key, the second holds the key `x` and its
/// evaluation would be void. The tick is refused, so the void intent's key can no longer cover the first's
/// write: the parent stays 0, nothing is evaluated, and a sequence already terminal does not escape the
/// check.
pub(crate) fn a_void_duplicate_cannot_lend_its_keys() -> Result<(), String> {
    use crate::harness::{
        run_tick, CompletionOrder, InfrastructureFault, Intent, MemoryBasis, Status, TickError,
    };
    let body = vec![
        step(1, "v", c(1)),
        step(2, "w", write(vec![text("x")], "v", &[])),
    ];
    let writer = operation(program("set-x", &[], region(body, Some("v"))), |_| {
        BTreeSet::new()
    });
    let keyed = operation(programs::w1(), |_| key("x"));
    let ingress = [intent(0, &writer, &[]), intent(0, &keyed, &[])];
    let mut calls = 0_u32;
    let mut evaluator = |i: &Intent<'_>, b: &MemoryBasis| {
        calls += 1;
        if std::ptr::eq(i.op, std::ptr::from_ref(&keyed)) {
            Err(InfrastructureFault)
        } else {
            crate::harness::default_evaluate(i, b)
        }
    };
    let mut store = MemoryStore::new(BTreeMap::new());
    let fresh = run_tick(
        &mut store,
        &ingress,
        &mut BTreeMap::new(),
        8,
        CompletionOrder::Ingress,
        &mut evaluator,
    )
    .err();
    // A repeated sequence whose status is already terminal is refused too, and the status is kept.
    let mut status: BTreeMap<u64, Status> = [(0, Status::RefusedStale)].into();
    let terminal = run_tick(
        &mut store,
        &ingress,
        &mut status,
        8,
        CompletionOrder::Ingress,
        &mut evaluator,
    )
    .err();
    let refused = Some(TickError::DuplicateSequence { sequence: 0 });
    ensure(
        fresh == refused
            && terminal == refused
            && calls == 0
            && status == [(0, Status::RefusedStale)].into()
            && store.parent() == crate::ports::BasisId(0),
        &format!(
            "{fresh:?} {terminal:?} {calls} {status:?} {:?}",
            store.parent()
        ),
    )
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

/// The rulings of 2026-12-05 (#474), spelled out as test functions so the test plan can cite them.
mod decided {
    #[test]
    fn violation_named_is_the_least_root_under_every_schedule() {
        assert_eq!(
            super::violation_named_is_the_least_root_under_every_schedule(),
            Ok(())
        );
    }
    #[test]
    fn violation_of_another_kind_is_named_by_identity() {
        assert_eq!(
            super::violation_of_another_kind_is_named_by_identity(),
            Ok(())
        );
    }
    #[test]
    fn a_descendant_of_a_violation_is_not_a_second_root() {
        assert_eq!(
            super::a_descendant_of_a_violation_is_not_a_second_root(),
            Ok(())
        );
    }
    #[test]
    fn a_mistagged_slot_is_an_adapter_violation() {
        assert_eq!(super::a_mistagged_slot_is_an_adapter_violation(), Ok(()));
    }
    #[test]
    fn a_consistent_pair_of_another_type_is_wrong_type_and_has_is_presence_only() {
        assert_eq!(
            super::a_consistent_pair_of_another_type_is_wrong_type_and_has_is_presence_only(),
            Ok(())
        );
    }
    #[test]
    fn a_repeated_sequence_number_refuses_the_tick() {
        assert_eq!(super::a_repeated_sequence_number_refuses_the_tick(), Ok(()));
    }
    #[test]
    fn a_void_duplicate_cannot_lend_its_keys() {
        assert_eq!(super::a_void_duplicate_cannot_lend_its_keys(), Ok(()));
    }
}
