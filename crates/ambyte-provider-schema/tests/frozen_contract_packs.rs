//! Every frozen provider contract pack keeps its frozen bytes.
//!
//! The convention: regenerate a pack in place only before publication, or when
//! regeneration reproduces the published bytes exactly. Publication under a
//! consumer-addressable identity freezes the payload and its digest-bearing
//! manifest; any byte change, including a CDDL comment, requires a new
//! identity.
//!
//! Every file of every frozen pack directory is pinned, README included, and
//! a frozen directory may hold no other file. The expected SHA-256 of each
//! file is taken from git
//! (`git show <commit>:<path> | shasum -a 256`), never from this code. For
//! every pack but one that is its bytes at compiler commit `75f78f51`.
//! `effect-cost-catalog-v1` is frozen at `aa8c7cbf` (CDDL `ca33e999…`), the
//! bytes a live consumer head pins, as ruled on 2026-11-30. Its other bytes are
//! historical provenance: `66f28b74…` at `a21de8c2` (a change that predates
//! the convention), `d04403e7…` at `75f78f51` and `d7745547…` on a superseded
//! candidate. `effect-bound-v1` is frozen at `64ddf531`, when `arm-payloads-v1`
//! replaced it as the current publication (#452).
#![allow(clippy::unwrap_used, reason = "test code fails loudly")]

use std::fmt::Write as _;
use std::path::Path;

use sha2::{Digest, Sha256};

const FROZEN: &[(&str, &[u8], &str)] = &[
    (
        "fixtures/provider-contracts/bounded-state-fold-v1/README.md",
        include_bytes!("../../../fixtures/provider-contracts/bounded-state-fold-v1/README.md"),
        "2e93dd4fb58dbec3d73e2a61991973f3c62967536aaa7e3e1ebd3ed26f54401f",
    ),
    (
        "fixtures/provider-contracts/bounded-state-fold-v1/edict-provider-contracts.cddl",
        include_bytes!("../../../fixtures/provider-contracts/bounded-state-fold-v1/edict-provider-contracts.cddl"),
        "2210f75386be76ea4182b967d2c29d1ff24c1c575ca4ffa7bbc1735f6e2c0284",
    ),
    (
        "fixtures/provider-contracts/bounded-state-fold-v1/manifest.json",
        include_bytes!("../../../fixtures/provider-contracts/bounded-state-fold-v1/manifest.json"),
        "48c08670e27bd722dc779488e5839f01252ff4ecc90c670043a509365bab6361",
    ),
    (
        "fixtures/provider-contracts/effect-bound-v1/edict-provider-contracts.cddl",
        include_bytes!("../../../fixtures/provider-contracts/effect-bound-v1/edict-provider-contracts.cddl"),
        "9609bac29578f648265ddb0e6e64ba95bc519ed41838193cfd341659668cdfb6",
    ),
    (
        "fixtures/provider-contracts/effect-bound-v1/manifest.json",
        include_bytes!("../../../fixtures/provider-contracts/effect-bound-v1/manifest.json"),
        "88af3d9df624f7ff9da9cc50bc1ad2a9f00d4476b1b779ce0df36c8f8baac0a6",
    ),
    (
        "fixtures/provider-contracts/effect-cost-catalog-v1/README.md",
        include_bytes!("../../../fixtures/provider-contracts/effect-cost-catalog-v1/README.md"),
        "38e89ea01f5a32c4e447f520a11acafd4135f439e6dab30391a85955d1e40f8e",
    ),
    (
        "fixtures/provider-contracts/effect-cost-catalog-v1/edict-provider-contracts.cddl",
        include_bytes!("../../../fixtures/provider-contracts/effect-cost-catalog-v1/edict-provider-contracts.cddl"),
        "ca33e99928edf8e0eaebdd3032ca1782c07eb84fd9e733a138711d7fcb4e53b8",
    ),
    (
        "fixtures/provider-contracts/effect-cost-catalog-v1/manifest.json",
        include_bytes!("../../../fixtures/provider-contracts/effect-cost-catalog-v1/manifest.json"),
        "6837fbf0b3fdc5ece9be31b5b4e1c4cb6017fa8dc002789c394691091c4ade96",
    ),
    (
        "fixtures/provider-contracts/function-preconditions-v1/README.md",
        include_bytes!("../../../fixtures/provider-contracts/function-preconditions-v1/README.md"),
        "7e1a832769a99303b6edd0c703cb4d3bff26905d516feb0fc80ce289384387a8",
    ),
    (
        "fixtures/provider-contracts/function-preconditions-v1/edict-provider-contracts.cddl",
        include_bytes!("../../../fixtures/provider-contracts/function-preconditions-v1/edict-provider-contracts.cddl"),
        "d83bb51133f7b7fc03f94dde4d3cc6dee165da31db77c6f82570b468223e1a1f",
    ),
    (
        "fixtures/provider-contracts/function-preconditions-v1/manifest.json",
        include_bytes!("../../../fixtures/provider-contracts/function-preconditions-v1/manifest.json"),
        "31ebc222b80be213d4b240a7dee85d0c6e781851706294965d8d025684910d62",
    ),
    (
        "fixtures/provider-contracts/pure-intrinsic-catalog-v1/README.md",
        include_bytes!("../../../fixtures/provider-contracts/pure-intrinsic-catalog-v1/README.md"),
        "11fb75abeb7a54b3da1bd3eb8e1fbec332a943b209a0ccc585d0102751a8f5d2",
    ),
    (
        "fixtures/provider-contracts/pure-intrinsic-catalog-v1/edict-provider-contracts.cddl",
        include_bytes!("../../../fixtures/provider-contracts/pure-intrinsic-catalog-v1/edict-provider-contracts.cddl"),
        "198f4516e642c40b8201f73b5a69b07021f2e922ae7b11824a3f7b11bb2be65c",
    ),
    (
        "fixtures/provider-contracts/pure-intrinsic-catalog-v1/manifest.json",
        include_bytes!("../../../fixtures/provider-contracts/pure-intrinsic-catalog-v1/manifest.json"),
        "4abaa81372c391dba9dee2c08facfe7ad9bcc177b4627d25161df25652eba5b3",
    ),
    (
        "fixtures/provider-contracts/source-functions-v1/README.md",
        include_bytes!("../../../fixtures/provider-contracts/source-functions-v1/README.md"),
        "47a90c46036dfcae5bbe4c35370d849c5872624921138b363b552fef62ae71c5",
    ),
    (
        "fixtures/provider-contracts/source-functions-v1/edict-provider-contracts.cddl",
        include_bytes!("../../../fixtures/provider-contracts/source-functions-v1/edict-provider-contracts.cddl"),
        "e484eabd615584a38cb57454b52747786f2314c135c13f99da6f6bae619a709f",
    ),
    (
        "fixtures/provider-contracts/source-functions-v1/manifest.json",
        include_bytes!("../../../fixtures/provider-contracts/source-functions-v1/manifest.json"),
        "aebc2e4133407ae433c18b55421a89bf15dc5d489368f82ce4874f948d4f9c79",
    ),
    (
        "fixtures/provider-contracts/source-modules-v1/README.md",
        include_bytes!("../../../fixtures/provider-contracts/source-modules-v1/README.md"),
        "74b42dc16cf42fb17e0bbc7c47e0d60c317fa017ff6daa2c001d8d4aff720909",
    ),
    (
        "fixtures/provider-contracts/source-modules-v1/edict-provider-contracts.cddl",
        include_bytes!("../../../fixtures/provider-contracts/source-modules-v1/edict-provider-contracts.cddl"),
        "8f8db4052e1bb85c4f728a0a453c4eb20904bcf2ce81530ffdbfce9351e209bc",
    ),
    (
        "fixtures/provider-contracts/source-modules-v1/manifest.json",
        include_bytes!("../../../fixtures/provider-contracts/source-modules-v1/manifest.json"),
        "29927f6db5e0fe1e5e7475bef3fb2c6e7f0f84ea56304fd97bd1299f1c2bb4be",
    ),
    (
        "fixtures/provider-contracts/structured-control-v1/README.md",
        include_bytes!("../../../fixtures/provider-contracts/structured-control-v1/README.md"),
        "83c90fc114d0c580998316c347f03b318fcd0bb75bf7aad433683b422c043fb3",
    ),
    (
        "fixtures/provider-contracts/structured-control-v1/edict-provider-contracts.cddl",
        include_bytes!("../../../fixtures/provider-contracts/structured-control-v1/edict-provider-contracts.cddl"),
        "d7602c50a2e6ed78e4e746eb561bcae9c8568def2bc6380f53086c852e127c47",
    ),
    (
        "fixtures/provider-contracts/structured-control-v1/manifest.json",
        include_bytes!("../../../fixtures/provider-contracts/structured-control-v1/manifest.json"),
        "dfb0386c233cf13c721edaa7ea33d1c8318787ad5e98d1f47dc4c72c28a952de",
    ),
    (
        "fixtures/provider-contracts/typed-failures-bound-v1/README.md",
        include_bytes!("../../../fixtures/provider-contracts/typed-failures-bound-v1/README.md"),
        "ee6c17b91a8d581705caf700cad4395a0c1b5973eedc38f2840bcd839e31613c",
    ),
    (
        "fixtures/provider-contracts/typed-failures-bound-v1/edict-provider-contracts.cddl",
        include_bytes!("../../../fixtures/provider-contracts/typed-failures-bound-v1/edict-provider-contracts.cddl"),
        "3eec1bffc4bd1533d25e12cf0bdb1d3a3393c2d402ea66ff5f0ab0d6fa0bfb4d",
    ),
    (
        "fixtures/provider-contracts/typed-failures-bound-v1/manifest.json",
        include_bytes!("../../../fixtures/provider-contracts/typed-failures-bound-v1/manifest.json"),
        "f81f529c4abaf20e383b7158b049cce918cb933543a4335917d9f6f4c94daaf2",
    ),
    (
        "fixtures/provider-contracts/typed-failures-v1/README.md",
        include_bytes!("../../../fixtures/provider-contracts/typed-failures-v1/README.md"),
        "9ca73147096a654620ad0cc2f3c58178ed62b869f0f1f72a89a40aa4e336ac04",
    ),
    (
        "fixtures/provider-contracts/typed-failures-v1/edict-provider-contracts.cddl",
        include_bytes!("../../../fixtures/provider-contracts/typed-failures-v1/edict-provider-contracts.cddl"),
        "ed60e6ad6e0a80e23f915a8f791342b9e97cadd03034541865e754ef30352233",
    ),
    (
        "fixtures/provider-contracts/typed-failures-v1/manifest.json",
        include_bytes!("../../../fixtures/provider-contracts/typed-failures-v1/manifest.json"),
        "ef57e32542bea8c07f4629e54174c1598fb1852378dc147ee2da505fdaf069fa",
    ),
    (
        "fixtures/provider-contracts/v1/README.md",
        include_bytes!("../../../fixtures/provider-contracts/v1/README.md"),
        "23167fbd4ee36daa562c1e5970504dccebd57efda06930f414de74861b94c6a0",
    ),
    (
        "fixtures/provider-contracts/v1/edict-provider-contracts.cddl",
        include_bytes!("../../../fixtures/provider-contracts/v1/edict-provider-contracts.cddl"),
        "82273f3ea016a421c881f15b0fd451802205903ac9177bac8accbf3173f66d2c",
    ),
    (
        "fixtures/provider-contracts/v1/manifest.json",
        include_bytes!("../../../fixtures/provider-contracts/v1/manifest.json"),
        "6303668861667a30418870ef25e5f169017905ae1f9d261451ba298120afdd9d",
    ),
];

/// The frozen pack directories.
const FROZEN_DIRECTORIES: &[&str] = &[
    "fixtures/provider-contracts/bounded-state-fold-v1",
    "fixtures/provider-contracts/effect-bound-v1",
    "fixtures/provider-contracts/effect-cost-catalog-v1",
    "fixtures/provider-contracts/function-preconditions-v1",
    "fixtures/provider-contracts/pure-intrinsic-catalog-v1",
    "fixtures/provider-contracts/source-functions-v1",
    "fixtures/provider-contracts/source-modules-v1",
    "fixtures/provider-contracts/structured-control-v1",
    "fixtures/provider-contracts/typed-failures-bound-v1",
    "fixtures/provider-contracts/typed-failures-v1",
    "fixtures/provider-contracts/v1",
];

#[test]
fn frozen_contract_packs_keep_their_bytes() {
    let changed = FROZEN
        .iter()
        .filter(|(_, bytes, expected)| {
            let actual = Sha256::digest(bytes)
                .iter()
                .fold(String::new(), |mut hex, byte| {
                    let _ = write!(hex, "{byte:02x}");
                    hex
                });
            actual != *expected
        })
        .map(|(path, _, _)| *path)
        .collect::<Vec<_>>();
    assert_eq!(changed, Vec::<&str>::new());
}

/// A frozen directory holds exactly its pinned files: adding a file to a
/// published pack is a byte change too.
#[test]
fn frozen_contract_pack_directories_hold_only_pinned_files() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut unpinned = Vec::new();
    for directory in FROZEN_DIRECTORIES {
        for entry in std::fs::read_dir(root.join(directory)).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            let path = format!("{directory}/{name}");
            if !FROZEN.iter().any(|(pinned, _, _)| *pinned == path) {
                unpinned.push(path);
            }
        }
    }
    assert_eq!(unpinned, Vec::<String>::new());
}
