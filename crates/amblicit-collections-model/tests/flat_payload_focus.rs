//! The payload focus description explains the existing flat `ReplaceRange`
//! read without changing it (#292).
//!
//! Boundary: the public compiler path (`author_lawpack`,
//! `prepare_lawpack_compilation`, `compile_to_core`,
//! `classify_lowering_configuration`, `lower_to_target_ir_for_program_kind`)
//! over the retained source in `fixtures/lang/bounded-read`, copied byte for
//! byte from Echo. The expected Target IR bytes are the existing golden
//! `fixtures/target-ir/canonical/echo-bounded-read.target-ir.cbor`, which
//! predates this change; the expected read is the one the source authors.
//!
//! The correspondence under test (contract section "Payload focus
//! description"): the description's `get` is the lawpack's own read effect at
//! the focus address, and its observation is that read's support. No Core
//! node, Target IR field or read is added for the description.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code fails loudly"
)]

use amblicit_collections_model::{prepare, Limits, Payload, PayloadFocus, Place, World};
use amblicit_syntax::{
    author_lawpack, classify_lowering_configuration, compile_to_core, decode_lawpack_adapter,
    decode_lawpack_bundle, encode_target_ir_artifact, lower_to_target_ir_for_program_kind,
    parse_module, prepare_lawpack_compilation, CoreExpr, CoreModule, CoreNode,
    LawpackArtifactKind, LawpackAuthoringDefinition, TargetLoweringReport, TargetLoweringStatus,
};

const SOURCE: &str = include_str!("../../../fixtures/lang/bounded-read/ReplaceRange.amblicit");
const LAWPACK_BUILD: &str = include_str!("../../../fixtures/lang/bounded-read/edict.lawpack.json");
const GOLDEN: &[u8] =
    include_bytes!("../../../fixtures/target-ir/canonical/echo-bounded-read.target-ir.cbor");
const TARGET: &str = "echo.dpo@1";
/// The lawpack read the flat operation already authors.
const FLAT_READ: &str = "jedit.text@1.readFact";

fn compile() -> (CoreModule, TargetLoweringReport) {
    let build: serde_json::Value = serde_json::from_str(LAWPACK_BUILD).unwrap();
    let definition: LawpackAuthoringDefinition =
        serde_json::from_value(build["lawpack"].clone()).unwrap();
    let authored = author_lawpack(&definition, &[]).unwrap();
    let manifest = authored.artifact(LawpackArtifactKind::Manifest).unwrap();
    let exports = authored.artifact(LawpackArtifactKind::Exports).unwrap();
    let adapter = authored.artifact(LawpackArtifactKind::Adapter).unwrap();
    let bundle = decode_lawpack_bundle(manifest.bytes(), exports.bytes()).unwrap();
    let adapter = decode_lawpack_adapter(&bundle, TARGET, adapter.bytes()).unwrap();
    let module = parse_module(SOURCE).unwrap();
    let preparation = prepare_lawpack_compilation(&module, &bundle, &adapter).unwrap();
    let core = compile_to_core(&module, preparation.compiler_context()).unwrap();
    let configuration = authored
        .artifacts()
        .iter()
        .find(|artifact| {
            artifact.kind() == LawpackArtifactKind::LocalResource
                && artifact.path() == "echo-operation-configuration.cbor"
        })
        .unwrap()
        .bytes();
    let kind = classify_lowering_configuration(TARGET, configuration).unwrap();
    let report = lower_to_target_ir_for_program_kind(&core, preparation.target_ir_facts(), kind);
    (core, report)
}

/// Every effect the intent body performs, as `(effect, input field path)`.
fn observed_reads(core: &CoreModule) -> Vec<(String, Vec<String>)> {
    let intent = core.intents.values().next().expect("one intent");
    intent
        .body
        .nodes
        .iter()
        .filter_map(|node| match node {
            CoreNode::Effect { effect, input, .. } => Some((effect.clone(), field_path(input))),
            _ => None,
        })
        .collect()
}

fn field_path(expr: &CoreExpr) -> Vec<String> {
    match expr {
        CoreExpr::Field { base, field } => {
            let mut path = field_path(base);
            path.push(field.clone());
            path
        }
        CoreExpr::Local { reference } => vec![reference.alpha_name.clone()],
        other => panic!("the read's input is not a field path: {other:?}"),
    }
}

#[test]
fn the_flat_operation_keeps_its_bytes_and_its_one_read() {
    let (core, report) = compile();
    assert_eq!(core.intents.len(), 1);
    assert_eq!(
        observed_reads(&core),
        vec![(FLAT_READ.to_owned(), vec!["input".to_owned(), "address".to_owned()])],
    );
    assert_eq!(report.status, TargetLoweringStatus::Lowered, "{:?}", report.failures);
    let bytes = encode_target_ir_artifact(&report.artifact.unwrap()).unwrap();
    assert_eq!(bytes, GOLDEN, "result, bounds and reads are unchanged");
}

#[test]
fn the_description_explains_the_flat_read_one_to_one() {
    // The flat operation focuses one stored payload (the fact at
    // `input.address`) and only reads it; `require` compares the value read.
    let address = Place::root(0, 0);
    let focus = PayloadFocus::new(address.clone());
    let world = World::new(1, [(address, Payload(1))]).unwrap();
    let candidate = prepare(&world.snapshot(), &[focus.get()], Limits::default()).unwrap();

    let (core, _) = compile();
    let reads = observed_reads(&core);
    // One description `get`, one observation, one authored read: no more.
    assert_eq!(candidate.support().len(), reads.len());
    assert!(candidate.support().contains_key(&focus.observation()));
}
