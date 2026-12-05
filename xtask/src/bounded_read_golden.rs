//! This module owns the source of the typed-read Target IR golden: the
//! retained `node-atom-read` program, compiled from its authored source and
//! lawpack (`fixtures/lang/bounded-read/`) through the public lawpack path,
//! as an application build does under `echo.dpo@1`. Unlike the
//! configuration-free goldens, it supplies the kind its lawpack's own
//! lowering configuration establishes (Echo ruling C012, rule 3).

use amblicit_syntax::{
    author_lawpack, classify_lowering_configuration, compile_to_core, decode_lawpack_adapter,
    decode_lawpack_bundle, lower_to_target_ir_for_program_kind, parse_module,
    prepare_lawpack_compilation, CoreModule, LawpackArtifactKind, LawpackAuthoringDefinition,
    TargetIrArtifact, ECHO_DPO_TARGET_PROFILE,
};

const SOURCE: &str = include_str!("../../fixtures/lang/bounded-read/ReplaceRange.amblicit");
const LAWPACK_BUILD: &str = include_str!("../../fixtures/lang/bounded-read/edict.lawpack.json");
const TWO_READS_SOURCE: &str =
    include_str!("../../fixtures/lang/bounded-two-reads/ReplaceTwoRanges.amblicit");
const PAIR_SOURCE: &str =
    include_str!("../../fixtures/lang/bounded-pair-reads/ReplaceRange.amblicit");
const SAME_ATOM_SOURCE: &str =
    include_str!("../../fixtures/lang/bounded-same-atom-reads/ReplaceRange.amblicit");
pub(crate) const TWO_READS_SOURCE_PATH: &str =
    "fixtures/lang/bounded-two-reads/ReplaceTwoRanges.amblicit";
pub(crate) const TWO_READS_LAWPACK_PATH: &str =
    "fixtures/lang/bounded-two-reads/edict.lawpack.json";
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

/// The Core of the retained one-read program.
#[cfg(test)]
pub(crate) fn one_read_core() -> Result<CoreModule, String> {
    Ok(typed_read_compilation(SOURCE, LAWPACK_BUILD)?.core)
}

/// The Core of the two-read program.
#[cfg(test)]
pub(crate) fn two_reads_core() -> Result<CoreModule, String> {
    Ok(typed_read_compilation(TWO_READS_SOURCE, TWO_READS_LAWPACK_BUILD)?.core)
}

/// A program whose lowering inputs are kept as goldens: the directory, the
/// source and its lawpack build, and which artifacts differ from the retained
/// single-read capture's (the rest are byte for byte its own).
struct CaptureCase {
    directory: &'static str,
    source: String,
    lawpack_build: String,
    all_artifacts: bool,
}

/// The two-read program (inside the bound's domain), the same two reads under
/// other names (inside), and two reads of one atom (outside: no bound).
fn capture_cases(root: &std::path::Path) -> Result<[CaptureCase; 3], String> {
    let read = |relative: &str| {
        std::fs::read_to_string(root.join(relative))
            .map_err(|error| format!("read {relative}: {error}"))
    };
    Ok([
        CaptureCase {
            directory: "fixtures/lowering/bounded-two-reads",
            source: read(TWO_READS_SOURCE_PATH)?,
            lawpack_build: read(TWO_READS_LAWPACK_PATH)?,
            all_artifacts: true,
        },
        CaptureCase {
            directory: "fixtures/lowering/bounded-pair-reads",
            source: PAIR_SOURCE.to_owned(),
            lawpack_build: LAWPACK_BUILD.to_owned(),
            all_artifacts: false,
        },
        CaptureCase {
            directory: "fixtures/lowering/bounded-same-atom-reads",
            source: SAME_ATOM_SOURCE.to_owned(),
            lawpack_build: LAWPACK_BUILD.to_owned(),
            all_artifacts: false,
        },
    ])
}

/// The compiler-produced inputs of Echo's lowerer for one program, as
/// `(file stem, canonical bytes)`. Nothing is written by hand: the source
/// artifact is the canonical byte string of the authored source, and every
/// other artifact is the compiler's own output.
fn capture(case: &CaptureCase) -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    use amblicit_syntax::{encode_core_module, encode_target_ir_artifact};
    let compiled = typed_read_compilation(&case.source, &case.lawpack_build)?;
    let source = amblicit_syntax::encode_canonical_cbor(&amblicit_syntax::CanonicalValue::Bytes(
        case.source.as_bytes().to_vec(),
    ))
    .map_err(|error| format!("encode the source artifact: {error}"))?;
    let core =
        encode_core_module(&compiled.core).map_err(|error| format!("encode the Core: {error}"))?;
    let target_ir = encode_target_ir_artifact(&compiled.target_ir)
        .map_err(|error| format!("encode the Target IR: {error}"))?;
    let mut files = vec![
        ("04-source", source),
        ("06-target-ir", target_ir),
        ("07-result-projection", compiled.result_projection),
        ("core", core),
    ];
    if case.all_artifacts {
        files.extend([
            ("01-lawpack-adapter", compiled.adapter),
            ("02-lawpack-exports", compiled.exports),
            ("03-lawpack", compiled.lawpack),
            ("05-target-configuration", compiled.configuration),
        ]);
    }
    Ok(files)
}

/// `cargo xtask lowering-capture-goldens [--check|--write]`.
pub(crate) fn bounded_two_reads_capture_goldens(
    root: &std::path::Path,
    write: bool,
) -> Result<(), String> {
    two_reads_ceilings(root, write)?;
    for case in &capture_cases(root)? {
        for (stem, bytes) in capture(case)? {
            let relative = format!("{}/{stem}.hex", case.directory);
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
    }
    Ok(())
}

/// `source` with the lawpack digest its `use lawpack` pins replaced by the
/// manifest digest of the lawpack `build` authors.
fn repin_source(source: &str, build: &str) -> Result<String, String> {
    use regex::Regex;
    let definition: serde_json::Value = serde_json::from_str(build).map_err(|e| e.to_string())?;
    let definition: LawpackAuthoringDefinition =
        serde_json::from_value(definition["lawpack"].clone()).map_err(|e| e.to_string())?;
    let authored = author_lawpack(&definition, &[])
        .map_err(|e| format!("author the two-read lawpack: {e:?}"))?;
    let manifest = authored
        .artifact(LawpackArtifactKind::Manifest)
        .ok_or("the authored two-read lawpack has no manifest")?;
    let digest = Regex::new("digest\\s+\"sha256:[0-9a-f]{64}\"").map_err(|e| e.to_string())?;
    if digest.find_iter(source).count() != 1 {
        return Err("the two-read source must pin exactly one lawpack digest".to_owned());
    }
    let pinned = format!("digest \"{}\"", manifest.digest());
    Ok(digest.replace(source, pinned.as_str()).into_owned())
}

/// The declared ceilings of the two-read lawpack, from the program itself:
/// each ceiling is the larger of what the lawpack declares and what the
/// program needs (`typed_read_ceilings::requirement`), the read-byte and
/// allocation ceilings being the ones the one-read lawpack's values fall
/// short of. The source pins the lawpack's digest, so it is rewritten to the
/// authored lawpack's. `write` stores both files; otherwise they are checked.
fn two_reads_ceilings(root: &std::path::Path, write: bool) -> Result<(), String> {
    use regex::Regex;
    let read = |relative: &str| {
        std::fs::read_to_string(root.join(relative))
            .map_err(|error| format!("read {relative}: {error}"))
    };
    let (source, build) = (read(TWO_READS_SOURCE_PATH)?, read(TWO_READS_LAWPACK_PATH)?);
    // The source pins the lawpack's manifest digest, and an edited lawpack has
    // another one: repin the working source to the lawpack as it stands before
    // compiling, so the compilation reaches the derivation.
    let working = repin_source(&source, &build)?;
    let compiled = typed_read_compilation(&working, &build)?;
    let needs = crate::typed_read_ceilings::requirement(&compiled.core, "replaceRange")
        .ok_or("the two-read program is not a straight-line typed-read program")?;
    let mut expected = build;
    for (key, need) in [
        ("maxSteps", needs.steps),
        ("maxAllocatedBytes", needs.allocated_bytes),
        ("maxOutputBytes", needs.output_bytes),
        ("maxReadBytes", needs.read_bytes),
        ("maxReads", needs.reads),
    ] {
        let pattern =
            Regex::new(&format!("(\"{key}\"\\s*:\\s*)(\\d+)")).map_err(|e| e.to_string())?;
        let declared: Vec<u64> = pattern
            .captures_iter(&expected)
            .filter_map(|c| c[2].parse().ok())
            .collect();
        let [declared] = declared.as_slice() else {
            return Err(format!(
                "the two-read lawpack declares `{key}` {} times",
                declared.len()
            ));
        };
        let value = (*declared).max(need);
        expected = pattern
            .replace(&expected, format!("${{1}}{value}"))
            .into_owned();
    }
    let expected_source = repin_source(&source, &expected)?;
    for (relative, text) in [
        (TWO_READS_LAWPACK_PATH, &expected),
        (TWO_READS_SOURCE_PATH, &expected_source),
    ] {
        if write {
            crate::goldens::write_golden_file(&root.join(relative), text.as_bytes())?;
        } else {
            crate::goldens::check_golden_file_with_command(
                root,
                relative,
                text.as_bytes(),
                "cargo xtask lowering-capture-goldens --write",
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Editing a ceiling of the two-read lawpack changes its manifest digest,
    /// which the source pins. `--write` must repin the working source before
    /// compiling, not stop at the stale pin, and land on the committed files.
    #[test]
    fn write_repins_the_source_after_a_ceiling_is_edited() {
        let root = crate::util::repo_root().expect("root");
        let scratch =
            std::env::temp_dir().join(format!("amblicit-ceilings-{}", std::process::id()));
        for relative in [TWO_READS_SOURCE_PATH, TWO_READS_LAWPACK_PATH] {
            let text = std::fs::read_to_string(root.join(relative)).expect("fixture");
            let text = text.replace(
                "\"maxAllocatedBytes\": 18884412",
                "\"maxAllocatedBytes\": 16777216",
            );
            crate::goldens::write_golden_file(&scratch.join(relative), text.as_bytes())
                .expect("copy");
        }
        two_reads_ceilings(&scratch, true).expect("write repins and succeeds");
        for relative in [TWO_READS_SOURCE_PATH, TWO_READS_LAWPACK_PATH] {
            assert_eq!(
                std::fs::read_to_string(scratch.join(relative)).expect("written"),
                std::fs::read_to_string(root.join(relative)).expect("committed"),
                "{relative}"
            );
        }
    }
}
