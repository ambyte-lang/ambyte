//! The typed-atom profile: `Bytes`, typed addresses, the typed atom read and encoding version 1.
//!
//! Oracle: the profile as `profile.rs`, `atom.rs` and `observation.rs` define it. Most charges here use the
//! flat comparison reading of tariff 1 (read 5, cmp 2, require 1), admitted through the test-only fixture
//! route, so that representation is tested apart from the pricing rule. Two tests run under
//! `ambyte-tariff/2` through public admission: the specification's Table 15 vectors and the single-root-key
//! witness of rule P7. The version-1 digest literals come from `fixtures/golden_digests_v1.py`, which shares
//! no code with `observation.rs`.

use std::collections::BTreeMap;

use super::{
    address, admit, admit_fixture, atoms, bytes, check_fields, grant, observe, read_guard,
    read_guard_args, read_only, typed_atom_versions, Want, DOCUMENT,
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
        &admit_fixture(&plan, flat()),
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
        &admit_fixture(&plan, flat()),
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
        &admit_fixture(&plan, flat()),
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
        check_fields(&plan, &admit_fixture(&plan, flat()), &basis, &inv, &want),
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
    let ctx = admit_fixture(&plan, flat());
    let basis = atoms(&[(at, b"alpha")]);
    assert_eq!(
        check_fields(&plan, &ctx, &basis, &read_guard_args(at, b"alpha"), &want),
        Ok(())
    );
}

#[test]
fn ordering_comparison_of_two_bytes_arguments_fails_with_operand_type() {
    let plan = program(
        "bytes-less-than",
        &["a", "b"],
        region(
            vec![step(1, "lt", Op::Cmp(CmpOp::Lt, n("a"), n("b")))],
            Some("lt"),
        ),
    );
    let inv = invocation(&[("a", bytes(b"a")), ("b", bytes(b"b"))], 0);
    // Rule P2 (specification Section 1.5): no ordering of `Bytes`; reaching firing, it is `operand_type`.
    // charge: one comparison, 2 (Table 6)
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::OperandType)]),
        reads: vec![],
        charge: 2,
    };
    assert_eq!(
        check_fields(
            &plan,
            &admit_fixture(&plan, flat()),
            &atoms(&[]),
            &inv,
            &want
        ),
        Ok(())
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
    let ctx = AdmittedContext::with_bound_unchecked(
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
    let got =
        observe(&plan, &admit_fixture(&plan, flat()), &atoms(&[]), &inv).expect("one observation");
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
        &admit_fixture(&plan, flat()),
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
    let ctx = AdmittedContext::with_bound_unchecked(grant(), versions(), flat(), 100);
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
    let ctx = AdmittedContext::with_bound_unchecked(grant(), versions(), flat(), 100);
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
    let ctx = AdmittedContext::with_bound_unchecked(grant(), only_plan_2, flat(), 100);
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
        let ctx = AdmittedContext::with_bound_unchecked(grant(), versions, flat(), 100);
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
        &admit_fixture(&guard, flat()),
        &basis,
        &read_guard_args(present, b"alpha"),
    );
    let read = read_only(8);
    // charge: read 5
    let missing = observe(
        &read,
        &admit_fixture(&read, flat()),
        &basis,
        &invocation(&[("address", Value::Address(gone))], 0),
    );
    let echo = program("echo", &["x"], region(vec![], Some("x")));
    // charge: nothing runs
    let returned = observe(
        &echo,
        &admit_fixture(&echo, flat()),
        &basis,
        &invocation(&[("x", Value::Address(present))], 0),
    );
    let short = read_only(4);
    // charge: read attempt 5; the five stored bytes exceed the maximum of 4, so nothing is delivered
    let too_large = observe(
        &short,
        &admit_fixture(&short, flat()),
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
        AdmittedContext::admit_with_fixture_tariff(
            &plan,
            grant(),
            typed_atom_versions(),
            Tariff::oracle_v1()
        ),
        Err(AdmissionError::Bound(BoundError::Unpriced(
            Primitive::ReadAtom
        )))
    );
    let ctx = AdmittedContext::with_bound_unchecked(
        grant(),
        typed_atom_versions(),
        Tariff::oracle_v1(),
        100,
    );
    let at = address(1, 2, DOCUMENT);
    let inv = invocation(&[("address", Value::Address(at))], 0);
    let got = observe(&plan, &ctx, &atoms(&[(at, b"alpha")]), &inv).expect("one observation");
    assert_eq!(
        got.outcome(),
        &Outcome::Violation(Violation::Unpriced(Primitive::ReadAtom))
    );
}

/// One row of Table 15 of the specification, with the stored atoms and the invocation that produce it.
struct Vector {
    name: &'static str,
    stored: Vec<(crate::atom::TypedAddress, Vec<u8>)>,
    asked: crate::atom::TypedAddress,
    expected: &'static [u8],
    outcome: Outcome,
    reads: Vec<ReadDep>,
    charge: u64,
    len: usize,
    digest: &'static str,
    encoding: &'static str,
}

/// Table 15 of Appendix A.1 of `docs/SPEC_ambyte-core-semantics-v0.md`, copied as literals.
fn specification_table_15() -> Vec<Vector> {
    // Table 15: a = (01^32, 02^32, 03^32), a' = (01^32, 09^32, 03^32).
    let (a, a_gone) = (address(1, 2, 3), address(1, 9, 3));
    let fail = |code| Outcome::Failures(vec![occ(&[], 1, &[], code)]);
    vec![
        Vector {
            name: "T1",
            stored: vec![(a, b"alpha".to_vec())],
            asked: a,
            expected: b"alpha",
            outcome: Outcome::Value(bytes(b"alpha")),
            reads: vec![ReadDep::Atom(a)],
            charge: 13,
            len: 145,
            digest: "af572794ee2d1c1449a4e7f16b250908e31a34ec8e88c6eebbacf80c8220bbde",
            encoding: concat!(
                "ff000000000000000100060000000000000005616c706861000000000000000000000000000000010201010101010101",
                "010101010101010101010101010101010101010101010101010202020202020202020202020202020202020202020202",
                "020202020202020202030303030303030303030303030303030303030303030303030303030303030300000000000000",
                "0d",
            ),
        },
        Vector {
            name: "T2",
            stored: vec![(a, Vec::new())],
            asked: a,
            expected: b"",
            outcome: Outcome::Value(bytes(b"")),
            reads: vec![ReadDep::Atom(a)],
            charge: 8,
            len: 140,
            digest: "75ce83c8d7d8892c0cdbb0062a1a7a99c535ca4960592153d3bf8b1b4fd5c5f6",
            encoding: concat!(
                "ff0000000000000001000600000000000000000000000000000000000000000000000102010101010101010101010101",
                "010101010101010101010101010101010101010102020202020202020202020202020202020202020202020202020202",
                "0202020203030303030303030303030303030303030303030303030303030303030303030000000000000008",
            ),
        },
        Vector {
            name: "T3",
            stored: vec![(a, b"alpha".to_vec())],
            asked: a_gone,
            expected: b"alpha",
            outcome: fail(FailureCode::Missing),
            reads: vec![ReadDep::AtomAbsent(a_gone)],
            charge: 5,
            len: 164,
            digest: "6332d4636c7ae7954d0598bbb285f3641cbda33b161432a12df08a05ec2c71ba",
            encoding: concat!(
                "ff0000000000000001010000000000000001000000000000000000000000000000010000000000000000030000000000",
                "000000000000000000000103010101010101010101010101010101010101010101010101010101010101010109090909",
                "090909090909090909090909090909090909090909090909090909090303030303030303030303030303030303030303",
                "0303030303030303030303030000000000000005",
            ),
        },
        Vector {
            name: "T4",
            stored: vec![(address(1, 2, DOCUMENT), b"alpha".to_vec())],
            asked: a,
            expected: b"alpha",
            outcome: fail(FailureCode::WrongType),
            reads: vec![ReadDep::Atom(a)],
            charge: 5,
            len: 164,
            digest: "ac77d5da3aab10d74f877d73863423783283eb2a40be6198a556435329b84519",
            encoding: concat!(
                "ff0000000000000001010000000000000001000000000000000000000000000000010000000000000000040000000000",
                "000000000000000000000102010101010101010101010101010101010101010101010101010101010101010102020202",
                "020202020202020202020202020202020202020202020202020202020303030303030303030303030303030303030303",
                "0303030303030303030303030000000000000005",
            ),
        },
        Vector {
            name: "T5",
            stored: vec![(a, vec![0x5A; 1_048_577])],
            asked: a,
            expected: b"alpha",
            outcome: fail(FailureCode::TooLarge),
            reads: vec![ReadDep::Atom(a)],
            charge: 5,
            len: 164,
            digest: "0179bf4a86cbf8c15323d641aa07dd43d39a2071f85d0149cff38c78eeb9f5ca",
            encoding: concat!(
                "ff0000000000000001010000000000000001000000000000000000000000000000010000000000000000060000000000",
                "000000000000000000000102010101010101010101010101010101010101010101010101010101010101010102020202",
                "020202020202020202020202020202020202020202020202020202020303030303030303030303030303030303030303",
                "0303030303030303030303030000000000000005",
            ),
        },
    ]
}

/// The typed-atom vectors of the specification, pinned to the oracle. Every expected value (bytes, length,
/// digest, outcome, reads, charge) is a literal copied from Table 15 of Appendix A.1 of
/// `docs/SPEC_ambyte-core-semantics-v0.md`, which derives them from the written encoding rules; nothing
/// here is computed with the oracle. The oracle is compared by digest and, through the test-only
/// `Observation::encoding`, byte for byte. The independent check of the table itself is
/// `scripts/check-typed-atom-vectors.py`.
#[test]
fn typed_atom_observation_vectors_match_the_specification() {
    // The retained program's shape with M = 1,048,576 under the published tariff `ambyte-tariff/2`.
    let plan = read_guard(1_048_576);
    let ctx = admit(&plan, super::published());
    let vectors = specification_table_15();
    for v in vectors {
        let stored: Vec<(crate::atom::TypedAddress, &[u8])> =
            v.stored.iter().map(|(at, p)| (*at, p.as_slice())).collect();
        let obs = observe(
            &plan,
            &ctx,
            &atoms(&stored),
            &read_guard_args(v.asked, v.expected),
        )
        .expect("one observation");
        let got = (
            obs.outcome().clone(),
            obs.reads().to_vec(),
            obs.charge(),
            obs.encoding().len(),
            hex_bytes(obs.encoding()),
            hex(obs.observation_digest()),
        );
        let want = (
            v.outcome,
            v.reads,
            v.charge,
            v.len,
            v.encoding.to_owned(),
            v.digest.to_owned(),
        );
        assert_eq!(got, want, "vector {}", v.name);
    }
}

fn hex_bytes(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

#[test]
fn host_refuses_a_proposal_with_an_atom_dependency_as_outside_its_keys() {
    use crate::harness::{run_tick, CompletionOrder, Decision, Intent, MemoryStore, Operation};
    let at = address(1, 2, DOCUMENT);
    let plan = read_only(8);
    let op = Operation {
        context: admit_fixture(&plan, flat()),
        plan,
        keys: |_| ["atoms".to_owned()].into_iter().collect(),
        atom_reads: crate::harness::no_atom_reads,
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
    )
    .expect("distinct ingress sequences");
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
        context: admit_fixture(&plan, flat()),
        plan,
        keys: |_| [String::new(), "/".to_owned()].into_iter().collect(),
        atom_reads: crate::harness::no_atom_reads,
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
    )
    .expect("distinct ingress sequences");
    assert!(
        matches!(
            report.decisions.get(&0),
            Some(Decision::RefusedOutsideKeys(_))
        ),
        "got {:?}",
        report.decisions
    );
}

#[test]
fn a_successful_read_under_the_root_key_alone_is_refused_outside_keys() {
    use crate::harness::{run_tick, CompletionOrder, Decision, Intent, MemoryStore, Operation};
    let at = address(1, 2, DOCUMENT);
    let plan = read_only(8);
    let op = Operation {
        context: admit(&plan, super::published()),
        plan,
        keys: |_| [String::new()].into_iter().collect(),
        atom_reads: crate::harness::no_atom_reads,
    };
    let intent = Intent {
        seq: 0,
        op: &op,
        invocation: invocation(&[("address", Value::Address(at))], 0),
    };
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
    )
    .expect("distinct ingress sequences");
    // Rule P7: no key, the root key included, covers an atom dependency, even with no effect proposed.
    let observed = report.observations.get(&0).expect("the read was evaluated");
    assert_eq!(
        (observed.proposal().len(), observed.reads()),
        (0, &[ReadDep::Atom(at)][..])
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
