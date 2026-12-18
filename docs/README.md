# Ambyte Specifications

The current specification set is:

- [Topic Shelves](./topics/README.md): current reference chapters and
  verification plans for landed subsystems. A topic shelf is a contract graph,
  not a proposal: `README.md` says what is true in HEAD, `test-plan.md` says how
  it is verified and where gaps remain, and optional `architecture.md` /
  `rationale.md` files explain machinery and still-relevant tradeoffs.
- [Testing Workflow Topic](./topics/tests/): RED/GREEN development discipline,
  fixture reuse, and local verification workflow.
- [v2 Design Topic](./topics/v2-design/): current HEAD boundary for future
  adapter composition work.
- [Amblicit Name Decision](./design/amblicit-name.md): the rename from Edict to
  Amblicit, its stages, and the current and planned names.
- [Ambyte Name Decision](./design/ambyte-name.md): the name is Ambyte, for the
  language, the compiler and everything else; the rename stages are planned
  and none has landed.
- [Ambyte Language Design](./design/ambyte-language.md): proposed design for
  layout types, views, bit operations, a third cost schedule and typed atoms;
  awaiting approval, nothing implemented.
- [Typed Pipeline Composition RFC](./design/rfc-typed-pipeline-composition.md). Editor’s Edition for composing independently verified pure operations.
- [Typed Pipeline Composition acceptance ADR](./design/adr-typed-pipeline-composition.md). Authorizes the two-stage experimental witness.
- [Ambyte Language Reference Draft](./design/ambyte-language-reference.md):
  draft grammar, layout algorithm, typing, evaluation and cost rules for the
  proposed additions; nothing implemented.
- [Ambyte Executable Cost Model](./design/ambyte-cost-model/README.md): a
  Python model of the proposed cost rules and a 16-way rope, with its tests
  and results; a model of a proposal, not a compiler.
- [The Prices and Boundary Rules of `ambyte-tariff/2`](./design/ambyte-tariff-2-decision.md):
  accepted decision, not yet implemented. A typed atom read costs `5 + n`
  tariff units; an oversized stored value is a language failure. It completes
  Stage B of the [W9 Read Pricing Decision](./design/ambyte-w9-read-pricing-decision.md).
- [The `ambyte-tariff/3` Decision and Effect Key Derivation](./design/ambyte-tariff-3-decision.md):
  accepted decision, not yet implemented. Every event costs `5 + t` for the
  `t` logical bytes it touches; `ambyte-tariff/2` stays as published; the
  adapter maps graph intrinsics' operand paths to C019 key templates.
- [Ambyte Evaluation-Contract Oracle](../crates/ambyte-oracle/README.md): a Rust
  reference evaluator for the draft evaluation contract, its witnesses, results
  and ambiguity log; not the Ambyte implementation.
- [Ambyte Core Semantics v0](./SPEC_ambyte-core-semantics-v0.md): draft
  specification of evaluation, resource accounting and host conformance.
- [Ambyte Evaluation Contract](./design/ambyte-evaluation-contract.md): adopted
  record of what every conforming evaluator must produce identically; the
  normative text lives in Ambyte Core Semantics v0.
- [W9 Read Pricing Decision](./design/ambyte-w9-read-pricing-decision.md):
  accepted decision to price bounded logical payloads with a lookup fee.
- [Echo One Admission Path Decisions](./design/echo-one-admission-path-decisions.md):
  accepted owner decisions on the fourteen open questions of Echo's
  one-admission-path design.
- [Authority Fact Governance Design Note](./design/authority-fact-governance.md):
  non-topic planning note for trusted lawpack and target-profile authorship.
- [v2 Obligation-Closure Design Note](./design/v2-obligation-closure.md):
  non-topic planning note for future adapter composition and
  obligation-closure resolution.
- [Obstruction Strands Design Note](./design/obstruction-strands-v0.md):
  non-topic planning note for future repairable obstruction preservation.
- [Collections and Optics Implementation Rationale](./design/collections-optics-roadmap.md):
  planned contract constraints and merge boundaries for the broader collections
  work and authored Jim rope proof; links to the live GitHub roadmap.
- [Interactive Task DAG](./design/collections-optics-dag/index.html): offline,
  project-colored dependency map of the collections and authored rope roadmap;
  a dated snapshot of native prerequisite edges.
- [Roadmap Visualization Topic](./topics/roadmap-visualization/): current viewer
  behavior and its Python/browser verification plan, separate from the language
  capabilities proposed in the roadmap.
- [Documentation Standards Topic](./topics/documentation/): reader-task page
  types, documentation coverage, examples, and docs-impact rules.
- [Release Roadmap](../ROADMAP.md): scheduled alpha milestones, release gates,
  and the GitHub issue/milestone map.
- [v0.11 Release Notes](./releases/v0.11.0-alpha.1.md): release-prep notes for
  the contract-bundle assembly and canonical Target IR artifact freeze alpha.
- [v0.10 Release Notes](./releases/v0.10.0-alpha.1.md): published notes for the
  first public CLI and structured-diagnostics alpha.
- [v0.9 Release Notes](./releases/v0.9.0-alpha.1.md): published notes for the
  Echo and git-warp Target IR alpha.
- [v0.8 Release Notes](./releases/v0.8.0-alpha.1.md): published notes for
  the minimal effectful compiler-spine alpha.
- [v0.7 Release Notes](./releases/v0.7.0-alpha.1.md): published notes for
  the file-backed authority-facts alpha.
- [v0.6 Release Notes](./releases/v0.6.0-alpha.1.md): published notes for the
  developer-tooling alpha.
- [v0.5 Release Notes](./releases/v0.5.0-alpha.1.md): published notes for the
  Gate C admission-boundary alpha.
- [v0.4 Release Notes](./releases/v0.4.0-alpha.1.md): published notes for
  the target-profile, lowerability, and contract-bundle validation alpha.
- [v0.3 Release Notes](./releases/v0.3.0-alpha.1.md): published notes for
  the compiler-spine, canonical Core encoder, reviewed golden bytes, and exact
  digest alpha.
- [v0.2 Release Notes](./releases/v0.2.0-alpha.1.md): published notes for the
  Core semantic model and normative schema alpha.
- [v0.1 Release Notes](./releases/v0.1.0-alpha.1.md): published notes for the
  first front-end alpha milestone.
- [Release Process Topic](./topics/release-process/): tag-triggered GitHub
  Release publication contract and verification matrix.
- [Review Process Topic](./topics/review-process/): pull request review-bot
  fallback policy for CodeRabbit outages and alternate bot review (CodeRabbit approval temporarily not required).
- [Rust Standards Topic](./topics/rust-standards/): Rust safety, determinism,
  error design, I/O boundary, dependency, generated-artifact, and review policy.
- [Admission Topic](./topics/admission/): typed Gate C admission-boundary checks
  for Edict-owned artifact and invocation evidence semantics.
- [Ambyte Reference Oracle Topic](./topics/ambyte-oracle/): the oracle's
  typed-atom profile under the published `ambyte-tariff/2`.
- [Assurance Topic](./topics/assurance/): optional, hash-bound HOLMES, Watson,
  and Moriarty evidence references at the contract-bundle boundary.
- [Authority Facts Topic](./topics/authority-facts/): JSON and canonical-CBOR
  compiler context facts with digest-bound source identity, normative CDDL, and
  stable load/decode failures.
- [CLI Topic](./topics/cli/): JSONL-only `amblicit` command-line boundary for
  stdin request records, structured stdout/stderr events, and compiler settings.
- [Contract Bundles Topic](./topics/contract-bundles/): typed v1
  participant-neutral bundle and assurance evidence manifest validation.
- [Fixtures Topic](./topics/fixtures/): shared executable fixture corpus and
  reviewed Core golden artifact contract.
- [Numeric Foundation](./topics/numeric-foundation/): the checked Bunny Q32.32
  compiler API and its conformance boundary.
- [Lawpacks Topic](./topics/lawpacks/): lawpack import, direct-adapter, bundle
  reference, and deferred manifest-validation boundary.
- [Lowerability Topic](./topics/lowerability/): typed v1 lowering
  requirements, target-profile facts, and direct-only support classification.
- [Target Profiles Topic](./topics/target-profiles/): typed v1 target-profile
  manifest conformance and runtime-neutral profile validation.
- [Compiler Spine Topic](./topics/compiler-spine/): executable
  source-AST-to-in-memory-Core stage contract for the initial lowerable subset.
- [Core IR Topic](./topics/core-ir/): current contract and verification matrix
  for the `edict.core/v1` semantic model and CDDL schema.
- [Compiler Settings JSON Schema](./schemas/edict.compiler-settings.v1.schema.json):
  stable JSON Schema artifact for `edict.compiler.settings/v1` input records.
- [Compiler Input JSON Schema](./schemas/edict.compiler-input.v1.schema.json):
  stable JSON Schema artifact for `edict.compiler.input/v1` input records.
- [CLI Check Result JSON Schema](./schemas/edict.cli-check-result.v1.schema.json):
  stable JSON Schema artifact for `edict.cli.check-result/v1` stdout records.
- [CLI Diagnostic JSON Schema](./schemas/edict.cli-diagnostic.v1.schema.json):
  stable JSON Schema artifact for `edict.cli.diagnostic/v1` stderr records.
- [CLI Event JSON Schema](./schemas/edict.cli-event.v1.schema.json):
  stable JSON Schema artifact for `edict.cli.event/v1` terminal status records.
- [CLI Info JSON Schema](./schemas/edict.cli-info.v1.schema.json):
  stable JSON Schema artifact for `edict.cli.info/v1` `--help`/`--version` records.
- [Syntax Topic](./topics/syntax/): current contract and verification matrix for
  the Phase 1 `amblicit-syntax` lexer/parser.
- [SPEC - Ambyte Language v1](./SPEC_edict-language-v1.md): source syntax, type
  system, effect rules, Core IR, and language-level canonical value semantics.
- [SPEC - Ambyte Lawpack ABI v1](./SPEC_edict-lawpack-abi-v1.md): lawpack
  manifest and dependency graph, exported types/constants, pure helper and
  semantic effect signatures, proof-only vs runtime-materialized classification,
  typed obstruction payloads, footprint/cost obligations, and target adapters.
- [SPEC - Ambyte Target Profile ABI v1](./SPEC_edict-target-profile-abi-v1.md):
  intrinsic signatures, effect signatures, target lowering, application model,
  verifier ABI, footprint algebra, and cost algebra. Canonical schemas live in
  [`abi/`](./abi/) (`edict-target-profile.cddl`, `edict-authority-facts.cddl`,
  `edict-target-provider.wit`).
- [SPEC - Continuum Contract Bundle v1](./SPEC_continuum-contract-bundle-v1.md):
  participant-neutral contract bundle identity, artifact graph, provenance
  references, canonical CBOR/hash framing, and attestation roles.
- [SPEC - Continuum Admission v1](./SPEC_continuum-admission-v1.md):
  participant descriptors, policy epochs, admission requests, admission
  receipts, capability receipts, and participant-specific decisions.
- [GUIDE - Ambyte Assurance and Transparency](./GUIDE_edict-assurance-transparency.md):
  HOLMES, Watson, Moriarty, transparency logs, nutrition labels, profile diffs,
  relapse fuzzing, the hash ladder, the Aperture Ledger, and the two-lowerer
  trial.
- [REQUIREMENTS - Fixture Constitution](./REQUIREMENTS.md): every normative
  requirement ID, its owner spec, and its positive/negative/golden fixtures.
- [Design Baseline](./DESIGN_runtime-neutral-edict-sha-lock-assurance.md):
  original runtime-neutral Ambyte/SHA-lock design packet retained as
  non-normative context.
- [EXPLAINER - Inside Ambyte](./EXPLAINER_inside-edict.md): a zero-familiarity
  walkthrough of the toolchain as implemented in `crates/`, following the
  `hello-echo` fixture from source through Core IR, Target IR, digests, and the
  provider sandbox, recorded at `e4fa81dd`. Draft; non-normative.
- [Audit - Inside Ambyte claims](./audit/2026-09-10_inside-edict-claims-audit.md):
  the explainer's companion, a dated ledger of where the README's claims ran
  ahead of the code at `e4fa81dd`, how that was measured, and acceptance
  criteria for closing each gap. Draft; non-normative.

Machine-readable ABIs live in [`abi/`](./abi/) and are the single source of
truth for the artifacts they describe; prose JSON in the specs is generated from
them.

## External libraries

[Studio](studio.md) provides music lawpacks and a standalone Rust renderer.
