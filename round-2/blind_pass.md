# Fresh Blind Code Pass (Round 2)

- **Case ID**: `ambyte-pr-548-r2`
- **Role / Phase**: Combined Holmes + Moriarty Fresh Blind Code Pass (`plain: true`)
- **Examined HEAD**: `92f6adf2393557013c6e327a12119276f00d3e6a`
- **Exposure Disclosure**: Conducted on the pinned candidate `92f6adf2393557013c6e327a12119276f00d3e6a`, its 4-file diff (`59e7d326..92f6adf2`), surrounding CLI/xtask sources, and PR `#548` body prior to reading Round 1 Baker Street or Safety Review comments. Exposure to the commit message of `92f6adf2` (which mentions addressing findings F-3 and F-4) is disclosed. Executed in the same single fresh subagent context as sequential passes (`fresh_subagent_contexts: false`).

## Code Inspection of `59e7d326..92f6adf2`

1. **`crates/ambyte-cli/tests/jsonl_cli.rs#1018-1049@92f6adf2` (`retired_stdin_cap_variable_is_ignored`)**:
   - Loops over `["EDICT_CLI_MAX_STDIN_BYTES", "AMBLICIT_CLI_MAX_STDIN_BYTES"]`.
   - For each retired name, asserts:
     - Setting only `(retired, "64")` on a 65-byte input does not produce `InputTooLarge`.
     - Pairing `(retired, "64")` with `(AMBYTE_CLI_MAX_STDIN_BYTES, "1024")` does not produce `InputTooLarge`.
     - Pairing `(retired, "1048576")` with `(AMBYTE_CLI_MAX_STDIN_BYTES, "64")` does produce `InputTooLarge` (positive control confirming the cap triggers on the same 65-byte input).
   - Verified `run_edict_configured` (`crates/ambyte-cli/tests/jsonl_cli.rs#1705@92f6adf2`) calls `.env_remove(ambyte_cli::MAX_STDIN_BYTES_ENV)`, preventing ambient `AMBYTE_CLI_MAX_STDIN_BYTES` pollution.
   - Verified `crates/ambyte-cli/src/main.rs#308@92f6adf2` only reads `std::env::var(MAX_STDIN_BYTES_ENV)` (`"AMBYTE_CLI_MAX_STDIN_BYTES"`, defined at `crates/ambyte-cli/src/lib.rs#39@92f6adf2`).

2. **`crates/ambyte-cli/tests/jsonl_cli.rs#1327-1355@92f6adf2` (`directory_input_selects_only_ambyte_sources_by_default`)**:
   - Writes `a.ambyte`, `b.edict`, and `c.amblicit` into a temporary directory.
   - Verifies default directory scan returns exactly `[a.ambyte]`, explicit `[".edict"]` returns `[b.edict]`, and explicit `[".amblicit"]` returns `[c.amblicit]`.
   - Verified helper `checked_directory_paths` (`crates/ambyte-cli/tests/jsonl_cli.rs#1357-1393@92f6adf2`) asserts exit `0`, empty stderr, and terminal status counts `(checked=1, errors=0)`.
   - Verified `default_directory_extensions()` (`crates/ambyte-cli/src/main.rs#2615-2617@92f6adf2`) returns exactly `vec![".ambyte".to_owned()]`.

3. **`crates/ambyte-cli/tests/jsonl_cli.rs#1501-1517@92f6adf2` (`help_flag_emits_info_record`)**:
   - Asserts `--help` and `-h` emit a `usage` string starting with `"ambyte "`, matching `crates/ambyte-cli/src/main.rs#2382@92f6adf2`.

4. **Topic shelves updated in `92f6adf2`**:
   - `docs/topics/cli/README.md#338-341@92f6adf2` accurately states that directory inputs do not fall back to `.edict` or `.amblicit` by default.
   - `docs/topics/cli/test-plan.md#185-186@92f6adf2` (`CLI-TP-051`, `CLI-TP-052`) accurately mirror the two updated tests.
   - `docs/topics/rust-standards/test-plan.md#37,60@92f6adf2` (`RUST-REQ-009`, `RUST-TP-009`) accurately reflect Rust `1.100.1`, all 8 workspace crates, and the single-leg CI job in `.github/workflows/ci.yml#21-24@92f6adf2` enforced by `workspace_msrv_matches_the_ci_toolchain` (`xtask/src/tests.rs#2295-2332@92f6adf2`).

## Blind Pass Result

Zero code or test defects found in `92f6adf2393557013c6e327a12119276f00d3e6a`. Direct execution of the 4 targeted `jsonl_cli` tests, direct `ambyte` binary probes, and full `cargo xtask verify` all passed (`exit 0`). Four minor PR-body citation/attribution slips were noted in the PR description (non-blocking, `LOW`).
