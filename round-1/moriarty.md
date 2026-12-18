# Moriarty — Falsification & Probes

- **Case ID**: `ambyte-pr-548-r1`
- **Phase**: Falsification (plain voice)
- **Execution basis**: Local macOS arm64 host, Rust `1.100.1`, scratch artifacts in `$TMPDIR/…`, subject working tree untouched.

## Attempts

### `M-A-1` — Non-rename behavioral smuggle / unintended change audit across all 509 files
- **Hypothesis**: In a 509-file rename diff (+2937/-3003), unintended semantic edits, dropped assertions, or stray identifier rewrites could hide inside mechanical rename noise.
- **Target**: Complete diff `b553eff246371a47eadfd3695072e1487a018dce..59e7d326e268a15331db656ff179b82d458e495a`.
- **Method**: Normalized every removed/added hunk by substituting exact rename pairs (`flyingrobots-amblicit` -> `ambyte`, `flyingrobots/amblicit|ambyte` -> `ambyte-lang/ambyte`, `AMBLICIT`/`Amblicit`/`amblicit` -> `AMBYTE`/`Ambyte`/`ambyte`) and whitespace/wrapping, then inspected every remaining non-equivalent hunk.
- **Oracle**: Every non-equivalent hunk must map strictly to the declared Rust `1.100.1` pin, the 4 `clippy::map_unwrap_or` pedantic fixes, `rustfmt` line-wrapping, `Cargo.lock` alphabetical ordering, or provider fixture regeneration.
- **Outcome**: `NOT_REPRODUCED` (no unintended semantic change found). Exactly 61 non-equivalent hunks across 31 files surfaced; every one mapped cleanly to the declared scope.
- **Artifacts**: `evidence/moriarty/non-rename-diff-audit.txt`.
- **Limits**: Does not catch a rename that should NOT have occurred inside a prose sentence if the substitution matched the normalized rename pair; mitigated by separate frozen-file and wire-identifier checks.

### `M-A-2` — Direct CLI runtime probes (env var isolation, extension filter, inline display default)
- **Hypothesis**: The `ambyte` binary might still honor `AMBLICIT_CLI_MAX_STDIN_BYTES`, still pick up `.amblicit` files in directory scans, or still emit `inline.amblicit`.
- **Target**: Compiled binary `target/debug/ambyte` built from `59e7d326e268a15331db656ff179b82d458e495a`.
- **Method**:
  1. Invoked `ambyte` with `AMBYTE_CLI_MAX_STDIN_BYTES=64` and 65-byte stdin.
  2. Invoked `ambyte` with `AMBLICIT_CLI_MAX_STDIN_BYTES=64` (and `AMBYTE_CLI_MAX_STDIN_BYTES` unset) and a valid >64-byte JSONL check request.
  3. Created a temp directory containing `good.ambyte` and `legacy.amblicit`, invoked `ambyte` with `kind: "directory"` and no `directoryExtensions` override.
  4. Inspected `input.name` on the inline source check result.
- **Oracle**: (1) Exit 2 with `InputTooLarge`; (2) Exit 0 (`checked: 1`, legacy env var ignored); (3) Exit 0 with `checked: 1` checking only `good.ambyte`; (4) `input.name == "inline.ambyte"`.
- **Outcome**: `NOT_REPRODUCED` (all 4 safeguards held).
- **Artifacts**: `evidence/moriarty/cli-probes.txt`.
- **Limits**: Tested only on macOS arm64 debug binary; Windows path containment relies on CI (`windows lawpack containment` `SUCCESS`).

### `M-A-3` — Tree-sitter generated C parser symbol and compilation check
- **Hypothesis**: Manual or partial rename of `grammars/tree-sitter-ambyte/src/parser.c` could leave a broken C compilation unit or stale `tree_sitter_amblicit` exported symbol.
- **Target**: `grammars/tree-sitter-ambyte/src/parser.c@59e7d326e268a15331db656ff179b82d458e495a`.
- **Method**: Compiled `grammars/tree-sitter-ambyte/src/parser.c` with `cc -std=c11 -I grammars/tree-sitter-ambyte/src -c` to a scratch object file and inspected exported symbols via `nm`.
- **Oracle**: Exit 0 with exported symbol `_tree_sitter_ambyte` and zero `tree_sitter_amblicit` symbols.
- **Outcome**: `NOT_REPRODUCED` (compiled cleanly, exported `T _tree_sitter_ambyte`).
- **Artifacts**: `evidence/moriarty/tree-sitter-symbols.txt`.
- **Limits**: Does not execute `tree-sitter test` corpus parse assertions against the C runtime (only verifies C compilation and symbol export; Rust reference parser corpus parity is checked by `xtask`).

### `M-A-4` — Stale toolchain (`1.94`/`1.96`) and stale `amblicit` sweep across repo
- **Hypothesis**: Switching from `1.94`/`1.96`+`stable` to `1.100.1` or renaming `amblicit` left stale assertions or broken references in active contracts or scripts.
- **Target**: Full tracked tree at `59e7d326e268a15331db656ff179b82d458e495a`.
- **Method**: `git grep -ni '1\.96\|1\.94'` (excluding `CHANGELOG.md`, `docs/releases/*`, lockfiles) and `git grep -ni 'amblicit'`.
- **Oracle**: No active contract or executable file retains stale `amblicit` or `1.94`/`1.96` requirements.
- **Outcome**: `CONFIRMED_FINDING` (`M-F-1`, corroborates `H-F-2`): `docs/topics/rust-standards/test-plan.md#37,60` and `docs/topics/providers/test-plan.md#142` retain stale `1.96` / `stable` matrix descriptions. Zero stale `amblicit` matches in any executable, config, schema, grammar, CI, or topic shelf file.

## Findings
- **`M-F-1` (LOW, CONFIRMED, SOURCE)**: Corroborates `H-F-2` on stale `1.96` / `stable` rows in `docs/topics/rust-standards/test-plan.md#37,60@59e7d326e268a15331db656ff179b82d458e495a` and `docs/topics/providers/test-plan.md#142@59e7d326e268a15331db656ff179b82d458e495a`.

## Untried Vectors / Limits
- Docker-guarded `scripts/consumer-witnesses/test_jedit_source_functions.py` and Playwright-dependent `docs/design/collections-optics-dag/verify.mjs` could not run on this host (`BLOCKED` setup).
- Downstream companion PRs (`studio#16`, `desk#101`, `jim#751`, `baton#32`, `echo#1736`) are outside this repository's scope.
