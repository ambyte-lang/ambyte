//! Typed-atom tests (W9 Stage A): the typed-atom profile, read pricing, the witnesses of the pricing
//! decision's Table 4 and their mutants.
//!
//! Oracle: `docs/design/ambyte-w9-read-pricing-decision.md` (Tables 1 and 4) for the form of the read price,
//! `docs/design/ambyte-tariff-2-decision.md` (Tables 1, 3 and 4) for the published prices and the reads that
//! deliver nothing, and the oracle's own profile definition for representation. Every expected charge is
//! summed by hand in a comment from the full event inventory; no test calls the tariff or the bound to
//! compute an expectation.
//!
//! The witness check compares each observation field separately and names every field that differs, so a
//! mutant test can require that one named assertion, and no other, catches it.

mod capability;
mod coverage;
mod mutants;
mod pricing;
mod representation;
mod roles;
mod translation;
mod two_reads;
mod witnesses;

use std::collections::{BTreeMap, BTreeSet};

use super::{invocation, n, program, region, step};
use crate::atom::{AtomTypeId, NodeId, TypedAddress, WarpId};
use crate::context::{AdmittedContext, Capability, Invocation};
use crate::evaluate;
use crate::harness::{MemoryBasis, MemoryIntrinsics};
use crate::ir::{CmpOp, Op, Program, Value};
use crate::observation::{Observation, Outcome, ReadDep};
use crate::ports::{Basis, BasisId};
use crate::profile::Profile;
use crate::schedule::Standard;
use crate::tariff::{ReadCoefficients, Tariff};

/// The atom type every stored test atom has.
pub(crate) const DOCUMENT: u8 = 0xD0;

/// A typed address whose three identities are each one repeated byte.
pub(crate) fn address(warp: u8, node: u8, ty: u8) -> TypedAddress {
    TypedAddress {
        warp: WarpId([warp; 32]),
        node: NodeId([node; 32]),
        ty: AtomTypeId([ty; 32]),
    }
}

/// A snapshot (basis 0) that stores these atoms and no slots.
pub(crate) fn atoms(stored: &[(TypedAddress, &[u8])]) -> MemoryBasis {
    MemoryBasis::new(BasisId(0), BTreeMap::new())
        .with_atoms(stored.iter().map(|(a, payload)| (*a, payload.to_vec())))
}

/// The semantic versions that pin the typed-atom profile.
pub(crate) fn typed_atom_versions() -> BTreeMap<String, String> {
    Profile::TypedAtoms
        .versions()
        .into_iter()
        .map(|(key, version)| (key.to_owned(), version.to_owned()))
        .collect()
}

pub(crate) fn grant() -> BTreeSet<Capability> {
    [Capability::ReadAtoms].into_iter().collect()
}

/// Admit a plan under the typed-atom profile through the public admission, which pins `ambyte-tariff/2`.
pub(crate) fn admit(plan: &Program, tariff: Tariff) -> AdmittedContext {
    AdmittedContext::admit(plan, grant(), typed_atom_versions(), tariff)
        .expect("typed-atom plans admit")
}

/// FIXTURE ROUTE: admit a plan under the typed-atom profile and a SYNTHETIC tariff (the flat reading of
/// tariff 1, or the draft under test coefficients), with every admission check except rule P5's tariff pin.
pub(crate) fn admit_fixture(plan: &Program, tariff: Tariff) -> AdmittedContext {
    AdmittedContext::admit_with_fixture_tariff(plan, grant(), typed_atom_versions(), tariff)
        .expect("typed-atom plans admit under a fixture tariff")
}

/// The published tariff `ambyte-tariff/2`: read `5 + n`, bound `5 + M`, cmp 2, require 1, const 1.
pub(crate) fn published() -> Tariff {
    Tariff::ambyte_v2()
}

/// TEST COEFFICIENTS, NOT THE PUBLISHED TARIFF: lookup fee `a = 7`, byte price `b = 3`. Chosen so that no
/// charge can coincide with the flat read price of 5 or with a payload length: 7 + 3n is never n or 5.
pub(crate) const TEST_A: u64 = 7;
pub(crate) const TEST_B: u64 = 3;

/// NOT THE PUBLISHED TARIFF: the draft structure of tariff 2 under the test coefficients, for discriminating
/// tests only.
pub(crate) fn test_tariff() -> Tariff {
    Tariff::draft_v2(ReadCoefficients::new(TEST_A, TEST_B).expect("positive test coefficients"))
}

pub(crate) fn bytes(payload: &[u8]) -> Value {
    Value::Bytes(payload.to_vec())
}

/// `actual = read_atom(address, max)`, returned: one read at site 1.
pub(crate) fn read_only(max_bytes: u64) -> Program {
    let read = Op::ReadAtom {
        address: n("address"),
        max_bytes,
    };
    program(
        "atom-read",
        &["address"],
        region(vec![step(1, "actual", read)], Some("actual")),
    )
}

/// The shape of the `node-atom-read` witness: a read at site 1, `actual == expected` at site 2, a guard on
/// it at site 3, and `actual` returned.
pub(crate) fn read_guard(max_bytes: u64) -> Program {
    let read = Op::ReadAtom {
        address: n("address"),
        max_bytes,
    };
    program(
        "atom-read-guard",
        &["address", "expected"],
        region(
            vec![
                step(1, "actual", read),
                step(2, "same", Op::Cmp(CmpOp::Eq, n("actual"), n("expected"))),
                step(3, "", Op::Require(n("same"))),
            ],
            Some("actual"),
        ),
    )
}

/// The invocation of [`read_guard`] against basis 0.
pub(crate) fn read_guard_args(at: TypedAddress, expected: &[u8]) -> Invocation {
    invocation(
        &[
            ("address", Value::Address(at)),
            ("expected", bytes(expected)),
        ],
        0,
    )
}

/// Run under the eight schedules and require one observation.
pub(crate) fn observe(
    plan: &Program,
    ctx: &AdmittedContext,
    basis: &impl Basis,
    inv: &Invocation,
) -> Result<Observation, String> {
    let mut runs = Standard::eight().into_iter().map(|(name, mut s)| {
        (
            name,
            evaluate(plan, inv, ctx, basis, &MemoryIntrinsics, &mut s),
        )
    });
    let (_, first) = runs.next().ok_or("no schedules")?;
    match runs.find(|(_, obs)| *obs != first) {
        Some((name, obs)) => Err(format!(
            "{}: schedule {name} gave {obs:?}, source gave {first:?}",
            plan.name
        )),
        None => Ok(first),
    }
}

/// A literal expected observation of a plan that stages no effect.
#[derive(Debug)]
pub(crate) struct Want {
    pub(crate) outcome: Outcome,
    pub(crate) reads: Vec<ReadDep>,
    pub(crate) charge: u64,
}

/// Compare an observation with the expectation field by field. The error starts with
/// `mismatch in [fields]`, listing every field that differs, in the order outcome, proposal, reads, charge.
pub(crate) fn compare(name: &str, got: &Observation, want: &Want) -> Result<(), String> {
    let mut fields = Vec::new();
    let mut detail = String::new();
    let mut differs = |field: &'static str, text: String| {
        fields.push(field);
        detail.push_str(&text);
    };
    if got.outcome() != &want.outcome {
        let text = format!(
            "; outcome: expected {:?}, got {:?}",
            want.outcome,
            got.outcome()
        );
        differs("outcome", text);
    }
    if !got.proposal().is_empty() {
        differs(
            "proposal",
            format!("; proposal: expected none, got {:?}", got.proposal()),
        );
    }
    if got.reads() != want.reads.as_slice() {
        let text = format!("; reads: expected {:?}, got {:?}", want.reads, got.reads());
        differs("reads", text);
    }
    if got.charge() != want.charge {
        let text = format!("; charge: expected {}, got {}", want.charge, got.charge());
        differs("charge", text);
    }
    if fields.is_empty() {
        Ok(())
    } else {
        Err(format!("mismatch in {fields:?}{detail} ({name})"))
    }
}

/// Run under the eight schedules; require one observation, equal to the expectation in every field.
pub(crate) fn check_fields(
    plan: &Program,
    ctx: &AdmittedContext,
    basis: &impl Basis,
    inv: &Invocation,
    want: &Want,
) -> Result<(), String> {
    compare(&plan.name, &observe(plan, ctx, basis, inv)?, want)
}
