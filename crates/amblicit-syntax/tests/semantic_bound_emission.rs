//! The compiler writes the typed read's bound `U` into its Target IR intent.
//!
//! Boundary: the compiler's Target IR output, produced from authored source
//! through the public lawpack path (`author_lawpack`, `compile_to_core`,
//! `lower_to_target_ir`) and encoded by `encode_target_ir_artifact`. The
//! retained program's source and lawpack are copied byte for byte from Echo
//! (`fixtures/lang/bounded-read/README.md`); no Target IR is built by hand.
//!
//! Expected bytes come from Echo's ruling C008 ("The two fields", Table 55 and
//! the 49-byte example under "In the target IR"), written there by hand from
//! the encoding rules; never from a run of this compiler.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code fails loudly"
)]

use amblicit_syntax::{
    author_lawpack, compile_to_core, decode_lawpack_adapter, decode_lawpack_bundle,
    encode_target_ir_artifact, lower_to_target_ir, parse_module, prepare_lawpack_compilation,
    CompilerError, CompilerErrorKind, CompilerStage, LawpackArtifactKind,
    LawpackAuthoringDefinition, SemanticBound, SemanticBoundTariff, TargetIrArtifact,
    TargetLoweringFailure, TargetLoweringFailureKind, TargetLoweringReport, TargetLoweringStatus,
    UnsupportedTariff,
};

const SOURCE: &str = include_str!("../../../fixtures/lang/bounded-read/ReplaceRange.amblicit");
const LAWPACK_BUILD: &str = include_str!("../../../fixtures/lang/bounded-read/edict.lawpack.json");

/// Ruling C008, "In the target IR": the key `semanticBound` and its value, the
/// map `{units: 1048584, tariff: "ambyte-tariff/2"}` in canonical key order.
/// Copied from the ruling's hexadecimal text, line by line.
fn ruling_c008_semantic_bound_entry() -> Vec<u8> {
    let hex = concat!(
        // text(13) "semanticBound"
        "6d",
        "73656d616e746963426f756e64",
        // map(2), text(5) "units", uint32 1,048,584
        "a2",
        "65",
        "756e697473",
        "1a",
        "00100008",
        // text(6) "tariff", text(15) "ambyte-tariff/2"
        "66",
        "746172696666",
        "6f",
        "616d627974652d7461726966662f32",
    );
    (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).expect("hex digit pair"))
        .collect()
}

/// The authored lawpack definition: the `lawpack` member of the copied
/// `edict.lawpack-build/v1` document.
fn definition() -> LawpackAuthoringDefinition {
    let build: serde_json::Value = serde_json::from_str(LAWPACK_BUILD).expect("lawpack build JSON");
    serde_json::from_value(build["lawpack"].clone()).expect("typed authoring definition")
}

/// Compile the retained source under `echo.dpo@1`, as the application build
/// does, and lower it to Target IR.
fn compile_retained(definition: &LawpackAuthoringDefinition) -> TargetLoweringReport {
    compile(definition, SOURCE, "echo.dpo@1").expect("compiles to Core")
}

fn compile(
    definition: &LawpackAuthoringDefinition,
    source: &str,
    target_profile: &str,
) -> Result<TargetLoweringReport, Vec<CompilerError>> {
    let authored = author_lawpack(definition, &[]).expect("author the retained lawpack");
    let manifest = authored.artifact(LawpackArtifactKind::Manifest).unwrap();
    let exports = authored.artifact(LawpackArtifactKind::Exports).unwrap();
    let adapter = authored.artifact(LawpackArtifactKind::Adapter).unwrap();
    let bundle = decode_lawpack_bundle(manifest.bytes(), exports.bytes()).expect("exact bundle");
    let adapter =
        decode_lawpack_adapter(&bundle, target_profile, adapter.bytes()).expect("adapter");
    // The source names the lawpack by its manifest digest; a changed
    // definition authors a different manifest, so the import follows it.
    let source = source.replace(
        "sha256:2ea164293719d2b03231c4904eb75ddcdf55fd29cc31f4fc5a5319d9ae5e60e7",
        manifest.digest(),
    );
    let module = parse_module(&source).expect("the source parses");
    let preparation =
        prepare_lawpack_compilation(&module, &bundle, &adapter).expect("exact closure");
    let core = compile_to_core(&module, preparation.compiler_context())?;
    Ok(lower_to_target_ir(&core, preparation.target_ir_facts()))
}

fn lowered(report: TargetLoweringReport) -> TargetIrArtifact {
    assert_eq!(
        report.status,
        TargetLoweringStatus::Lowered,
        "{:?}",
        report.failures
    );
    report.artifact.expect("lowered Target IR")
}

fn occurrences(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .filter(|window| *window == needle)
        .count()
}

#[test]
fn node_atom_read_emits_semantic_bound() {
    let expected = ruling_c008_semantic_bound_entry();
    assert_eq!(expected.len(), 49, "ruling C008 states a 49-byte entry");

    let artifact = lowered(compile_retained(&definition()));
    let bytes = encode_target_ir_artifact(&artifact).expect("canonical Target IR");

    assert_eq!(
        occurrences(&bytes, &expected),
        1,
        "the replaceRange intent carries ruling C008's complete semanticBound entry \
         (tariff \"ambyte-tariff/2\", units 1,048,584) exactly once"
    );
    // Ruling C008 Table 54: (5 + 1,048,576) + 2 + 1 under ambyte-tariff/2.
    assert_eq!(
        artifact.intents["replaceRange"].semantic_bound,
        Some(SemanticBound {
            tariff: SemanticBoundTariff::AmbyteTariff2,
            units: 1_048_584,
        })
    );
}

/// The one failure a refused bound leaves: `InvalidBound` on the intent, with
/// the calculation's message naming the subreason.
fn invalid_bound(detail: &str) -> Vec<TargetLoweringFailure> {
    vec![TargetLoweringFailure {
        kind: TargetLoweringFailureKind::InvalidBound,
        intent: Some("replaceRange".to_owned()),
        node_index: None,
        detail: detail.to_owned(),
    }]
}

#[test]
fn an_unsupported_construct_refuses_lowering_with_invalid_bound() {
    // Ruling C008, D4: the one requirement must be `==`; `!=` is outside the
    // domain and is never priced.
    let source = SOURCE.replace(
        "require actual == input.expected",
        "require actual != input.expected",
    );
    let report = compile(&definition(), &source, "echo.dpo@1").expect("compiles to Core");
    assert_eq!(report.status, TargetLoweringStatus::Unsupported);
    assert_eq!(
        report.artifact, None,
        "no intent is emitted without its bound"
    );
    assert_eq!(
        report.failures,
        invalid_bound("typed read bound U: UnsupportedConstruct (OneEqualityRequirement)")
    );
}

#[test]
fn a_read_whose_bound_would_overflow_is_refused_before_lowering() {
    // `U` overflows only when M > 2^64 - 9 (5 + M, then + 2, then + 1). Core
    // already refuses such a read, because its return-size bound (M plus the
    // byte string's header) leaves U64, so compilation fails and no intent is
    // emitted. The bound's own `Overflow` is reachable only through the
    // calculator (`tests/semantic_bound.rs`).
    let mut definition = definition();
    let fact_bytes = definition
        .exports
        .types
        .iter_mut()
        .find(|ty| ty.coordinate == "jedit.text@1.FactBytes")
        .expect("FactBytes");
    "Bytes<max=18446744073709551608>".clone_into(&mut fact_bytes.definition);
    let errors = compile(&definition, SOURCE, "echo.dpo@1").expect_err("no Target IR is produced");
    assert_eq!(
        errors
            .iter()
            .map(|error| (error.stage, error.kind))
            .collect::<Vec<_>>(),
        [(CompilerStage::TypeCheck, CompilerErrorKind::InvalidBound)]
    );
}

#[test]
fn an_echo_dpo_2_typed_read_carries_no_semantic_bound() {
    // The same program under `echo.dpo@2`, whose read is
    // `echo.dpo@2.node-atom-read`: ruling C008 refuses the field there.
    let mut definition = definition();
    let adapter = &mut definition.target_adapters[0];
    "echo.dpo@2".clone_into(&mut adapter.accepted_target_profile.id);
    for implementation in adapter.effect_implementations.values_mut() {
        implementation.target_intrinsic = implementation
            .target_intrinsic
            .replace("echo.dpo@1.", "echo.dpo@2.");
    }
    let artifact = lowered(compile(&definition, SOURCE, "echo.dpo@2").expect("compiles to Core"));
    let intent = &artifact.intents["replaceRange"];
    assert_eq!(
        intent.steps[0].target_intrinsic,
        "echo.dpo@2.node-atom-read"
    );
    assert_eq!(intent.semantic_bound, None);
    let bytes = encode_target_ir_artifact(&artifact).expect("canonical Target IR");
    assert_eq!(occurrences(&bytes, b"semanticBound"), 0);
}

#[test]
fn no_target_ir_golden_but_the_typed_read_carries_semantic_bound() {
    // Every `cargo xtask target-ir-goldens` case, each checked there against
    // the compiler's output. The typed read is the positive control that shows
    // the search finds the key when it is present.
    const KEY: &[u8] = b"\x6dsemanticBound";
    let goldens: [(&str, &[u8], usize); 8] = [
        (
            "echo-effectful",
            include_bytes!("../../../fixtures/target-ir/canonical/echo-effectful.target-ir.cbor"),
            0,
        ),
        (
            "gitwarp-append",
            include_bytes!("../../../fixtures/target-ir/canonical/gitwarp-append.target-ir.cbor"),
            0,
        ),
        (
            "workspace-snapshot",
            include_bytes!(
                "../../../fixtures/target-ir/canonical/workspace-snapshot.target-ir.cbor"
            ),
            0,
        ),
        (
            "echo-structured-loop",
            include_bytes!(
                "../../../fixtures/target-ir/canonical/echo-structured-loop.target-ir.cbor"
            ),
            0,
        ),
        (
            "option-spine",
            include_bytes!("../../../fixtures/target-ir/canonical/option-spine.target-ir.cbor"),
            0,
        ),
        (
            "echo-function-precondition",
            include_bytes!(
                "../../../fixtures/target-ir/canonical/echo-function-precondition.target-ir.cbor"
            ),
            0,
        ),
        (
            "echo-dpo-2-structured",
            include_bytes!(
                "../../../fixtures/target-ir/canonical/echo-dpo-2-structured.target-ir.cbor"
            ),
            0,
        ),
        (
            "echo-bounded-read",
            include_bytes!(
                "../../../fixtures/target-ir/canonical/echo-bounded-read.target-ir.cbor"
            ),
            1,
        ),
    ];
    let found = goldens
        .iter()
        .map(|(name, bytes, _)| (*name, occurrences(bytes, KEY)))
        .collect::<Vec<_>>();
    let expected = goldens
        .iter()
        .map(|(name, _, count)| (*name, *count))
        .collect::<Vec<_>>();
    assert_eq!(found, expected);
}

#[test]
fn the_oracle_test_tariff_is_unsupported() {
    // `ambyte-oracle-tariff/1` is the oracle's test tariff, not a pricing the
    // compiler emits (ruling C008, Table 55: only `ambyte-tariff/2`).
    assert_eq!(
        SemanticBoundTariff::from_identifier("ambyte-oracle-tariff/1"),
        Err(UnsupportedTariff {
            identifier: "ambyte-oracle-tariff/1".to_owned(),
        })
    );
}

#[test]
fn the_supported_tariff_reads_back_as_its_identifier() {
    assert_eq!(
        SemanticBoundTariff::from_identifier("ambyte-tariff/2")
            .map(SemanticBoundTariff::identifier),
        Ok("ambyte-tariff/2")
    );
}
