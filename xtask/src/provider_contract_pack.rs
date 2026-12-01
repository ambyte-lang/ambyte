use std::fs;
use std::path::Path;

use amblicit_provider_schema::{assemble_provider_contract_pack, ProviderContractPackInput};
use amblicit_syntax::canonical_target_profile_contract_resources;

use crate::effect_cost_cddl::splice_effect_cost_levels;
use crate::goldens::{
    check_golden_file_with_command, check_golden_file_with_instruction, write_golden_file,
};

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
    generated_target_profile_cddl(root, mode)?;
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

/// Publish the pair at `CONTRACT_PACK_CDDL` and `CONTRACT_PACK_MANIFEST`.
///
/// The convention: regenerate in place only before publication, or when
/// regeneration reproduces the published bytes exactly. So an existing pack
/// directory is left alone when both files already hold these bytes and is
/// refused when anything differs, a missing or extra file included. A new
/// pack is written whole into a sibling temporary directory and renamed into
/// place: `rename(2)` of a directory to an absent name on one file system is
/// atomic on Linux and macOS, where CI and maintainers run, so the identity
/// either does not exist or holds both files.
fn publish_pack(root: &Path, cddl: &[u8], manifest: &[u8]) -> Result<(), String> {
    let cddl_path = root.join(CONTRACT_PACK_CDDL);
    let manifest_path = root.join(CONTRACT_PACK_MANIFEST);
    let directory = cddl_path
        .parent()
        .filter(|parent| Some(*parent) == manifest_path.parent())
        .ok_or("the pack's CDDL and manifest must share one directory")?;
    if directory.exists() {
        let unchanged = fs::read(&cddl_path).ok().as_deref() == Some(cddl)
            && fs::read(&manifest_path).ok().as_deref() == Some(manifest);
        if unchanged {
            return Ok(());
        }
        return Err(format!(
            "{} is a published pack and the generated pair differs from it; \
             a published pack is never rewritten: {NEW_IDENTITY_INSTRUCTION}",
            directory.display()
        ));
    }
    let name = directory
        .file_name()
        .ok_or("the pack directory has no name")?
        .to_string_lossy()
        .into_owned();
    let staging = directory.with_file_name(format!(".{name}.staging-{}", std::process::id()));
    let file = |path: &Path| path.file_name().map(|name| staging.join(name));
    let staged = (|| {
        fs::create_dir_all(&staging)
            .map_err(|err| format!("create {}: {err}", staging.display()))?;
        for (path, bytes) in [(&cddl_path, cddl), (&manifest_path, manifest)] {
            let target = file(path).ok_or("pack file has no name")?;
            fs::write(&target, bytes)
                .map_err(|err| format!("write {}: {err}", target.display()))?;
        }
        fs::rename(&staging, directory).map_err(|err| {
            format!(
                "rename {} to {}: {err}",
                staging.display(),
                directory.display()
            )
        })
    })();
    if staged.is_err() {
        fs::remove_dir_all(&staging).ok();
    }
    staged
}

/// Check (`Check`) or rewrite (`Write`) the generated effect-cost block of
/// the target-profile ABI source.
fn generated_target_profile_cddl(
    root: &Path,
    mode: ProviderContractPackMode,
) -> Result<(), String> {
    let committed = read(root, TARGET_PROFILE_CDDL)?;
    let committed_text = String::from_utf8(committed)
        .map_err(|error| format!("{TARGET_PROFILE_CDDL} is not UTF-8: {error}"))?;
    let generated = splice_effect_cost_levels(&committed_text)?.into_bytes();
    match mode {
        ProviderContractPackMode::Check => check_golden_file_with_command(
            root,
            TARGET_PROFILE_CDDL,
            &generated,
            "cargo xtask provider-contract-pack --write",
        )?,
        ProviderContractPackMode::Write => {
            write_golden_file(&root.join(TARGET_PROFILE_CDDL), &generated)?;
        }
    }
    Ok(())
}

fn read(root: &Path, relative: &str) -> Result<Vec<u8>, String> {
    let path = root.join(relative);
    fs::read(&path).map_err(|err| format!("read {}: {err}", path.display()))
}
