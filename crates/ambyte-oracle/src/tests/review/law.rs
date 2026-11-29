//! The digest and the law: the canonical encoding against independent vectors, and L1 over every schedule.

use super::{c, empty, ensure, guards, none, observe, rules, single, write, U64};
use crate::context::Invocation;
use crate::evaluate;
use crate::harness::{MemoryBasis, MemoryIntrinsics};
use crate::ir::{Op, Program, Ty, Value};
use crate::schedule::{Pick, Schedule};
use crate::tests::{context, invocation, memory, n, programs, region, step, text};

/// The digest binds each of the four parts. Each pair differs in exactly one part; a digest that left that
/// part out would be equal. `digest_distinguishes_observations` compares one pair that differs in outcome
/// and charge together, which a digest of the outcome alone passes.
pub(crate) fn digest_binds_each_part_separately() -> Result<(), String> {
    let has = |slot: &str| Op::Has(vec![text(slot)]);
    let pairs = [
        (
            "outcome",
            single("o1", vec![step(1, "x", c(1))], "x"),
            single("o2", vec![step(1, "x", c(2))], "x"),
        ),
        (
            "proposal",
            single(
                "p1",
                vec![
                    step(1, "x", c(1)),
                    step(2, "w", write(vec![text("X")], "x", &[])),
                ],
                "x",
            ),
            single(
                "p2",
                vec![
                    step(1, "x", c(1)),
                    step(2, "w", write(vec![text("Y")], "x", &[])),
                ],
                "x",
            ),
        ),
        (
            "reads",
            single("r1", vec![step(1, "h", has("p")), step(2, "x", c(1))], "x"),
            single("r2", vec![step(1, "h", has("q")), step(2, "x", c(1))], "x"),
        ),
        (
            "charge",
            single("c1", vec![step(1, "x", c(1))], "x"),
            single("c2", vec![step(1, "y", c(5)), step(2, "x", c(1))], "x"),
        ),
    ];
    for (part, left, right) in pairs {
        let (a, b) = (
            observe(&left, &empty(), &none()),
            observe(&right, &empty(), &none()),
        );
        let same = [
            ("outcome", a.outcome() == b.outcome()),
            ("proposal", a.proposal() == b.proposal()),
            ("reads", a.reads() == b.reads()),
            ("charge", a.charge() == b.charge()),
        ];
        for (name, equal) in same {
            ensure(
                equal == (name != part),
                &format!("pair {part}: part {name} equal is {equal}"),
            )?;
        }
        ensure(
            a.observation_digest() != b.observation_digest(),
            &format!("observations that differ only in {part} share a digest"),
        )?;
    }
    Ok(())
}

fn hex(digest: [u8; 32]) -> String {
    use std::fmt::Write as _;
    digest.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// The canonical encoding, version 0, pinned by literal digests. The literals were computed by
/// `fixtures/golden_digests.py` from the specification's Appendix A, so this is a differential test between
/// two encoders, and any change to the encoding must change `V_obs`.
pub(crate) fn observation_digests_match_the_appendix_vectors() -> Result<(), String> {
    let buf = memory(
        0,
        &[
            ("buf/head", U64, Value::U64(7)),
            ("buf/text", Ty::Str, Value::Str(String::new())),
        ],
    );
    let missing = single(
        "missing-read",
        vec![step(1, "v", Op::Read(vec![text("nope")], U64))],
        "v",
    );
    let collected = {
        let body = region(vec![step(2, "k", c(1))], Some("k"));
        let lp = Op::Loop {
            rounds: 2,
            index: n("i"),
            body,
            fold: None,
        };
        single("collected-loop", vec![step(1, "xs", lp)], "xs")
    };
    let text_arg = invocation(&[("text", Value::Str(n("one")))], 0);
    let vectors = [
        (
            observe(&programs::w4(), &empty(), &none()),
            "f2aafcc99dd61c4d546fb55c81b7797ebb4102f9634196b033f98f134dd64b37",
        ),
        (
            observe(&programs::w1(), &empty(), &none()),
            "dffd09034e10243a67d148025d2a5c88630f0a1c66709068e0f52336f1b72431",
        ),
        (
            observe(&programs::w5(), &empty(), &none()),
            "6d63fcb690155a0035257b047cc67263e01942aa4eb730797e55050df36ab41b",
        ),
        (
            observe(&programs::w5b(), &empty(), &none()),
            "85435d523708b10f2874958b2468f941a43ace6b58044d3432cd5cdc33683ba7",
        ),
        (
            observe(&programs::edit(), &buf, &text_arg),
            "6b04bed724cb1a004eb09dfaf93700f8c7d687c558501ce4c4d0790b518ca10d",
        ),
        (
            observe(&programs::group_right(), &empty(), &none()),
            "05130b512ab8d71c4e0103d53fe7c8edd4737248fed04294269db7c796da49d9",
        ),
        (
            observe(&missing, &empty(), &none()),
            "bfa52a7d93a205b59dc6938c6a00c7ec165528f53406fa647fd543e932e86558",
        ),
        (
            observe(&collected, &empty(), &none()),
            "b37a58ea031644ee66a1ccf668044b4b0e18d97578a45d9b80e6c891a20253a7",
        ),
    ];
    for (i, (obs, expected)) in vectors.iter().enumerate() {
        let got = hex(obs.observation_digest());
        ensure(
            got == *expected,
            &format!("vector {i}: expected {expected}, got {got}"),
        )?;
    }
    Ok(())
}

/// A schedule that replays a list of choices, then always takes the first ready step, and records how many
/// steps were ready at each pick. Enumerating its choice lists enumerates every schedule.
struct Replay {
    choices: Vec<usize>,
    widths: Vec<usize>,
}

impl Schedule for Replay {
    fn pick(&mut self, ready: usize, _failures: usize) -> Pick {
        let choice = self.choices.get(self.widths.len()).copied().unwrap_or(0);
        self.widths.push(ready);
        Pick::Index(choice)
    }
}

/// The next choice list in depth-first order, or `None` after the last.
fn next_choices(mut choices: Vec<usize>, widths: &[usize]) -> Option<Vec<usize>> {
    choices.resize(widths.len(), 0);
    while let (Some(choice), Some(width)) = (
        choices.last().copied(),
        widths.get(choices.len().wrapping_sub(1)),
    ) {
        if choice.saturating_add(1) < *width {
            if let Some(last) = choices.last_mut() {
                *last = choice.saturating_add(1);
            }
            return Some(choices);
        }
        choices.pop();
    }
    None
}

/// Run a plan under every schedule; return how many there are. Fails if two disagree or the limit is hit.
fn every_schedule(
    plan: &Program,
    basis: &MemoryBasis,
    inv: &Invocation,
    limit: usize,
) -> Result<usize, String> {
    let ctx = context(plan);
    let reference = observe(plan, basis, inv);
    let mut choices = Some(Vec::new());
    let mut count = 0_usize;
    while let Some(current) = choices {
        if count >= limit {
            return Err(format!("{}: more than {limit} schedules", plan.name));
        }
        let mut schedule = Replay {
            choices: current,
            widths: Vec::new(),
        };
        let obs = evaluate(plan, inv, &ctx, basis, &MemoryIntrinsics, &mut schedule);
        count = count.saturating_add(1);
        if obs != reference {
            return Err(format!(
                "{}: schedule {:?} gave {obs:?}, source gave {reference:?}",
                plan.name, schedule.choices
            ));
        }
        choices = next_choices(schedule.choices, &schedule.widths);
    }
    Ok(count)
}

/// L1 over every schedule of the small plans. The sampled suites run 8 or 14 schedules per plan; this runs
/// all of them, so for these plans the law is checked, not sampled.
pub(crate) fn l1_holds_under_every_schedule_of_the_small_plans() -> Result<(), String> {
    let xy = memory(0, &[("X", U64, Value::U64(4)), ("Y", U64, Value::U64(5))]);
    let buf = memory(
        0,
        &[
            ("buf/0", U64, Value::U64(10)),
            ("buf/1", U64, Value::U64(11)),
            ("buf/head", U64, Value::U64(7)),
        ],
    );
    let i_len = |i: u64| invocation(&[("i", Value::U64(i)), ("len", Value::U64(3))], 0);
    let text_arg = invocation(&[("text", Value::Str(n("one")))], 0);
    let cases: Vec<(Program, MemoryBasis, Invocation)> = vec![
        (programs::w1(), empty(), none()),
        (programs::w2(), empty(), none()),
        (programs::w3(), buf.clone(), i_len(3)),
        (programs::w3(), buf.clone(), i_len(1)),
        (programs::w4(), empty(), none()),
        (programs::w5b(), empty(), none()),
        (programs::group_left(), empty(), none()),
        (programs::group_right(), empty(), none()),
        (programs::bump("X", "Y"), xy, none()),
        (programs::edit(), buf, text_arg),
        (programs::double_write(), empty(), none()),
        (rules::then_selected(), empty(), none()),
        (rules::inactive_guard(), empty(), none()),
        (rules::effect_after_inactive(), empty(), none()),
        (rules::two_sites_two_rounds(), empty(), none()),
        (rules::call_then_fail(), empty(), none()),
        (rules::call_with_failed_argument(), empty(), none()),
        (rules::failing_fold(), empty(), none()),
        (rules::write_in_unselected_arm(), empty(), none()),
        (guards::guard_after_result_in_arm(), empty(), none()),
        (guards::guard_after_result_in_callee(), empty(), none()),
        (guards::guarded_fold(), empty(), none()),
    ];
    let mut total = 0_usize;
    for (plan, basis, inv) in &cases {
        let count = every_schedule(plan, basis, inv, 200_000)?;
        eprintln!("L1 exhaustive: {} has {count} schedules", plan.name);
        total = total.saturating_add(count);
    }
    // A floor, so that the exhaustive check cannot silently shrink to nothing. Since folds stop entering
    // rounds after a failed round (2026-11-29), these plans have 739 schedules in all.
    ensure(total >= 700, &format!("only {total} schedules enumerated"))
}

mod run {
    crate::tests::witness_tests!(
        digest_binds_each_part_separately,
        observation_digests_match_the_appendix_vectors,
        l1_holds_under_every_schedule_of_the_small_plans,
    );
}
