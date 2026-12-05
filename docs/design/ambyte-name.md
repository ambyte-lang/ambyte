# Ambyte Name Decision

Status: accepted decision. The rename is staged. Stage 1 (product prose) has
landed on `main` through #460, and the repository move that follows it has
happened: the repository is `ambyte-lang/ambyte`, and #456 updated the
locators. Stages 2, 3 and 4 have not landed, so the repository still carries
the old spellings listed under [What gets renamed](#what-gets-renamed).

This note is agent-written and has not had a human editorial pass.

## Decision

The name is **Ambyte**, pronounced AM-bite. The owner decided it on
2026-11-25.

| Thing | Name |
| --- | --- |
| The language | Ambyte |
| The compiler | Ambyte |
| The command | `ambyte` |
| Source files | `.ambyte` |
| The repository | `ambyte-lang/ambyte` |

There is one name. The language and the compiler do not have different names,
and no earlier name remains in use beside it.

The term **lawpack** does not change.

## Reasons

1. Ambyte handles data defined to the bit and the byte: packed structs, bit
   fields and views of stored bytes. The
   [Ambyte language design](./ambyte-language.md) describes them.
2. It is easy to say and to spell.
3. One name removes the need to explain which of two names is the language
   and which is the tool.

## Names considered and rejected

Checked on 2026-11-24 and 2026-11-25.

- *Ambit*: AMBIT is a pattern-matching language from 1964, and the
  [`ambit` crate](https://crates.io/crates/ambit), an npm package and a PyPI
  package already use the name.
- *Lyte*: at least three programming languages on GitHub use the name, and
  the `lyte` crate is taken.
- *Scrypt*: it names a key derivation function (RFC 7914) and an existing
  smart-contract language.

## What was checked

- No programming language named Ambyte was found by a web search.
- `ambyte` returned HTTP 404 from the crates.io and npm registry APIs before
  the placeholders below were published.
- The crates.io API returned HTTP 404 for `ambyte-cli`, `ambyte-syntax`,
  `ambyte-provider-schema` and `ambyte-provider-host-wasmtime`.
- The GitHub user `ambyte` is an unrelated personal account created in 2010,
  which is why the organisation is `ambyte-lang`.

Known collisions:

- The PyPI package [`ambyte`](https://pypi.org/project/ambyte/) is an
  unrelated tool described as "Policy as Code for Data & AI".
- The domains `ambyte.com`, `ambyte.org`, `ambyte.net` and `ambyte.dev`
  resolve to other parties.

Not checked: trademark registries, and whether domains without DNS records are
registered.

## Reserved

Published on 2026-11-25 as placeholders with no functionality:

| Registry | Name | Version |
| --- | --- | --- |
| crates.io | [`ambyte`](https://crates.io/crates/ambyte) | 0.0.0 |
| npm | [`ambyte`](https://www.npmjs.com/package/ambyte) | 0.0.0 |

The GitHub organisation [`ambyte-lang`](https://github.com/ambyte-lang) exists
and holds no repositories yet.

## What gets renamed

Every surface below takes the name Ambyte. The left column is the spelling in
the repository today, given so that it can be found and replaced.

| Surface | Spelling today | Ambyte | Stage |
| --- | --- | --- | --- |
| Product prose in the README, specifications and topic shelves | older product names | Ambyte | 1 |
| Crates | `flyingrobots-amblicit`, `amblicit-cli`, `amblicit-syntax`, `amblicit-provider-schema`, `amblicit-provider-host-wasmtime` | `ambyte`, `ambyte-cli`, `ambyte-syntax`, `ambyte-provider-schema`, `ambyte-provider-host-wasmtime` | 2 |
| Library | `amblicit` | `ambyte` | 2 |
| Command | `amblicit` | `ambyte` | 2 |
| Environment variable | `AMBLICIT_CLI_MAX_STDIN_BYTES` | `AMBYTE_CLI_MAX_STDIN_BYTES` | 2 |
| Source extension | `.amblicit` | `.ambyte` | 3 |
| Editor scope | `source.amblicit` | `source.ambyte` | 3 |
| Tree-sitter grammar | `grammars/tree-sitter-amblicit` | `grammars/tree-sitter-ambyte` | 3 |
| TextMate grammar | `grammars/textmate/amblicit.tmLanguage.json` | `grammars/textmate/ambyte.tmLanguage.json` | 3 |
| Editor extension | `amblicit-vscode`, language id `amblicit` | `ambyte-vscode`, language id `ambyte` | 3 |
| Wire identifiers | `edict.*/vN` | `ambyte.*/vN` | 4 |
| WIT package | `edict:target-provider` | `ambyte:target-provider` | 4 |
| Files named after a wire identifier | `docs/SPEC_edict-*.md`, `docs/abi/edict-*.cddl`, `docs/schemas/edict.*.schema.json` | the same names with `ambyte` | 4 |
| Repository | `flyingrobots/amblicit` | `ambyte-lang/ambyte` | after 1 |

## Stages

Each stage is one pull request and leaves `main` working.

| Stage | Scope | Posture |
| --- | --- | --- |
| 1 | Product prose and the documentation router | Landed (#460) |
| 2 | Crates, the library, the command and the environment variable | Planned |
| 3 | The source extension, editor grammars and scopes | Planned |
| 4 | Wire identifiers, the WIT package and the files named after them | Planned |

Rules for the stages:

- Stage 3 renames files and editor names only. It changes no canonical bytes.
- Stage 4 changes canonical bytes, digests and golden artifacts, because a
  wire identifier is part of the bytes it appears in. It introduces each
  `ambyte.*` identifier as a new version. Downstream consumers, such as Echo
  and Jedit, regenerate after it merges.
- Artefacts that are frozen are not rewritten. Echo's `echo.dpo@1` profile and
  the catalogs it pins keep the bytes they have, old identifiers included,
  until Echo retires them. This is the only place an old spelling outlives
  the rename, and it is data inside frozen bytes, not a name in use.
- Every identifier added by new work uses `ambyte.` from the start and does
  not wait for Stage 4.
- After Stage 1 merges, the repository moves to `ambyte-lang/ambyte`. A
  maintainer performs the transfer and updates the references in Echo, Jedit
  and the warpspace in the same pass.

## Relationships

| Relationship | Targets |
| --- | --- |
| `refines` | none |
| `supersedes` | [The previous name decision](./amblicit-name.md) |
| `depends_on` | [DOCS-REQ-007](../topics/documentation/README.md#durable-decision-discipline) |
| `related` | [Ambyte language design](./ambyte-language.md), [README](../../README.md) |
