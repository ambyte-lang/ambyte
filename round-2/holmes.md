# Holmes — Evidence Verification (Round 2)

- **Case ID**: `ambyte-pr-548-r2`
- **Role / Phase**: Holmes — Verification (`plain: true`, `DELTA_ANCESTOR` `59e7d326..92f6adf2` + full invariant recheck)
- **Examined HEAD**: `92f6adf2393557013c6e327a12119276f00d3e6a`
- **Base / Merge-base**: `b553eff246371a47eadfd3695072e1487a018dce` (`origin/main`)
- **Saved Evidence**: `evidence/holmes/citation-audit.txt`, `evidence/holmes/xtask-verify-summary.txt`, `evidence/holmes/targeted-cli-tests.txt`, `evidence/holmes/changelog-checks.txt`, `evidence/holmes/ci-checks.txt`

## Claims Assessment

| ID | Proposition | Assessment | Basis | Evidence | Limits |
| --- | --- | --- | --- | --- | --- |
| H-C-1 | Exact HEAD `92f6adf2393557013c6e327a12119276f00d3e6a` has ancestor `59e7d326e268a15331db656ff179b82d458e495a` and merge-base `b553eff246371a47eadfd3695072e1487a018dce` (`origin/main`), with 3 commits (`119c7fac`, `59e7d326`, `92f6adf2`). | SUPPORTED | SOURCE, EXECUTED | `git rev-parse HEAD origin/main`; `git merge-base`; `git log --oneline origin/main..92f6adf2` | Local git graph verified against `origin/main` and GitHub PR `#548` metadata. |
| H-C-2 | `docs/topics/rust-standards/test-plan.md` (`RUST-REQ-009`, `RUST-TP-009`) is aligned to Rust `1.100.1` across all 8 workspace packages and `.github/workflows/ci.yml`. | SUPPORTED | SOURCE, EXECUTED | `docs/topics/rust-standards/test-plan.md#37,60@92f6adf2`; `Cargo.toml#2-18@92f6adf2`; `rust-toolchain.toml#1-5@92f6adf2`; `.github/workflows/ci.yml#21-24@92f6adf2`; `xtask/src/tests.rs#2295-2332@92f6adf2`; `cargo xtask verify` exit 0 | Residual `PROVIDERS-TP-033` Notes phrase in `docs/topics/providers/test-plan.md#142@92f6adf2` still mentions a `stable` job (`H-F-2`). |
| H-C-3 | CLI regression tests in `crates/ambyte-cli/tests/jsonl_cli.rs` and docs in `docs/topics/cli/{README,test-plan}.md` cover retired `EDICT_CLI_MAX_STDIN_BYTES` & `AMBLICIT_CLI_MAX_STDIN_BYTES`, retired `.edict` & `.amblicit` default exclusion, and `ambyte ` `--help` usage. | SUPPORTED | SOURCE, EXECUTED | `crates/ambyte-cli/tests/jsonl_cli.rs#1018-1049,1327-1355,1501-1517@92f6adf2`; `docs/topics/cli/README.md#338-341@92f6adf2`; `docs/topics/cli/test-plan.md#185-186@92f6adf2`; `evidence/holmes/targeted-cli-tests.txt` (4/4 passed) | Covers JSONL CLI boundary on macOS arm64; Windows CI ran separately. |
| H-C-4 | PR `#548` `## Changelog` accurately lists the Rust `1.100.1` pin, all 6 renamed workspace crates, CLI/env var, and extension/grammars/editor renames, and passes `changelog_sections.py check`. | SUPPORTED | SOURCE, EXECUTED | `evidence/holmes/changelog-checks.txt` (`changelog_sections_test.py`: 38/38 OK; `changelog_sections.py check`: exit 0); `Cargo.toml#2-11@92f6adf2` | Round 1 `F-1` `## Changelog` crate-list error is verified repaired. |
| H-C-5 | All 20 `path#line@sha` citations and commit-attribution claims in the PR `#548` body are exact at `92f6adf2`. | REFUTED (minor slips) | SOURCE | `evidence/holmes/citation-audit.txt`; `git log -S map_or_default origin/main..92f6adf2`; `git diff -G flyingrobots/amblicit`; `git diff origin/main..92f6adf2 -- docs/abi/` | 19 of 20 line citations are exact; 1 citation (`docs/topics/cli/test-plan.md#187`) is off by 1–2 lines (`CLI-TP-053` vs `CLI-TP-051`/`052`), plus 3 minor prose attribution slips (`H-F-1`). |
| H-C-6 | Frozen historical docs, `docs/abi/edict-core.cddl`, all 11 frozen provider contract packs, and all `.cbor`/`.sha256` goldens remain byte-unchanged across `origin/main..92f6adf2`. | SUPPORTED | SOURCE, EXECUTED | `git diff origin/main..92f6adf2 -- CHANGELOG.md docs/design/amblicit-name.md docs/design/ambyte-name.md docs/abi/edict-core.cddl '*.cbor' '*.sha256'` (0 bytes); `crates/ambyte-provider-schema/tests/frozen_contract_packs.rs` passes in `cargo xtask verify` | `docs/abi/ambyte-collections-artifact.cddl#7,111@92f6adf2` updated 2 comment lines only. |
| H-C-7 | Local verification gate (`cargo xtask verify`) and GitHub CI checks pass at exact HEAD `92f6adf2393557013c6e327a12119276f00d3e6a`. | SUPPORTED | EXECUTED, REPORTED | `evidence/holmes/xtask-verify-summary.txt` (`cargo xtask verify` exit 0, 35 topic shelves, clean `git status`); `evidence/holmes/ci-checks.txt` (all 5 required CI checks `pass`; CodeRabbit `skipping` >100 files) | Windows job and `cargo-deny` observed via GitHub CI (`REPORTED`), not re-run locally on macOS. |

## Findings

### H-F-1 (maps to F-1)

- **Status**: CONFIRMED | **Severity**: LOW | **Origin**: INTRODUCED | **Disposition**: FOLLOW_UP
- **Basis**: SOURCE
- **Evidence**:
  - `docs/topics/cli/test-plan.md#185-187@92f6adf2393557013c6e327a12119276f00d3e6a` (Appendix cites `#187` which is `CLI-TP-053` instead of `#185-186` `CLI-TP-051`/`CLI-TP-052`).
  - `git log --stat -S map_or_default origin/main..92f6adf2` shows the 4 `clippy::map_unwrap_or` -> `map_or_default` fixes landed in `59e7d326`, not `119c7fac` as stated in Key Changes row 1.
  - `git diff -G flyingrobots/amblicit --name-only origin/main..92f6adf2` = 29 files vs `flyingrobots/ambyte` = 0 files (Key Changes row 4 writes `flyingrobots/ambyte`).
  - `docs/abi/ambyte-collections-artifact.cddl#7,111@92f6adf2` updated two comment lines (TL;DR says "ABI CDDL schemas ... remain unchanged" without narrowing to `edict-core.cddl` and frozen packs).
- **Impact**: Reader consulting PR body citations or commit table sees minor line/commit-attribution inaccuracies -> no runtime, build, wire, or merge-safety impact -> minor review-hygiene imperfection.
- **Decision relevance**: Non-blocking; fails adverse-consequence bar for `REQUIRED_REPAIR`.

### H-F-2 (maps to F-2)

- **Status**: CONFIRMED | **Severity**: LOW | **Origin**: EXPOSED (Round 1 residual) | **Disposition**: FOLLOW_UP
- **Basis**: SOURCE
- **Evidence**: `docs/topics/providers/test-plan.md#142@92f6adf2393557013c6e327a12119276f00d3e6a` (`PROVIDERS-TP-033` Notes still says `"Both exact MSRV and stable jobs run the inventory check."`) vs `.github/workflows/ci.yml#21-24@92f6adf2393557013c6e327a12119276f00d3e6a` (`1.100.1` only).
- **Impact**: Reader of `PROVIDERS-TP-033` Notes column sees outdated dual-matrix wording -> CI workflow and `provider_fixture_inventory_is_an_explicit_ci_gate` (`xtask/src/tests.rs#2335-2346@92f6adf2`) remain enforced -> minor docs drift.
- **Decision relevance**: Non-blocking; batch in a follow-up docs sweep.

## Coverage Limits

- Local execution on macOS arm64; `windows lawpack containment` and `supply-chain (cargo-deny)` verified via GitHub CI checks (`REPORTED`).
- Guarded Docker witness (`scripts/consumer-witnesses/`) and Playwright DAG check (`docs/design/collections-optics-dag/verify.mjs`) not executed locally.
- Downstream consumer companion PRs are outside scope.
