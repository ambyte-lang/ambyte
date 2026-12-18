//! An effect intent whose effect inputs are built by source helpers, and whose body calls helpers and
//! folds, still carries `effectBound` and `effectKeys` (flyingrobots/amblicit#439, for Jim's
//! `ReplaceRange`; Echo ruling C022; the `ambyte-tariff/3` decision).
//!
//! The programs are `link` (`fixtures/lang/effect-link`) with one change each, so every figure below is
//! the hand sum of `effect_bound_emission.rs` (2,674) plus the events the change adds, under Table 2 of
//! the decision: one event per Core node, `5 + t`. The declaration must still equal Echo's hand-written
//! `link_declaration()`, rebuilt from raw CBOR.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code fails loudly"
)]

use amblicit_syntax::canonical::{encode_canonical_cbor, CanonicalValue as V};
use amblicit_syntax::{
    author_lawpack, compile_to_core, decode_lawpack_adapter, decode_lawpack_bundle,
    lower_to_target_ir, parse_module, prepare_lawpack_compilation, LawpackArtifactKind,
    LawpackAuthoringDefinition, TargetLoweringFailureKind, TargetLoweringReport,
    TargetLoweringStatus,
};

const LAWPACK: &str = include_str!("../../../fixtures/lang/effect-link/edict.lawpack.json");
const SOURCE: &str = include_str!("../../../fixtures/lang/effect-link/FollowLink.edict");

/// Lower `link` after `edit` rewrites its source.
fn lower(edit: impl FnOnce(String) -> String) -> TargetLoweringReport {
    let mut build: serde_json::Value = serde_json::from_str(LAWPACK).unwrap();
    // Two obstructions whose schemas fit the reason payloads below (flyingrobots/amblicit#448).
    let exports = &mut build["lawpack"]["exports"];
    for (name, definition) in [
        ("Traced", "Record<at:U64,k:U64>"),
        ("Folded", "Record<at:U64>"),
    ] {
        let coordinate = format!("consumer.links@1.{name}");
        exports["types"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"coordinate": coordinate, "definition": definition}));
        exports["obstructions"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "coordinate": coordinate,
                "authorityClass": "resourceFault",
                "payloadSchema": coordinate,
            }));
    }
    let definition: LawpackAuthoringDefinition =
        serde_json::from_value(build["lawpack"].clone()).unwrap();
    let authored = author_lawpack(&definition, &[]).unwrap();
    let artifact = |kind| authored.artifact(kind).unwrap();
    let manifest = artifact(LawpackArtifactKind::Manifest);
    let bundle = decode_lawpack_bundle(
        manifest.bytes(),
        artifact(LawpackArtifactKind::Exports).bytes(),
    )
    .unwrap();
    let adapter = decode_lawpack_adapter(
        &bundle,
        "echo.dpo@2",
        artifact(LawpackArtifactKind::Adapter).bytes(),
    )
    .unwrap();
    let start = SOURCE.find("digest \"").unwrap() + "digest \"".len();
    let end = start + SOURCE[start..].find('"').unwrap();
    let source = edit(format!(
        "{}{}{}",
        &SOURCE[..start],
        manifest.digest(),
        &SOURCE[end..]
    ));
    let module = parse_module(&source).unwrap();
    let preparation = prepare_lawpack_compilation(&module, &bundle, &adapter).unwrap();
    let core = compile_to_core(&module, preparation.compiler_context()).unwrap();
    lower_to_target_ir(&core, preparation.target_ir_facts())
}

fn replace(source: &str, from: &str, to: &str) -> String {
    assert_eq!(source.matches(from).count(), 1, "{from}");
    source.replace(from, to)
}

fn text(s: &str) -> V {
    V::Text(s.to_owned())
}

fn map(fields: Vec<(&str, V)>) -> V {
    V::Map(fields.into_iter().map(|(k, v)| (text(k), v)).collect())
}

fn input(path: &[&str]) -> V {
    map(vec![(
        "input",
        V::Array(path.iter().map(|p| text(p)).collect()),
    )])
}

fn key(mode: i128, class: i128, local: Option<V>, sub: Option<V>) -> V {
    let mut fields = vec![
        ("mode", V::Integer(mode)),
        ("warp", input(&["read", "warpId"])),
        ("class", V::Integer(class)),
    ];
    if let Some(local) = local {
        fields.push(("local", local));
    }
    if let Some(sub) = sub {
        fields.push(("sub", sub));
    }
    map(fields)
}

/// Echo's `link_declaration()` (Echo `crates/warp-core/src/edict_effects/keys_tests.rs`).
fn echo_link_declaration() -> Vec<u8> {
    encode_canonical_cbor(&map(vec![(
        "keys",
        V::Array(vec![
            key(0, 0, Some(input(&["read", "nodeId"])), None),
            key(0, 0, None, None),
            key(
                0,
                4,
                Some(input(&["read", "nodeId"])),
                Some(input(&["read", "edgeType"])),
            ),
            key(1, 1, Some(input(&["edgeId"])), None),
            key(
                1,
                4,
                Some(input(&["fromId"])),
                Some(input(&["read", "edgeType"])),
            ),
        ]),
    )]))
    .unwrap()
}

fn profile(report: &TargetLoweringReport) -> (u64, Vec<u8>) {
    assert_eq!(
        report.status,
        TargetLoweringStatus::Lowered,
        "{:?}",
        report.failures
    );
    let intent = &report.artifact.as_ref().unwrap().intents["link"];
    let bound = intent.effect_bound.as_ref().expect("effectBound");
    assert_eq!(bound.tariff, "ambyte-tariff/3");
    (bound.units, intent.effect_keys.clone().expect("effectKeys"))
}

/// The `EdgeWrite` is built by a helper, as Jim's `proposal.childWrite` builds it. Each key component
/// traces through the helper's result to its parameter, then to the call's argument, then to the input.
///
/// `U`: the record literal moves into the helper's body (still 5 + 160 = 165), and the call adds one
/// call-overhead event (5 + 0). The five arguments are the old record's fields (1,310). 2,674 + 5 = 2,679.
#[test]
fn a_write_built_by_a_helper_keeps_its_keys_and_adds_one_call() {
    let report = lower(|source| {
        let source = replace(
            &source,
            "intent link(",
            "fn edgeWrite(w: Bytes<exact=32>, e: Bytes<exact=32>, f: Bytes<exact=32>, t: Bytes<exact=32>, ty: Bytes<exact=32>) -> fx.EdgeWrite {\n  return { warpId: w, edgeId: e, fromId: f, toId: t, edgeType: ty };\n}\nintent link(",
        );
        replace(
            &source,
            "{ warpId: input.read.warpId, edgeId: input.edgeId, fromId: input.fromId, toId: target, edgeType: input.read.edgeType }",
            "edgeWrite(input.read.warpId, input.edgeId, input.fromId, target, input.read.edgeType)",
        )
    });
    assert_eq!(profile(&report), (2679, echo_link_declaration()));
}

/// A key component the helper computes from graph data is still refused: `toId` reaches the scan.
#[test]
fn a_key_through_a_helper_over_graph_data_is_refused() {
    let report = lower(|source| {
        let source = replace(
            &source,
            "intent link(",
            "fn edgeWrite(w: Bytes<exact=32>, e: Bytes<exact=32>, f: Bytes<exact=32>, t: Bytes<exact=32>, ty: Bytes<exact=32>) -> fx.EdgeWrite {\n  return { warpId: w, edgeId: t, fromId: f, toId: t, edgeType: ty };\n}\nintent link(",
        );
        replace(
            &source,
            "{ warpId: input.read.warpId, edgeId: input.edgeId, fromId: input.fromId, toId: target, edgeType: input.read.edgeType }",
            "edgeWrite(input.read.warpId, input.edgeId, input.fromId, target, input.read.edgeType)",
        )
    });
    assert_eq!(report.status, TargetLoweringStatus::Unsupported);
    let failure = report
        .failures
        .iter()
        .find(|f| f.detail.contains("input path edgeId does not trace"))
        .unwrap_or_else(|| panic!("{:?}", report.failures));
    assert_eq!(
        (failure.kind, failure.intent.as_deref()),
        (TargetLoweringFailureKind::InvalidBound, Some("link")),
        "{failure:?}"
    );
}

/// A fold over a helper, then a `require`, are priced instead of refused.
///
/// - `step(n)`'s body: `n < 9u64` is the constant 5 + 8 = 13 and a comparison 5 + (8 + 8 + 1) = 22; the
///   selection 5 + 1 = 6; the costlier arm, `0u64`, 13. 54.
/// - `fold(0u64, step, 3u64)`: the initial `0u64` 13, then three rounds of a loop round 5, a call 5 and
///   the body 54: 13 + 3 * 64 = 205.
/// - `require n < 9u64`: the comparison 13 + 22 = 35 and the guard 5 + 1 = 6: 41.
///
/// 2,674 + 205 + 41 = 2,920.
#[test]
fn a_fold_over_a_helper_is_priced_round_by_round() {
    let report = lower(|source| {
        let source = replace(
            &source,
            "intent link(",
            "fn step(n: U64) -> U64 {\n  return if n < 9u64 then n else 0u64;\n}\nintent link(",
        );
        replace(
            &source,
            "  return observed;",
            "  let n: U64 = fold(0u64, step, 3u64);\n  require n < 9u64 else fx.SourceMissing;\n  return observed;",
        )
    });
    assert_eq!(profile(&report), (2920, echo_link_declaration()));
}

/// `link` with `let n: U64 = 7u64;` and a `require` on it whose reason is `fx.<reason>`.
fn with_require_reason(reason: &str) -> TargetLoweringReport {
    lower(|source| {
        let source = replace(
            &source,
            "intent link(",
            "fn step(n: U64) -> U64 {\n  return if n < 9u64 then n else 0u64;\n}\nintent link(",
        );
        replace(
            &source,
            "  return observed;",
            &format!(
                "  let n: U64 = 7u64;\n  require n < 9u64 else fx.{reason};\n  return observed;"
            ),
        )
    })
}

/// A `require`'s reason payload is priced on its failing path (flyingrobots/amblicit#446).
///
/// - `let n: U64 = 7u64`: the constant 5 + 8 = 13.
/// - `require n < 9u64`: the comparison 13 + 22 = 35 and the guard 5 + 1 = 6: 41.
/// - The reason `{ at: n, k: 3u64 }`: `n` is a local (0) and `3u64` a constant (13): 13.
///
/// Without a payload: 2,674 + 13 + 41 = 2,728. With it: 2,728 + 13 = 2,741.
#[test]
fn a_require_reason_payload_is_priced() {
    assert_eq!(
        profile(&with_require_reason("SourceMissing")),
        (2728, echo_link_declaration())
    );
    assert_eq!(
        profile(&with_require_reason("Traced({ at: n, k: 3u64 })")),
        (2741, echo_link_declaration())
    );
}

/// A fold inside a `require`'s reason contributes its rounds at the certified bound: the same 205 as
/// `a_fold_over_a_helper_is_priced_round_by_round`, after the predicate and guard. 2,728 + 205 = 2,933.
#[test]
fn a_fold_in_a_require_reason_is_priced_round_by_round() {
    assert_eq!(
        profile(&with_require_reason(
            "Folded({ at: fold(0u64, step, 3u64) })"
        )),
        (2933, echo_link_declaration())
    );
}

/// `link` with a failing helper `distance` attempted once, its failure mapped
/// as `fx.<reason>`.
fn with_attempt_reason(reason: &str) -> TargetLoweringReport {
    lower(|source| {
        let source = replace(
            &source,
            "intent link(",
            "failure Underflow;\nfn distance(start: U64, end: U64) -> U64 fails Underflow {\n  return if start <= end then end - start else fail Underflow;\n}\nintent link(",
        );
        replace(
            &source,
            "  return observed;",
            &format!("  let span: U64 = distance(1u64, 3u64) else fx.{reason};\n  require span < 9u64 else fx.SourceMissing;\n  return observed;"),
        )
    })
}

/// An attempt's failure payload is priced on its failing path: `{ at: 4u64, k: 5u64 }` adds two
/// constants, 13 + 13 = 26, to the same program without a payload.
#[test]
fn an_attempt_failure_payload_is_priced() {
    let (bare, keys) = profile(&with_attempt_reason("SourceMissing"));
    assert_eq!(keys, echo_link_declaration());
    assert_eq!(
        profile(&with_attempt_reason("Traced({ at: 4u64, k: 5u64 })")),
        (bare + 26, echo_link_declaration())
    );
}

/// `link` with a helper `pick` that projects `.nodeId` from `if flag then q else <alt>`, called once.
/// When `alt` is `fail Stop`, the helper declares `Stop` and the call maps it to `fx.SourceMissing`.
fn with_projected_branch(alt: &str) -> TargetLoweringReport {
    let fails = alt.starts_with("fail");
    let (declared, signature, handled) = if fails {
        ("failure Stop;\n", " fails Stop", " else fx.SourceMissing")
    } else {
        ("", "", "")
    };
    lower(|source| {
        let source = replace(
            &source,
            "intent link(",
            &format!("{declared}fn pick(flag: Bool, q: fx.EdgeQuery) -> Bytes<exact=32>{signature} {{\n  return (if flag then q else {alt}).nodeId;\n}}\nintent link("),
        );
        replace(
            &source,
            "  return observed;",
            &format!("  let picked: Bytes<exact=32> = pick(true, input.read){handled};\n  return observed;"),
        )
    })
}

/// The reference oracle's `ambyte-tariff/3` charge for `pick(flag, q)` alone, under the effect profile:
/// the call, the selection, the taken arm (`q`, or `fail Stop`), then `.nodeId` when the arm returns.
/// Every one of the eight schedules must observe the same charge.
fn oracle_pick_charge(flag: bool) -> u64 {
    use ambyte_oracle::harness::{MemoryBasis, MemoryIntrinsics};
    use ambyte_oracle::ir::{Function, Op, Program, Region, Site, Step, Value};
    use ambyte_oracle::observation::Outcome;
    use ambyte_oracle::ports::BasisId;
    use ambyte_oracle::schedule::Standard;
    use ambyte_oracle::{AdmittedContext, Invocation};
    use std::collections::{BTreeMap, BTreeSet};
    use std::rc::Rc;

    let step = |site, name: &str, op| Step {
        site: Site(site),
        name: name.to_owned(),
        op,
    };
    let region = |steps, result: Option<&str>| Region {
        steps,
        result: result.map(str::to_owned),
    };
    let pick = Rc::new(Function {
        params: vec!["flag".into(), "q".into()],
        body: region(
            vec![
                step(
                    2,
                    "selected",
                    Op::If(
                        "flag".into(),
                        region(Vec::new(), Some("q")),
                        region(vec![step(3, "stop", Op::Fail("Stop".into()))], Some("stop")),
                    ),
                ),
                step(4, "nodeId", Op::Project("selected".into(), "nodeId".into())),
            ],
            Some("nodeId"),
        ),
    });
    let plan = Program {
        name: "pick".into(),
        params: vec!["flag".into(), "q".into()],
        body: region(
            vec![step(
                1,
                "picked",
                Op::Call(pick, vec!["flag".into(), "q".into()]),
            )],
            Some("picked"),
        ),
    };
    let bytes = |b: u8| Value::Bytes(vec![b; 32]);
    let query = Value::Record(BTreeMap::from([
        ("edgeType".to_owned(), bytes(1)),
        ("nodeId".to_owned(), bytes(2)),
        ("warpId".to_owned(), bytes(3)),
    ]));
    let invocation = Invocation {
        args: BTreeMap::from([
            ("flag".to_owned(), Value::Bool(flag)),
            ("q".to_owned(), query),
        ]),
        basis: BasisId(0),
    };
    let versions = ambyte_oracle::profile::Profile::Effects
        .versions()
        .into_iter()
        .map(|(key, version)| (key.to_owned(), version.to_owned()))
        .collect();
    // Only the oracle's run-time charge is compared, so the context carries no static bound of its own:
    // the oracle's static bound has the same join as the compiler had before this fix and refuses
    // `selected.nodeId` (ambyte-lang/ambyte#490).
    let ctx = AdmittedContext::with_bound_unchecked(
        BTreeSet::new(),
        versions,
        ambyte_oracle::tariff::Tariff::ambyte_v3(),
        u64::MAX,
    );
    let basis = MemoryBasis::new(BasisId(0), BTreeMap::new());
    let mut runs = Standard::eight().into_iter().map(|(_, mut schedule)| {
        ambyte_oracle::evaluate(
            &plan,
            &invocation,
            &ctx,
            &basis,
            &MemoryIntrinsics,
            &mut schedule,
        )
    });
    let first = runs.next().expect("a schedule");
    assert!(runs.all(|run| run == first), "schedules disagree");
    // The record arm returns `q.nodeId`; the other arm ends the run with `Stop`.
    match first.outcome() {
        Outcome::Value(value) => assert!(flag && *value == bytes(2), "{value:?}"),
        Outcome::Failures(failures) => assert!(!flag && failures.len() == 1, "{failures:?}"),
        Outcome::Violation(violation) => panic!("{violation:?}"),
    }
    first.charge()
}

/// A terminal `fail` arm never returns a value, so joining it with a bounded record keeps the record's
/// shape and the projection `.nodeId` stays bounded (ambyte-lang/ambyte#472). Before, the join
/// flattened the record to a leaf and lowering refused `.nodeId` as unsized.
///
/// The bound must cover the reference oracle's charge on both arms. What `pick` adds to the bound is
/// the bound with it less the bound of `link` alone; that increment is at least the oracle's charge for
/// `pick` with `flag` true (the record arm, then the projection) and with `flag` false (`fail Stop`).
///
/// The oracle's charges, by Table 2 of the decision:
/// - `flag` true: the call 5 + 0 = 5, the selection 5 + 1 = 6, the arm `q` a local (0), and `.nodeId`
///   touching the record and the field, 5 + 96 + 32 = 133: 144.
/// - `flag` false: the call 5, the selection 6, and `fail Stop`, 5 + 0 = 5: 16.
#[test]
fn a_terminal_failure_arm_keeps_the_record_shape() {
    let (base, keys) = profile(&lower(|source| source));
    assert_eq!(keys, echo_link_declaration());
    let (failing, keys) = profile(&with_projected_branch("fail Stop"));
    assert_eq!(keys, echo_link_declaration());
    let added = failing - base;
    for flag in [true, false] {
        let charge = oracle_pick_charge(flag);
        assert_eq!(charge, if flag { 144 } else { 16 });
        assert!(
            added >= charge,
            "flag {flag}: bound adds {added}, oracle charges {charge}"
        );
    }
}
