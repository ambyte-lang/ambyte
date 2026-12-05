//! The public application build of the retained `node-atom-read` program
//! through Echo's own provider package (issue #385).
//!
//! Boundary: the compiler's public build (`amblicit` JSONL `build`), run on
//! authored source and the package copied unchanged from Echo commit
//! `dd8e2af13eca9d9d5085a2c65540805287cff3a7`
//! (`fixtures/providers/echo-package/README.md`). The package's lowerer and
//! verifier components run in the compiler's provider host; nothing here is
//! built by hand.
//!
//! Oracles: the bound 1,048,584 is Echo ruling C008 Table 54's value for this
//! program, written there by hand; the Target IR's `semanticBound` comes from
//! the compiler's own lowering of the same files, the input the provider
//! lowered.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code fails loudly"
)]

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use amblicit_syntax::{
    author_lawpack, classify_lowering_configuration, compile_to_core, decode_canonical_cbor,
    decode_lawpack_adapter, decode_lawpack_bundle, lower_to_target_ir_for_program_kind,
    parse_module, prepare_lawpack_compilation, CanonicalValue, LawpackArtifactKind,
    LawpackAuthoringDefinition, TargetLoweringStatus,
};
use serde_json::{json, Value};

const SOURCE: &str = include_str!("../../../fixtures/lang/bounded-read/ReplaceRange.amblicit");
const LAWPACK_BUILD: &str = include_str!("../../../fixtures/lang/bounded-read/edict.lawpack.json");
/// Echo ruling C008 Table 54: `(5 + 1,048,576) + 2 + 1` under `ambyte-tariff/2`.
const RULING_C008_UNITS: i128 = 1_048_584;
const LOWERER: &str = "components/lowerer.echo-dpo.component.wasm";
const VERIFIER: &str = "components/verifier.echo-dpo.component.wasm";

fn echo_package() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/providers/echo-package/v1")
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("create package directory");
    for entry in fs::read_dir(from).expect("read Echo package fixture") {
        let entry = entry.expect("package entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("entry type").is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).expect("copy package file");
        }
    }
}

/// Author the retained lawpack through the public build, then write the
/// source and an application document that selects the copied package.
fn write_application(root: &Path) {
    fs::write(root.join("edict.lawpack.json"), LAWPACK_BUILD).expect("write lawpack document");
    let authored = run_public_build(root, "lawpack", "edict.lawpack.json");
    assert_eq!(authored.status.code(), Some(0), "{authored:?}");
    // The retained source already names the digest this compiler authors.
    let digest =
        fs::read_to_string(root.join("vendor/atom-read/manifest.sha256")).expect("lawpack digest");
    assert_eq!(
        SOURCE
            .matches(&format!("digest \"{}\"", digest.trim()))
            .count(),
        1,
        "the retained source imports the authored lawpack"
    );
    fs::create_dir_all(root.join("src")).expect("source directory");
    fs::write(root.join("src/ReplaceRange.amblicit"), SOURCE).expect("write source");
    let application = json!({
        "schema": "edict.application/v1",
        "coordinate": "jedit.text.replace_range@1",
        "sources": ["src/ReplaceRange.amblicit"],
        "lawpacks": [{
            "manifest": "vendor/atom-read/manifest.cbor",
            "exports": "vendor/atom-read/exports.cbor",
            "adapter": "vendor/atom-read/adapter.cbor",
            "targetConfiguration": "vendor/atom-read/echo-operation-configuration.cbor"
        }],
        "target": {"profile": "echo.dpo@1", "providerPackage": ".build/echo-provider"},
        "outputDirectory": ".build/application"
    });
    fs::write(
        root.join("edict.application.json"),
        serde_json::to_vec_pretty(&application).expect("encode application"),
    )
    .expect("write application");
    copy_tree(&echo_package(), &root.join(".build/echo-provider"));
}

fn run_public_build(root: &Path, key: &str, document: &str) -> Output {
    let request = json!({
        "schema": "edict.compiler.settings/v1", "type": "compilerSettings",
        "operation": "build", key: document,
    });
    let mut child = Command::new(env!("CARGO_BIN_EXE_amblicit"))
        .current_dir(root)
        .env_remove(amblicit_cli::MAX_STDIN_BYTES_ENV)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn public binary");
    writeln!(child.stdin.take().expect("stdin"), "{request}").expect("write request");
    child.wait_with_output().expect("public binary output")
}

fn field<'a>(value: &'a CanonicalValue, key: &str) -> Option<&'a CanonicalValue> {
    let CanonicalValue::Map(entries) = value else {
        panic!("expected a canonical map, found {value:?}")
    };
    entries
        .iter()
        .find(|(name, _)| matches!(name, CanonicalValue::Text(text) if text == key))
        .map(|(_, value)| value)
}

/// The retained intent's `semanticBound` units, from the compiler's own
/// lowering of the same lawpack and source under the lawpack's configuration.
fn target_ir_units() -> u64 {
    let build: Value = serde_json::from_str(LAWPACK_BUILD).expect("lawpack build JSON");
    let definition: LawpackAuthoringDefinition =
        serde_json::from_value(build["lawpack"].clone()).expect("typed authoring definition");
    let authored = author_lawpack(&definition, &[]).expect("author the retained lawpack");
    let artifact = |kind| authored.artifact(kind).expect("authored artifact");
    let bundle = decode_lawpack_bundle(
        artifact(LawpackArtifactKind::Manifest).bytes(),
        artifact(LawpackArtifactKind::Exports).bytes(),
    )
    .expect("bundle");
    let adapter = decode_lawpack_adapter(
        &bundle,
        "echo.dpo@1",
        artifact(LawpackArtifactKind::Adapter).bytes(),
    )
    .expect("adapter");
    let module = parse_module(SOURCE).expect("source parses");
    let preparation =
        prepare_lawpack_compilation(&module, &bundle, &adapter).expect("exact closure");
    let core = compile_to_core(&module, preparation.compiler_context()).expect("Core");
    let configuration = authored
        .artifacts()
        .iter()
        .find(|artifact| {
            artifact.kind() == LawpackArtifactKind::LocalResource
                && artifact.path() == "echo-operation-configuration.cbor"
        })
        .expect("authored lowering configuration")
        .bytes();
    let kind = classify_lowering_configuration("echo.dpo@1", configuration).expect("classified");
    let report = lower_to_target_ir_for_program_kind(&core, preparation.target_ir_facts(), kind);
    assert_eq!(report.status, TargetLoweringStatus::Lowered, "{report:?}");
    report.artifact.expect("Target IR").intents["replaceRange"]
        .semantic_bound
        .as_ref()
        .expect("the retained intent carries semanticBound")
        .units
}

fn diagnostic_kinds(output: &Output) -> Vec<String> {
    std::str::from_utf8(&output.stderr)
        .expect("UTF-8 JSONL")
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("JSONL record"))
        .filter(|record| record["schema"] == "edict.cli.diagnostic/v1")
        .map(|record| record["kind"].as_str().unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn node_atom_read_builds_through_echo_package() {
    let directory = tempfile::Builder::new()
        .prefix("amblicit-echo-package-")
        .tempdir()
        .expect("owned temp directory");
    let root = directory.path();
    write_application(root);

    let built = run_public_build(root, "application", "edict.application.json");

    assert_eq!(built.status.code(), Some(0), "{built:?}");
    let package = fs::read(root.join(".build/application/executable-operation-package.cbor"))
        .expect("the build publishes Echo's executable-operation package");
    let package = decode_canonical_cbor(&package).expect("canonical package");
    let bound = field(&package, "semantic_bound").expect("the package carries semantic_bound");
    assert_eq!(
        field(bound, "tariff"),
        Some(&CanonicalValue::Text("ambyte-tariff/2".to_owned()))
    );
    let Some(CanonicalValue::Integer(units)) = field(bound, "units") else {
        panic!("semantic_bound.units is an integer: {bound:?}")
    };
    assert_eq!(*units, i128::from(target_ir_units()));
    assert_eq!(*units, RULING_C008_UNITS);
}

/// The successful build above is also the witness that every resolved
/// component reproduces its manifest digest; this is the refusal side, for
/// each of the package's two components.
#[test]
fn a_changed_component_byte_is_refused() {
    for (component, kind, stage) in [
        (LOWERER, "ProviderLowererFailed", "lowerer"),
        (VERIFIER, "ProviderVerifierFailed", "verifier"),
    ] {
        let directory = tempfile::Builder::new()
            .prefix("amblicit-echo-package-tampered-")
            .tempdir()
            .expect("owned temp directory");
        let root = directory.path();
        write_application(root);
        let path = root.join(".build/echo-provider").join(component);
        let mut bytes = fs::read(&path).expect("component");
        let last = bytes.len() - 1;
        bytes[last] ^= 0x01;
        fs::write(&path, bytes).expect("write changed component");

        let built = run_public_build(root, "application", "edict.application.json");

        assert_eq!(built.status.code(), Some(2), "{stage}: {built:?}");
        // The host's preflight compares the resolved bytes with the
        // manifest's raw SHA-256 before instantiating the component.
        assert_eq!(diagnostic_kinds(&built), [kind], "{stage}: {built:?}");
        let stderr = String::from_utf8_lossy(&built.stderr);
        assert!(
            stderr.contains("ComponentDigestMismatch during Preflight"),
            "{stage}: {stderr}"
        );
        assert!(!root.join(".build/application").exists(), "{stage}");
    }
}
