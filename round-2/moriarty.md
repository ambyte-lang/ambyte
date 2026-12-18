# Moriarty — Falsification Attempts (Round 2)

- **Case ID**: `ambyte-pr-548-r2`
- **Role / Phase**: Moriarty — Falsification (`plain: true`)
- **Examined HEAD**: `92f6adf2393557013c6e327a12119276f00d3e6a`
- **Execution / Isolation Basis**: Local macOS arm64 host, Rust `1.100.1`. Read-only probes executed against `target/debug/ambyte` compiled from `92f6adf2` with bounded stdin and controlled `env`; subject working tree confirmed clean before and after (`git status --short` empty). Saved artifacts in `evidence/moriarty/cli-probes.txt` and `evidence/moriarty/stale-sweep.txt`.

## Attempts

### M-A-1 — Retired `AMBLICIT_CLI_MAX_STDIN_BYTES` invalid-value parsing probe

- **Hypothesis**: If `ambyte` still inspected `AMBLICIT_CLI_MAX_STDIN_BYTES` anywhere (e.g., validation or fallback), passing an invalid value `AMBLICIT_CLI_MAX_STDIN_BYTES=0` with `AMBYTE_CLI_MAX_STDIN_BYTES` unset would fail with `InvalidStdinLimit` instead of reaching stdin parsing (`EmptyInput`).
- **Attacked contract**: Single-name stdin cap contract (`CLI-REQ-010`, `CLI-TP-051`, `crates/ambyte-cli/src/main.rs#307-333@92f6adf2`).
- **Method / Control**: Invoked `target/debug/ambyte` with empty stdin, `AMBYTE_CLI_MAX_STDIN_BYTES` unset, and `AMBLICIT_CLI_MAX_STDIN_BYTES=0`. Positive control: same empty stdin with `AMBYTE_CLI_MAX_STDIN_BYTES=0`.
- **Oracle**: Ignored retired variable emits `kind: "EmptyInput"` (exit `2`); active variable control emits `kind: "InvalidStdinLimit"` naming `AMBYTE_CLI_MAX_STDIN_BYTES` (exit `2`).
- **Outcome**: NOT_REPRODUCED (safeguard held). Retired env var emitted `EmptyInput`; control emitted `InvalidStdinLimit`.
- **Artifacts**: `evidence/moriarty/cli-probes.txt` (Probes 3 & 4).
- **Limits**: Tests macOS binary build at `92f6adf2`.

### M-A-2 — Ambient environment pollution of `retired_stdin_cap_variable_is_ignored`

- **Hypothesis**: If `crates/ambyte-cli/tests/jsonl_cli.rs::retired_stdin_cap_variable_is_ignored` failed to scrub ambient `AMBYTE_CLI_MAX_STDIN_BYTES`, running `cargo test` in an environment exporting `AMBYTE_CLI_MAX_STDIN_BYTES=1` would break the `retired_only` assertion (`!reports_input_too_large`).
- **Attacked contract**: Deterministic, ambient-env-isolated regression test (`RUST-REQ-002`, `CLI-TP-051`).
- **Method / Oracle**: Ran `AMBYTE_CLI_MAX_STDIN_BYTES=1 cargo test -p ambyte-cli --test jsonl_cli -- retired_stdin_cap_variable_is_ignored` and inspected `run_edict_configured` (`crates/ambyte-cli/tests/jsonl_cli.rs#1705@92f6adf2`).
- **Outcome**: NOT_REPRODUCED (safeguard held). Test passed (`1 passed; 0 failed`), backed by `.env_remove(ambyte_cli::MAX_STDIN_BYTES_ENV)`.
- **Artifacts**: `crates/ambyte-cli/tests/jsonl_cli.rs#1705@92f6adf2`; test stdout recorded in case session.
- **Limits**: Does not test non-UTF-8 ambient env values.

### M-A-3 — Stale `amblicit` identifier, frozen-artifact invariance, and PR-body commit/URL attribution audit

- **Hypothesis**: Commit `92f6adf2` or the broader PR diff left unintended `amblicit` identifiers in active code/config/docs, modified frozen artifacts, or misattributed hunks in the PR `#548` body.
- **Attacked contract**: Stages 2–3 rename completeness, frozen-artifact invariance, and PR description factual accuracy.
- **Method**: Ran `git grep -il amblicit`, `git ls-files '*.amblicit'`, `git ls-files '*.ambyte'`, `git diff` over frozen paths, `git log -S map_or_default`, and `git diff -G flyingrobots/amblicit` vs `flyingrobots/ambyte`.
- **Outcome**:
  - Code, tests, tracked `.amblicit` files (0), `.ambyte` fixtures (35), and frozen artifacts: **NOT_REPRODUCED** (all invariants held; the 11 files matching `amblicit` case-insensitively are strictly the 3 intentional retired-name regression/doc files added in `92f6adf2`, 7 frozen/historical files, and `docs/README.md` links to `amblicit-name.md`).
  - PR `#548` body commit/URL attribution: **CONFIRMED_FINDING** (`M-F-1`, corroborating `H-F-1` / `F-1`): Key Changes row 1 attributes the 4 `map_or_default` fixes to `119c7fac` (actual commit: `59e7d326`), row 4 says `flyingrobots/ambyte` instead of `flyingrobots/amblicit` (29 files vs 0), and Appendix cites `docs/topics/cli/test-plan.md#187` (`CLI-TP-053`) instead of `#185-186` (`CLI-TP-051`/`CLI-TP-052`).
- **Artifacts**: `evidence/moriarty/stale-sweep.txt`.
- **Limits**: Does not re-run Round 1's C11 Tree-sitter compilation or full 509-file normalized diff audit, as `59e7d326..92f6adf2` touched only 4 files (`crates/ambyte-cli/tests/jsonl_cli.rs`, `docs/topics/cli/README.md`, `docs/topics/cli/test-plan.md`, `docs/topics/rust-standards/test-plan.md`).

### M-A-4 — `--help` and `--version` binary payload inspection

- **Hypothesis**: `ambyte --help` or `ambyte --version` still leaks `amblicit` anywhere in JSON fields beyond the `usage.starts_with("ambyte ")` prefix asserted in `help_flag_emits_info_record`.
- **Attacked contract**: `CLI-REQ-009` and Stage 2 binary rename.
- **Method / Oracle**: Executed `target/debug/ambyte --help` and `target/debug/ambyte --version` directly and inspected full stdout JSON payloads.
- **Outcome**: NOT_REPRODUCED (safeguard held). Zero occurrences of `amblicit` in either output; `usage` begins with `"ambyte reads JSONL request records on stdin..."`.
- **Artifacts**: `evidence/moriarty/cli-probes.txt` (Probes 1 & 2).

## Summary

All runtime, CLI test-isolation, stale-identifier, and frozen-artifact safeguards held at `92f6adf2393557013c6e327a12119276f00d3e6a`. One LOW PR-body factual precision finding (`M-F-1`, merged into `F-1`) confirmed.
