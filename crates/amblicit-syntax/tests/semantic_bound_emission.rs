//! The compiler writes the typed read's bound `U` into its Target IR intent.
//!
//! Boundary: the compiler's Target IR output, produced from authored source
//! through the public lawpack path (`author_lawpack`, `compile_to_core`), the
//! classification of the lawpack's own digest-bound lowering configuration
//! (`classify_lowering_configuration`) and `lower_to_target_ir_for_program_kind`,
//! the two calls the application build makes after its digest check, and
//! encoded by `encode_target_ir_artifact`. Witnesses W1 to W8 are those of
//! Echo ruling C012, Table 56b. The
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
    author_lawpack, classify_lowering_configuration, compile_to_core, decode_lawpack_adapter,
    decode_lawpack_bundle, encode_canonical_cbor, encode_target_ir_artifact,
    lower_to_target_ir_for_program_kind, parse_module, prepare_lawpack_compilation, CanonicalValue,
    CompilerError, CompilerErrorKind, CompilerStage, LawpackArtifactKind,
    LawpackAuthoringDefinition, LoweringConfigurationError, ProgramKindFact, SemanticBound,
    SemanticBoundTariff, TargetIrArtifact, TargetLoweringFailure, TargetLoweringFailureKind,
    TargetLoweringReport, TargetLoweringStatus, UnsupportedTariff,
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

/// The lowering configuration the lawpack authors, `echo-config`.
fn configuration_mut(definition: &mut LawpackAuthoringDefinition) -> &mut serde_json::Value {
    &mut definition
        .local_resources
        .iter_mut()
        .find(|resource| resource.name == "echo-config")
        .expect("echo-config")
        .value
}

/// Compile under the lawpack's own selected configuration, as the
/// application build does.
fn compile(
    definition: &LawpackAuthoringDefinition,
    source: &str,
    target_profile: &str,
) -> Result<TargetLoweringReport, Vec<CompilerError>> {
    compile_as(definition, source, target_profile, Configuration::Selected)
}

#[derive(Clone, Copy)]
enum Configuration {
    /// Classify the authored, digest-bound `echo-config` bytes.
    Selected,
    /// A path with no configuration.
    Absent,
}

fn compile_as(
    definition: &LawpackAuthoringDefinition,
    source: &str,
    target_profile: &str,
    configuration: Configuration,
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
    let kind = match configuration {
        Configuration::Absent => ProgramKindFact::NoConfiguration,
        Configuration::Selected => {
            let bytes = authored
                .artifacts()
                .iter()
                .find(|artifact| {
                    artifact.kind() == LawpackArtifactKind::LocalResource
                        && artifact.path() == "echo-operation-configuration.cbor"
                })
                .expect("the authored lowering configuration")
                .bytes();
            classify_lowering_configuration(target_profile, bytes).expect("classified")
        }
    };
    Ok(lower_to_target_ir_for_program_kind(
        &core,
        preparation.target_ir_facts(),
        kind,
    ))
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

/// Ruling C015 rule 3: an intent outside the domain carries no
/// `semanticBound`, and the build proceeds. The intent is lowered, its field
/// is absent, and its canonical bytes hold no `semanticBound` key.
fn assert_lowered_without_bound(report: TargetLoweringReport) {
    let artifact = lowered(report);
    assert_eq!(artifact.intents["replaceRange"].semantic_bound, None);
    let bytes = encode_target_ir_artifact(&artifact).expect("canonical Target IR");
    assert_eq!(occurrences(&bytes, b"semanticBound"), 0);
}

#[test]
fn an_unsupported_construct_lowers_without_the_bound() {
    // Ruling C008, D4: the one requirement must be `==`; `!=` is outside the
    // domain and is never priced. Ruling C015 rule 3: emit none for it.
    let source = SOURCE.replace(
        "require actual == input.expected",
        "require actual != input.expected",
    );
    assert_lowered_without_bound(
        compile(&definition(), &source, "echo.dpo@1").expect("compiles to Core"),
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

#[test]
fn the_same_read_under_an_effect_configuration_carries_no_bound() {
    // C012 W2: the kind is the configuration's, not the program's.
    let mut definition = definition();
    configuration_mut(&mut definition)["programKind"] = "edict-effect-program/v1".into();
    let artifact = lowered(compile(&definition, SOURCE, "echo.dpo@1").expect("compiles to Core"));
    assert_eq!(artifact.intents["replaceRange"].semantic_bound, None);
}

#[test]
fn a_build_without_a_configuration_carries_no_bound() {
    // C012 W7: projection without a configuration; this certifies nothing
    // about the kind, and the lowerer refuses such Target IR for a bounded read.
    let report = compile_as(&definition(), SOURCE, "echo.dpo@1", Configuration::Absent)
        .expect("compiles to Core");
    assert_eq!(lowered(report).intents["replaceRange"].semantic_bound, None);
}

/// The retained source with a second read of the same address: two reads,
/// outside the domain by D3.
fn two_read_source() -> String {
    SOURCE.replace(
        "  require actual",
        "  let again: text.FactBytes = text.readFact(input.address)\n    else {\n      missing(address) => text.FactMissing,\n      typeMismatch(address) => text.FactMalformed,\n      notAtom(address) => text.FactMalformed,\n      tooLarge(address) => text.FactMalformed,\n    };\n  require actual",
    )
}

#[test]
fn a_program_outside_the_domain_under_a_bounded_read_configuration_lowers_without_the_bound() {
    // Ruling C015 rule 3 (amending C012 W6): two reads (D3) under a
    // bounded-read configuration without `graphReads` lower with no field.
    assert_lowered_without_bound(
        compile(&definition(), &two_read_source(), "echo.dpo@1").expect("compiles to Core"),
    );
}

/// The retained source with `declarations` before the intent, `statements`
/// before its requirement, and `operand` compared with the expected bytes.
fn with_requirement_operand(declarations: &str, statements: &str, operand: &str) -> String {
    SOURCE
        .replace(
            "intent replaceRange",
            &format!("{declarations}\nintent replaceRange"),
        )
        .replace(
            "  require actual == input.expected",
            &format!("{statements}  require {operand} == input.expected"),
        )
}

/// Compile `source` under the bounded-read configuration with a small read
/// type and ample operational ceilings, so that only the bound decides.
fn compile_small_read(source: &str) -> TargetLoweringReport {
    compile(&with_read_maximum(8), source, "echo.dpo@1").expect("compiles to Core")
}

#[test]
fn a_source_function_call_lowers_without_the_bound() {
    // A source function call as the compared operand is outside D5 (operand
    // forms). Ruling C015 rule 3: emit none.
    assert_lowered_without_bound(compile_small_read(&with_requirement_operand(
        "fn same(bytes: text.FactBytes) -> text.FactBytes { return bytes; }",
        "",
        "same(actual)",
    )));
}

#[test]
fn a_fold_lowers_without_the_bound() {
    // A fold as the compared operand is outside D5. Ruling C015 rule 3:
    // emit none.
    assert_lowered_without_bound(compile_small_read(&with_requirement_operand(
        "fn keep(bytes: text.FactBytes) -> text.FactBytes { return bytes; }",
        "",
        "fold(actual, keep, 1u64)",
    )));
}

#[test]
fn a_list_lowers_without_the_bound() {
    // A list binding lowers to a pure binding, outside D1. Ruling C015
    // rule 3: emit none.
    assert_lowered_without_bound(compile_small_read(&with_requirement_operand(
        "",
        "  let both: List<text.FactBytes, max=1> = [actual];\n",
        "(if 0u64 < listLen(both) then listAt(both, 0u64) else actual)",
    )));
}

/// Ruling C015 rule 3 changes nothing for a program inside the domain: the
/// retained program's canonical Target IR is the committed golden, whose
/// bytes (SHA-256 `7d4508fb…0436`) were checked against this compiler's
/// output at `75f78f51` by `cargo xtask target-ir-goldens` before the change.
#[test]
fn the_in_domain_program_emits_its_golden_bytes_unchanged() {
    let artifact = lowered(compile_retained(&definition()));
    let bytes = encode_target_ir_artifact(&artifact).expect("canonical Target IR");
    assert_eq!(
        bytes,
        include_bytes!("../../../fixtures/target-ir/canonical/echo-bounded-read.target-ir.cbor")
    );
}

/// C012 W8, as the owner decided proposal N2 (flyingrobots/echo#1097): a
/// bounded-read configuration that declares `graphReads` (key presence)
/// carries no bound. The program lowers as it did before the bound was
/// emitted, with no `semanticBound`, and the calculation is not run.
#[test]
fn a_bounded_read_configuration_declaring_graph_reads_carries_no_bound() {
    let mut definition = definition();
    configuration_mut(&mut definition)["graphReads"] = serde_json::json!({});
    let artifact = lowered(compile(&definition, SOURCE, "echo.dpo@1").expect("compiles to Core"));
    assert_eq!(artifact.intents["replaceRange"].semantic_bound, None);
}

/// Output check: a two-read program under a graph-read configuration lowers
/// with no field. It does not detect the calculation running, since a
/// non-graph calculation would also give no field for two reads; the
/// discriminating test is
/// `a_bounded_read_configuration_declaring_graph_reads_carries_no_bound`,
/// whose single read would carry a bound if the calculation ran.
#[test]
fn a_graph_read_configuration_does_not_run_the_calculation() {
    let mut definition = definition();
    configuration_mut(&mut definition)["graphReads"] = serde_json::json!({});
    let artifact =
        lowered(compile(&definition, &two_read_source(), "echo.dpo@1").expect("compiles to Core"));
    assert_eq!(artifact.intents["replaceRange"].semantic_bound, None);
}

fn configuration_bytes(entries: Vec<(&str, CanonicalValue)>) -> Vec<u8> {
    encode_canonical_cbor(&CanonicalValue::Map(
        entries
            .into_iter()
            .map(|(key, value)| (CanonicalValue::Text(key.to_owned()), value))
            .collect(),
    ))
    .expect("canonical configuration")
}

fn text(value: &str) -> CanonicalValue {
    CanonicalValue::Text(value.to_owned())
}

#[test]
fn a_configuration_that_is_not_canonical_cbor_is_not_classified() {
    // C012 W4c: the classifier's own refusal, given non-canonical bytes
    // directly (a non-minimal integer header, `18 01` for 1). In a build such
    // bytes are refused earlier, at the binding check (W4a).
    assert_eq!(
        classify_lowering_configuration("echo.dpo@1", &[0xa1, 0x61, 0x61, 0x18, 0x01]),
        Err(LoweringConfigurationError::NotCanonicalCbor)
    );
}

#[test]
fn an_echo_configuration_without_program_kind_is_not_classified() {
    let bytes = configuration_bytes(vec![(
        "apiVersion",
        text("echo.operation-lowering-configuration/v1"),
    )]);
    assert_eq!(
        classify_lowering_configuration("echo.dpo@1", &bytes),
        Err(LoweringConfigurationError::MissingProgramKind)
    );
}

#[test]
fn an_echo_configuration_whose_program_kind_is_not_text_is_not_classified() {
    let bytes = configuration_bytes(vec![
        (
            "apiVersion",
            text("echo.operation-lowering-configuration/v1"),
        ),
        ("programKind", CanonicalValue::Integer(1)),
    ]);
    assert_eq!(
        classify_lowering_configuration("echo.dpo@1", &bytes),
        Err(LoweringConfigurationError::MissingProgramKind)
    );
}

#[test]
fn a_configuration_without_api_version_is_not_classified() {
    let bytes = configuration_bytes(vec![(
        "programKind",
        text("compiler-produced-bounded-read/v1"),
    )]);
    assert_eq!(
        classify_lowering_configuration("echo.dpo@1", &bytes),
        Err(LoweringConfigurationError::MissingApiVersion)
    );
}

#[test]
fn graph_reads_is_classified_by_key_presence() {
    // C012 rule 1: presence of the key, not its value.
    let bytes = configuration_bytes(vec![
        (
            "apiVersion",
            text("echo.operation-lowering-configuration/v1"),
        ),
        ("programKind", text("compiler-produced-bounded-read/v1")),
        ("graphReads", CanonicalValue::Null),
    ]);
    assert_eq!(
        classify_lowering_configuration("echo.dpo@1", &bytes),
        Ok(ProgramKindFact::BoundedRead {
            declares_graph_reads: true
        })
    );
}

#[test]
fn workspace_request_profiles_without_program_kind_are_another_kind() {
    // These configurations have a text `apiVersion` that is not Echo's
    // lowering-configuration API and no `programKind`; Echo's bounded-read
    // predicate is false for them, and so is the compiler's.
    for bytes in [
        &include_bytes!(
            "../../../fixtures/lawpack/workspace-snapshot/request-profile-configuration.cbor"
        )[..],
        &include_bytes!(
            "../../../fixtures/lawpack/workspace-patch/request-profile-configuration.cbor"
        )[..],
    ] {
        assert_eq!(
            classify_lowering_configuration("echo.dpo@1", bytes),
            Ok(ProgramKindFact::OtherKind)
        );
    }
}

#[test]
fn a_bounded_read_program_kind_under_another_api_version_is_another_kind() {
    // Echo's predicate requires both values; so does the compiler's.
    let bytes = configuration_bytes(vec![
        (
            "apiVersion",
            text("echo.operation-lowering-configuration/v2"),
        ),
        ("programKind", text("compiler-produced-bounded-read/v1")),
    ]);
    assert_eq!(
        classify_lowering_configuration("echo.dpo@1", &bytes),
        Ok(ProgramKindFact::OtherKind)
    );
}

#[test]
fn configurations_outside_echo_dpo_1_are_not_read() {
    // The kind exists only under `echo.dpo@1`; other profiles' bytes are the
    // lowerer's to validate.
    assert_eq!(
        classify_lowering_configuration("echo.dpo@2", &[0xff]),
        Ok(ProgramKindFact::OtherKind)
    );
}

/// The retained lawpack with the read type `Bytes<max=M>` and ample
/// operational ceilings, which are not inputs of `U`.
fn with_read_maximum(max: u64) -> LawpackAuthoringDefinition {
    let mut definition = definition();
    let fact_bytes = definition
        .exports
        .types
        .iter_mut()
        .find(|ty| ty.coordinate == "jedit.text@1.FactBytes")
        .expect("FactBytes");
    fact_bytes.definition = format!("Bytes<max={max}>");
    for budget in definition.target_adapters[0].budgets.values_mut() {
        budget.max_steps = 1 << 40;
        budget.max_allocated_bytes = 1 << 40;
        budget.max_output_bytes = 1 << 40;
    }
    definition
}

/// The retained program under its bounded-read configuration with the read
/// type `Bytes<max=M>`, compiled and lowered.
fn retained_with_read_maximum(max: u64) -> TargetLoweringReport {
    compile(&with_read_maximum(max), SOURCE, "echo.dpo@1").expect("compiles to Core")
}

// Ruling C008, D3: the read is "bound to a `Bytes` type with `max` = `M`",
// and Echo's read decoder limits that type to `Bytes { min: 0, max }` with
// `1 ≤ max ≤ 67,108,864`, a limit D3 inherits. `U` = (5 + M) + 2 + 1.

#[test]
fn a_read_maximum_of_one_emits_its_bound() {
    let artifact = lowered(retained_with_read_maximum(1));
    assert_eq!(
        artifact.intents["replaceRange"].semantic_bound,
        Some(SemanticBound {
            tariff: SemanticBoundTariff::AmbyteTariff2,
            units: 9,
        })
    );
}

#[test]
fn the_largest_read_maximum_in_the_domain_emits_its_bound() {
    let artifact = lowered(retained_with_read_maximum(67_108_864));
    assert_eq!(
        artifact.intents["replaceRange"].semantic_bound,
        Some(SemanticBound {
            tariff: SemanticBoundTariff::AmbyteTariff2,
            units: 67_108_872,
        })
    );
}

// Ruling C015 (2026-11-30): D3's range is a validity condition of the
// program, refused with `InvalidBound` before membership is decided.

/// C015 rule 4 and Table 56e row 19: under a graph-read configuration the
/// compiler runs neither the calculation nor the range check, so a read
/// maximum outside D3's range lowers with no field and its refusal is left to
/// Echo's decoder.
#[test]
fn a_graph_read_configuration_skips_the_range_check() {
    for max in [0, 67_108_865] {
        let mut definition = with_read_maximum(max);
        configuration_mut(&mut definition)["graphReads"] = serde_json::json!({});
        let report = compile(&definition, SOURCE, "echo.dpo@1").expect("compiles to Core");
        assert_eq!(report.failures, Vec::new(), "M = {max}");
        assert_eq!(
            lowered(report).intents["replaceRange"].semantic_bound,
            None,
            "M = {max}"
        );
    }
}

#[test]
fn a_read_maximum_above_the_domain_is_refused() {
    let report = retained_with_read_maximum(67_108_865);
    assert_eq!(
        report.artifact, None,
        "no intent is emitted without its bound"
    );
    assert_eq!(
        report.failures,
        invalid_bound("typed read bound U: UnsupportedConstruct (OneRead)")
    );
}

#[test]
fn a_read_maximum_of_zero_is_refused() {
    let report = retained_with_read_maximum(0);
    assert_eq!(
        report.artifact, None,
        "no intent is emitted without its bound"
    );
    assert_eq!(
        report.failures,
        invalid_bound("typed read bound U: UnsupportedConstruct (OneRead)")
    );
}

/// The four boundaries of D3's range in one place: 0 and 67,108,865 refuse,
/// 1 and 67,108,864 carry `(5 + M) + 2 + 1` units.
#[test]
fn the_read_maximum_range_boundaries() {
    let units = |max| {
        let report = retained_with_read_maximum(max);
        (
            report.failures.len(),
            report
                .artifact
                .and_then(|artifact| artifact.intents["replaceRange"].semantic_bound)
                .map(|bound| bound.units),
        )
    };
    assert_eq!(units(0), (1, None), "M = 0");
    assert_eq!(units(1), (0, Some(9)), "M = 1");
    assert_eq!(units(67_108_864), (0, Some(67_108_872)), "M = 67,108,864");
    assert_eq!(units(67_108_865), (1, None), "M = 67,108,865");
}

/// Ruling C015, rule 3 and Table 56e (Echo `042ff0f4`): "A compiler-produced
/// two-read program whose read maximum is 0 or 67,108,865 is refused by the
/// compiler with `InvalidBound` and no artifact, and is never emitted without
/// a bound, although it is also outside the domain". The range is checked on
/// every read before membership.
#[test]
fn a_two_read_program_with_a_read_maximum_outside_the_range_is_refused() {
    for max in [0, 67_108_865] {
        let report = compile(&with_read_maximum(max), &two_read_source(), "echo.dpo@1")
            .expect("compiles to Core");
        assert_eq!(report.artifact, None, "M = {max}: no artifact");
        assert_eq!(
            report.failures,
            invalid_bound("typed read bound U: UnsupportedConstruct (OneRead)"),
            "M = {max}"
        );
    }
}

/// The same two-read program with in-range maxima is outside the domain and
/// builds without the field (C015 rule 3).
#[test]
fn a_two_read_program_with_in_range_read_maxima_lowers_without_the_bound() {
    for max in [1, 67_108_864] {
        assert_lowered_without_bound(
            compile(&with_read_maximum(max), &two_read_source(), "echo.dpo@1")
                .expect("compiles to Core"),
        );
    }
}

/// The retained lawpack (read type `FactBytes` = `Bytes<max=8>`) with a second
/// node-atom-read effect, `readOther`, returning its own named type
/// `OtherBytes` = `Bytes<max=second_max>`.
fn with_second_read_type(second_max: u64) -> LawpackAuthoringDefinition {
    let mut definition = with_read_maximum(8);
    let mut other = definition
        .exports
        .types
        .iter()
        .find(|ty| ty.coordinate == "jedit.text@1.FactBytes")
        .expect("FactBytes")
        .clone();
    "jedit.text@1.OtherBytes".clone_into(&mut other.coordinate);
    other.definition = format!("Bytes<max={second_max}>");
    definition.exports.types.push(other);
    let mut effect = definition.exports.effects[0].clone();
    "jedit.text@1.readOther".clone_into(&mut effect.coordinate);
    "jedit.text@1.OtherBytes".clone_into(&mut effect.output_type);
    definition.exports.effects.push(effect);
    let adapter = &mut definition.target_adapters[0];
    let implementation = adapter.effect_implementations["jedit.text@1.readFact"].clone();
    adapter
        .effect_implementations
        .insert("jedit.text@1.readOther".to_owned(), implementation);
    for profile in adapter.operation_profiles.values_mut() {
        profile
            .semantic_effects
            .push("jedit.text@1.readOther".to_owned());
    }
    definition
}

/// The retained source, its first read's binding typed `first_type`, with a
/// second read through `readOther`.
fn first_and_other_read_source(first_type: &str) -> String {
    SOURCE
        .replace(
            "let actual: text.FactBytes",
            &format!("let actual: {first_type}"),
        )
        .replace(
            "  require actual",
            "  let again: text.OtherBytes = text.readOther(input.address)\n    else {\n      missing(address) => text.FactMissing,\n      typeMismatch(address) => text.FactMalformed,\n      notAtom(address) => text.FactMalformed,\n      tooLarge(address) => text.FactMalformed,\n    };\n  require actual",
        )
}

/// Ruling C015 rule 3: every read typed through C013 V2's named-type cases
/// is range-checked, not only the first. A valid first read (`FactBytes`,
/// `M` = 8) followed by a second read of its own type with `M` = 0 or
/// 67,108,865 refuses; with 1 or 67,108,864 it lowers with no field.
#[test]
fn the_second_reads_maximum_is_range_checked() {
    let source = first_and_other_read_source("text.FactBytes");
    for max in [0, 67_108_865] {
        let report =
            compile(&with_second_read_type(max), &source, "echo.dpo@1").expect("compiles to Core");
        assert_eq!(report.artifact, None, "second M = {max}: no artifact");
        assert_eq!(
            report.failures,
            invalid_bound("typed read bound U: UnsupportedConstruct (OneRead)"),
            "second M = {max}"
        );
    }
    for max in [1, 67_108_864] {
        assert_lowered_without_bound(
            compile(&with_second_read_type(max), &source, "echo.dpo@1").expect("compiles to Core"),
        );
    }
}

/// A first read whose type C013 V2 does not resolve (an inline structural
/// spelling) has no maximum to check; a following read of a resolvable type
/// with an invalid maximum still refuses.
#[test]
fn an_unresolved_first_read_does_not_hide_an_invalid_second_read() {
    let source = first_and_other_read_source("Bytes<max=8>");
    let report =
        compile(&with_second_read_type(0), &source, "echo.dpo@1").expect("compiles to Core");
    assert_eq!(report.artifact, None);
    assert_eq!(
        report.failures,
        invalid_bound("typed read bound U: UnsupportedConstruct (OneRead)")
    );
}
