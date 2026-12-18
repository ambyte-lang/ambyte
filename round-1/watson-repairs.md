# Watson — Recall (Repairs and Probe Triage)

- **Case ID**: `ambyte-pr-548-r1`
- **Phase**: Recall (plain voice)
- **Basis**: Same sequential context receiving frozen `WATSON_FIRST.md`, `HOLMES.md`, `MORIARTY.md`, and provisional findings `F-1` and `F-2`.

## Repair Menu (All FOLLOW_UP — Non-Blocking)

### `R-1` (for `F-1`)
- **Type**: `PR_BODY`
- **Disposition**: `FOLLOW_UP` (optional in-place edit via `gh pr edit 548` before merge; does not alter HEAD commit `59e7d326`)
- **Scope**: `FOLLOW_UP`
- **Audience**: Maintainers and release-changelog readers
- **Concrete edit**:
  1. In `## Changelog`, replace `` `ambyte-oracle` `` with `` `ambyte-collections-model` `` so the six renamed crates match `Cargo.toml` (`ambyte`, `ambyte-cli`, `ambyte-collections-model`, `ambyte-syntax`, `ambyte-provider-schema`, `ambyte-provider-host-wasmtime`).
  2. In `### TL;DR` and `claim:frozen-artifacts-preserved`, clarify that hash-pinned ABI/contract CDDL packs and canonical `.cbor`/`.sha256` language goldens are untouched across the full PR, while `lowerer.component.wasm` and `verifier.component.wasm` were rebuilt for Rust `1.100.1` in `119c7fac` and kept byte-identical across the rename commit `59e7d326` (with only `sourceDigest` updated in `inventory.json`), and `docs/abi/ambyte-collections-artifact.cddl` updated two comment lines.
- **Effort**: ~2 minutes (no CI re-run needed).
- **Acceptance check**: PR body agrees verbatim with `git diff origin/main..59e7d326 -- Cargo.toml fixtures/providers/components/inventory.json docs/abi/`.
- **Validation**: `PROPOSED`.

### `R-2` (for `F-2`)
- **Type**: `DOC`
- **Disposition**: `FOLLOW_UP`
- **Scope**: `FOLLOW_UP`
- **Audience**: Contributors consulting topic test plans
- **Concrete edit**:
  1. Update `docs/topics/rust-standards/test-plan.md#37` (`RUST-REQ-009`) and `#60` (`RUST-TP-009`) from Rust `1.96` / `1.96.0` plus `stable` to Rust `1.100.1` (matching `docs/topics/rust-standards/README.md#23-25`, `Cargo.toml#18`, `.github/workflows/ci.yml#23-24`, and `xtask/src/tests.rs#2317-2331`).
  2. Update `docs/topics/providers/test-plan.md#142` (`PROVIDERS-TP-033` Notes) from "Both exact MSRV and stable jobs run the inventory check" to reflect the single `msrv 1.100.1` Rust job.
- **Effort**: ~5 minutes in a follow-up PR.
- **Acceptance check**: `cargo xtask contract-check` passes and rows match `Cargo.toml` / `.github/workflows/ci.yml`.
- **Validation**: `PROPOSED`.

## Probe Dispositions
- **`P-1` (`M-A-1` non-rename diff audit)**: `ARCHIVE` — one-time migration audit over `b553eff2..59e7d326`.
- **`P-2` (`M-A-2` CLI env var / extension / inline probes)**: `ARCHIVE` — core assertions are already covered by `crates/ambyte-cli/tests/jsonl_cli.rs` (`directory_input_selects_only_ambyte_sources_by_default`, `inline_source_without_name_reports_ambyte_display_name`, stdin cap test); retaining a permanent test for the deleted legacy env var name is unnecessary.
- **`P-3` (`M-A-3` Tree-sitter C compile check)**: `ARCHIVE` — one-time symbol-rename verification.
