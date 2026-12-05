//! In-tree calibration: each retained counterexample must fail once its guard
//! is disabled. Runs only with the `calibration` feature (CI uses
//! `--all-features`); the feature never changes behavior unless a test enables
//! a fault on its own thread.
#![cfg(feature = "calibration")]

use amblicit_collections_model::calibration::{with_fault, Fault};

#[path = "traces/adapter.rs"]
mod adapter;
#[path = "traces/oracle.rs"]
mod oracle;
#[allow(
    dead_code,
    reason = "shared trace vocabulary; calibration replays only the retained traces"
)]
#[path = "traces/program.rs"]
mod program;
#[path = "traces/regressions.rs"]
mod regressions;
#[path = "traces/runner.rs"]
mod runner;

fn assert_caught(fault: Fault, trace: &program::Trace) {
    assert!(
        runner::run(trace).is_ok(),
        "correct model must pass {fault:?}"
    );
    let broken = with_fault(fault, || runner::run(trace));
    assert!(
        broken.is_err(),
        "corpus must catch {fault:?}, got {broken:?}"
    );
}

#[test]
fn corpus_catches_omitted_capacity() {
    assert_caught(Fault::OmitCapacity, &regressions::capacity());
}

#[test]
fn corpus_catches_omitted_empty_range_support() {
    assert_caught(Fault::OmitRangeSupport, &regressions::empty_range());
}

#[test]
fn corpus_catches_omitted_owner_survival() {
    assert_caught(Fault::OmitOwnerSurvival, &regressions::ownership());
}
