//! Obstruction payloads in failure-mapping arms, checked against the lawpack's `payloadSchema`
//! (flyingrobots/amblicit#448, for jedit#460's `Decided = Record<check: Bytes<max=24>>`).
//!
//! The programs are `link` (`fixtures/lang/effect-link`) with its lawpack's obstruction schemas
//! replaced: `SourceMissing` carries `Decided`, `EdgeBoundExceeded` carries `Located`,
//! `ScanBoundExceeded` the empty record, and a new `Counted` carries `Record<k:U64>`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code fails loudly"
)]

use std::collections::BTreeMap;

use amblicit_syntax::{
    author_lawpack, compile_to_core, decode_lawpack_adapter, decode_lawpack_bundle,
    lower_to_target_ir, parse_module, prepare_lawpack_compilation, CompilerError,
    CompilerErrorKind, CoreExpr, CoreModule, CoreNode, LawpackArtifactKind,
    LawpackAuthoringDefinition, TargetIrLoweringFacts, TargetLoweringFailureKind,
    TargetLoweringReport, TargetLoweringStatus,
};

const LAWPACK: &str = include_str!("../../../fixtures/lang/effect-link/edict.lawpack.json");
const SOURCE: &str = include_str!("../../../fixtures/lang/effect-link/FollowLink.edict");

const BARE_ARMS: &str = "      sourceMissing(query) => fx.SourceMissing,\n      edgeBound(query) => fx.EdgeBoundExceeded,\n      scanBound(query) => fx.ScanBoundExceeded,\n";

fn definition() -> LawpackAuthoringDefinition {
    let mut build: serde_json::Value = serde_json::from_str(LAWPACK).unwrap();
    let exports = &mut build["lawpack"]["exports"];
    let types = exports["types"].as_array_mut().unwrap();
    for (name, definition) in [
        ("Decided", "Record<check:Bytes<max=24>>"),
        (
            "Located",
            "Record<anchor:Bytes<exact=32>,node:Bytes<exact=32>>",
        ),
        ("Counted", "Record<k:U64>"),
    ] {
        types.push(serde_json::json!({
            "coordinate": format!("consumer.links@1.{name}"),
            "definition": definition,
        }));
    }
    let obstructions = exports["obstructions"].as_array_mut().unwrap();
    for obstruction in obstructions.iter_mut() {
        let schema = match obstruction["coordinate"].as_str().unwrap() {
            "consumer.links@1.SourceMissing" => "Decided",
            "consumer.links@1.EdgeBoundExceeded" => "Located",
            _ => "Written",
        };
        obstruction["payloadSchema"] = format!("consumer.links@1.{schema}").into();
    }
    obstructions.push(serde_json::json!({
        "coordinate": "consumer.links@1.Counted",
        "authorityClass": "resourceFault",
        "payloadSchema": "consumer.links@1.Counted",
    }));
    serde_json::from_value(build["lawpack"].clone()).unwrap()
}

/// Compile `link` after replacing its failure arms with `arms` and inserting `extra` before its
/// `return`.
fn compile(
    arms: &str,
    extra: &str,
) -> Result<(CoreModule, TargetLoweringReport), Vec<CompilerError>> {
    let authored = author_lawpack(&definition(), &[]).unwrap();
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
    let source = format!(
        "{}{}{}",
        &SOURCE[..start],
        manifest.digest(),
        &SOURCE[end..]
    );
    assert_eq!(source.matches(BARE_ARMS).count(), 1);
    let source = source
        .replace(BARE_ARMS, arms)
        .replace("  return observed;", &format!("{extra}  return observed;"));
    let module = parse_module(&source).unwrap();
    let preparation = prepare_lawpack_compilation(&module, &bundle, &adapter).unwrap();
    let core = compile_to_core(&module, preparation.compiler_context())?;
    let report = lower_to_target_ir(&core, preparation.target_ir_facts());
    *FACTS.lock().unwrap() = Some(preparation.target_ir_facts().clone());
    Ok((core, report))
}

/// The lowering facts of the last `compile`, for re-lowering an edited Core.
static FACTS: std::sync::Mutex<Option<TargetIrLoweringFacts>> = std::sync::Mutex::new(None);

fn arms(source_missing: &str, edge_bound: &str, scan_bound: &str) -> String {
    format!(
        "      sourceMissing(query) => {source_missing},\n      edgeBound(query) => {edge_bound},\n      scanBound(query) => {scan_bound},\n"
    )
}

fn paid_arms() -> String {
    arms(
        "fx.SourceMissing({ check: b\"presence\" })",
        "fx.EdgeBoundExceeded({ anchor: input.anchor, node: query.nodeId })",
        "fx.ScanBoundExceeded",
    )
}

fn effect_arm_payloads(core: &CoreModule) -> BTreeMap<String, BTreeMap<String, CoreExpr>> {
    core.intents["link"]
        .body
        .nodes
        .iter()
        .find_map(|node| match node {
            CoreNode::Effect {
                obstruction_map, ..
            } => Some(
                obstruction_map
                    .iter()
                    .map(|(failure, arm)| (failure.clone(), arm.payload.clone()))
                    .collect(),
            ),
            _ => None,
        })
        .expect("the read's effect node")
}

fn rejected(result: Result<(CoreModule, TargetLoweringReport), Vec<CompilerError>>) -> Vec<String> {
    let errors = result.expect_err("the program is rejected");
    assert!(
        errors
            .iter()
            .all(|error| error.kind == CompilerErrorKind::TypeMismatch),
        "{errors:?}"
    );
    errors.into_iter().map(|error| error.message).collect()
}

fn bound(report: &TargetLoweringReport) -> u64 {
    assert_eq!(
        report.status,
        TargetLoweringStatus::Lowered,
        "{:?}",
        report.failures
    );
    let intent = &report.artifact.as_ref().unwrap().intents["link"];
    let bound = intent.effect_bound.as_ref().expect("effectBound");
    assert_eq!(bound.tariff, "ambyte-tariff/3");
    bound.units
}

/// Test plan 1: an arm's record payload compiles to Core, reading the arm binder (`query.nodeId`) and a
/// value bound before the attempt (`input.anchor`), and Target IR carries the same arms.
#[test]
fn a_failure_arm_builds_its_record_payload() {
    let (core, report) = compile(&paid_arms(), "").expect("arm payloads compile");
    let payloads = effect_arm_payloads(&core);
    assert_eq!(
        payloads["sourceMissing"].keys().collect::<Vec<_>>(),
        ["check"]
    );
    assert!(matches!(
        payloads["sourceMissing"]["check"],
        CoreExpr::Const(_)
    ));
    assert_eq!(
        payloads["edgeBound"].keys().collect::<Vec<_>>(),
        ["anchor", "node"]
    );
    let CoreExpr::Field { base, field } = &payloads["edgeBound"]["node"] else {
        panic!("the binder's field: {:?}", payloads["edgeBound"]["node"]);
    };
    assert_eq!(field, "nodeId");
    let CoreExpr::Local { reference } = base.as_ref() else {
        panic!("the arm binder: {base:?}");
    };
    assert_eq!(reference.ty, "consumer.links@1.EdgeQuery");
    assert!(payloads["scanBound"].is_empty());

    assert_eq!(
        report.status,
        TargetLoweringStatus::Lowered,
        "{:?}",
        report.failures
    );
    let step = &report.artifact.unwrap().intents["link"].steps[0];
    let core_arms = match &core.intents["link"].body.nodes[0] {
        CoreNode::Effect {
            obstruction_map, ..
        } => obstruction_map.clone(),
        node => panic!("{node:?}"),
    };
    assert_eq!(
        step.obstruction_arms.values().collect::<Vec<_>>(),
        core_arms.values().collect::<Vec<_>>()
    );
}

/// Test plan 2, at an arm: a payload field whose type differs from the schema is rejected.
#[test]
fn an_arm_payload_must_match_its_schema() {
    let messages = rejected(compile(
        &arms(
            "fx.SourceMissing({ check: 3u64 })",
            "fx.EdgeBoundExceeded({ anchor: input.anchor, node: query.nodeId })",
            "fx.ScanBoundExceeded",
        ),
        "",
    ));
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(
        messages[0].contains("consumer.links@1.Decided"),
        "{messages:?}"
    );
}

/// Test plan 2, at an arm: a missing field and an extra field are both rejected.
#[test]
fn an_arm_payload_must_have_exactly_the_schema_fields() {
    for payload in [
        "fx.EdgeBoundExceeded({ anchor: input.anchor })",
        "fx.EdgeBoundExceeded({ anchor: input.anchor, node: query.nodeId, extra: 1u64 })",
    ] {
        let messages = rejected(compile(
            &arms(
                "fx.SourceMissing({ check: b\"presence\" })",
                payload,
                "fx.ScanBoundExceeded",
            ),
            "",
        ));
        assert_eq!(messages.len(), 1, "{payload}: {messages:?}");
    }
}

/// A bare coordinate still builds the empty record against any schema, as every published lawpack
/// relies on (ruled on #448; refusing it against a non-empty schema is flyingrobots/amblicit#450). Its
/// arm carries no payload, so its canonical encoding keeps the two keys it had.
#[test]
fn a_bare_coordinate_is_still_admitted_against_any_schema() {
    let (core, _) = compile(
        &arms(
            "fx.SourceMissing",
            "fx.EdgeBoundExceeded({ anchor: input.anchor, node: query.nodeId })",
            "fx.ScanBoundExceeded",
        ),
        "  require 0u64 < listLen(observed) else fx.SourceMissing;\n",
    )
    .expect_err_free();
    assert!(effect_arm_payloads(&core)["sourceMissing"].is_empty());
}

/// Test plan 2, at a terminal `require`: the payload is checked against the schema.
#[test]
fn a_terminal_require_payload_must_match_its_schema() {
    compile(
        &paid_arms(),
        "  require 0u64 < listLen(observed) else fx.SourceMissing({ check: b\"non-empty\" });\n",
    )
    .expect("a matching terminal payload compiles");
    let messages = rejected(compile(
        &paid_arms(),
        "  require 0u64 < listLen(observed) else fx.SourceMissing({ check: input.anchor });\n",
    ));
    assert_eq!(messages.len(), 1, "{messages:?}");
    let messages = rejected(compile(
        &paid_arms(),
        "  require 0u64 < listLen(observed) else fx.ScanBoundExceeded({ check: b\"x\" });\n",
    ));
    assert_eq!(messages.len(), 1, "{messages:?}");
}

/// The `ambyte-tariff/3` bound adds the costliest arm's payload after the read, as an `attempt` adds
/// its costliest failure arm's payload (flyingrobots/amblicit#446): at most one arm runs. `Counted`'s
/// `k: 3u64` is one constant, 5 + 8 = 13. `{ check: b"presence" }` is one 8-byte constant, also
/// 5 + 8 = 13, so two arms that each cost 13 add 13, not 26.
#[test]
fn the_costliest_arm_payload_is_priced() {
    let (_, bare) = compile(BARE_ARMS_EMPTY_SCHEMAS, "").expect_err_free();
    let bare = bound(&bare);
    let (_, one) = compile(
        &arms(
            "fx.Counted({ k: 3u64 })",
            "fx.ScanBoundExceeded",
            "fx.ScanBoundExceeded",
        ),
        "",
    )
    .expect_err_free();
    assert_eq!(bound(&one), bare + 13);
    let (_, two) = compile(
        &arms(
            "fx.Counted({ k: 3u64 })",
            "fx.Counted({ k: 4u64 })",
            "fx.ScanBoundExceeded",
        ),
        "",
    )
    .expect_err_free();
    assert_eq!(bound(&two), bare + 13);
}

/// Every arm names the empty-record obstruction, so the program is `link` with no payload.
const BARE_ARMS_EMPTY_SCHEMAS: &str = "      sourceMissing(query) => fx.ScanBoundExceeded,\n      edgeBound(query) => fx.ScanBoundExceeded,\n      scanBound(query) => fx.ScanBoundExceeded,\n";

trait ExpectErrFree<T> {
    fn expect_err_free(self) -> T;
}

impl<T> ExpectErrFree<T> for Result<T, Vec<CompilerError>> {
    fn expect_err_free(self) -> T {
        match self {
            Ok(value) => value,
            Err(errors) => panic!("{errors:?}"),
        }
    }
}

/// A repeated payload field is refused at a schema-checked arm and `require`, as it is without a
/// schema (safety review of #449, finding 1).
#[test]
fn a_repeated_payload_field_is_refused_under_a_schema() {
    for (arms, extra) in [
        (
            arms(
                "fx.SourceMissing({ check: b\"a\", check: b\"b\" })",
                "fx.EdgeBoundExceeded({ anchor: input.anchor, node: query.nodeId })",
                "fx.ScanBoundExceeded",
            ),
            String::new(),
        ),
        (
            paid_arms(),
            "  require 0u64 < listLen(observed) else fx.SourceMissing({ check: b\"a\", check: b\"b\" });\n"
                .to_owned(),
        ),
    ] {
        let errors = compile(&arms, &extra).expect_err("a repeated field is refused");
        assert_eq!(
            errors.iter().map(|error| &error.kind).collect::<Vec<_>>(),
            [&CompilerErrorKind::DuplicateObstructionPayloadField],
            "{errors:?}"
        );
    }
}

/// A payload on a lawpack coordinate the lawpack does not export as an obstruction has no schema to
/// check against, so it is refused, at an arm and at a `require` (Baker Street on #449, finding 2).
#[test]
fn a_payload_on_an_unexported_lawpack_obstruction_is_refused() {
    for (arms, extra) in [
        (
            arms(
                "fx.Unexported({ k: 1u64 })",
                "fx.EdgeBoundExceeded({ anchor: input.anchor, node: query.nodeId })",
                "fx.ScanBoundExceeded",
            ),
            String::new(),
        ),
        (
            paid_arms(),
            "  require 0u64 < listLen(observed) else fx.Unexported({ k: 1u64 });\n".to_owned(),
        ),
    ] {
        let errors = compile(&arms, &extra).expect_err("an unchecked payload is refused");
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(
            errors[0].kind,
            CompilerErrorKind::MissingContextFact,
            "{errors:?}"
        );
        assert!(errors[0].message.contains("fx.Unexported"), "{errors:?}");
    }
}

/// A payload that fails for a reason other than its types reports that cause alone, with no schema
/// diagnostic added (Baker Street on #449, finding 4).
#[test]
fn a_payload_with_an_unbound_name_reports_only_that_cause() {
    let errors = compile(
        &arms(
            "fx.SourceMissing({ check: nowhere })",
            "fx.EdgeBoundExceeded({ anchor: input.anchor, node: query.nodeId })",
            "fx.ScanBoundExceeded",
        ),
        "",
    )
    .expect_err("an unbound name is refused");
    errors.first().expect("at least one cause");
    assert!(
        errors
            .iter()
            .all(|error| !error.message.contains("payload schema")),
        "{errors:?}"
    );
}

/// Target lowering independently checks a caller-supplied Core's arm payloads (Codex review of #449):
/// a payload field reading an unknown local, or calling an unauthenticated function, refuses the
/// intent, as the same
/// expression in the effect input would.
#[test]
fn target_lowering_checks_arm_payloads_of_a_supplied_core() {
    // Each forged payload with the intent the failure names and a supplementary detail fragment.
    let fold = (Some("link"), "fold-capable Core work is unestablished");
    for (forged, (intent, detail)) in [
        CoreExpr::Local {
            reference: amblicit_syntax::LocalRef {
                id: "local.99".to_owned(),
                alpha_name: "$local99".to_owned(),
                ty: "Bytes<max=24>".to_owned(),
            },
        },
        CoreExpr::Call {
            callee: "nowhere.forged".to_owned(),
            type_args: Vec::new(),
            args: Vec::new(),
        },
    ]
    .into_iter()
    .zip([fold, fold])
    .chain([
        // An undeclared typed failure, and a subtraction that can underflow (Codex round 2).
        (
            CoreExpr::Fail {
                failure: "undeclared".to_owned(),
            },
            (None, "intents.link.body.nodes[0]"),
        ),
        (
            CoreExpr::Call {
                callee: "core.integer.subtract".to_owned(),
                type_args: vec!["U64".to_owned()],
                args: vec![u64_const("0"), u64_const("1")],
            },
            (Some("link"), "not proven total"),
        ),
    ]) {
        let facts = {
            let (mut core, report) = compile(&paid_arms(), "").expect_err_free();
            assert_eq!(report.status, TargetLoweringStatus::Lowered);
            let CoreNode::Effect {
                obstruction_map, ..
            } = &mut core.intents.get_mut("link").unwrap().body.nodes[0]
            else {
                panic!("the read");
            };
            obstruction_map
                .get_mut("sourceMissing")
                .unwrap()
                .payload
                .insert("check".to_owned(), forged.clone());
            let facts = FACTS.lock().unwrap().clone().unwrap();
            (core, facts)
        };
        let report = lower_to_target_ir(&facts.0, &facts.1);
        let shape: Vec<_> = report
            .failures
            .iter()
            .map(|f| (f.kind, f.intent.as_deref()))
            .collect();
        assert_eq!(
            shape,
            [(TargetLoweringFailureKind::InvalidCoreIdentity, intent)],
            "{forged:?}: {:?}",
            report.failures
        );
        assert!(
            report.failures[0].detail.contains(detail),
            "{:?}",
            report.failures
        );
        assert_ne!(
            report.status,
            TargetLoweringStatus::Lowered,
            "{forged:?} must refuse"
        );
    }
}

fn u64_const(value: &str) -> CoreExpr {
    CoreExpr::Const(amblicit_syntax::CoreValue::Int {
        width: "u64".to_owned(),
        value: value.to_owned(),
    })
}

/// Encoding an ordered Target IR artifact checks each arm payload's references against the execution
/// order, as it checks the arm value (Codex review of #449, round 3).
#[test]
fn an_ordered_artifact_with_an_unbound_arm_payload_does_not_encode() {
    let (_, report) = compile(&paid_arms(), "").expect_err_free();
    let mut artifact = report.artifact.expect("lowered");
    amblicit_syntax::encode_target_ir_artifact(&artifact).expect("the lowered artifact encodes");
    let step = &mut artifact.intents.get_mut("link").unwrap().steps[0];
    let arm = step.obstruction_arms.values_mut().next().unwrap();
    arm.payload.insert(
        "check".to_owned(),
        CoreExpr::Local {
            reference: amblicit_syntax::LocalRef {
                id: "local.99".to_owned(),
                alpha_name: "$local99".to_owned(),
                ty: "Bytes<max=24>".to_owned(),
            },
        },
    );
    let error = amblicit_syntax::encode_target_ir_artifact(&artifact)
        .expect_err("an unbound arm payload reference is refused");
    assert_eq!(
        error.kind(),
        amblicit_syntax::CanonicalErrorKind::UnsupportedValue,
        "{error}"
    );
}

/// flyingrobots/amblicit#452: the Core and Target IR that `link` with paid arms encodes to, kept as
/// goldens so the contract pack tests can validate a real arm payload against the published CDDL.
#[test]
fn paid_arms_encode_to_the_reviewed_goldens() {
    let (core, report) = compile(&paid_arms(), "").expect("arm payloads compile");
    let artifact = report.artifact.expect("lowered");
    let core_bytes = amblicit_syntax::encode_core_module(&core).expect("the Core encodes");
    let target_bytes =
        amblicit_syntax::encode_target_ir_artifact(&artifact).expect("the Target IR encodes");
    assert_eq!(
        core_bytes,
        include_bytes!("../../../fixtures/lang/effect-link-arm-payload/link.core.cbor").as_slice()
    );
    assert_eq!(
        target_bytes,
        include_bytes!("../../../fixtures/lang/effect-link-arm-payload/link.target-ir.cbor")
            .as_slice()
    );
}
