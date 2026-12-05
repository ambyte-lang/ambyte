# Contributing

Ambyte treats tests and fixtures as contract evidence. Before changing behavior,
public APIs, schemas, release workflow, validation rules, compiler stages, or
other durable project contracts, read the testing workflow topic:

- [Testing Workflow](docs/topics/tests/README.md)

Documentation changes follow the same contract-oriented model. Before adding or
rewriting docs, read the documentation workflow topic:

- [Documentation Standards](docs/topics/documentation/README.md)

Rust changes must preserve the project safety and determinism contract. Before
changing public Rust APIs, validation behavior, compiler paths, dependencies, or
generated artifacts, read:

- [Rust Standards](docs/topics/rust-standards/README.md)

Release-prep work follows the repo-local release process, not a generic tag
flow. Before preparing a release branch, read:

- [Release Process](docs/topics/release-process/README.md)
- [Release Runbook](docs/topics/release-process/runbook.md)

Pull request review follows the repo-local review-bot fallback policy:

- [Review Process](docs/topics/review-process/README.md)

The short rule is RED/GREEN:

1. Add or update the relevant topic-shelf `test-plan.md` first.
2. Write the deterministic test or fixture that describes the intended contract.
3. Run the narrowest command and observe it fail.
4. Implement the smallest coherent change that makes the test pass.
5. Run the narrow test again, then `cargo xtask verify` before claiming the
   branch is ready.

The short documentation rule is reader-task first:

1. Decide whether the page is a tutorial, how-to, reference, explanation,
   troubleshooting guide, or contributor guide.
2. Keep that primary job intact instead of making one page serve every reader.
3. Use runnable, illustrative, or abridged examples honestly and label the
   difference when it matters.
4. Keep `docs/SPEC_edict-language-v1.md`, its coupled CDDL, and owning evidence
   current with source-language or Core semantic changes.
5. Update other affected docs with behavior changes, or state `docs-impact: none` with
   a concise rationale.

Pull request bodies for issue work must include GitHub auto-close text such as
`Closes #123` for every issue the PR is intended to close.

## Changelog

Pull requests do not edit `CHANGELOG.md`. Describe the user-visible change in
the PR description's `## Changelog` section instead, as one or more paragraphs
or a Markdown list. For a change with no user-visible effect, write
`none: <reason>`, for example `none: CI configuration only`.

The `PR Changelog` CI check fails when the section is missing or empty, or when
the PR edits `CHANGELOG.md`. Only release-prep branches (`release/*`) in this repository, not in a fork, may edit
`CHANGELOG.md`: the [release runbook](docs/topics/release-process/runbook.md)
runs `scripts/changelog_sections.py` to write the release section from the
`## Changelog` sections of the PRs merged since the previous tag.

Transition: pull requests opened before this rule merged (`EDIT_CUTOFF` in
`scripts/changelog_sections.py`) keep their existing
`CHANGELOG.md` edits and are not rewritten. The existing Unreleased entries stay
until the next release folds them into its section.

The local verification gate is:

```text
cargo xtask verify
```
