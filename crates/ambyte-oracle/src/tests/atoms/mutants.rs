//! Three deliberate typed-atom defects, each switched on for this thread, and the named assertion that
//! catches each.
//!
//! Oracle: calibration. Each expected list is the witnesses whose stated promise the defect breaks, and each
//! mutant has one witness that must fail in exactly one named observation field. A mutant changes what the
//! evaluator does, so the observation digest is recomputed from the changed fields: no digest comparison
//! helps a witness here.
//!
//! The adapter-breach witness is not in the suite: its adapter ignores the address and the charge, so no
//! mutant of the core's read can reach it.

use super::witnesses as w;
use crate::fault::{with_fault, Fault};
use crate::tests::Witness;

const SUITE: &[(&str, Witness)] = &[
    (
        "one_byte_under_maximum_8_costs_9",
        w::one_byte_under_maximum_8_costs_9,
    ),
    (
        "five_bytes_under_maximum_8_cost_13",
        w::five_bytes_under_maximum_8_cost_13,
    ),
    (
        "five_bytes_under_maximum_16_cost_13_with_bound_24",
        w::five_bytes_under_maximum_16_cost_13_with_bound_24,
    ),
    (
        "empty_value_costs_the_lookup",
        w::empty_value_costs_the_lookup,
    ),
    (
        "missing_atom_costs_the_lookup_and_stops_its_dependents",
        w::missing_atom_costs_the_lookup_and_stops_its_dependents,
    ),
    (
        "wrong_type_costs_the_lookup_and_stops_its_dependents",
        w::wrong_type_costs_the_lookup_and_stops_its_dependents,
    ),
    (
        "value_of_exactly_the_maximum_reaches_the_bound",
        w::value_of_exactly_the_maximum_reaches_the_bound,
    ),
    (
        "stored_value_over_the_maximum_is_too_large",
        w::stored_value_over_the_maximum_is_too_large,
    ),
    (
        "wrong_type_and_over_the_maximum_is_wrong_type",
        w::wrong_type_and_over_the_maximum_is_wrong_type,
    ),
    (
        "attachment_that_is_not_an_atom_is_wrong_type",
        w::attachment_that_is_not_an_atom_is_wrong_type,
    ),
    (
        "two_reads_of_one_atom_are_charged_twice_with_one_dependency",
        w::two_reads_of_one_atom_are_charged_twice_with_one_dependency,
    ),
    (
        "failed_guard_after_a_read_refunds_nothing",
        w::failed_guard_after_a_read_refunds_nothing,
    ),
    (
        "dependency_names_the_address_read_among_identical_payloads",
        w::dependency_names_the_address_read_among_identical_payloads,
    ),
];

/// Each witness that fails under the fault, with the observation fields its failure names.
fn failing_under(fault: Fault) -> Vec<(&'static str, String)> {
    with_fault(fault, || {
        SUITE
            .iter()
            .filter_map(|(name, check)| check().err().map(|message| (*name, fields(&message))))
            .collect()
    })
}

/// The `[..]` field list of a `mismatch in [..]` message.
fn fields(message: &str) -> String {
    let list = message.strip_prefix("mismatch in ").unwrap_or(message);
    list.split_inclusive(']').next().unwrap_or(list).to_owned()
}

fn only(field: &str, names: &[&'static str]) -> Vec<(&'static str, String)> {
    names
        .iter()
        .map(|name| (*name, format!("[\"{field}\"]")))
        .collect()
}

#[test]
fn atom_suite_passes_with_no_fault() {
    let failing: Vec<_> = SUITE
        .iter()
        .filter(|(_, check)| check().is_err())
        .map(|(name, _)| *name)
        .collect();
    assert!(failing.is_empty(), "failing without a fault: {failing:?}");
}

/// The charge-only mutant. Every witness with slack below its bound fails, and in the charge field alone:
/// outcome, reads and bound are as expected, and the mutant's charge never exceeds the bound, so no
/// violation gives it away. The witness at exactly the maximum has no slack and cannot see it. Under
/// `ambyte-tariff/2` the mutant charges five bytes as eight: (5 + 8) + 2 + 1 = 16 for 13.
#[test]
fn charging_the_declared_maximum_is_caught_by_the_charge_assertion_alone() {
    let caught = only(
        "charge",
        &[
            "one_byte_under_maximum_8_costs_9",
            "five_bytes_under_maximum_8_cost_13",
            "five_bytes_under_maximum_16_cost_13_with_bound_24",
            "empty_value_costs_the_lookup",
            "two_reads_of_one_atom_are_charged_twice_with_one_dependency",
            "failed_guard_after_a_read_refunds_nothing",
            "dependency_names_the_address_read_among_identical_payloads",
        ],
    );
    assert_eq!(failing_under(Fault::AtomChargeDeclaredMax), caught);
}

#[test]
fn charge_only_mutant_reports_the_slack_case_charge_16_for_13() {
    let err = with_fault(
        Fault::AtomChargeDeclaredMax,
        w::five_bytes_under_maximum_8_cost_13,
    );
    let message = err.expect_err("the charge mutant must be detected");
    assert!(
        message.starts_with("mismatch in [\"charge\"]; charge: expected 13, got 16"),
        "detected by another assertion: {message}"
    );
}

/// The wrong-address mutant returns the same bytes, count and charge where a neighbour holds an identical
/// payload, so only the dependency assertion of that witness catches it. Every other witness stores one
/// atom, so there the mutant reads nothing and fails more loudly.
#[test]
fn reading_a_neighbouring_address_is_caught_by_the_dependency_assertion() {
    let failing = failing_under(Fault::AtomWrongAddress);
    let names: Vec<_> = failing.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names,
        SUITE.iter().map(|(name, _)| *name).collect::<Vec<_>>()
    );
    let identical = failing
        .iter()
        .find(|(name, _)| *name == "dependency_names_the_address_read_among_identical_payloads");
    assert_eq!(
        identical.map(|(_, fields)| fields.as_str()),
        Some("[\"reads\"]")
    );
}

/// The wrong-missing-code mutant needs an address that is actually absent: no successful read reaches it.
#[test]
fn wrong_code_for_a_missing_atom_is_caught_by_the_outcome_assertion_of_the_absent_case() {
    let caught = only(
        "outcome",
        &["missing_atom_costs_the_lookup_and_stops_its_dependents"],
    );
    assert_eq!(failing_under(Fault::AtomMissingAsWrongType), caught);
}
