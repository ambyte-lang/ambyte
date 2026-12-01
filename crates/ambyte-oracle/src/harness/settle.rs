//! This module owns the per-candidate settlement checks of a tick, after the whole-tick violation check
//! (design decision O10) and before atomic settlement.

use std::collections::BTreeSet;

use super::{atoms, covers, Decision, Status};
use crate::atom::{NodeId, WarpId};
use crate::observation::{Observation, Outcome, ReadDep};

/// The atom-read declarations of a typed-atom candidate (rule P7); `None` under the first profile.
pub(super) type Declared<'a> = Option<&'a BTreeSet<(WarpId, NodeId)>>;

/// Whether an atom-read declaration covers `dep` (rule P7): an `atom` or `atom_absent` dependency is covered
/// exactly when its (warp, node) pair is declared. Under the first profile nothing covers an atom dependency.
fn declared(dep: &ReadDep, atom_reads: Declared<'_>) -> bool {
    match dep {
        ReadDep::Atom(a) | ReadDep::AtomAbsent(a) => {
            atom_reads.is_some_and(|d| d.contains(&(a.warp, a.node)))
        }
        ReadDep::Slot(_) | ReadDep::Absent(_) => false,
    }
}

/// Coverage evidence (rule P7): the atom dependencies of a complete observation that no atom-read
/// declaration covers, in the observation's order. A violation is not a complete observation and has none.
pub(super) fn uncovered_atoms(obs: &Observation, atom_reads: Declared<'_>) -> Vec<ReadDep> {
    if matches!(obs.outcome(), Outcome::Violation(_)) {
        return Vec::new();
    }
    obs.reads()
        .iter()
        .filter(|d| d.slot().is_none() && !declared(d, atom_reads))
        .cloned()
        .collect()
}

/// Settlement checks, in order: a violation; a language failure; a read or write outside the keys; two
/// effects on one target (D8); capacity (D4). Every refusal before capacity is terminal.
pub(super) fn settle(
    obs: &Observation,
    keys: &BTreeSet<String>,
    atom_reads: Declared<'_>,
    remaining: &mut u64,
) -> (Decision, Option<Status>) {
    match obs.outcome() {
        Outcome::Violation(_) => {
            return (Decision::RefusedViolation, Some(Status::RefusedViolation))
        }
        Outcome::Failures(_) => return (Decision::Failed, Some(Status::Failed)),
        Outcome::Value(_) => {}
    }
    // An atom dependency is never inside a slot key, whatever the key's text: it is decided by its variant,
    // covered only by an atom-read declaration of its (warp, node) (rule P7).
    let reads = obs.reads().iter().map(|d| {
        let slot = d.slot().is_some();
        (atoms::key_text(d), slot, !slot && declared(d, atom_reads))
    });
    let touched = reads.chain(
        obs.proposal()
            .iter()
            .map(|e| (e.target.clone(), true, false)),
    );
    if let Some((outside, _, _)) = touched.into_iter().find(|(s, slot, atom_covered)| {
        if *slot {
            !keys.iter().any(|k| covers(k, s))
        } else {
            !atom_covered
        }
    }) {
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
