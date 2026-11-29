//! This module owns the per-candidate settlement checks of a tick, after the whole-tick violation check
//! (design decision O10) and before atomic settlement.

use std::collections::BTreeSet;

use super::{atoms, covers, Decision, Status};
use crate::observation::{Observation, Outcome};

/// Settlement checks, in order: a violation; a language failure; a read or write outside the keys; two
/// effects on one target (D8); capacity (D4). Every refusal before capacity is terminal.
pub(super) fn settle(
    obs: &Observation,
    keys: &BTreeSet<String>,
    remaining: &mut u64,
) -> (Decision, Option<Status>) {
    match obs.outcome() {
        Outcome::Violation(_) => {
            return (Decision::RefusedViolation, Some(Status::RefusedViolation))
        }
        Outcome::Failures(_) => return (Decision::Failed, Some(Status::Failed)),
        Outcome::Value(_) => {}
    }
    let reads = obs.reads().iter().map(atoms::key_text);
    let touched = reads.chain(obs.proposal().iter().map(|e| e.target.clone()));
    if let Some(outside) = touched
        .into_iter()
        .find(|s| !keys.iter().any(|k| covers(k, s)))
    {
        return (
            Decision::RefusedOutsideKeys(outside),
            Some(Status::RefusedOutsideKeys),
        );
    }
    let mut seen = BTreeSet::new();
    if let Some(dup) = obs
        .proposal()
        .iter()
        .find(|e| !seen.insert(e.target.as_str()))
    {
        return (
            Decision::RefusedDuplicateTarget(dup.target.clone()),
            Some(Status::RefusedDuplicateTarget),
        );
    }
    let need = u64::try_from(obs.proposal().len()).unwrap_or(u64::MAX);
    match remaining.checked_sub(need) {
        Some(left) => {
            *remaining = left;
            (Decision::Committed, Some(Status::Committed))
        }
        None => (Decision::DeferredCapacity, None),
    }
}
