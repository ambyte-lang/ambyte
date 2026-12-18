# Watson — Recall, Repair Menu, and Probe Triage (Round 2)

- **Case ID**: `ambyte-pr-548-r2`
- **Role / Phase**: Watson — Recall (`plain: true`, same subagent context continuing from frozen `WATSON_FIRST.md`)
- **Examined HEAD**: `92f6adf2393557013c6e327a12119276f00d3e6a`

## Frozen First Deposition Status

`WATSON_FIRST.md` is preserved unchanged. Holmes (`H-F-1`, `H-F-2`) and Moriarty (`M-A-1`..`M-A-4`) corroborated `W-F-1` and confirmed zero runtime, test, or contract defects in `92f6adf2393557013c6e327a12119276f00d3e6a`.

## Repair Menu (Ordered by Impact, All Optional FOLLOW_UP)

No `REQUIRED_REPAIR` items exist. Every confirmed finding fails the adverse-consequence bar for `REQUIRED_REPAIR` under `references/records.md` (no contract violation, no wrong action by any named audience, no integrity/security/compatibility/use loss).

### R-1 (Optional, `FOLLOW_UP`)

- **Finding ID**: `F-1`
- **Type**: `PR_BODY`
- **Concrete edit**: In PR `#548`'s description (via `gh pr edit 548`, no git commit needed):
  1. Change Appendix `claim:retired-name-regressions` citation `docs/topics/cli/test-plan.md#187@92f6adf2` to `docs/topics/cli/test-plan.md#185@92f6adf2` and `docs/topics/cli/test-plan.md#186@92f6adf2`.
  2. Move "fixed 4 Rust `1.100.1` `clippy::map_unwrap_or` pedantic diagnostics" from Key Changes row 1 (`119c7fac`) to row 2 (`59e7d326`).
  3. Change Key Changes row 4 `flyingrobots/ambyte` to `flyingrobots/amblicit`.
  4. In TL;DR, clarify "frozen ABI CDDL schemas (`docs/abi/edict-core.cddl` and all 11 frozen provider contract packs)" since `docs/abi/ambyte-collections-artifact.cddl#7,111` updated two comment lines.
- **Audience**: Reviewers and future readers auditing PR `#548` provenance.
- **Rationale**: Improves citation precision; no reader would take a wrong merge or migration action without it.
- **Effort**: < 2 minutes (`gh pr edit`).
- **Disposition / Scope**: `FOLLOW_UP` / `FOLLOW_UP`.
- **Acceptance check**: Re-run line-citation check against PR `#548` body and `scripts/changelog_sections.py check`.
- **Validation**: `PROPOSED`.

### R-2 (Optional, `FOLLOW_UP`)

- **Finding ID**: `F-2`
- **Type**: `DOC`
- **Concrete edit**: Update the Notes column of `PROVIDERS-TP-033` in `docs/topics/providers/test-plan.md#142` from `"Both exact MSRV and stable jobs run the inventory check."` to `"The Rust 1.100.1 CI job runs the inventory check."`.
- **Audience**: Contributors maintaining provider-fixture CI tests.
- **Rationale**: Removes the last stale `stable` matrix reference after `docs/topics/rust-standards/test-plan.md#37,60` was updated in `92f6adf2`.
- **Effort**: < 2 minutes in a follow-up docs sweep PR.
- **Disposition / Scope**: `FOLLOW_UP` / `FOLLOW_UP`.
- **Acceptance check**: `cargo xtask contract-check` passes.
- **Validation**: `PROPOSED`.

## Probe Triage

| ID | Attempt | Intended Contract | Disposition | Rationale |
| --- | --- | --- | --- | --- |
| P-1 | M-A-1 | `AMBLICIT_CLI_MAX_STDIN_BYTES=0` is ignored (reaches `EmptyInput`) while `AMBYTE_CLI_MAX_STDIN_BYTES=0` fails with `InvalidStdinLimit`. | `ARCHIVE` | `crates/ambyte-cli/tests/jsonl_cli.rs::retired_stdin_cap_variable_is_ignored` already maintains deterministic retired-variable regression coverage with positive/negative controls; this probe is investigative evidence only. |
| P-2 | M-A-2 | `retired_stdin_cap_variable_is_ignored` stays isolated under ambient `AMBYTE_CLI_MAX_STDIN_BYTES=1`. | `ARCHIVE` | Confirmed `.env_remove(ambyte_cli::MAX_STDIN_BYTES_ENV)` at `jsonl_cli.rs#1705`; no extra maintained test needed. |
| P-3 | M-A-3 | Repo-wide stale `amblicit` sweep, frozen-artifact invariance, and PR-body attribution audit. | `ARCHIVE` | Investigative PR audit; `xtask contract-check` and `frozen_contract_packs.rs` enforce ongoing repository invariants. |
