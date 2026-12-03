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
    author_lawpack, decode_lawpack_adapter, decode_lawpack_bundle, LawpackArtifactKind,
    LawpackAuthoringDefinition,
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

fn refused(edit: impl FnOnce(&mut serde_json::Value)) -> String {
    let definition = definition(edit);
    format!(
        "{:?}",
        author_lawpack(&definition, &[]).expect_err("refused")
    )
}

#[test]
fn a_read_effect_cannot_declare_a_write_key() {
    let why = refused(|effects| {
        effects["consumer.links@1.outgoing"]["keyTemplates"][0]["mode"] = "write".into();
    });
    assert!(why.contains("read effect"), "{why}");
}

#[test]
fn malformed_templates_are_refused() {
    let unknown_class = refused(|effects| {
        effects["consumer.links@1.outgoing"]["keyTemplates"][0]["class"] = "slot".into();
    });
    assert!(unknown_class.contains("class"), "{unknown_class}");
    let sub_on_node = refused(|effects| {
        effects["consumer.links@1.outgoing"]["keyTemplates"][0]["sub"] =
            serde_json::json!({"input": ["edgeType"]});
    });
    assert!(sub_on_node.contains("sub"), "{sub_on_node}");
    let duplicate = refused(|effects| {
        let templates = effects["consumer.links@1.outgoing"]["keyTemplates"]
            .as_array_mut()
            .unwrap();
        templates.push(templates[0].clone());
    });
    assert!(duplicate.contains("duplicate"), "{duplicate}");
    // C019: an attachment `sub` is a constant plane, never an input path.
    let input_plane = refused(|effects| {
        effects["consumer.links@1.outgoing"]["keyTemplates"][0]["class"] = "nodeAttachment".into();
        effects["consumer.links@1.outgoing"]["keyTemplates"][0]["sub"] =
            serde_json::json!({"input": ["edgeType"]});
    });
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
