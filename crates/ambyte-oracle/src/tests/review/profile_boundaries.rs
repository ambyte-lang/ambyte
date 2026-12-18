//! Profile boundaries (ambyte-lang/ambyte#466): records stay out of the typed-atom profile in nested
//! constants and in invocation arguments; ordering `Bytes` behaves the same under the typed-atom and effect
//! profiles; and an effect-profile operation keeps its atom-read declarations in settlement (rule P7).
//!
//! Oracle: Section 1.5 of `docs/SPEC_ambyte-core-semantics-v0.md` and `docs/design/ambyte-tariff-3-decision.md`,
//! which make the effect profile an extension of the typed-atom constructs, by hand.

use std::collections::{BTreeMap, BTreeSet};

use crate::atom::{NodeId, WarpId};
use crate::context::{AdmissionError, AdmittedContext, Capability};
use crate::evaluate;
use crate::harness::{
    run_tick, CompletionOrder, Decision, Intent, MemoryIntrinsics, MemoryStore, Operation, Status,
};
use crate::ir::{CmpOp, Op, Program, Shape, Value};
use crate::observation::{FailureCode, Outcome, Violation};
use crate::ports::BasisId;
use crate::profile::{Construct, Profile};
use crate::schedule::Standard;
use crate::tariff::Tariff;
use crate::tests::atoms::{address, atoms, bytes, read_only, typed_atom_versions, DOCUMENT};
use crate::tests::{invocation, n, program, region, step};

fn effect_versions() -> BTreeMap<String, String> {
    Profile::Effects
        .versions()
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

fn grant() -> BTreeSet<Capability> {
    [Capability::ReadAtoms].into_iter().collect()
}

fn typed(plan: &Program) -> Result<AdmittedContext, AdmissionError> {
    AdmittedContext::admit(plan, grant(), typed_atom_versions(), Tariff::ambyte_v2())
}

/// Admit under the effect profile; every parameter is a value of at most 128 logical bytes (a typed address is 96).
fn effects(plan: &Program) -> AdmittedContext {
    let inputs = plan
        .params
        .iter()
        .map(|p| (p.clone(), Shape::Leaf(128)))
        .collect();
    AdmittedContext::admit_with_input_sizes(
        plan,
        grant(),
        effect_versions(),
        Tariff::ambyte_v3(),
        &inputs,
    )
    .expect("effect plans admit")
}

fn record() -> Value {
    Value::Record([(n("f"), Value::U64(1))].into())
}

/// Thread r4782093138: a record nested in a list constant is an effect-profile construct.
#[test]
fn a_record_nested_in_a_list_constant_is_refused_under_the_typed_atom_profile() {
    let plan = program(
        "nested",
        &[],
        region(
            vec![step(1, "c", Op::Const(Value::List(vec![record()])))],
            Some("c"),
        ),
    );
    assert_eq!(
        typed(&plan).err(),
        Some(AdmissionError::NotInProfile(Construct::EffectOp))
    );
}

/// Thread r4790878480: a record argument to a typed-atom invocation is a violation before any step.
#[test]
fn a_record_argument_is_refused_under_the_typed_atom_profile() {
    let plan = program("identity", &["x"], region(vec![], Some("x")));
    let ctx = typed(&plan).expect("identity admits");
    for arg in [record(), Value::List(vec![record()])] {
        let obs = evaluate(
            &plan,
            &invocation(&[("x", arg)], 0),
            &ctx,
            &atoms(&[]),
            &MemoryIntrinsics,
            &mut Standard::Source,
        );
        assert_eq!(
            obs.outcome(),
            &Outcome::Violation(Violation::NotInProfile(Construct::EffectOp))
        );
    }
}

/// Thread r4798270427: ordering two `Bytes` arguments is `OperandType` under both profiles.
#[test]
fn ordering_bytes_fails_the_same_under_both_profiles() {
    let plan = program(
        "order",
        &["a", "b"],
        region(
            vec![step(1, "lt", Op::Cmp(CmpOp::Lt, n("a"), n("b")))],
            Some("lt"),
        ),
    );
    let args = invocation(&[("a", bytes(b"a")), ("b", bytes(b"b"))], 0);
    let run = |ctx: &AdmittedContext| {
        evaluate(
            &plan,
            &args,
            ctx,
            &atoms(&[]),
            &MemoryIntrinsics,
            &mut Standard::Source,
        )
        .outcome()
        .clone()
    };
    let typed_outcome = run(&typed(&plan).expect("comparison admits"));
    let effect_outcome = run(&effects(&plan));
    assert!(
        matches!(&effect_outcome, Outcome::Failures(f) if f[0].code == FailureCode::OperandType),
        "{effect_outcome:?}"
    );
    assert_eq!(effect_outcome, typed_outcome);
}

fn declares_at(_: &BTreeMap<String, Value>) -> BTreeSet<(WarpId, NodeId)> {
    [(WarpId([1; 32]), NodeId([2; 32]))].into()
}

/// Thread r4789511226: a declared, successful atom read under the effect profile commits.
#[test]
fn a_declared_atom_read_under_the_effect_profile_commits() {
    let plan = read_only(8);
    let op = Operation {
        context: effects(&plan),
        plan,
        keys: |_| BTreeSet::new(),
        atom_reads: declares_at,
    };
    let at = address(1, 2, DOCUMENT);
    let basis = atoms(&[(at, b"alpha")]);
    let intent = Intent {
        seq: 0,
        op: &op,
        invocation: invocation(&[("address", Value::Address(at))], 0),
    };
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status = BTreeMap::new();
    let mut evaluator = |i: &Intent<'_>, _: &crate::harness::MemoryBasis| {
        Ok(evaluate(
            &i.op.plan,
            &i.invocation,
            &i.op.context,
            &basis,
            &MemoryIntrinsics,
            &mut Standard::Source,
        ))
    };
    let report = run_tick(
        &mut store,
        &[intent],
        &mut status,
        8,
        CompletionOrder::Ingress,
        &mut evaluator,
    )
    .expect("one sequence");
    assert_eq!(
        (report.decisions, status, store.parent(), report.uncovered),
        (
            [(0, Decision::Committed)].into(),
            [(0, Status::Committed)].into(),
            BasisId(1),
            BTreeMap::new()
        )
    );
}

/// The duplicate-sequence refusal is a host rule of the typed-atom profile, which the effect profile extends:
/// two effect-profile candidates under sequence 0 are refused before any evaluation, and no status changes.
#[test]
fn an_effect_profile_tick_with_a_repeated_sequence_is_refused() {
    let plan = read_only(8);
    let op = Operation {
        context: effects(&plan),
        plan,
        keys: |_| BTreeSet::new(),
        atom_reads: declares_at,
    };
    let at = address(1, 2, DOCUMENT);
    let intent = || Intent {
        seq: 0,
        op: &op,
        invocation: invocation(&[("address", Value::Address(at))], 0),
    };
    let mut store = MemoryStore::new(BTreeMap::new());
    let mut status = BTreeMap::new();
    let mut calls = 0;
    let mut evaluator = |_: &Intent<'_>, _: &crate::harness::MemoryBasis| {
        calls += 1;
        Err(crate::harness::InfrastructureFault)
    };
    let got = run_tick(
        &mut store,
        &[intent(), intent()],
        &mut status,
        8,
        CompletionOrder::Ingress,
        &mut evaluator,
    )
    .map(|_| ());
    assert_eq!(
        (got, status, calls),
        (
            Err(crate::harness::TickError::DuplicateSequence { sequence: 0 }),
            BTreeMap::new(),
            0
        )
    );
}
