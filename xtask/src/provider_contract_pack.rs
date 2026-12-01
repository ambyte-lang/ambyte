use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use amblicit_provider_schema::{assemble_provider_contract_pack, ProviderContractPackInput};
use amblicit_syntax::canonical_target_profile_contract_resources;

use crate::effect_cost_cddl::splice_effect_cost_levels;
use crate::goldens::{check_golden_file_with_command, check_golden_file_with_instruction};

const COMMON_CDDL: &str = "docs/abi/edict-common.cddl";
const CORE_CDDL: &str = "docs/abi/edict-core.cddl";
const LAWPACK_CDDL: &str = "docs/abi/edict-lawpack.cddl";
const LAWPACK_ADAPTER_CDDL: &str = "docs/abi/edict-lawpack-adapter.cddl";
const TARGET_PROFILE_CDDL: &str = "docs/abi/edict-target-profile.cddl";
const AUTHORITY_FACTS_CDDL: &str = "docs/abi/edict-authority-facts.cddl";
const RESULT_PROJECTION_CDDL: &str = "docs/abi/edict-result-projection.cddl";
const TARGET_IR_CDDL: &str = "docs/abi/edict-target-ir.cddl";
/// The target-profile schema of the `typed-failures-v1` publication, retained
/// byte for byte. The current pack embeds it in place of the current
/// target-profile ABI source, so its catalog root stays the one Echo pins
/// (`/v2`), while its Target IR schema is the current one (`semanticBound`).
const RETAINED_TARGET_PROFILE_CDDL: &str =
    "fixtures/target-profile/pre-effect-cost-target-profile.cddl";

pub(crate) const CONTRACT_PACK_CDDL: &str =
    "fixtures/provider-contracts/typed-failures-bound-v1/edict-provider-contracts.cddl";
pub(crate) const CONTRACT_PACK_MANIFEST: &str =
    "fixtures/provider-contracts/typed-failures-bound-v1/manifest.json";

/// What a maintainer does when the generated pair differs from the published
/// one: a published pack is never rewritten under its identity.
const NEW_IDENTITY_INSTRUCTION: &str = "publish the changed pair under a new pack identity \
     (a new directory under fixtures/provider-contracts/, named in CONTRACT_PACK_CDDL and \
     CONTRACT_PACK_MANIFEST), then cargo xtask provider-contract-pack --write";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProviderContractPackMode {
    Check,
    Write,
}

pub(crate) fn provider_contract_pack(
    root: &Path,
    mode: ProviderContractPackMode,
) -> Result<(), String> {
    let common_cddl = read(root, COMMON_CDDL)?;
    let core_cddl = read(root, CORE_CDDL)?;
    let lawpack_cddl = read(root, LAWPACK_CDDL)?;
    let lawpack_adapter_cddl = read(root, LAWPACK_ADAPTER_CDDL)?;
    // The target-profile ABI source keeps its generated effect-cost block in
    // step with the compiler; the pack embeds the retained schema instead.
    // In `Write` mode the source is rewritten only after the pack is checked
    // or published, so a refused publication writes nothing.
    let target_profile_source = generated_target_profile_cddl(root, mode)?;
    let target_profile_cddl = read(root, RETAINED_TARGET_PROFILE_CDDL)?;
    let authority_facts_cddl = read(root, AUTHORITY_FACTS_CDDL)?;
    let result_projection_cddl = read(root, RESULT_PROJECTION_CDDL)?;
    let target_ir_cddl = read(root, TARGET_IR_CDDL)?;
    let source_closure_cddl = read(root, "docs/abi/edict-source-closure.cddl")?;
    let pack = assemble_provider_contract_pack(ProviderContractPackInput {
        common_cddl: &common_cddl,
        core_cddl: &core_cddl,
        lawpack_cddl: &lawpack_cddl,
        lawpack_adapter_cddl: &lawpack_adapter_cddl,
        target_profile_cddl: &target_profile_cddl,
        authority_facts_cddl: &authority_facts_cddl,
        result_projection_cddl: &result_projection_cddl,
        target_ir_cddl: &target_ir_cddl,
        source_closure_cddl: Some(&source_closure_cddl),
        contract_resources: canonical_target_profile_contract_resources(),
    })
    .map_err(|failures| format!("assemble provider contract pack: {failures:?}"))?;
    let manifest = pack.manifest_bytes();
    serde_json::from_slice::<serde_json::Value>(&manifest)
        .map_err(|error| format!("parse generated provider contract-pack manifest: {error}"))?;

    match mode {
        ProviderContractPackMode::Check => {
            check_golden_file_with_instruction(
                root,
                CONTRACT_PACK_CDDL,
                pack.cddl_bytes(),
                NEW_IDENTITY_INSTRUCTION,
            )?;
            check_golden_file_with_instruction(
                root,
                CONTRACT_PACK_MANIFEST,
                &manifest,
                NEW_IDENTITY_INSTRUCTION,
            )?;
        }
        ProviderContractPackMode::Write => {
            publish_pack(root, pack.cddl_bytes(), &manifest)?;
            if let Some(generated) = target_profile_source {
                replace_source_file(&root.join(TARGET_PROFILE_CDDL), &generated)?;
            }
        }
    }

    println!(
        "provider-contract-pack: {} schema and manifest",
        match mode {
            ProviderContractPackMode::Check => "checked",
            ProviderContractPackMode::Write => "written",
        }
    );
    Ok(())
}

/// The one file a pack directory may hold besides its CDDL and manifest: its
/// hand-written README. Every published pack holds exactly these three.
const PACK_README: &str = "README.md";

/// Publish the pair at `CONTRACT_PACK_CDDL` and `CONTRACT_PACK_MANIFEST`.
///
/// The convention: regenerate in place only before publication, or when
/// regeneration reproduces the published bytes exactly. An existing pack
/// directory is therefore only read. It is a success, writing nothing, when it
/// holds both files with exactly these bytes and nothing but an optional
/// `README.md` beside them, and a refusal otherwise: changed bytes, a missing
/// file (an incomplete pack) or an extra file. A new pack is published by
/// exclusive creation: `create_dir` fails if the directory exists, which is the
/// no-replace step, and each file is opened with `create_new`, so nothing is
/// ever written through an existing path. On a failure after the directory was
/// created, this invocation removes the files it created and the directory,
/// which it owns because it created them exclusively. A crash mid-write leaves
/// an incomplete directory, which the next run refuses and never overwrites.
fn publish_pack(root: &Path, cddl: &[u8], manifest: &[u8]) -> Result<(), String> {
    let cddl_path = root.join(CONTRACT_PACK_CDDL);
    let manifest_path = root.join(CONTRACT_PACK_MANIFEST);
    let directory = cddl_path
        .parent()
        .filter(|parent| Some(*parent) == manifest_path.parent())
        .ok_or("the pack's CDDL and manifest must share one directory")?;
    if let Some(parent) = directory.parent() {
        fs::create_dir_all(parent).map_err(|err| format!("create {}: {err}", parent.display()))?;
    }
    match fs::create_dir(directory) {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
            return existing_pack_is_unchanged(
                directory,
                &[(&cddl_path, cddl), (&manifest_path, manifest)],
            );
        }
        Err(err) => return Err(format!("create {}: {err}", directory.display())),
    }
    let mut created = Vec::new();
    let written = [(&cddl_path, cddl), (&manifest_path, manifest)]
        .into_iter()
        .try_for_each(|(path, bytes)| {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .map_err(|err| format!("create {}: {err}", path.display()))?;
            created.push(path.clone());
            file.write_all(bytes)
                .and_then(|()| file.sync_all())
                .map_err(|err| format!("write {}: {err}", path.display()))
        });
    if written.is_err() {
        for path in &created {
            fs::remove_file(path).ok();
        }
        fs::remove_dir(directory).ok();
    }
    written
}

/// Read-only check of an existing pack directory against the generated pair.
fn existing_pack_is_unchanged(
    directory: &Path,
    pair: &[(&PathBuf, &[u8]); 2],
) -> Result<(), String> {
    let refuse = |reason: String| {
        Err(format!(
            "{} is a published pack: {reason}; a published pack is never rewritten: \
             {NEW_IDENTITY_INSTRUCTION}",
            directory.display()
        ))
    };
    let io = |path: &Path, err: std::io::Error| format!("read {}: {err}", path.display());
    let metadata = fs::symlink_metadata(directory).map_err(|err| io(directory, err))?;
    if !metadata.is_dir() {
        return refuse("it is not a directory".to_owned());
    }
    let entries = fs::read_dir(directory).map_err(|err| io(directory, err))?;
    for entry in entries {
        let entry = entry.map_err(|err| io(directory, err))?;
        let name = entry.file_name();
        let allowed = name == PACK_README
            || pair
                .iter()
                .any(|(path, _)| path.file_name() == Some(name.as_os_str()));
        if !allowed {
            return refuse(format!(
                "it holds an unexpected file {}",
                name.to_string_lossy()
            ));
        }
        let path = entry.path();
        let kind = fs::symlink_metadata(&path).map_err(|err| io(&path, err))?;
        if !kind.is_file() {
            return refuse(format!("{} is not a regular file", name.to_string_lossy()));
        }
    }
    for (path, bytes) in pair {
        match fs::read(path) {
            Ok(actual) if actual == *bytes => {}
            Ok(_) => return refuse(format!("the generated {} differs from it", path.display())),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Err(format!(
                    "{} is an incomplete pack: {} is missing. An interrupted publication \
                     leaves one; check it and remove the directory by hand, then run \
                     cargo xtask provider-contract-pack --write again",
                    directory.display(),
                    path.display()
                ));
            }
            Err(err) => return Err(io(path, err)),
        }
    }
    Ok(())
}

/// The generated effect-cost block of the target-profile ABI source: checked
/// in `Check` mode; in `Write` mode, the regenerated source when its bytes
/// differ from the committed ones (`None` when they are identical).
fn generated_target_profile_cddl(
    root: &Path,
    mode: ProviderContractPackMode,
) -> Result<Option<Vec<u8>>, String> {
    let committed = read(root, TARGET_PROFILE_CDDL)?;
    let committed_text = String::from_utf8(committed.clone())
        .map_err(|error| format!("{TARGET_PROFILE_CDDL} is not UTF-8: {error}"))?;
    let generated = splice_effect_cost_levels(&committed_text)?.into_bytes();
    match mode {
        ProviderContractPackMode::Check => {
            check_golden_file_with_command(
                root,
                TARGET_PROFILE_CDDL,
                &generated,
                "cargo xtask provider-contract-pack --write",
            )?;
            Ok(None)
        }
        ProviderContractPackMode::Write => Ok((generated != committed).then_some(generated)),
    }
}

/// Replace a generated source file (not a published identity) atomically: write
/// a temporary file in the same directory, then rename it over the source.
fn replace_source_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let name = path
        .file_name()
        .ok_or_else(|| format!("{} has no file name", path.display()))?
        .to_string_lossy()
        .into_owned();
    let temporary = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let written = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .and_then(|mut file| file.write_all(bytes).and_then(|()| file.sync_all()))
        .and_then(|()| fs::rename(&temporary, path));
    written.map_err(|err| {
        fs::remove_file(&temporary).ok();
        format!("replace {}: {err}", path.display())
    })
}

fn read(root: &Path, relative: &str) -> Result<Vec<u8>, String> {
    let path = root.join(relative);
    fs::read(&path).map_err(|err| format!("read {}: {err}", path.display()))
}
