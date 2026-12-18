<!-- case-input-sha256: ed7e0128ec7c0f1a8c94f9a78f40d76fa1b22ebebe9f5535ca40f00d53dd37c2 -->

# Case ambyte-pr-548-r1

Decision: READY.

## Case header

```json
{
  "acceptance_criteria": [
    "All 6 renamed workspace crates use ambyte* names (ambyte, ambyte-cli, ambyte-collections-model, ambyte-provider-host-wasmtime, ambyte-provider-schema, ambyte-syntax) alongside existing ambyte-oracle and xtask, pinned to Rust 1.100.1.",
    "CLI binary is named ambyte, stdin cap env var is AMBYTE_CLI_MAX_STDIN_BYTES (with no legacy alias fallback), default inline display name is inline.ambyte, and default directory scan selects .ambyte only.",
    "Tree-sitter grammar, TextMate grammars, VS Code extension, and all 35 language fixtures use ambyte/.ambyte with zero remaining tracked *.amblicit files.",
    "Frozen hash-pinned CDDL/pack artifacts, canonical .cbor/.sha256 language goldens, CHANGELOG.md, and name-decision records remain preserved.",
    "cargo xtask verify, cargo test --workspace --all-features, and python3 scripts/tests/changelog_sections_test.py pass on Rust 1.100.1 at exact HEAD with zero unintended behavioral changes."
  ],
  "audience": [
    "Repository maintainer (ambyte-lang/ambyte)",
    "Downstream Rust facade, CLI, and grammar consumers",
    "Contributors with intersecting open pull requests"
  ],
  "authorized_actions": [
    "Read-only repository inspection (working tree and HEAD untouched)",
    "Local execution of cargo xtask verify, cargo test --workspace --all-features, changelog_sections_test.py, CLI probes, and C compile check",
    "Writing case records in $TMPDIR/…",
    "Archiving Baker Street reports to baker-street/pr-548 and posting the top-level report comment on ambyte-lang/ambyte#548"
  ],
  "authorized_tools": [
    "git",
    "cargo (Rust 1.100.1)",
    "python3",
    "cc",
    "gh"
  ],
  "budget": "Focused/standard single-round review sufficient to verify all rename invariants, non-rename hunks, and local verification gates.",
  "capabilities": {
    "bounded_local_execution": true,
    "fresh_subagent_contexts": false,
    "git_push_evidence_branch": true,
    "github_formal_approve_review": false,
    "github_formal_approve_review_reason": "Authenticated GitHub account (flyingrobots) is the author of PR #548; GitHub refuses self-approval.",
    "github_pr_comment": true
  },
  "case_id": "ambyte-pr-548-r1",
  "evidence_locations": {
    "case": "case-out/",
    "holmes": "evidence/holmes/",
    "moriarty": "evidence/moriarty/"
  },
  "execution": "Local macOS arm64 host with Rust 1.100.1 toolchain; scratch outputs confined to $TMPDIR/… subject repository checkout kept clean and untouched.",
  "phase": "final_adjudication",
  "plain": true,
  "requested_decision": "Determine whether ambyte-lang/ambyte#548 at head 59e7d326e268a15331db656ff179b82d458e495a against origin/main (b553eff246371a47eadfd3695072e1487a018dce) is READY to merge.",
  "reviewer_basis": "SEQUENTIAL_SELF_CHECK",
  "scope": "Full diff b553eff246371a47eadfd3695072e1487a018dce..59e7d326e268a15331db656ff179b82d458e495a (509 files, +2937/-3003), PR #548 description/claims, linked issues #367/#368/#547, live-code stale-reference sweep, frozen-artifact verification, local gate execution, and CLI/grammar probes. Excludes downstream repositories (studio#16, desk#101, jim#751, baton#32, echo#1736), Docker-only witness test, Playwright verification script, and local Windows runtime execution.",
  "sealed_basis": {
    "base": "b553eff246371a47eadfd3695072e1487a018dce",
    "commits": [
      "119c7faca19721d0ca4965d4f180b250a2e84691",
      "59e7d326e268a15331db656ff179b82d458e495a"
    ],
    "head": "59e7d326e268a15331db656ff179b82d458e495a",
    "merge_base": "b553eff246371a47eadfd3695072e1487a018dce",
    "repository": "ambyte-lang/ambyte",
    "toolchain": "rustc 1.100.1 (aarch64-apple-darwin)",
    "working_tree": "clean (tracked and untracked untouched)"
  },
  "separation": "Labeled sequential passes (Watson first deposition, Holmes verification, Moriarty falsification, Watson recall, Checker self-check) executed in a single fresh subagent context with no author overlap on PR #548.",
  "target": "ambyte-lang/ambyte#548 (refactor: pin Rust 1.100.1 and rename amblicit crates, CLI, extension, and grammars to ambyte)",
  "tier": "standard",
  "write_directory": "$TMPDIR/…"
}
```

## Findings reckoning

- CRITICAL: 0
- HIGH: 0
- MODERATE: 0
- LOW: 2
- INFORMATIONAL: 0
- UNKNOWN: 0

## Why READY is withheld

```json
[]
```

## Findings

```json
[
  {
    "basis": [
      "SOURCE"
    ],
    "disposition": "FOLLOW_UP",
    "id": "F-1",
    "mechanism": "PR #548 body contains two factual inaccuracies: (1) ## Changelog lists ambyte-oracle as renamed from amblicit and omits ambyte-collections-model (which was renamed from amblicit-collections-model, while ambyte-oracle already had that name on origin/main); (2) ### TL;DR and claim:frozen-artifacts-preserved state that ABI CDDL schemas and compiled .wasm provider digests remain unchanged without scoping .wasm invariance to commit 59e7d326 vs 119c7fac (commit 119c7fac in this PR rebuilt lowerer.component.wasm and verifier.component.wasm on Rust 1.100.1, and docs/abi/ambyte-collections-artifact.cddl updated two comment lines).",
    "notes": "PR-body prose only; editable in-place via gh pr edit without changing HEAD or invalidating checks. Does not affect repository code, tests, builds, or frozen canonical artifacts.",
    "severity": "LOW",
    "sources": [
      "Cargo.toml#5@59e7d326e268a15331db656ff179b82d458e495a",
      "Cargo.toml#9@b553eff246371a47eadfd3695072e1487a018dce",
      "fixtures/providers/components/inventory.json#6-10@59e7d326e268a15331db656ff179b82d458e495a",
      "docs/abi/ambyte-collections-artifact.cddl#7@59e7d326e268a15331db656ff179b82d458e495a",
      "docs/abi/ambyte-collections-artifact.cddl#111@59e7d326e268a15331db656ff179b82d458e495a"
    ],
    "status": "CONFIRMED"
  },
  {
    "basis": [
      "SOURCE"
    ],
    "disposition": "FOLLOW_UP",
    "id": "F-2",
    "mechanism": "Two topic-shelf test plans retain stale Rust 1.96 / dual-matrix (MSRV + stable) descriptions after commit 119c7fac pinned the workspace and CI to Rust 1.100.1 only: docs/topics/rust-standards/test-plan.md (RUST-REQ-009 line 37, RUST-TP-009 line 60) still states Rust 1.96 / 1.96.0 plus stable, and docs/topics/providers/test-plan.md (PROVIDERS-TP-033 line 142) still states both exact MSRV and stable jobs run the inventory check.",
    "notes": "Owning README (docs/topics/rust-standards/README.md), Cargo.toml, CI workflow, and xtask guard test all consistently specify and enforce Rust 1.100.1; contract-check passes all 35 topic shelves.",
    "severity": "LOW",
    "sources": [
      "docs/topics/rust-standards/test-plan.md#37@59e7d326e268a15331db656ff179b82d458e495a",
      "docs/topics/rust-standards/test-plan.md#60@59e7d326e268a15331db656ff179b82d458e495a",
      "docs/topics/providers/test-plan.md#142@59e7d326e268a15331db656ff179b82d458e495a",
      "docs/topics/rust-standards/README.md#23-25@59e7d326e268a15331db656ff179b82d458e495a",
      ".github/workflows/ci.yml#23-24@59e7d326e268a15331db656ff179b82d458e495a",
      "xtask/src/tests.rs#2317-2331@59e7d326e268a15331db656ff179b82d458e495a"
    ],
    "status": "CONFIRMED"
  }
]
```

## Rulings

```json
[
  {
    "id": "RULING-1",
    "ruling": "Both F-1 and F-2 are CONFIRMED LOW findings with FOLLOW_UP disposition. Neither violates a runtime/build/rename acceptance criterion or causes loss of integrity, security, compatibility, or essential intended use. Optional follow-ups below HIGH severity do not prevent scoped READY.",
    "subject": "F-1 and F-2 dispositions under adverse-consequence rule"
  }
]
```

## Path to READY

```json
[]
```

## Batched follow-ups

```json
[
  "F-1",
  "F-2"
]
```

## Probe triage

```json
[
  {
    "attempt": "M-A-1",
    "contract": "All 509 changed files contain only intended renames, Rust 1.100.1 pin, and 4 clippy::map_unwrap_or fixes",
    "disposition": "ARCHIVE",
    "id": "P-1",
    "rationale": "One-time migration diff audit script over b553eff2..59e7d326; not a recurring product invariant."
  },
  {
    "attempt": "M-A-2",
    "contract": "AMBYTE_CLI_MAX_STDIN_BYTES enforces stdin cap while legacy AMBLICIT_CLI_MAX_STDIN_BYTES is ignored, directory scan defaults to .ambyte only, and inline default name is inline.ambyte",
    "disposition": "ARCHIVE",
    "id": "P-2",
    "rationale": "Existing jsonl_cli.rs tests already cover AMBYTE_CLI_MAX_STDIN_BYTES, .ambyte directory selection, and inline.ambyte; adding a permanent test for the deleted legacy env var is unnecessary after single-name migration."
  },
  {
    "attempt": "M-A-3",
    "contract": "grammars/tree-sitter-ambyte/src/parser.c compiles under C11 and exports tree_sitter_ambyte",
    "disposition": "ARCHIVE",
    "id": "P-3",
    "rationale": "One-time verification of the renamed Tree-sitter C symbol; full grammar testing belongs to tree-sitter test."
  }
]
```

## Coverage matrix

```json
[]
```

## Notes

```json
"Fresh-context Baker Street review of ambyte-lang/ambyte#548 at head 59e7d326e268a15331db656ff179b82d458e495a. Valid only for the recorded artifacts, environment, and examined scope. Reassess affected claims when these change."
```

Valid only for the recorded artifacts, environment, and examined scope. Reassess affected claims when these change.
