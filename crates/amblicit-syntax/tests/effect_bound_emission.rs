//! The compiler emits `effectBound` and `effectKeys` on an effect intent whose effects have adapter key
//! templates (Echo ruling C022; the `ambyte-tariff/3` decision; flyingrobots/amblicit#428).
//!
//! Oracles, independent of the code under test:
//! - `U` for `link` is 2,674, summed by hand from Tables 1 and 2 of the decision (one event per Core node;
//!   see the sum below). The Ambyte oracle's `link` plan (`ambyte-oracle` `tests/tariff3_link.rs`) is
//!   bounded at the same 2,674 by its own calculation.
//! - The key declaration equals Echo's hand-written `link_declaration()` (Echo
//!   `crates/warp-core/src/edict_effects/keys_tests.rs` at `25d2c6d1`), rebuilt here as canonical CBOR
//!   from raw values.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code fails loudly"
)]

use amblicit_syntax::canonical::{encode_canonical_cbor, CanonicalValue as V};
use amblicit_syntax::{
    author_lawpack, compile_to_core, decode_lawpack_adapter, decode_lawpack_bundle,
    encode_target_ir_artifact, lower_to_target_ir, parse_module, prepare_lawpack_compilation,
    LawpackArtifactKind, LawpackAuthoringDefinition, TargetLoweringFailureKind,
    TargetLoweringReport, TargetLoweringStatus,
};

const LAWPACK: &str = include_str!("../../../fixtures/lang/effect-link/edict.lawpack.json");
const SOURCE: &str = include_str!("../../../fixtures/lang/effect-link/FollowLink.edict");

fn lower(edit: impl FnOnce(&mut serde_json::Value)) -> TargetLoweringReport {
    let mut build: serde_json::Value = serde_json::from_str(LAWPACK).unwrap();
    edit(&mut build["lawpack"]["targetAdapters"][0]["effectImplementations"]);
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
    // The fixture pins the digest of Echo's lawpack; this one carries key templates, so re-pin it.
    let start = SOURCE.find("digest \"").unwrap() + "digest \"".len();
    let end = start + SOURCE[start..].find('"').unwrap();
    let source = format!(
        "{}{}{}",
        &SOURCE[..start],
        manifest.digest(),
        &SOURCE[end..]
    );
    let module = parse_module(&source).unwrap();
    let preparation = prepare_lawpack_compilation(&module, &bundle, &adapter).unwrap();
    let core = compile_to_core(&module, preparation.compiler_context()).unwrap();
    lower_to_target_ir(&core, preparation.target_ir_facts())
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

/// Echo's `link_declaration()`.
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

/// `U` for `link`, one event per Core node, `5 + t` each:
/// - `fx.outgoing(input.read)`: projection `input.read` 5 + 192 + 96 = 293; the scan reads at most its
///   output type, 4 edges of 64 bytes: 5 + 256 = 261.
/// - `target`: `0u64` 13, `listLen` 5 + 8 = 13, `<` 5 + 8 + 8 + 1 = 22, selection 5 + 1 = 6, then the
///   costlier arm: `input.read.nodeId` 293 + (5 + 96 + 32 = 133) = 426 (the other arm: 13 + listAt 5 + 8
///   + 64 = 77 + `.toId` 5 + 64 + 32 = 101, 191). 480.
/// - `write`: `input.edgeId` 5 + 192 + 32 = 229, `input.read.edgeType` 426, `input.fromId` 229,
///   `target` 0, `input.read.warpId` 426, the record 5 + 160 = 165: 1,475.
/// - `fx.ensureEdge(write)` writes its whole value: 5 + 160 = 165.
/// - `return observed`: 0. Total 554 + 480 + 1,475 + 165 = 2,674.
#[test]
fn link_carries_its_bound_and_echo_s_declaration() {
    let report = lower(|_| {});
    assert_eq!(
        report.status,
        TargetLoweringStatus::Lowered,
        "{:?}",
        report.failures
    );
    let artifact = report.artifact.unwrap();
    let intent = &artifact.intents["link"];
    let bound = intent.effect_bound.as_ref().expect("effectBound");
    assert_eq!(
        (bound.tariff.as_str(), bound.units),
        ("ambyte-tariff/3", 2674)
    );
    assert_eq!(
        intent.effect_keys.as_deref(),
        Some(echo_link_declaration().as_slice())
    );
    assert_eq!(intent.semantic_bound, None, "C015 P11: never semanticBound");
    // The canonical Target IR carries both fields under the agreed names.
    let bytes = encode_target_ir_artifact(&artifact).unwrap();
    let find = |needle: &[u8]| bytes.windows(needle.len()).any(|w| w == needle);
    assert!(find(b"effectBound") && find(b"effectKeys") && find(b"constant"));
}

#[test]
fn an_intent_without_key_templates_carries_neither_field() {
    let report = lower(|effects| {
        for effect in effects.as_object_mut().unwrap().values_mut() {
            effect.as_object_mut().unwrap().remove("keyTemplates");
        }
    });
    let artifact = report.artifact.expect("lowers as before");
    let intent = &artifact.intents["link"];
    assert_eq!((&intent.effect_bound, &intent.effect_keys), (&None, &None));
}

#[test]
fn templates_on_only_some_effects_are_refused() {
    let report = lower(|effects| {
        effects["consumer.links@1.ensureEdge"]
            .as_object_mut()
            .unwrap()
            .remove("keyTemplates");
    });
    assert_eq!(report.status, TargetLoweringStatus::Unsupported);
    let failure = report
        .failures
        .iter()
        .find(|f| f.detail.contains("no key templates"))
        .unwrap_or_else(|| panic!("{:?}", report.failures));
    assert_eq!(
        (failure.kind, failure.intent.as_deref()),
        (TargetLoweringFailureKind::InvalidBound, Some("link")),
        "{failure:?}"
    );
}

/// `toId` comes from the edge the scan read, so a key over it cannot be selected from the input (C019
/// rule 3): the build is refused, never emitted with a wrong key.
#[test]
fn a_key_over_a_graph_derived_value_is_refused() {
    let report = lower(|effects| {
        effects["consumer.links@1.ensureEdge"]["keyTemplates"][0]["local"] =
            serde_json::json!({"input": ["toId"]});
    });
    assert_eq!(report.status, TargetLoweringStatus::Unsupported);
    let failure = report
        .failures
        .iter()
        .find(|f| f.detail.contains("does not trace to the invocation input"))
        .unwrap_or_else(|| panic!("{:?}", report.failures));
    assert_eq!(
        (failure.kind, failure.intent.as_deref()),
        (TargetLoweringFailureKind::InvalidBound, Some("link")),
        "{failure:?}"
    );
}
