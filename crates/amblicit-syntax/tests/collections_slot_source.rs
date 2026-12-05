//! Source slot places and witnessed slot operations through the `ambyte.collections@1`
//! lawpack (ambyte-lang/ambyte#499).
//!
//! The specimens in `fixtures/lang/collections-slot/` compile to Core through the existing
//! lawpack effect machinery: a slot place is a typed record, `get` yields a reading, and
//! `add`, `replace` and `remove` carry the reading that witnesses their place. The
//! operation-level failures belong to `commit`, never to a mutation site. The negative
//! cases are one-line edits of the positive specimen, each refused with a stable kind.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code fails loudly"
)]

use std::fmt::Write as _;

use amblicit_syntax::{
    author_lawpack, compile_to_core, decode_lawpack_adapter, decode_lawpack_bundle, parse_module,
    prepare_lawpack_compilation, CompilerError, CompilerErrorKind, CoreBlock, CoreModule, CoreNode,
    LawpackArtifactKind, LawpackAuthoringDefinition,
};

const LAWPACK: &str =
    include_str!("../../../fixtures/lang/collections-slot/collections.lawpack.json");
const OPERATIONS: &str =
    include_str!("../../../fixtures/lang/collections-slot/SlotOperations.amblicit");
const READ: &str = include_str!("../../../fixtures/lang/collections-slot/ReadSlot.amblicit");
const TARGET: &str = "ambyte.collections-fixture@1";

fn compile(source: &str) -> Result<CoreModule, Vec<CompilerError>> {
    let definition: LawpackAuthoringDefinition = serde_json::from_str(LAWPACK).unwrap();
    let authored = author_lawpack(&definition, &[]).unwrap();
    let artifact = |kind| authored.artifact(kind).unwrap();
    let manifest = artifact(LawpackArtifactKind::Manifest);
    assert!(
        source.contains(&format!("digest \"{}\"", manifest.digest())),
        "the specimen pins the fixture lawpack's digest {}",
        manifest.digest()
    );
    let bundle = decode_lawpack_bundle(
        manifest.bytes(),
        artifact(LawpackArtifactKind::Exports).bytes(),
    )
    .unwrap();
    let adapter = decode_lawpack_adapter(
        &bundle,
        TARGET,
        artifact(LawpackArtifactKind::Adapter).bytes(),
    )
    .unwrap();
    let module = parse_module(source).unwrap();
    let preparation = prepare_lawpack_compilation(&module, &bundle, &adapter).unwrap();
    compile_to_core(&module, preparation.compiler_context())
}

/// The positive operations specimen with `from` replaced by `to`, exactly once.
fn edited(from: &str, to: &str) -> String {
    assert_eq!(OPERATIONS.matches(from).count(), 1, "edit anchor {from:?}");
    OPERATIONS.replacen(from, to, 1)
}

fn refusal_kinds(source: &str) -> Vec<CompilerErrorKind> {
    compile(source)
        .expect_err("the program is refused")
        .into_iter()
        .map(|error| error.kind)
        .collect()
}

fn effects(block: &CoreBlock, out: &mut Vec<(String, Vec<String>)>) {
    for node in &block.nodes {
        match node {
            CoreNode::Effect {
                effect,
                obstruction_map,
                ..
            } => out.push((effect.clone(), obstruction_map.keys().cloned().collect())),
            CoreNode::For { body, .. } => effects(body, out),
            CoreNode::Branch {
                then_block,
                else_block,
                ..
            } => {
                effects(then_block, out);
                effects(else_block, out);
            }
            _ => {}
        }
    }
}

const ADD_ARMS: &str = "      ownerMissing(place) => coll.OwnerUnavailable,\n      alreadyPresent(place) => coll.AlreadyPresent,\n";
const COMMIT: &str = "  let settled: coll.Done = coll.commit({})\n    else {\n      capacity(done) => coll.Capacity,\n      ownerSurvival(done) => coll.OwnerSurvival,\n      duplicateMutation(done) => coll.DuplicateMutation,\n    };\n  return settled;";

#[test]
fn get_add_replace_and_remove_under_one_owner_compile_to_core_effects() {
    let core = compile(OPERATIONS).expect("the operations specimen compiles");
    let mut seen = Vec::new();
    effects(&core.intents["restock"].body, &mut seen);
    let names: Vec<&str> = seen.iter().map(|(effect, _)| effect.as_str()).collect();
    assert_eq!(
        names,
        [
            "coll.get",
            "coll.get",
            "coll.get",
            "coll.add",
            "coll.replace",
            "coll.remove",
            "coll.commit",
        ]
    );
    // The operation-level failures belong to `commit`, and no mutation site can map them.
    let failures = |effect: &str| {
        seen.iter()
            .find(|(name, _)| name == effect)
            .map(|(_, failures)| failures.clone())
            .unwrap()
    };
    assert_eq!(
        failures("coll.commit"),
        ["capacity", "duplicateMutation", "ownerSurvival"]
    );
    assert_eq!(failures("coll.add"), ["alreadyPresent", "ownerMissing"]);
}

#[test]
fn a_slot_reading_keeps_owner_unavailable_and_incomplete_apart_from_absent() {
    let core = compile(READ).expect("the read specimen compiles");
    let mut seen = Vec::new();
    effects(&core.intents["peek"].body, &mut seen);
    // Present and absent are the reading's value; the three obstructions are distinct
    // failures of the read itself, so none of them can be observed as absence.
    assert_eq!(
        seen,
        [(
            "coll.get".to_owned(),
            vec![
                "incomplete".to_owned(),
                "ownerMissing".to_owned(),
                "unavailable".to_owned()
            ]
        )]
    );
}

#[test]
fn two_access_paths_to_one_canonical_place_are_refused() {
    let source = edited(
        COMMIT,
        &format!(
            "  let again: coll.Done = coll.remove({{ place: {{ owner: input.shelf, field: \"items\", key: input.kept }}, seen: keptRead.seen }})\n    else {{\n      ownerMissing(place) => coll.OwnerUnavailable,\n      notFound(place) => coll.NotFound,\n      notEmpty(place) => coll.NotEmpty,\n    }};\n{COMMIT}"
        ),
    );
    assert_eq!(refusal_kinds(&source), [CompilerErrorKind::SlotPlaceAlias]);
}

#[test]
fn a_payload_used_as_a_place_is_refused() {
    let source = edited("coll.get(freshSlot)", "coll.get(input.payload)");
    assert_eq!(refusal_kinds(&source), [CompilerErrorKind::TypeMismatch]);
}

#[test]
fn a_payload_used_as_an_owner_is_refused() {
    let source = edited(
        "{ owner: input.shelf, field: \"items\", key: input.gone }",
        "{ owner: input.payload, field: \"items\", key: input.gone }",
    );
    assert_eq!(refusal_kinds(&source), [CompilerErrorKind::TypeMismatch]);
}

#[test]
fn an_operation_without_its_operation_level_failures_is_refused() {
    let source = edited(COMMIT, "  return removed;");
    assert_eq!(
        refusal_kinds(&source),
        [CompilerErrorKind::UndeclaredOperationFailures]
    );
}

#[test]
fn a_commit_that_omits_an_operation_level_failure_is_refused() {
    let source = edited("      ownerSurvival(done) => coll.OwnerSurvival,\n", "");
    assert_eq!(
        refusal_kinds(&source),
        [CompilerErrorKind::UndeclaredOperationFailures]
    );
}

#[test]
fn an_add_site_cannot_catch_a_candidate_wide_capacity_failure() {
    let source = edited(
        ADD_ARMS,
        &format!("{ADD_ARMS}      capacity(place) => coll.Capacity,\n"),
    );
    assert_eq!(
        refusal_kinds(&source),
        [CompilerErrorKind::MissingContextFact]
    );
}

#[test]
fn a_reading_from_another_basis_used_as_current_is_refused() {
    let source = edited(
        ", payload: Bytes<max=256> };",
        ", payload: Bytes<max=256>, prior: coll.Reading };",
    )
    .replacen("seen: keptRead.seen", "seen: input.prior.seen", 1);
    assert_eq!(
        refusal_kinds(&source),
        [CompilerErrorKind::ForeignSlotReading]
    );
}

#[test]
fn a_reading_of_another_place_does_not_witness_a_mutation() {
    let source = edited("seen: keptRead.seen", "seen: freshRead.seen");
    assert_eq!(
        refusal_kinds(&source),
        [CompilerErrorKind::ForeignSlotReading]
    );
}

#[test]
fn a_copied_description_used_as_authority_is_refused() {
    let source = edited(
        ", payload: Bytes<max=256> };",
        ", payload: Bytes<max=256>, copied: coll.Description };",
    )
    .replacen("seen: goneRead.seen", "seen: input.copied", 1);
    assert_eq!(refusal_kinds(&source), [CompilerErrorKind::TypeMismatch]);
}

#[test]
fn a_place_hidden_behind_a_long_let_chain_is_still_refused() {
    let mut chain = String::from("  let hop0: coll.Place = keptSlot;\n");
    for step in 1..=80 {
        writeln!(chain, "  let hop{step}: coll.Place = hop{};", step - 1).unwrap();
    }
    let source = edited(
        COMMIT,
        &format!(
            "{chain}  let again: coll.Done = coll.remove({{ place: hop80, seen: keptRead.seen }})\n    else {{\n      ownerMissing(place) => coll.OwnerUnavailable,\n      notFound(place) => coll.NotFound,\n      notEmpty(place) => coll.NotEmpty,\n    }};\n{COMMIT}"
        ),
    );
    assert_eq!(refusal_kinds(&source), [CompilerErrorKind::SlotPlaceAlias]);
}
