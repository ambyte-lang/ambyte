//! This module owns the source of the typed-read Target IR golden: the
//! retained `node-atom-read` program, compiled from its authored source and
//! lawpack (`fixtures/lang/bounded-read/`) through the public lawpack path,
//! as an application build does under `echo.dpo@1`. Unlike the
//! configuration-free goldens, it supplies the kind its lawpack's own
//! lowering configuration establishes (Echo ruling C012, rule 3).

use amblicit_syntax::{
    author_lawpack, classify_lowering_configuration, compile_to_core, decode_lawpack_adapter,
    decode_lawpack_bundle, lower_to_target_ir_for_program_kind, parse_module,
    prepare_lawpack_compilation, LawpackArtifactKind, LawpackAuthoringDefinition, TargetIrArtifact,
    ECHO_DPO_TARGET_PROFILE,
};

const SOURCE: &str = include_str!("../../fixtures/lang/bounded-read/ReplaceRange.amblicit");
const LAWPACK_BUILD: &str = include_str!("../../fixtures/lang/bounded-read/edict.lawpack.json");
const TWO_READS_SOURCE: &str =
    include_str!("../../fixtures/lang/bounded-two-reads/ReplaceTwoRanges.amblicit");
const TWO_READS_LAWPACK_BUILD: &str =
    include_str!("../../fixtures/lang/bounded-two-reads/edict.lawpack.json");

/// Compile the retained typed-read program and lower it to Target IR.
pub(crate) fn bounded_read_target_ir() -> Result<TargetIrArtifact, String> {
    typed_read_target_ir(SOURCE, LAWPACK_BUILD)
}

/// Compile the retained two-read program and lower it to Target IR.
pub(crate) fn bounded_two_reads_target_ir() -> Result<TargetIrArtifact, String> {
    typed_read_target_ir(TWO_READS_SOURCE, TWO_READS_LAWPACK_BUILD)
}

fn typed_read_target_ir(source: &str, lawpack_build: &str) -> Result<TargetIrArtifact, String> {
    let build: serde_json::Value = serde_json::from_str(lawpack_build)
        .map_err(|error| format!("parse the bounded-read lawpack build: {error}"))?;
    let definition: LawpackAuthoringDefinition =
        serde_json::from_value(build["lawpack"].clone())
            .map_err(|error| format!("read the bounded-read lawpack definition: {error}"))?;
    let authored = author_lawpack(&definition, &[])
        .map_err(|error| format!("author the bounded-read lawpack: {error:?}"))?;
    let artifact = |kind| {
        authored
            .artifact(kind)
            .ok_or_else(|| format!("the authored lawpack has no {kind:?} artifact"))
    };
    let bundle = decode_lawpack_bundle(
        artifact(LawpackArtifactKind::Manifest)?.bytes(),
        artifact(LawpackArtifactKind::Exports)?.bytes(),
    )
    .map_err(|error| format!("decode the bounded-read lawpack: {error:?}"))?;
    let adapter = decode_lawpack_adapter(
        &bundle,
        ECHO_DPO_TARGET_PROFILE,
        artifact(LawpackArtifactKind::Adapter)?.bytes(),
    )
    .map_err(|error| format!("decode the bounded-read adapter: {error:?}"))?;
    let module =
        parse_module(source).map_err(|error| format!("parse the bounded-read source: {error}"))?;
    let preparation = prepare_lawpack_compilation(&module, &bundle, &adapter)
        .map_err(|error| format!("prepare the bounded-read compilation: {error:?}"))?;
    let core = compile_to_core(&module, preparation.compiler_context())
        .map_err(|error| format!("compile the bounded-read source: {error:?}"))?;
    let configuration = authored
        .artifacts()
        .iter()
        .find(|artifact| {
            artifact.kind() == LawpackArtifactKind::LocalResource
                && artifact.path() == "echo-operation-configuration.cbor"
        })
        .ok_or("the bounded-read lawpack has no lowering configuration")?;
    let kind = classify_lowering_configuration(ECHO_DPO_TARGET_PROFILE, configuration.bytes())
        .map_err(|error| format!("classify the bounded-read configuration: {error}"))?;
    let report = lower_to_target_ir_for_program_kind(&core, preparation.target_ir_facts(), kind);
    report.artifact.ok_or_else(|| {
        format!(
            "lower the bounded-read source failed: {:?}",
            report.failures
        )
    })
}
