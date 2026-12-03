//! This module owns the source of the typed-read Target IR golden: the
//! retained `node-atom-read` program, compiled from its authored source and
//! lawpack (`fixtures/lang/bounded-read/`) through the public lawpack path,
//! as an application build does under `echo.dpo@1`. Unlike the
//! configuration-free goldens, it supplies the kind its lawpack's own
//! lowering configuration establishes (Echo ruling C012, rule 3).

use amblicit_syntax::{
    CoreModule,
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
    Ok(typed_read_compilation(source, lawpack_build)?.target_ir)
}

/// Everything one compilation of a typed-read program produces: the artifacts
/// Echo's lowerer takes in its request, and the Target IR.
struct TypedReadCompilation {
    core: CoreModule,
    target_ir: TargetIrArtifact,
    result_projection: Vec<u8>,
    adapter: Vec<u8>,
    exports: Vec<u8>,
    lawpack: Vec<u8>,
    configuration: Vec<u8>,
}

fn typed_read_compilation(
    source: &str,
    lawpack_build: &str,
) -> Result<TypedReadCompilation, String> {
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
    let target_ir = report.artifact.ok_or_else(|| {
        format!(
            "lower the bounded-read source failed: {:?}",
            report.failures
        )
    })?;
    let mut projections = report.result_projections.values();
    let (Some(projection), None) = (projections.next(), projections.next()) else {
        return Err("the bounded-read source has no single result projection".to_owned());
    };
    Ok(TypedReadCompilation {
        result_projection: projection.canonical_bytes().to_vec(),
        adapter: artifact(LawpackArtifactKind::Adapter)?.bytes().to_vec(),
        exports: artifact(LawpackArtifactKind::Exports)?.bytes().to_vec(),
        lawpack: artifact(LawpackArtifactKind::Manifest)?.bytes().to_vec(),
        configuration: configuration.bytes().to_vec(),
        core,
        target_ir,
    })
}

/// Where the two-read lowering inputs are kept, one lowercase-hexadecimal
/// file per artifact (one trailing newline), named as Echo's lowerer fixtures
/// name them.
const TWO_READS_CAPTURE_DIR: &str = "fixtures/lowering/bounded-two-reads";

/// The compiler-produced inputs of Echo's lowerer for the two-read program,
/// as `(file stem, canonical bytes)`. Nothing is written by hand: the source
/// artifact is the canonical byte string of the authored source, and every
/// other artifact is the compiler's own output.
fn bounded_two_reads_capture() -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    use amblicit_syntax::{encode_core_module, encode_target_ir_artifact};
    let compiled = typed_read_compilation(TWO_READS_SOURCE, TWO_READS_LAWPACK_BUILD)?;
    let source = amblicit_syntax::encode_canonical_cbor(&amblicit_syntax::CanonicalValue::Bytes(
        TWO_READS_SOURCE.as_bytes().to_vec(),
    ))
    .map_err(|error| format!("encode the two-read source artifact: {error}"))?;
    let core = encode_core_module(&compiled.core)
        .map_err(|error| format!("encode the two-read Core: {error}"))?;
    let target_ir = encode_target_ir_artifact(&compiled.target_ir)
        .map_err(|error| format!("encode the two-read Target IR: {error}"))?;
    Ok(vec![
        ("01-lawpack-adapter", compiled.adapter),
        ("02-lawpack-exports", compiled.exports),
        ("03-lawpack", compiled.lawpack),
        ("04-source", source),
        ("05-target-configuration", compiled.configuration),
        ("06-target-ir", target_ir),
        ("07-result-projection", compiled.result_projection),
        ("core", core),
    ])
}

/// `cargo xtask lowering-capture-goldens [--check|--write]`.
pub(crate) fn bounded_two_reads_capture_goldens(
    root: &std::path::Path,
    write: bool,
) -> Result<(), String> {
    for (stem, bytes) in bounded_two_reads_capture()? {
        let relative = format!("{TWO_READS_CAPTURE_DIR}/{stem}.hex");
        let mut text = bytes.iter().fold(String::new(), |mut text, byte| {
            use std::fmt::Write as _;
            let _ = write!(text, "{byte:02x}");
            text
        });
        text.push('\n');
        if write {
            crate::goldens::write_golden_file(&root.join(&relative), text.as_bytes())?;
        } else {
            crate::goldens::check_golden_file_with_command(
                root,
                &relative,
                text.as_bytes(),
                "cargo xtask lowering-capture-goldens --write",
            )?;
        }
    }
    Ok(())
}
