//! Each deliberate defect, switched on for this thread, makes specific named witnesses fail.
//!
//! Oracle: calibration. The expected lists are the witnesses whose stated promise the defect breaks.

use std::collections::BTreeMap;

use super::{composition as c, corpus, witnesses as w, Witness};
use crate::fault::{with_fault, Fault};
use crate::harness::{CompletionOrder, Decision};

const SUITE: &[(&str, Witness)] = &[
    (
        "w1_both_failures_in_source_order",
        w::w1_both_failures_in_source_order,
    ),
    (
        "w2_strict_unused_failure_fails",
        w::w2_strict_unused_failure_fails,
    ),
    (
        "w3_failed_guard_stops_the_read",
        w::w3_failed_guard_stops_the_read,
    ),
    (
        "w3_passing_guard_reads_the_element",
        w::w3_passing_guard_reads_the_element,
    ),
    (
        "w4_unselected_arm_is_inactive",
        w::w4_unselected_arm_is_inactive,
    ),
    (
        "w5_loop_failures_are_two_occurrences",
        w::w5_loop_failures_are_two_occurrences,
    ),
    (
        "w5b_two_calls_are_two_occurrences",
        w::w5b_two_calls_are_two_occurrences,
    ),
    (
        "listing2_left_grouped_sum_overflows",
        w::listing2_left_grouped_sum_overflows,
    ),
    (
        "listing2_right_grouped_sum_is_127",
        w::listing2_right_grouped_sum_is_127,
    ),
    (
        "f5_charge_above_bound_is_reported_alone",
        w::f5_charge_above_bound_is_reported_alone,
    ),
    (
        "w6_bump_has_one_observation",
        c::w6_bump_has_one_observation,
    ),
    (
        "w6_bumps_applied_together_break_the_invariant",
        c::w6_bumps_applied_together_break_the_invariant,
    ),
    (
        "w6_write_only_keys_are_rejected",
        c::w6_write_only_keys_are_rejected,
    ),
    (
        "w6_covering_keys_are_accepted",
        c::w6_covering_keys_are_accepted,
    ),
    (
        "w6_covering_keys_serialise_and_the_retry_fails_its_guard",
        c::w6_covering_keys_serialise_and_the_retry_fails_its_guard,
    ),
    (
        "w7_fill_has_one_observation",
        c::w7_fill_has_one_observation,
    ),
    (
        "w7_capacity_in_ingress_order_when_finishing_in_order",
        c::w7_capacity_in_ingress_order_when_finishing_in_order,
    ),
    (
        "w7_capacity_in_ingress_order_when_finishing_reversed",
        c::w7_capacity_in_ingress_order_when_finishing_reversed,
    ),
    (
        "w8_edit_has_one_observation",
        c::w8_edit_has_one_observation,
    ),
    (
        "w8_second_edit_is_refused_stale_when_next_considered",
        c::w8_second_edit_is_refused_stale_when_next_considered,
    ),
    (
        "duplicate_effects_are_preserved_in_the_proposal",
        c::duplicate_effects_are_preserved_in_the_proposal,
    ),
    (
        "duplicate_target_is_refused_at_settlement",
        c::duplicate_target_is_refused_at_settlement,
    ),
    (
        "n1_two_fitting_proposals_settle_in_one_transition",
        c::n1_two_fitting_proposals_settle_in_one_transition,
    ),
    (
        "n2_stale_candidate_is_refused_before_key_contention",
        c::n2_stale_candidate_is_refused_before_key_contention,
    ),
    (
        "n3_separate_writes_to_one_target_are_a_key_conflict",
        c::n3_separate_writes_to_one_target_are_a_key_conflict,
    ),
    (
        "ancestor_and_descendant_keys_conflict_either_way",
        c::ancestor_and_descendant_keys_conflict_either_way,
    ),
    ("corpus_law", corpus::corpus_law),
];

fn failing_under(fault: Fault) -> Vec<&'static str> {
    with_fault(fault, || {
        SUITE
            .iter()
            .filter(|(_, check)| check().is_err())
            .map(|(name, _)| *name)
            .collect()
    })
}

#[test]
fn suite_passes_with_no_fault() {
    let failing: Vec<_> = SUITE
        .iter()
        .filter(|(_, check)| check().is_err())
        .map(|(name, _)| *name)
        .collect();
    assert!(failing.is_empty(), "failing without a fault: {failing:?}");
}

#[test]
fn cancelling_siblings_after_a_failure_is_detected() {
    assert_eq!(failing_under(Fault::CancelSiblings), EXPECT_CANCEL);
}

#[test]
fn charging_what_physically_ran_is_detected() {
    assert_eq!(failing_under(Fault::ChargePhysical), EXPECT_PHYSICAL);
}

#[test]
fn regrouping_a_checked_sum_is_detected() {
    assert_eq!(failing_under(Fault::Regroup), EXPECT_REGROUP);
}

#[test]
fn allocating_capacity_by_completion_order_is_detected() {
    assert_eq!(
        failing_under(Fault::CapacityByCompletion),
        EXPECT_COMPLETION
    );
}

#[test]
fn capacity_by_completion_is_caught_by_w7_event_one_decisions() {
    // W7 event (i) under reversed completion: the mutant commits B and defers A
    assert_eq!(
        c::w7_event_one_decisions(CompletionOrder::Reversed),
        c::w7_event_one_expected(),
        "no fault: A committed, B deferred"
    );
    let mutated = with_fault(Fault::CapacityByCompletion, || {
        c::w7_event_one_decisions(CompletionOrder::Reversed)
    });
    assert_eq!(
        mutated,
        BTreeMap::from([(0, Decision::DeferredCapacity), (1, Decision::Committed)])
    );
}

#[test]
fn demand_driven_evaluation_is_detected() {
    assert_eq!(failing_under(Fault::DemandDriven), EXPECT_DEMAND);
}

const EXPECT_CANCEL: &[&str] = &[
    "w1_both_failures_in_source_order",
    "w2_strict_unused_failure_fails",
    "w5_loop_failures_are_two_occurrences",
    "w5b_two_calls_are_two_occurrences",
    "listing2_left_grouped_sum_overflows",
    "f5_charge_above_bound_is_reported_alone",
    "corpus_law",
];
const EXPECT_PHYSICAL: &[&str] = &[
    "w1_both_failures_in_source_order",
    "w5_loop_failures_are_two_occurrences",
    "w5b_two_calls_are_two_occurrences",
    "f5_charge_above_bound_is_reported_alone",
    "corpus_law",
];
const EXPECT_REGROUP: &[&str] = &[
    "listing2_left_grouped_sum_overflows",
    "w6_bump_has_one_observation",
    "w6_bumps_applied_together_break_the_invariant",
    "w6_covering_keys_serialise_and_the_retry_fails_its_guard",
];
const EXPECT_COMPLETION: &[&str] = &["w7_capacity_in_ingress_order_when_finishing_reversed"];
const EXPECT_DEMAND: &[&str] = &[
    "w1_both_failures_in_source_order",
    "w2_strict_unused_failure_fails",
    "w5b_two_calls_are_two_occurrences",
    "f5_charge_above_bound_is_reported_alone",
    "corpus_law",
];
