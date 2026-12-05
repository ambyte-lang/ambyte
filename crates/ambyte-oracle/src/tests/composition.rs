//! Witnesses W6 to W8, duplicate-target refusal, the result layers (Table 12a), and three tests from
//! reviewer G1 (N2 stale-first ordering, L4 atomicity on refusal, W3 resubmission), under exact-basis ticks.
//!
//! Oracle: Listing 3, Tables 12, 12a and 13 of the contract (exact-basis profile, W1 to W3) and the README
//! tariff, by hand. Each tick sequence is one multistep protocol; every event has its own assertion.

use std::collections::{BTreeMap, BTreeSet};

use super::{check_plan, context, effect, invocation, memory, occ, programs, slot, Expected};
use crate::harness::{
    default_evaluate, key_soundness, run_tick, CompletionOrder, Decision, InfrastructureFault,
    Intent, KeyDefect, MemoryStore, Operation, Status,
};
use crate::ir::{IntTy, Program, Ty, Value};
use crate::observation::{FailureCode, Outcome};

const U64: Ty = Ty::Int(IntTy::U64);
const CAPACITY: u64 = 128;

fn ensure(ok: bool, what: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(what.to_owned())
    }
}

fn keys(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|s| (*s).to_owned()).collect()
}

fn op(plan: Program, keys: crate::harness::KeyFn) -> Operation {
    let context = context(&plan);
    Operation {
        plan,
        context,
        keys,
        atom_reads: crate::harness::no_atom_reads,
    }
}

fn xy_store() -> MemoryStore {
    MemoryStore::new(
        [
            ("X".to_owned(), (U64, Value::U64(4))),
            ("Y".to_owned(), (U64, Value::U64(5))),
        ]
        .into_iter()
        .collect(),
    )
}

fn intent<'o>(seq: u64, op: &'o Operation, args: &[(&str, Value)], basis: u64) -> Intent<'o> {
    Intent {
        seq,
        op,
        invocation: invocation(args, basis),
    }
}

fn decisions(pairs: &[(u64, Decision)]) -> BTreeMap<u64, Decision> {
    pairs.iter().cloned().collect()
}

pub(crate) fn w6_bump_has_one_observation() -> Result<(), String> {
    // charge: read.slot 5 × 2 + const 1 + arith.U64 3 (m1 = 5) + arith.U64 3 (s = 10) + const 1 + cmp 2
    //   + require 1 + write 6 = 27
    let basis = memory(0, &[("X", U64, Value::U64(4)), ("Y", U64, Value::U64(5))]);
    let want = Expected {
        outcome: Outcome::Value(Value::U64(5)),
        proposal: vec![effect(9, &[], "X", U64, Value::U64(5))],
        reads: vec![slot("X"), slot("Y")],
        charge: 27,
    };
    check_plan(
        &programs::bump("X", "Y"),
        &basis,
        &invocation(&[], 0),
        &want,
    )
}

pub(crate) fn w6_bumps_applied_together_break_the_invariant() -> Result<(), String> {
    // each passes its own guard against X = 4, Y = 5; together they would settle X = 5, Y = 6, so X + Y = 11
    let basis = memory(0, &[("X", U64, Value::U64(4)), ("Y", U64, Value::U64(5))]);
    let run = |p: &Program| {
        crate::evaluate(
            p,
            &invocation(&[], 0),
            &context(p),
            &basis,
            &crate::harness::MemoryIntrinsics,
            &mut crate::schedule::Standard::Seeded(1),
        )
    };
    let (x, y) = (
        run(&programs::bump("X", "Y")),
        run(&programs::bump("Y", "X")),
    );
    let values = (
        x.proposal().first().map(|e| e.value.clone()),
        y.proposal().first().map(|e| e.value.clone()),
    );
    ensure(
        values == (Some(Value::U64(5)), Some(Value::U64(6))),
        &format!("together: {values:?}"),
    )
}

pub(crate) fn w6_write_only_keys_are_rejected() -> Result<(), String> {
    let (a, b) = (
        op(programs::bump("X", "Y"), |_| keys(&["X"])),
        op(programs::bump("Y", "X"), |_| keys(&["Y"])),
    );
    let defects = key_soundness(
        &intent(0, &a, &[], 0),
        &intent(1, &b, &[], 0),
        &xy_store().basis(),
    )
    .map_err(|e| format!("{e:?}"))?;
    let expected = vec![
        KeyDefect::OutsideKeys {
            side: 'A',
            slots: vec!["Y".to_owned()],
        },
        KeyDefect::OutsideKeys {
            side: 'B',
            slots: vec!["X".to_owned()],
        },
        KeyDefect::DisjointKeysInterfere,
    ];
    ensure(
        defects == expected,
        &format!("write-only keys: expected {expected:?}, got {defects:?}"),
    )
}

pub(crate) fn w6_covering_keys_are_accepted() -> Result<(), String> {
    let (a, b) = (
        op(programs::bump("X", "Y"), |_| keys(&["X", "Y"])),
        op(programs::bump("Y", "X"), |_| keys(&["X", "Y"])),
    );
    let defects = key_soundness(
        &intent(0, &a, &[], 0),
        &intent(1, &b, &[], 0),
        &xy_store().basis(),
    )
    .map_err(|e| format!("{e:?}"))?;
    ensure(
        defects.is_empty(),
        &format!("covering keys: got {defects:?}"),
    )
}

pub(crate) fn w6_covering_keys_serialise_and_the_retry_fails_its_guard() -> Result<(), String> {
    let (a, b) = (
        op(programs::bump("X", "Y"), |_| keys(&["X", "Y"])),
        op(programs::bump("Y", "X"), |_| keys(&["X", "Y"])),
    );
    let mut store = xy_store();
    let mut status = BTreeMap::new();
    let ingress = vec![intent(0, &a, &[], 0), intent(1, &b, &[], 0)];
    let t1 = run_tick(
        &mut store,
        &ingress,
        &mut status,
        CAPACITY,
        CompletionOrder::Ingress,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences");
    ensure(
        t1.decisions == decisions(&[(0, Decision::Committed), (1, Decision::DeferredKeys)]),
        &format!("tick 1: {:?}", t1.decisions),
    )?;
    let t2 = run_tick(
        &mut store,
        &ingress,
        &mut status,
        CAPACITY,
        CompletionOrder::Ingress,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences");
    ensure(
        t2.decisions == decisions(&[(1, Decision::RefusedStale)]),
        &format!("tick 2: {:?}", t2.decisions),
    )?;
    let retry = vec![intent(2, &b, &[], 1)];
    let t3 = run_tick(
        &mut store,
        &retry,
        &mut status,
        CAPACITY,
        CompletionOrder::Ingress,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences");
    ensure(
        t3.decisions == decisions(&[(2, Decision::Failed)]),
        &format!("tick 3: {:?}", t3.decisions),
    )?;
    let guard = t3.observations.get(&2).map(|o| o.outcome().clone());
    ensure(
        guard
            == Some(Outcome::Failures(vec![occ(
                &[],
                8,
                &[],
                FailureCode::Require,
            )])),
        &format!("retry outcome: {guard:?}"),
    )?;
    let x_y = (
        store.slots().get("X").cloned(),
        store.slots().get("Y").cloned(),
    );
    ensure(
        x_y == (Some((U64, Value::U64(5))), Some((U64, Value::U64(5)))),
        &format!("store: {x_y:?}"),
    )
}

pub(crate) fn w7_fill_has_one_observation() -> Result<(), String> {
    // charge: 80 rounds × (loop.round 1 + const 1 + write 6) = 640; value Unit (no result binding)
    let proposal = (0..80)
        .map(|i| effect(3, &[i], &format!("a/{i}"), U64, Value::U64(1)))
        .collect();
    let want = Expected {
        outcome: Outcome::Value(Value::Unit),
        proposal,
        reads: vec![],
        charge: 640,
    };
    check_plan(
        &programs::fill80(),
        &memory(0, &[]),
        &invocation(&[("prefix", Value::Str("a".to_owned()))], 0),
        &want,
    )
}

fn prefix_key(args: &BTreeMap<String, Value>) -> BTreeSet<String> {
    match args.get("prefix") {
        Some(Value::Str(p)) => keys(&[p.as_str()]),
        _ => BTreeSet::new(),
    }
}

fn w7_three_events(order: CompletionOrder) -> Result<(), String> {
    let fill = op(programs::fill80(), prefix_key);
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status = BTreeMap::new();
    let a = |s: &str| [("prefix", Value::Str(s.to_owned()))];
    let ingress = vec![intent(0, &fill, &a("a"), 0), intent(1, &fill, &a("b"), 0)];
    // (i) at S both are evaluated; capacity 128 admits A (80) in ingress order and defers B (80 more)
    let t1 = run_tick(
        &mut store,
        &ingress,
        &mut status,
        CAPACITY,
        order,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences");
    ensure(
        t1.observations.len() == 2,
        &format!("(i) {order:?}: both evaluated: {}", t1.observations.len()),
    )?;
    ensure(
        t1.decisions == w7_event_one_expected(),
        &format!("(i) {order:?}: {:?}", t1.decisions),
    )?;
    // (ii) the parent advanced to S′; B's original invocation names S and is refused stale, terminally
    ensure(store.parent().0 == 1, "(ii) parent advanced to S′")?;
    let t2 = run_tick(
        &mut store,
        &ingress,
        &mut status,
        CAPACITY,
        order,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences");
    ensure(
        t2.decisions == decisions(&[(1, Decision::RefusedStale)])
            && status.get(&1) == Some(&Status::RefusedStale),
        &format!("(ii) {order:?}: {:?}", t2.decisions),
    )?;
    // (iii) an explicit new invocation B′ against S′ commits
    let b2 = vec![intent(2, &fill, &a("b"), 1)];
    let t3 = run_tick(
        &mut store,
        &b2,
        &mut status,
        CAPACITY,
        order,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences");
    ensure(
        t3.decisions == decisions(&[(2, Decision::Committed)]),
        &format!("(iii) {order:?}: {:?}", t3.decisions),
    )
}

/// W7 event (i) alone: the decisions of the first tick, as the structured map the fault suite compares.
pub(crate) fn w7_event_one_decisions(order: CompletionOrder) -> BTreeMap<u64, Decision> {
    let fill = op(programs::fill80(), prefix_key);
    let a = |s: &str| [("prefix", Value::Str(s.to_owned()))];
    let ingress = vec![intent(0, &fill, &a("a"), 0), intent(1, &fill, &a("b"), 0)];
    run_tick(
        &mut MemoryStore::new(BTreeMap::new()),
        &ingress,
        &mut BTreeMap::new(),
        CAPACITY,
        order,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences")
    .decisions
}

/// W7 event (i)'s required decisions in either completion order: A committed, B deferred.
pub(crate) fn w7_event_one_expected() -> BTreeMap<u64, Decision> {
    decisions(&[(0, Decision::Committed), (1, Decision::DeferredCapacity)])
}

pub(crate) fn w7_capacity_in_ingress_order_when_finishing_in_order() -> Result<(), String> {
    w7_three_events(CompletionOrder::Ingress)
}

pub(crate) fn w7_capacity_in_ingress_order_when_finishing_reversed() -> Result<(), String> {
    w7_three_events(CompletionOrder::Reversed)
}

fn buf_store() -> MemoryStore {
    MemoryStore::new(
        [
            ("buf/head".to_owned(), (U64, Value::U64(7))),
            ("buf/text".to_owned(), (Ty::Str, Value::Str(String::new()))),
        ]
        .into_iter()
        .collect(),
    )
}

pub(crate) fn w8_edit_has_one_observation() -> Result<(), String> {
    // charge: read.slot 5 + const 1 + arith.U64 3 + write 6 × 2 = 21
    let basis = memory(
        0,
        &[
            ("buf/head", U64, Value::U64(7)),
            ("buf/text", Ty::Str, Value::Str(String::new())),
        ],
    );
    let want = Expected {
        outcome: Outcome::Value(Value::U64(8)),
        proposal: vec![
            effect(4, &[], "buf/head", U64, Value::U64(8)),
            effect(5, &[], "buf/text", Ty::Str, Value::Str("one".to_owned())),
        ],
        reads: vec![slot("buf/head")],
        charge: 21,
    };
    check_plan(
        &programs::edit(),
        &basis,
        &invocation(&[("text", Value::Str("one".to_owned()))], 0),
        &want,
    )
}

pub(crate) fn w8_second_edit_is_refused_stale_when_next_considered() -> Result<(), String> {
    let edit = op(programs::edit(), |_| keys(&["buf"]));
    let mut store = buf_store();
    let mut status = BTreeMap::new();
    let t = |s: &str| [("text", Value::Str(s.to_owned()))];
    let ingress = vec![
        intent(0, &edit, &t("one"), 0),
        intent(1, &edit, &t("two"), 0),
    ];
    let mut tick = || {
        run_tick(
            &mut store,
            &ingress,
            &mut status,
            CAPACITY,
            CompletionOrder::Ingress,
            &mut default_evaluate,
        )
        .expect("distinct ingress sequences")
        .decisions
    };
    let ticks = [tick(), tick(), tick()];
    let want = [
        decisions(&[(0, Decision::Committed), (1, Decision::DeferredKeys)]),
        decisions(&[(1, Decision::RefusedStale)]),
        BTreeMap::new(),
    ];
    ensure(ticks == want, &format!("ticks: {ticks:?}"))?;
    ensure(
        store.slots().get("buf/text") == Some(&(Ty::Str, Value::Str("one".to_owned()))),
        "first edit settled",
    )
}

pub(crate) fn duplicate_effects_are_preserved_in_the_proposal() -> Result<(), String> {
    // charge: const 1 × 2 + write 6 × 2 = 14; both effects on X kept, in identity order. The plan's result is
    // the second write's binding, and a write binds `()` (E-Write, owner ruling 2026-11-29), not the value.
    let want = Expected {
        outcome: Outcome::Value(Value::Unit),
        proposal: vec![
            effect(3, &[], "X", U64, Value::U64(1)),
            effect(4, &[], "X", U64, Value::U64(2)),
        ],
        reads: vec![],
        charge: 14,
    };
    check_plan(
        &programs::double_write(),
        &memory(0, &[]),
        &invocation(&[], 0),
        &want,
    )
}

pub(crate) fn duplicate_target_is_refused_at_settlement() -> Result<(), String> {
    let double = op(programs::double_write(), |_| keys(&["X"]));
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status = BTreeMap::new();
    let r = run_tick(
        &mut store,
        &[intent(0, &double, &[], 0)],
        &mut status,
        CAPACITY,
        CompletionOrder::Ingress,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences");
    ensure(
        r.decisions == decisions(&[(0, Decision::RefusedDuplicateTarget("X".to_owned()))]),
        &format!("{:?}", r.decisions),
    )?;
    ensure(
        store.slots().is_empty() && store.parent().0 == 0,
        "nothing settled",
    )
}

pub(crate) fn infrastructure_fault_voids_the_attempt() -> Result<(), String> {
    let fill = op(programs::fill80(), prefix_key);
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status = BTreeMap::new();
    let mut crash = |_: &Intent<'_>, _: &crate::harness::MemoryBasis| Err(InfrastructureFault);
    let r = run_tick(
        &mut store,
        &[intent(
            0,
            &fill,
            &[("prefix", Value::Str("a".to_owned()))],
            0,
        )],
        &mut status,
        CAPACITY,
        CompletionOrder::Ingress,
        &mut crash,
    )
    .expect("distinct ingress sequences");
    ensure(
        r.decisions == decisions(&[(0, Decision::Void)]) && r.observations.is_empty(),
        &format!("{r:?}"),
    )?;
    ensure(
        status.get(&0) == Some(&Status::Pending),
        "a void attempt stays pending",
    )
}

pub(crate) fn capacity_deferral_keeps_the_observation() -> Result<(), String> {
    // the deferred intent's evaluation is kept, unchanged, with its charge of 640 (W3)
    let fill = op(programs::fill80(), prefix_key);
    let mut store = MemoryStore::new(BTreeMap::new());
    let ingress = vec![
        intent(0, &fill, &[("prefix", Value::Str("a".to_owned()))], 0),
        intent(1, &fill, &[("prefix", Value::Str("b".to_owned()))], 0),
    ];
    let r = run_tick(
        &mut store,
        &ingress,
        &mut BTreeMap::new(),
        CAPACITY,
        CompletionOrder::Ingress,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences");
    let kept = r.observations.get(&1).map(crate::Observation::charge);
    ensure(
        kept == Some(640),
        &format!("deferred observation charge: {kept:?}"),
    )
}

fn n1_both_fit(order: CompletionOrder) -> Result<(), String> {
    let fill = op(programs::fill(40), prefix_key);
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status = BTreeMap::new();
    let a = |s: &str| [("prefix", Value::Str(s.to_owned()))];
    let ingress = vec![intent(0, &fill, &a("a"), 0), intent(1, &fill, &a("b"), 0)];
    let t1 = run_tick(
        &mut store,
        &ingress,
        &mut status,
        CAPACITY,
        order,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences");
    // both evaluated against S, both commit (40 + 40 <= 128), neither refused stale by the other's acceptance
    ensure(
        t1.observations.len() == 2,
        &format!("N1 {order:?}: both evaluated"),
    )?;
    ensure(
        t1.decisions == decisions(&[(0, Decision::Committed), (1, Decision::Committed)]),
        &format!("N1 {order:?}: {:?}", t1.decisions),
    )?;
    // one transition S -> S': the parent advanced exactly once and holds all 80 writes
    ensure(
        store.parent().0 == 1 && store.slots().len() == 80,
        &format!(
            "N1 {order:?}: parent {:?}, {} slots",
            store.parent(),
            store.slots().len()
        ),
    )
}

pub(crate) fn n1_two_fitting_proposals_settle_in_one_transition() -> Result<(), String> {
    n1_both_fit(CompletionOrder::Ingress)?;
    n1_both_fit(CompletionOrder::Reversed)
}

pub(crate) fn n2_stale_candidate_is_refused_before_key_contention() -> Result<(), String> {
    // after edit 0 commits (S -> S'), a fresh edit against S' holds `buf`; the stale edit 1 named S. Checked
    // first for basis validity, edit 1 is refused stale in this tick instead of waiting on the key.
    let edit = op(programs::edit(), |_| keys(&["buf"]));
    let mut store = buf_store();
    let mut status = BTreeMap::new();
    let t = |s: &str| [("text", Value::Str(s.to_owned()))];
    let first = vec![intent(0, &edit, &t("one"), 0)];
    run_tick(
        &mut store,
        &first,
        &mut status,
        CAPACITY,
        CompletionOrder::Ingress,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences");
    let second = vec![
        intent(2, &edit, &t("three"), 1),
        intent(1, &edit, &t("two"), 0),
    ];
    let r = run_tick(
        &mut store,
        &second,
        &mut status,
        CAPACITY,
        CompletionOrder::Ingress,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences");
    ensure(
        r.decisions == decisions(&[(1, Decision::RefusedStale), (2, Decision::Committed)]),
        &format!("N2: {:?}", r.decisions),
    )
}

pub(crate) fn n3_separate_writes_to_one_target_are_a_key_conflict() -> Result<(), String> {
    // two valid proposals, one effect each on X: a composition conflict (keys), not a duplicate-target refusal
    let set = op(programs::set_x(), |_| keys(&["X"]));
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status = BTreeMap::new();
    let ingress = vec![intent(0, &set, &[], 0), intent(1, &set, &[], 0)];
    let r = run_tick(
        &mut store,
        &ingress,
        &mut status,
        CAPACITY,
        CompletionOrder::Ingress,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences");
    ensure(
        r.decisions == decisions(&[(0, Decision::Committed), (1, Decision::DeferredKeys)]),
        &format!("N3: {:?}", r.decisions),
    )
}

pub(crate) fn keys_cover_by_path_components() -> Result<(), String> {
    use crate::harness::{covers, overlaps};
    ensure(
        covers("buffer/1", "buffer/1/head"),
        "buffer/1 covers buffer/1/head",
    )?;
    ensure(
        !covers("buffer/1", "buffer/10"),
        "buffer/1 must not cover buffer/10",
    )?;
    ensure(
        !covers("buffer/1/head", "buffer/1"),
        "a descendant does not cover its ancestor",
    )?;
    ensure(
        overlaps("buffer/1", "buffer/1/head") && overlaps("buffer/1/head", "buffer/1"),
        "overlap is symmetric",
    )?;
    ensure(
        !overlaps("buffer/1", "buffer/10"),
        "buffer/1 and buffer/10 are disjoint",
    )
}

pub(crate) fn ancestor_and_descendant_keys_conflict_either_way() -> Result<(), String> {
    let whole = op(programs::edit(), |_| keys(&["buf"]));
    let head = op(programs::edit(), |_| keys(&["buf/head"]));
    let t = [("text", Value::Str("x".to_owned()))];
    for (first, second) in [(&whole, &head), (&head, &whole)] {
        let mut store = buf_store();
        let ingress = vec![intent(0, first, &t, 0), intent(1, second, &t, 0)];
        let r = run_tick(
            &mut store,
            &ingress,
            &mut BTreeMap::new(),
            CAPACITY,
            CompletionOrder::Ingress,
            &mut default_evaluate,
        )
        .expect("distinct ingress sequences");
        ensure(
            r.decisions.get(&1) == Some(&Decision::DeferredKeys),
            &format!("ancestor/descendant: {:?}", r.decisions),
        )?;
    }
    Ok(())
}

pub(crate) fn n2_stale_candidate_before_fresh_does_not_block_key() -> Result<(), String> {
    // Stale intent 1 precedes fresh intent 2 in ingress order; stale refusal must not reserve `buf`.
    let edit = op(programs::edit(), |_| keys(&["buf"]));
    let mut store = buf_store();
    let mut status = BTreeMap::new();
    let t = |s: &str| [("text", Value::Str(s.to_owned()))];
    run_tick(
        &mut store,
        &[intent(0, &edit, &t("one"), 0)],
        &mut status,
        CAPACITY,
        CompletionOrder::Ingress,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences");
    let second = vec![
        intent(1, &edit, &t("two"), 0),
        intent(2, &edit, &t("three"), 1),
    ];
    let r = run_tick(
        &mut store,
        &second,
        &mut status,
        CAPACITY,
        CompletionOrder::Ingress,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences");
    ensure(
        r.decisions == decisions(&[(1, Decision::RefusedStale), (2, Decision::Committed)]),
        &format!("N2 [stale, fresh]: {:?}", r.decisions),
    )?;
    ensure(
        store.slots().get("buf/text") == Some(&(Ty::Str, Value::Str("three".to_owned()))),
        "fresh candidate settled after stale refusal",
    )
}

pub(crate) fn l4_refused_and_void_ticks_leave_store_unchanged() -> Result<(), String> {
    let double = op(programs::double_write(), |_| keys(&["X"]));
    let mut store = buf_store();
    let before = store.clone();
    let mut status = BTreeMap::new();
    let r1 = run_tick(
        &mut store,
        &[intent(0, &double, &[], 0)],
        &mut status,
        CAPACITY,
        CompletionOrder::Ingress,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences");
    ensure(
        r1.decisions == decisions(&[(0, Decision::RefusedDuplicateTarget("X".to_owned()))])
            && store == before,
        "refused tick must leave store unchanged",
    )?;
    let mut crash = |_: &Intent<'_>, _: &crate::harness::MemoryBasis| Err(InfrastructureFault);
    let r2 = run_tick(
        &mut store,
        &[intent(1, &double, &[], 0)],
        &mut status,
        CAPACITY,
        CompletionOrder::Ingress,
        &mut crash,
    )
    .expect("distinct ingress sequences");
    ensure(
        r2.decisions == decisions(&[(1, Decision::Void)]) && store == before,
        "void tick must leave store unchanged",
    )
}

pub(crate) fn w3_resubmitted_intent_against_new_basis_succeeds() -> Result<(), String> {
    let edit = op(programs::edit(), |_| keys(&["buf"]));
    let mut store = buf_store();
    let mut status = BTreeMap::new();
    let t = |s: &str| [("text", Value::Str(s.to_owned()))];
    let first = vec![
        intent(0, &edit, &t("one"), 0),
        intent(1, &edit, &t("two"), 0),
    ];
    run_tick(
        &mut store,
        &first,
        &mut status,
        CAPACITY,
        CompletionOrder::Ingress,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences");
    run_tick(
        &mut store,
        &first,
        &mut status,
        CAPACITY,
        CompletionOrder::Ingress,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences");
    // Re-include terminally refused intent 1 alongside a new intent 2 against the new basis 1.
    let retry = vec![
        intent(1, &edit, &t("two"), 0),
        intent(2, &edit, &t("two"), 1),
    ];
    let t3 = run_tick(
        &mut store,
        &retry,
        &mut status,
        CAPACITY,
        CompletionOrder::Ingress,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences");
    ensure(
        t3.decisions == decisions(&[(2, Decision::Committed)])
            && status.get(&1) == Some(&Status::RefusedStale)
            && status.get(&2) == Some(&Status::Committed),
        &format!("W3 retry: {:?}", t3.decisions),
    )?;
    ensure(
        store.parent().0 == 2
            && store.slots().get("buf/head") == Some(&(U64, Value::U64(9)))
            && store.slots().get("buf/text") == Some(&(Ty::Str, Value::Str("two".to_owned()))),
        "new intent against new basis settled",
    )
}

mod run {
    super::super::witness_tests!(
        n1_two_fitting_proposals_settle_in_one_transition,
        n2_stale_candidate_is_refused_before_key_contention,
        n3_separate_writes_to_one_target_are_a_key_conflict,
        keys_cover_by_path_components,
        ancestor_and_descendant_keys_conflict_either_way,
        w6_bump_has_one_observation,
        w6_bumps_applied_together_break_the_invariant,
        w6_write_only_keys_are_rejected,
        w6_covering_keys_are_accepted,
        w6_covering_keys_serialise_and_the_retry_fails_its_guard,
        w7_fill_has_one_observation,
        w7_capacity_in_ingress_order_when_finishing_in_order,
        w7_capacity_in_ingress_order_when_finishing_reversed,
        w8_edit_has_one_observation,
        w8_second_edit_is_refused_stale_when_next_considered,
        duplicate_effects_are_preserved_in_the_proposal,
        duplicate_target_is_refused_at_settlement,
        infrastructure_fault_voids_the_attempt,
        capacity_deferral_keeps_the_observation,
        n2_stale_candidate_before_fresh_does_not_block_key,
        l4_refused_and_void_ticks_leave_store_unchanged,
        w3_resubmitted_intent_against_new_basis_succeeds,
    );
}
