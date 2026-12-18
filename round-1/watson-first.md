# Watson — First Deposition (Blind Reader Assessment)

- **Case ID**: `ambyte-pr-548-r1`
- **Phase**: First deposition (plain voice)
- **Basis**: `SOURCE` (PR #548 description, linked issues `#367`/`#368`/`#547`, diff stat, README, schemas, topic shelves). Executed as first sequential pass in this fresh subagent context with no prior exposure to the branch.
- **Target**: `ambyte-lang/ambyte#548` at `59e7d326e268a15331db656ff179b82d458e495a` against `origin/main` (`b553eff246371a47eadfd3695072e1487a018dce`).

## Audience Perspectives

### 1. Repository maintainer
- **Do I need to change anything?** Yes: update local toolchain to Rust `1.100.1` (`rust-toolchain.toml#2@59e7d326e268a15331db656ff179b82d458e495a`) and expect intersecting open PRs (`#399`, `#436`, `#481`, `#487`, `#488`) to merge/rebase onto the `ambyte` crate paths after this rename wave lands.
- **Can I tell from this?** Mostly yes. The PR walkthrough clearly states the two-commit structure (`119c7fac` toolchain pin, `59e7d326` Stages 2–3 rename) and explicitly separates Stage 4 wire identifiers (`edict.*`, `ambyte-lang/ambyte#369`).
- **Observed reader friction (`W-F-1`)**: Two statements in the PR description contradict the diff on first read:
  1. `## Changelog` lists `ambyte-oracle` as renamed from `amblicit` and omits `ambyte-collections-model`, even though the diff renames `crates/amblicit-collections-model` to `crates/ambyte-collections-model` and `crates/ambyte-oracle` was already named `ambyte-oracle` on `origin/main`.
  2. `### TL;DR` states "compiled `.wasm` provider digests remain unchanged" for the PR as a whole, while commit `119c7fac` in the same PR explicitly rebuilt `lowerer.component.wasm` and `verifier.component.wasm` under Rust `1.100.1` (changing their byte sizes and SHA-256 digests relative to `origin/main`).

### 2. Downstream Rust and CLI consumer
- **Do I need to change anything?** Yes, on next pin update: change Cargo dependencies from `flyingrobots-amblicit` / `amblicit-*` to `ambyte` / `ambyte-*`, invoke binary `ambyte`, set `AMBYTE_CLI_MAX_STDIN_BYTES` (no legacy fallback), and use `.ambyte` source filenames or explicit `directoryExtensions`.
- **Can I tell from this?** Yes. `README.md`, `docs/topics/public-rust-api/README.md`, `docs/topics/cli/README.md`, `docs/schemas/edict.compiler-settings.v1.schema.json`, and `crates/ambyte/src/lib.rs` all consistently state the new names and single-name policy.

### 3. Editor / grammar consumer
- **Do I need to change anything?** Yes: update TextMate scope to `source.ambyte`, Tree-sitter grammar path/symbol to `grammars/tree-sitter-ambyte` (`tree_sitter_ambyte`), and VS Code extension id to `ambyte-vscode` / language id `ambyte` / extension `.ambyte`.
- **Can I tell from this?** Yes. `editors/vscode/package.json`, `grammars/tree-sitter-ambyte/tree-sitter.json`, `grammars/textmate/ambyte.tmLanguage.json`, and `docs/topics/developer-tooling/README.md` are internally consistent.

## Limits
- Simulated reader assessment only; no probes or repairs run in this pass.
