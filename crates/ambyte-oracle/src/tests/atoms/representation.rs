//! The typed-atom profile: `Bytes`, typed addresses, the typed atom read and encoding version 1.
//!
//! Oracle: the profile as `profile.rs`, `atom.rs` and `observation.rs` define it. Charges here use the flat
//! comparison reading of tariff 1 (read 5, cmp 2, require 1), so that representation is tested apart from
//! the pricing rule. The digest literals come from `fixtures/golden_digests_v1.py`, which shares no code
//! with `observation.rs`.

use std::collections::BTreeMap;

use super::{
    address, admit, atoms, bytes, check_fields, grant, observe, read_guard, read_guard_args,
    read_only, typed_atom_versions, Want, DOCUMENT,
};
use crate::context::{AdmissionError, AdmittedContext};
use crate::evaluate;
use crate::harness::MemoryIntrinsics;
use crate::ir::{CmpOp, Op, Ty, Value};
use crate::observation::{FailureCode, Outcome, ReadDep, Violation};
use crate::profile::{Construct, Profile, UnknownVersions, PLAN_KEY};
use crate::schedule::Standard;
use crate::static_bound::BoundError;
use crate::tariff::{Primitive, Tariff};
use crate::tests::{invocation, n, occ, program, region, step, text, versions};

fn flat() -> Tariff {
    Tariff::oracle_v1_pricing_atom_reads_as_slot_reads()
}

fn hex(digest: [u8; 32]) -> String {
    use std::fmt::Write as _;
    digest.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

#[test]
fn atom_read_delivers_the_stored_bytes_and_a_typed_dependency() {
    let at = address(1, 2, DOCUMENT);
    let plan = read_only(8);
    // charge: read 5
    let want = Want {
        outcome: Outcome::Value(bytes(b"alpha")),
        reads: vec![ReadDep::Atom(at)],
        charge: 5,
    };
    let inv = invocation(&[("address", Value::Address(at))], 0);
    let got = check_fields(
        &plan,
        &admit(&plan, flat()),
        &atoms(&[(at, b"alpha")]),
        &inv,
        &want,
    );
    assert_eq!(got, Ok(()));
}

#[test]
fn another_type_at_the_same_node_is_a_wrong_type_failure() {
    let stored = address(1, 2, DOCUMENT);
    let asked = address(1, 2, 0xEE);
    let plan = read_only(8);
    // charge: read 5; the dependency names the address as asked, because the node did hold an atom
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::WrongType)]),
        reads: vec![ReadDep::Atom(asked)],
        charge: 5,
    };
    let inv = invocation(&[("address", Value::Address(asked))], 0);
    let got = check_fields(
        &plan,
        &admit(&plan, flat()),
        &atoms(&[(stored, b"alpha")]),
        &inv,
        &want,
    );
    assert_eq!(got, Ok(()));
}

#[test]
fn the_same_node_in_another_warp_is_missing() {
    let stored = address(1, 2, DOCUMENT);
    let asked = address(7, 2, DOCUMENT);
    let plan = read_only(8);
    // charge: read 5
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::Missing)]),
        reads: vec![ReadDep::AtomAbsent(asked)],
        charge: 5,
    };
    let inv = invocation(&[("address", Value::Address(asked))], 0);
    let got = check_fields(
        &plan,
        &admit(&plan, flat()),
        &atoms(&[(stored, b"alpha")]),
        &inv,
        &want,
    );
    assert_eq!(got, Ok(()));
}

#[test]
fn read_dependencies_order_by_kind_then_warp_node_and_type() {
    let (low, high, gone) = (
        address(1, 2, DOCUMENT),
        address(1, 3, DOCUMENT),
        address(0, 0, 0),
    );
    let read = |name: &str| Op::ReadAtom {
        address: n(name),
        max_bytes: 8,
    };
    let plan = program(
        "three-reads",
        &["high", "gone", "low"],
        region(
            vec![
                step(1, "a", read("high")),
                step(2, "b", read("gone")),
                step(3, "c", read("low")),
            ],
            Some("a"),
        ),
    );
    // charge: three reads, 3 * 5 = 15. The absent address sorts below both others, but its kind comes last.
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 2, &[], FailureCode::Missing)]),
        reads: vec![
            ReadDep::Atom(low),
            ReadDep::Atom(high),
            ReadDep::AtomAbsent(gone),
        ],
        charge: 15,
    };
    let inv = invocation(
        &[
            ("high", Value::Address(high)),
            ("gone", Value::Address(gone)),
            ("low", Value::Address(low)),
        ],
        0,
    );
    let basis = atoms(&[(low, b"l"), (high, b"h")]);
    assert_eq!(
        check_fields(&plan, &admit(&plan, flat()), &basis, &inv, &want),
        Ok(())
    );
}

#[test]
fn bytes_are_equal_when_their_content_is_equal() {
    let at = address(1, 2, DOCUMENT);
    let plan = read_guard(8);
    // charge: read 5 + cmp 2 + require 1 = 8
    let want = Want {
        outcome: Outcome::Value(bytes(b"alpha")),
        reads: vec![ReadDep::Atom(at)],
        charge: 8,
    };
    let ctx = admit(&plan, flat());
    let basis = atoms(&[(at, b"alpha")]);
    assert_eq!(
        check_fields(&plan, &ctx, &basis, &read_guard_args(at, b"alpha"), &want),
        Ok(())
    );
}

#[test]
fn ordering_comparison_of_bytes_is_rejected() {
    let plan = program(
        "bytes-less-than",
        &["a", "b"],
        region(
            vec![step(1, "lt", Op::Cmp(CmpOp::Lt, n("a"), n("b")))],
            Some("lt"),
        ),
    );
    let inv = invocation(&[("a", bytes(b"a")), ("b", bytes(b"b"))], 0);
    let got = observe(&plan, &admit(&plan, flat()), &atoms(&[]), &inv).expect("one observation");
    assert_eq!(
        got.outcome(),
        &Outcome::Violation(Violation::MalformedPlan(
            "comparison at site 1 orders Bytes or addresses, which this profile does not define"
                .to_owned()
        ))
    );
}

#[test]
fn bytes_slot_is_rejected() {
    let plan = program(
        "bytes-slot",
        &[],
        region(
            vec![step(1, "v", Op::Read(vec![text("x")], Ty::Bytes))],
            Some("v"),
        ),
    );
    let ctx = AdmittedContext::with_bound(
        [crate::Capability::ReadSlots].into_iter().collect(),
        typed_atom_versions(),
        flat(),
        100,
    );
    let got = observe(&plan, &ctx, &atoms(&[]), &invocation(&[], 0)).expect("one observation");
    assert_eq!(
        got.outcome(),
        &Outcome::Violation(Violation::MalformedPlan(
            "slot at site 1 has type Bytes, which is not a slot type".to_owned()
        ))
    );
}

#[test]
fn atom_read_of_a_value_that_is_not_an_address_is_a_violation() {
    let plan = read_only(8);
    let inv = invocation(&[("address", bytes(b"not an address"))], 0);
    let got = observe(&plan, &admit(&plan, flat()), &atoms(&[]), &inv).expect("one observation");
    assert_eq!(
        got.outcome(),
        &Outcome::Violation(Violation::MalformedPlan(
            "operand of the atom read at site 1 is not a typed address".to_owned()
        ))
    );
}

#[test]
fn stored_value_longer_than_the_bound_is_a_too_large_failure() {
    let at = address(1, 2, DOCUMENT);
    let plan = read_only(4);
    let inv = invocation(&[("address", Value::Address(at))], 0);
    let got = observe(
        &plan,
        &admit(&plan, flat()),
        &atoms(&[(at, b"alpha")]),
        &inv,
    )
    .expect("one observation");
    // charge: read attempt 5 under the flat reading; the 5 stored bytes are not delivered
    assert_eq!(
        (got.outcome(), got.reads(), got.charge()),
        (
            &Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::TooLarge)]),
            [ReadDep::Atom(at)].as_slice(),
            5
        )
    );
}

#[test]
fn first_profile_rejects_a_typed_atom_plan_at_admission_and_evaluation() {
    let plan = read_only(8);
    let admitted = AdmittedContext::admit(&plan, grant(), versions(), flat());
    assert_eq!(
        admitted,
        Err(AdmissionError::NotInProfile(Construct::AtomRead))
    );
    let ctx = AdmittedContext::with_bound(grant(), versions(), flat(), 100);
    let at = address(1, 2, DOCUMENT);
    let inv = invocation(&[("address", Value::Address(at))], 0);
    let got = observe(&plan, &ctx, &atoms(&[(at, b"alpha")]), &inv).expect("one observation");
    assert_eq!(
        got.outcome(),
        &Outcome::Violation(Violation::NotInProfile(Construct::AtomRead))
    );
}

#[test]
fn first_profile_rejects_a_bytes_argument() {
    let plan = program("echo", &["x"], region(vec![], Some("x")));
    let ctx = AdmittedContext::with_bound(grant(), versions(), flat(), 100);
    let inv = invocation(&[("x", bytes(b"alpha"))], 0);
    let got = observe(&plan, &ctx, &atoms(&[]), &inv).expect("one observation");
    assert_eq!(
        got.outcome(),
        &Outcome::Violation(Violation::NotInProfile(Construct::BytesValue))
    );
}

#[test]
fn mixed_profile_versions_are_rejected() {
    let plan = program("echo", &["x"], region(vec![], Some("x")));
    let only_plan_2: BTreeMap<String, String> = [(PLAN_KEY.to_owned(), "2".to_owned())]
        .into_iter()
        .collect();
    let unknown = UnknownVersions {
        key: PLAN_KEY,
        found: Some("2".to_owned()),
    };
    assert_eq!(Profile::of(&only_plan_2), Err(unknown.clone()));
    assert_eq!(
        AdmittedContext::admit(&plan, grant(), only_plan_2.clone(), flat()),
        Err(AdmissionError::Versions(unknown.clone()))
    );
    let ctx = AdmittedContext::with_bound(grant(), only_plan_2, flat(), 100);
    let got = observe(
        &plan,
        &ctx,
        &atoms(&[]),
        &invocation(&[("x", Value::U64(1))], 0),
    )
    .expect("one observation");
    assert_eq!(
        got.outcome(),
        &Outcome::Violation(Violation::UnknownVersions(unknown))
    );
}

#[test]
fn the_two_profiles_never_share_a_digest() {
    // A plan with no typed-atom construct means the same under both profiles, and still has two digests.
    let plan = program(
        "constant",
        &[],
        region(vec![step(1, "one", Op::Const(Value::U64(1)))], Some("one")),
    );
    let run = |versions| {
        let ctx = AdmittedContext::with_bound(grant(), versions, flat(), 100);
        evaluate(
            &plan,
            &invocation(&[], 0),
            &ctx,
            &atoms(&[]),
            &MemoryIntrinsics,
            &mut Standard::Source,
        )
    };
    let (first, typed) = (run(versions()), run(typed_atom_versions()));
    assert_eq!(
        (first.outcome(), first.charge()),
        (typed.outcome(), typed.charge())
    );
    assert_ne!(first.observation_digest(), typed.observation_digest());
}

/// Encoding version 1, pinned by literal digests from `fixtures/golden_digests_v1.py`: a differential test
/// between two encoders.
#[test]
fn observation_digests_match_the_version_1_vectors() {
    let (present, gone) = (address(1, 2, 3), address(1, 9, 3));
    let basis = atoms(&[(present, b"alpha")]);
    let guard = read_guard(8);
    // charge: read 5 + cmp 2 + require 1 = 8
    let delivered = observe(
        &guard,
        &admit(&guard, flat()),
        &basis,
        &read_guard_args(present, b"alpha"),
    );
    let read = read_only(8);
    // charge: read 5
    let missing = observe(
        &read,
        &admit(&read, flat()),
        &basis,
        &invocation(&[("address", Value::Address(gone))], 0),
    );
    let echo = program("echo", &["x"], region(vec![], Some("x")));
    // charge: nothing runs
    let returned = observe(
        &echo,
        &admit(&echo, flat()),
        &basis,
        &invocation(&[("x", Value::Address(present))], 0),
    );
    let short = read_only(4);
    // charge: read attempt 5; the five stored bytes exceed the maximum of 4, so nothing is delivered
    let too_large = observe(
        &short,
        &admit(&short, flat()),
        &basis,
        &invocation(&[("address", Value::Address(present))], 0),
    );
    let digests: Vec<String> = [delivered, missing, returned, too_large]
        .into_iter()
        .map(|obs| hex(obs.expect("one observation").observation_digest()))
        .collect();
    assert_eq!(
        digests,
        [
            "146e52af38646c9c9e51061388285203c5a3da9c0097fe8ac90570b723e44e72",
            "6332d4636c7ae7954d0598bbb285f3641cbda33b161432a12df08a05ec2c71ba",
            "01c9567be95294d9cf98dd491baf145e89b40e0cd50762118d02a027f036f59e",
            "0179bf4a86cbf8c15323d641aa07dd43d39a2071f85d0149cff38c78eeb9f5ca",
        ]
    );
}

#[test]
fn tariff_1_is_unchanged_and_does_not_price_an_atom_read() {
    let tariff = Tariff::oracle_v1();
    let table = [
        (Primitive::Const, 1),
        (Primitive::Arith(crate::ir::IntTy::I8), 2),
        (Primitive::Arith(crate::ir::IntTy::U64), 3),
        (Primitive::Cmp, 2),
        (Primitive::Fail, 1),
        (Primitive::Require, 1),
        (Primitive::Branch, 2),
        (Primitive::LoopRound, 1),
        (Primitive::Call, 4),
        (Primitive::ReadSlot, 5),
        (Primitive::Has, 4),
        (Primitive::Write, 6),
    ];
    assert_eq!(tariff.version(), "ambyte-oracle-tariff/1");
    assert_eq!(
        table.map(|(p, _)| tariff.price(p)),
        table.map(|(_, price)| Some(price))
    );
    assert_eq!(
        (tariff.price(Primitive::ReadAtom), tariff.atom_read()),
        (None, None)
    );
    let plan = read_only(8);
    assert_eq!(
        AdmittedContext::admit(&plan, grant(), typed_atom_versions(), Tariff::oracle_v1()),
        Err(AdmissionError::Bound(BoundError::Unpriced(
            Primitive::ReadAtom
        )))
    );
    let ctx = AdmittedContext::with_bound(grant(), typed_atom_versions(), Tariff::oracle_v1(), 100);
    let at = address(1, 2, DOCUMENT);
    let inv = invocation(&[("address", Value::Address(at))], 0);
    let got = observe(&plan, &ctx, &atoms(&[(at, b"alpha")]), &inv).expect("one observation");
    assert_eq!(
        got.outcome(),
        &Outcome::Violation(Violation::Unpriced(Primitive::ReadAtom))
    );
}

#[test]
fn host_refuses_a_proposal_with_an_atom_dependency_as_outside_its_keys() {
    use crate::harness::{run_tick, CompletionOrder, Decision, Intent, MemoryStore, Operation};
    let at = address(1, 2, DOCUMENT);
    let plan = read_only(8);
    let op = Operation {
        context: admit(&plan, flat()),
        plan,
        keys: |_| ["atoms".to_owned()].into_iter().collect(),
    };
    let intent = Intent {
        seq: 0,
        op: &op,
        invocation: invocation(&[("address", Value::Address(at))], 0),
    };
    // The store has no atoms, so the evaluation is given a snapshot of the same parent that has one.
    let basis = atoms(&[(at, b"alpha")]);
    let mut with_atoms = |intent: &Intent<'_>, _: &crate::harness::MemoryBasis| {
        let (plan, ctx) = (&intent.op.plan, &intent.op.context);
        Ok(evaluate(
            plan,
            &intent.invocation,
            ctx,
            &basis,
            &MemoryIntrinsics,
            &mut Standard::Source,
        ))
    };
    let mut store = MemoryStore::new(BTreeMap::new());
    let report = run_tick(
        &mut store,
        &[intent],
        &mut BTreeMap::new(),
        8,
        CompletionOrder::Ingress,
        &mut with_atoms,
    );
    assert!(
        matches!(
            report.decisions.get(&0),
            Some(Decision::RefusedOutsideKeys(_))
        ),
        "got {:?}",
        report.decisions
    );
}

/// A key with no components covers every slot; it must still not cover an atom dependency.
#[test]
fn host_refuses_an_atom_dependency_even_under_a_key_that_covers_every_slot() {
    use crate::harness::{run_tick, CompletionOrder, Decision, Intent, MemoryStore, Operation};
    let at = address(1, 2, DOCUMENT);
    let plan = read_only(8);
    let op = Operation {
        context: admit(&plan, flat()),
        plan,
        keys: |_| [String::new(), "/".to_owned()].into_iter().collect(),
    };
    let intent = Intent {
        seq: 0,
        op: &op,
        invocation: invocation(&[("address", Value::Address(at))], 0),
    };
    // The store has no atoms, so the evaluation is given a snapshot of the same parent that has one.
    let basis = atoms(&[(at, b"alpha")]);
    let mut with_atoms = |intent: &Intent<'_>, _: &crate::harness::MemoryBasis| {
        let (plan, ctx) = (&intent.op.plan, &intent.op.context);
        Ok(evaluate(
            plan,
            &intent.invocation,
            ctx,
            &basis,
            &MemoryIntrinsics,
            &mut Standard::Source,
        ))
    };
    let mut store = MemoryStore::new(BTreeMap::new());
    let report = run_tick(
        &mut store,
        &[intent],
        &mut BTreeMap::new(),
        8,
        CompletionOrder::Ingress,
        &mut with_atoms,
    );
    assert!(
        matches!(
            report.decisions.get(&0),
            Some(Decision::RefusedOutsideKeys(_))
        ),
        "got {:?}",
        report.decisions
    );
}
