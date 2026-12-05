//! A lawpack adapter maps each graph effect to Echo C019 key templates over the effect's input paths
//! (`docs/design/ambyte-tariff-3-decision.md`, rule 4; flyingrobots/amblicit#427).
//!
//! Oracle: the templates written in `fixtures/lang/effect-link/edict.lawpack.json`, which C019 rule 6
//! states for `link` (Echo `keys_tests.rs::link_declaration`), and C019 rule 2's shape rules.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code fails loudly"
)]

use amblicit_syntax::effect_keys::{
    EffectKeyClass, EffectKeyComponent, EffectKeyMode, EffectKeyTemplate,
};
use amblicit_syntax::{
    author_lawpack, decode_lawpack_adapter, decode_lawpack_bundle, LawpackAdapterFailureKind,
    LawpackArtifactKind, LawpackAuthoringDefinition, LawpackAuthoringFailureCause,
    LawpackAuthoringFailureKind,
};

const LAWPACK: &str = include_str!("../../../fixtures/lang/effect-link/edict.lawpack.json");

fn definition(edit: impl FnOnce(&mut serde_json::Value)) -> LawpackAuthoringDefinition {
    let mut build: serde_json::Value = serde_json::from_str(LAWPACK).unwrap();
    edit(&mut build["lawpack"]["targetAdapters"][0]["effectImplementations"]);
    serde_json::from_value(build["lawpack"].clone()).unwrap()
}

fn effects(
    definition: &LawpackAuthoringDefinition,
) -> std::collections::BTreeMap<String, amblicit_syntax::LawpackAdapterEffect> {
    let authored = author_lawpack(definition, &[]).unwrap();
    let artifact = |kind| authored.artifact(kind).unwrap();
    let bundle = decode_lawpack_bundle(
        artifact(LawpackArtifactKind::Manifest).bytes(),
        artifact(LawpackArtifactKind::Exports).bytes(),
    )
    .unwrap();
    decode_lawpack_adapter(
        &bundle,
        "echo.dpo@2",
        artifact(LawpackArtifactKind::Adapter).bytes(),
    )
    .unwrap()
    .effects()
    .clone()
}

fn input(fields: &[&str]) -> EffectKeyComponent {
    EffectKeyComponent::Input(fields.iter().map(|f| (*f).to_owned()).collect())
}

fn key(
    mode: EffectKeyMode,
    class: EffectKeyClass,
    local: Option<&[&str]>,
    sub: Option<&[&str]>,
) -> EffectKeyTemplate {
    EffectKeyTemplate {
        mode,
        warp: input(&["warpId"]),
        class: Some(class),
        local: local.map(input),
        sub: sub.map(input),
    }
}

#[test]
fn the_link_adapter_carries_its_graph_key_templates() {
    let effects = effects(&definition(|_| {}));
    let read = EffectKeyMode::Read;
    assert_eq!(
        effects["consumer.links@1.outgoing"].key_templates,
        Some(vec![
            key(read, EffectKeyClass::Node, Some(&["nodeId"]), None),
            key(read, EffectKeyClass::Node, None, None),
            key(
                read,
                EffectKeyClass::OutgoingRange,
                Some(&["nodeId"]),
                Some(&["edgeType"])
            ),
        ])
    );
    let write = EffectKeyMode::Write;
    assert_eq!(
        effects["consumer.links@1.ensureEdge"].key_templates,
        Some(vec![
            key(write, EffectKeyClass::Edge, Some(&["edgeId"]), None),
            key(
                write,
                EffectKeyClass::OutgoingRange,
                Some(&["fromId"]),
                Some(&["edgeType"])
            ),
        ])
    );
}

#[test]
fn an_adapter_without_templates_still_decodes() {
    let effects = effects(&definition(|effects| {
        for effect in effects.as_object_mut().unwrap().values_mut() {
            effect.as_object_mut().unwrap().remove("keyTemplates");
        }
    }));
    assert!(effects.values().all(|e| e.key_templates.is_none()));
}

/// The structured shape of a refusal: each failure's kind and path, and the adapter validator's
/// kind and path when it is the cause. Diagnostic text is returned separately and only supplements it.
type Shape = Vec<(
    LawpackAuthoringFailureKind,
    String,
    Option<(LawpackAdapterFailureKind, String)>,
)>;

fn refused(edit: impl FnOnce(&mut serde_json::Value)) -> (Shape, String) {
    let definition = definition(edit);
    let failures = author_lawpack(&definition, &[]).expect_err("refused");
    let shape = failures
        .iter()
        .map(|f| {
            let cause = match &f.cause {
                Some(LawpackAuthoringFailureCause::Adapter(a)) => Some((a.kind, a.path.clone())),
                _ => None,
            };
            (f.kind, f.path.clone(), cause)
        })
        .collect();
    (shape, format!("{failures:?}"))
}

const TEMPLATES: &str = "consumer.links@1.outgoing.keyTemplates";

/// The authoring document's own shape check refuses the templates before any adapter is emitted.
fn definition_refusal() -> Shape {
    vec![(
        LawpackAuthoringFailureKind::InvalidDefinition,
        format!("targetAdapters.0.effectImplementations.{TEMPLATES}"),
        None,
    )]
}

/// The emitted adapter fails its owning validator, which names the templates.
fn adapter_refusal(kind: LawpackAdapterFailureKind) -> Shape {
    vec![(
        LawpackAuthoringFailureKind::InvalidAdapter,
        format!("targetAdapters.consumer.links.echo-adapter/v1.adapter.effectImplementations.{TEMPLATES}"),
        Some((kind, format!("adapter.effectImplementations.{TEMPLATES}"))),
    )]
}

#[test]
fn a_read_effect_cannot_declare_a_write_key() {
    let (why_shape, why) = refused(|effects| {
        effects["consumer.links@1.outgoing"]["keyTemplates"][0]["mode"] = "write".into();
    });
    assert_eq!(
        why_shape,
        adapter_refusal(LawpackAdapterFailureKind::InvalidShape),
        "{why}"
    );
    assert!(why.contains("read effect"), "{why}");
}

#[test]
fn malformed_templates_are_refused() {
    let (unknown_class_shape, unknown_class) = refused(|effects| {
        effects["consumer.links@1.outgoing"]["keyTemplates"][0]["class"] = "slot".into();
    });
    assert_eq!(unknown_class_shape, definition_refusal(), "{unknown_class}");
    assert!(unknown_class.contains("class"), "{unknown_class}");
    let (sub_on_node_shape, sub_on_node) = refused(|effects| {
        effects["consumer.links@1.outgoing"]["keyTemplates"][0]["sub"] =
            serde_json::json!({"input": ["edgeType"]});
    });
    assert_eq!(sub_on_node_shape, definition_refusal(), "{sub_on_node}");
    assert!(sub_on_node.contains("sub"), "{sub_on_node}");
    let (duplicate_shape, duplicate) = refused(|effects| {
        let templates = effects["consumer.links@1.outgoing"]["keyTemplates"]
            .as_array_mut()
            .unwrap();
        templates.push(templates[0].clone());
    });
    assert_eq!(duplicate_shape, definition_refusal(), "{duplicate}");
    assert!(duplicate.contains("duplicate"), "{duplicate}");
    // C019: an attachment `sub` is a constant plane, never an input path.
    let (input_plane_shape, input_plane) = refused(|effects| {
        effects["consumer.links@1.outgoing"]["keyTemplates"][0]["class"] = "nodeAttachment".into();
        effects["consumer.links@1.outgoing"]["keyTemplates"][0]["sub"] =
            serde_json::json!({"input": ["edgeType"]});
    });
    assert_eq!(input_plane_shape, definition_refusal(), "{input_plane}");
    assert!(input_plane.contains("plane"), "{input_plane}");
}

#[test]
fn an_attachment_template_names_a_plane() {
    let beta = format!("01{}", "00".repeat(31));
    let effects = effects(&definition(|effects| {
        effects["consumer.links@1.outgoing"]["keyTemplates"][0]["class"] = "nodeAttachment".into();
        effects["consumer.links@1.outgoing"]["keyTemplates"][0]["sub"] =
            serde_json::json!({"const": beta});
    }));
    let mut plane = [0; 32];
    plane[0] = 1;
    assert_eq!(
        effects["consumer.links@1.outgoing"]
            .key_templates
            .as_ref()
            .unwrap()[0]
            .sub,
        Some(EffectKeyComponent::Constant(plane))
    );
}
