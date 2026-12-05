//! Review witnesses (2026-11-29 review of Ambyte Core Semantics v0).
//!
//! Four groups. `rules` and `guards` strengthen rule records whose named tests a plausible wrong evaluator
//! would pass. `law` checks the canonical encoding against digests computed by an independent encoder, and
//! schedule invariance over every schedule of the small plans, not a sample. `gaps` pins behaviour the
//! specification leaves open: each `gap_` test asserts what the oracle does today, so a ruling that changes
//! it must change the test.
//!
//! Oracle: the specification's rules and the README tariff table, by hand; each charge is summed in a comment.
//! The digest literals come from `fixtures/golden_digests.py`, which encodes from Appendix A and shares no
//! code with `observation.rs`.

mod conformance;
mod gaps;
mod guards;
mod law;
mod profile_boundaries;
mod profile_gating;
mod rules;
mod settlement;

use std::collections::{BTreeMap, BTreeSet};

use super::{context, invocation, memory, n, program, region, Expected};
use crate::context::Invocation;
use crate::evaluate;
use crate::harness::{
    default_evaluate, run_tick, CompletionOrder, Decision, Intent, KeyFn, MemoryBasis,
    MemoryIntrinsics, MemoryStore, Operation,
};
use crate::ir::{IntTy, KeyPart, Op, Program, Ty, Value};
use crate::observation::{Observation, Outcome};
use crate::schedule::Standard;

pub(super) const U64: Ty = Ty::Int(IntTy::U64);

pub(super) fn c(v: u64) -> Op {
    Op::Const(Value::U64(v))
}

pub(super) fn flag(b: bool) -> Op {
    Op::Const(Value::Bool(b))
}

pub(super) fn fail(code: &str) -> Op {
    Op::Fail(n(code))
}

pub(super) fn write(key: Vec<KeyPart>, value: &str, after: &[&str]) -> Op {
    Op::Write {
        key,
        value: n(value),
        ty: U64,
        after: after.iter().map(|a| n(a)).collect(),
    }
}

pub(super) fn empty() -> MemoryBasis {
    memory(0, &[])
}

pub(super) fn none() -> Invocation {
    invocation(&[], 0)
}

pub(super) fn ensure(ok: bool, what: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(what.to_owned())
    }
}

pub(super) fn want(outcome: Outcome, charge: u64) -> Expected {
    Expected {
        outcome,
        proposal: vec![],
        reads: vec![],
        charge,
    }
}

pub(super) fn operation(plan: Program, keys: KeyFn) -> Operation {
    let context = context(&plan);
    Operation {
        plan,
        context,
        keys,
        atom_reads: crate::harness::no_atom_reads,
    }
}

pub(super) fn key(name: &str) -> BTreeSet<String> {
    [name.to_owned()].into_iter().collect()
}

pub(super) fn tick(
    store: &mut MemoryStore,
    ingress: &[Intent<'_>],
    capacity: u64,
) -> BTreeMap<u64, Decision> {
    run_tick(
        store,
        ingress,
        &mut BTreeMap::new(),
        capacity,
        CompletionOrder::Ingress,
        &mut default_evaluate,
    )
    .expect("distinct ingress sequences")
    .decisions
}

pub(super) fn intent<'o>(seq: u64, op: &'o Operation, args: &[(&str, Value)]) -> Intent<'o> {
    Intent {
        seq,
        op,
        invocation: invocation(args, 0),
    }
}

pub(super) fn observe(plan: &Program, basis: &MemoryBasis, inv: &Invocation) -> Observation {
    evaluate(
        plan,
        inv,
        &context(plan),
        basis,
        &MemoryIntrinsics,
        &mut Standard::Source,
    )
}

pub(super) fn single(name: &str, steps: Vec<crate::ir::Step>, result: &str) -> Program {
    program(name, &[], region(steps, Some(result)))
}
