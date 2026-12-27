//! Test support: plan builders and the witness check (eight schedules, identical observations, literal
//! expectation). Oracle for every expectation: the contract's rules and the README tariff table, by hand.

mod atoms;
mod composition;
mod corpus;
mod faults;
mod programs;
mod review;
mod tariff3;
mod tariff3_failure;
mod tariff3_link;
mod witnesses;

use std::collections::{BTreeMap, BTreeSet};

use crate::context::{AdmittedContext, Capability, Invocation};
use crate::evaluate;
use crate::harness::{MemoryBasis, MemoryIntrinsics};
use crate::ir::{KeyPart, Op, Program, Region, Site, Step, Ty, Value};
use crate::observation::{Effect, FailureCode, Identity, Occurrence, Outcome, ReadDep};
use crate::ports::BasisId;
use crate::schedule::Standard;
use crate::tariff::Tariff;

/// A witness: a named check that returns a mismatch description instead of panicking.
pub(crate) type Witness = fn() -> Result<(), String>;

pub(crate) fn step(site: u32, name: &str, op: Op) -> Step {
    Step {
        site: Site(site),
        name: name.to_owned(),
        op,
    }
}

pub(crate) fn region(steps: Vec<Step>, result: Option<&str>) -> Region {
    Region {
        steps,
        result: result.map(str::to_owned),
    }
}

pub(crate) fn program(name: &str, params: &[&str], body: Region) -> Program {
    Program {
        name: name.to_owned(),
        params: params.iter().map(|p| (*p).to_owned()).collect(),
        body,
    }
}

pub(crate) fn n(s: &str) -> String {
    s.to_owned()
}

pub(crate) fn text(s: &str) -> KeyPart {
    KeyPart::Text(s.to_owned())
}

pub(crate) fn var(s: &str) -> KeyPart {
    KeyPart::Ref(s.to_owned())
}

pub(crate) fn id(path: &[u32], site: u32, iters: &[u32]) -> Identity {
    Identity {
        path: path.iter().map(|s| Site(*s)).collect(),
        site: Site(site),
        iters: iters.to_vec(),
    }
}

pub(crate) fn occ(path: &[u32], site: u32, iters: &[u32], code: FailureCode) -> Occurrence {
    Occurrence {
        id: id(path, site, iters),
        code,
    }
}

pub(crate) fn declared(c: &str) -> FailureCode {
    FailureCode::Declared(c.to_owned())
}

pub(crate) fn effect(site: u32, iters: &[u32], target: &str, ty: Ty, value: Value) -> Effect {
    Effect {
        id: id(&[], site, iters),
        target: target.to_owned(),
        ty,
        value,
    }
}

pub(crate) fn slot(k: &str) -> ReadDep {
    ReadDep::Slot(k.to_owned())
}

pub(crate) fn all_capabilities() -> BTreeSet<Capability> {
    [Capability::ReadSlots, Capability::WriteSlots]
        .into_iter()
        .collect()
}

pub(crate) fn versions() -> BTreeMap<String, String> {
    [("ambyte-oracle-ir".to_owned(), "1".to_owned())]
        .into_iter()
        .collect()
}

pub(crate) fn context(plan: &Program) -> AdmittedContext {
    AdmittedContext::admit(plan, all_capabilities(), versions(), Tariff::oracle_v1())
        .expect("witness plans admit")
}

pub(crate) fn invocation(args: &[(&str, Value)], basis: u64) -> Invocation {
    Invocation {
        args: args
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
        basis: BasisId(basis),
    }
}

pub(crate) fn memory(id: u64, slots: &[(&str, Ty, Value)]) -> MemoryBasis {
    MemoryBasis::new(
        BasisId(id),
        slots
            .iter()
            .map(|(k, t, v)| ((*k).to_owned(), (*t, v.clone())))
            .collect(),
    )
}

/// A literal expected observation (the digest is checked for identity across schedules, not literally).
#[derive(Debug)]
pub(crate) struct Expected {
    pub(crate) outcome: Outcome,
    pub(crate) proposal: Vec<Effect>,
    pub(crate) reads: Vec<ReadDep>,
    pub(crate) charge: u64,
}

/// Run under the eight schedules; require one observation, equal to the expectation.
pub(crate) fn check(
    plan: &Program,
    ctx: &AdmittedContext,
    basis: &MemoryBasis,
    inv: &Invocation,
    want: &Expected,
) -> Result<(), String> {
    let runs: Vec<_> = Standard::eight()
        .into_iter()
        .map(|(name, mut s)| {
            (
                name,
                evaluate(plan, inv, ctx, basis, &MemoryIntrinsics, &mut s),
            )
        })
        .collect();
    let (_, first) = runs.first().ok_or("no schedules")?;
    for (name, obs) in &runs {
        if obs != first {
            return Err(format!(
                "{}: schedule {name} gave {obs:?}, source gave {first:?}",
                plan.name
            ));
        }
    }
    let got = (
        first.outcome(),
        first.proposal(),
        first.reads(),
        first.charge(),
    );
    let exp = (
        &want.outcome,
        want.proposal.as_slice(),
        want.reads.as_slice(),
        want.charge,
    );
    if got == exp {
        Ok(())
    } else {
        Err(format!("{}: expected {exp:?}, got {got:?}", plan.name))
    }
}

/// Shorthand: a witness over the plan's own admitted context.
pub(crate) fn check_plan(
    plan: &Program,
    basis: &MemoryBasis,
    inv: &Invocation,
    want: &Expected,
) -> Result<(), String> {
    check(plan, &context(plan), basis, inv, want)
}

/// Generate one `#[test]` per witness function.
macro_rules! witness_tests {
    ($($name:ident),* $(,)?) => {
        $(#[test] fn $name() { assert_eq!(super::$name(), Ok(())); })*
    };
}
pub(crate) use witness_tests;
