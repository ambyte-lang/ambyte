//! Echo's `link` program (`fixtures/lang/effect-link/FollowLink.edict`) as an effect-profile plan, charged
//! and bounded under `ambyte-tariff/3`. Each source event is one step: every `input.read` projection is its
//! own event, as it is in the source.
//!
//! Oracle: hand sums from Tables 1 and 2 of `docs/design/ambyte-tariff-3-decision.md`. The input is 192
//! bytes (`anchor`, `edgeId`, `fromId` 32 each; `read` 96 = three 32-byte identifiers); an edge item is 64
//! (`edgeId`, `toId`); `Edges` holds at most 4 items.

use std::collections::BTreeMap;

use super::{check, invocation, memory, n, program, region, step, text, Expected};
use crate::context::{AdmittedContext, Capability};
use crate::ir::{CmpOp, Op, Program, Shape, Ty, Value};
use crate::observation::{Effect, FailureCode, Outcome};
use crate::profile::Profile;
use crate::static_bound::program_bound_with_inputs;
use crate::tariff::Tariff;

fn id(byte: u8) -> Value {
    Value::Bytes(vec![byte; 32])
}

fn rec(fields: &[(&str, Value)]) -> Value {
    Value::Record(
        fields
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

fn leaf32() -> Shape {
    Shape::Leaf(32)
}

fn shape(fields: &[(&str, Shape)]) -> Shape {
    Shape::Record(
        fields
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

fn query_shape() -> Shape {
    shape(&[
        ("edgeType", leaf32()),
        ("nodeId", leaf32()),
        ("warpId", leaf32()),
    ])
}

fn inputs() -> BTreeMap<String, Shape> {
    let input = shape(&[
        ("anchor", leaf32()),
        ("edgeId", leaf32()),
        ("fromId", leaf32()),
        ("read", query_shape()),
    ]);
    [(n("input"), input)].into_iter().collect()
}

fn query() -> Value {
    rec(&[
        ("edgeType", id(0x6d)),
        ("nodeId", id(0x63)),
        ("warpId", id(0x61)),
    ])
}

fn input() -> Value {
    rec(&[
        ("anchor", id(0x5a)),
        ("edgeId", id(0x66)),
        ("fromId", id(0x65)),
        ("read", query()),
    ])
}

fn proj(site: u32, name: &str, record: &str, field: &str) -> crate::ir::Step {
    step(site, name, Op::Project(n(record), n(field)))
}

fn link() -> Program {
    let item = shape(&[("edgeId", leaf32()), ("toId", leaf32())]);
    let then_arm = region(
        vec![
            step(7, "z", Op::Const(Value::U64(0))),
            step(8, "e", Op::ListAt(n("observed"), n("z"))),
            proj(9, "t", "e", "toId"),
        ],
        Some("t"),
    );
    let else_arm = region(
        vec![
            proj(10, "q2", "input", "read"),
            proj(11, "nid", "q2", "nodeId"),
        ],
        Some("nid"),
    );
    program(
        "link",
        &["input"],
        region(
            vec![
                proj(1, "q1", "input", "read"),
                step(
                    2,
                    "observed",
                    Op::ScanEdges {
                        source: n("q1"),
                        max_items: 4,
                        item,
                    },
                ),
                step(3, "zero", Op::Const(Value::U64(0))),
                step(4, "len", Op::ListLen(n("observed"))),
                step(5, "c", Op::Cmp(CmpOp::Lt, n("zero"), n("len"))),
                step(6, "target", Op::If(n("c"), then_arm, else_arm)),
                proj(12, "eid", "input", "edgeId"),
                proj(13, "q3", "input", "read"),
                proj(14, "et", "q3", "edgeType"),
                proj(15, "from", "input", "fromId"),
                proj(16, "q4", "input", "read"),
                proj(17, "warp", "q4", "warpId"),
                step(
                    18,
                    "w",
                    Op::RecordLit(vec![
                        (n("edgeId"), n("eid")),
                        (n("edgeType"), n("et")),
                        (n("fromId"), n("from")),
                        (n("toId"), n("target")),
                        (n("warpId"), n("warp")),
                    ]),
                ),
                step(
                    19,
                    "written",
                    Op::Write {
                        key: vec![text("edge")],
                        value: n("w"),
                        ty: Ty::Record,
                        after: vec![],
                    },
                ),
            ],
            Some("observed"),
        ),
    )
}

fn versions() -> BTreeMap<String, String> {
    Profile::Effects
        .versions()
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

fn admit(plan: &Program) -> AdmittedContext {
    AdmittedContext::admit_with_input_sizes(
        plan,
        [Capability::ReadSlots, Capability::WriteSlots]
            .into_iter()
            .collect(),
        versions(),
        Tariff::ambyte_v3(),
        &inputs(),
    )
    .expect("link admits under the effect profile")
}

fn edge(edge: u8, to: u8) -> Value {
    rec(&[("edgeId", id(edge)), ("toId", id(to))])
}

fn written(to: u8) -> Effect {
    super::effect(
        19,
        &[],
        "edge",
        Ty::Record,
        rec(&[
            ("edgeId", id(0x66)),
            ("edgeType", id(0x6d)),
            ("fromId", id(0x65)),
            ("toId", id(to)),
            ("warpId", id(0x61)),
        ]),
    )
}

/// `U` for `link`: q1 293, scan 5 + 4*64 = 261, zero 13, len 13, cmp 22, selection 6, the costlier arm
/// (else: 293 + 133 = 426), eid 229, q3 293 + et 133, from 229, q4 293 + warp 133, record 165, write 165.
#[test]
fn link_bound_is_2674() {
    assert_eq!(
        program_bound_with_inputs(&link(), &Tariff::ambyte_v3(), &inputs()).map(|b| b.charge),
        Ok(2674)
    );
    assert_eq!(admit(&link()).static_bound(), 2674);
}

/// One edge: q1 293, scan 5 + 64 = 69, 13 + 13 + 22, selection 6, then-arm 13 + (5 + 8 + 64) + (5 + 64
/// + 32) = 191, then 229 + 426 + 229 + 426 + 165 + 165: 2247.
#[test]
fn link_with_one_edge_links_to_its_target() {
    let plan = link();
    let basis = memory(0, &[]).with_edges(query(), vec![edge(0x70, 0x64)]);
    let want = Expected {
        outcome: Outcome::Value(Value::List(vec![edge(0x70, 0x64)])),
        proposal: vec![written(0x64)],
        reads: vec![],
        charge: 2247,
    };
    let inv = invocation(&[("input", input())], 0);
    assert_eq!(check(&plan, &admit(&plan), &basis, &inv, &want), Ok(()));
}

/// No edge: the scan delivers an empty list (5), the else-arm runs (426): 298 + 48 + 6 + 426 + 1740 =
/// 2418, and the link goes to the requested node.
#[test]
fn link_without_edges_links_to_the_source() {
    let plan = link();
    let basis = memory(0, &[]).with_edges(query(), vec![]);
    let want = Expected {
        outcome: Outcome::Value(Value::List(vec![])),
        proposal: vec![written(0x63)],
        reads: vec![],
        charge: 2418,
    };
    let inv = invocation(&[("input", input())], 0);
    assert_eq!(check(&plan, &admit(&plan), &basis, &inv, &want), Ok(()));
}

/// A missing source: q1 293 and the attempted scan 5, then nothing that depends on it runs: 298 plus
/// the steps that do not depend on it, the constant `zero` (13) and the four projections (229 + 426 +
/// 229 + 426) = 1621.
#[test]
fn link_with_a_missing_source_charges_the_lookup_only() {
    let plan = link();
    let inv = invocation(&[("input", input())], 0);
    let ctx = admit(&plan);
    let obs = crate::evaluate(
        &plan,
        &inv,
        &ctx,
        &memory(0, &[]),
        &crate::harness::MemoryIntrinsics,
        &mut crate::schedule::Standard::Source,
    );
    assert!(matches!(obs.outcome(), Outcome::Failures(f) if f[0].code == FailureCode::Missing));
    assert_eq!(obs.charge(), 1621);
    assert!(obs.charge() <= 2674);
}

/// The typed-atom profile refuses the effect-profile steps.
#[test]
fn the_typed_atom_profile_refuses_effect_steps() {
    let versions = Profile::TypedAtoms
        .versions()
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
    let refused = AdmittedContext::admit(
        &link(),
        [Capability::ReadSlots, Capability::WriteSlots]
            .into_iter()
            .collect(),
        versions,
        Tariff::ambyte_v2(),
    );
    assert_eq!(
        refused.err(),
        Some(crate::context::AdmissionError::NotInProfile(
            crate::profile::Construct::EffectOp
        ))
    );
}

/// An argument outside the admitted input shape is a violation before any step: the bound (2,674) was
/// computed for 32-byte identifiers and would not cover a 4,000-byte `edgeId`.
#[test]
fn an_argument_outside_its_shape_is_refused() {
    let plan = link();
    let mut big = input();
    if let Value::Record(fields) = &mut big {
        fields.insert(n("edgeId"), Value::Bytes(vec![0x66; 4000]));
    }
    let obs = crate::evaluate(
        &plan,
        &invocation(&[("input", big)], 0),
        &admit(&plan),
        &memory(0, &[]).with_edges(query(), vec![]),
        &crate::harness::MemoryIntrinsics,
        &mut crate::schedule::Standard::Source,
    );
    assert_eq!(
        obs.outcome(),
        &Outcome::Violation(crate::observation::Violation::InputOutsideShape(n("input")))
    );
}

/// A scanned item must fit its shape field by field, not only in total: an item whose `toId` holds 64
/// bytes (and `edgeId` none) is refused as too large, so the `toId` projection never exceeds the 101 the
/// bound assumed.
#[test]
fn a_scanned_item_must_fit_field_by_field() {
    let plan = link();
    let lopsided = rec(&[
        ("edgeId", Value::Bytes(vec![])),
        ("toId", Value::Bytes(vec![0x64; 64])),
    ]);
    let obs = crate::evaluate(
        &plan,
        &invocation(&[("input", input())], 0),
        &admit(&plan),
        &memory(0, &[]).with_edges(query(), vec![lopsided]),
        &crate::harness::MemoryIntrinsics,
        &mut crate::schedule::Standard::Source,
    );
    assert!(
        matches!(obs.outcome(), Outcome::Failures(f) if f[0].code == FailureCode::TooLarge),
        "{:?}",
        obs.outcome()
    );
    assert!(obs.charge() <= 2674);
}
