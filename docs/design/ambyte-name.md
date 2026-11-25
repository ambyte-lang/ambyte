# Ambyte Name Decision

Status: accepted decision with staged implementation. No stage has landed.
Until each stage lands, the names it replaces remain the current names. The
[Amblicit name decision](./amblicit-name.md) lists those current names.

This note is agent-written and has not had a human editorial pass.

## Decision

The language and the compiler are named **Ambyte**, pronounced AM-bite. The
owner made the decision on 2026-11-25. The name is currently Amblicit, and it
was Edict before that.

- **Source extension:** `.ambyte`.
- **GitHub organisation:** [`ambyte-lang`](https://github.com/ambyte-lang).
- **Slogan and description:** unchanged from the Amblicit decision.

The term **lawpack** does not change.

## Reasons

1. The language is gaining data defined to the bit and the byte: packed
   structs, bit fields and views of stored bytes. The
   [Ambyte language design](./ambyte-language.md) describes them. The name
   says what the language handles.
2. Ambyte keeps the root of *Amblicit* and is easier to say and spell.
3. Candidates considered and rejected on 2026-11-24 and 2026-11-25:
   - *Ambit*: AMBIT is a pattern-matching language from 1964, and the
     [`ambit` crate](https://crates.io/crates/ambit), an npm package and a
     PyPI package already use the name.
   - *Lyte*: at least three programming languages on GitHub use the name, and
     the `lyte` crate is taken.
   - *Scrypt*: it names a key derivation function (RFC 7914) and an existing
     smart-contract language.
4. Checks made on 2026-11-25:
   - No programming language named Ambyte was found by a web search.
   - `ambyte` returned HTTP 404 from the crates.io and npm registry APIs
     before the placeholders below were published.
   - The GitHub user `ambyte` is an unrelated personal account created in
     2010, which is why the organisation is `ambyte-lang`.

## Known collisions

- The PyPI package [`ambyte`](https://pypi.org/project/ambyte/) is an
  unrelated tool described as "Policy as Code for Data & AI".
- The domains `ambyte.com`, `ambyte.org`, `ambyte.net` and `ambyte.dev`
  resolve to other parties.

Not checked: trademark registries, and whether domains without DNS records are
registered.

## Reserved names

Published on 2026-11-25 as placeholders with no functionality:

| Registry | Name | Version |
| --- | --- | --- |
| crates.io | [`ambyte`](https://crates.io/crates/ambyte) | 0.0.0 |
| npm | [`ambyte`](https://www.npmjs.com/package/ambyte) | 0.0.0 |

The `ambyte-lang` organisation exists and holds no repositories yet.

## Stages

Each stage is one pull request. Each stage leaves `main` in a working state.
These stages replace Amblicit Stage 4: the wire identifiers move from `edict`
directly to `ambyte`, so canonical bytes and downstream consumers change once.

| Stage | Scope | Posture |
| --- | --- | --- |
| 1 | Product prose: the root `README.md`, the specifications and topic shelves where they name the product, and the documentation router | Planned |
| 2 | Package names, the facade library `ambyte`, the CLI binary `ambyte` and the CLI environment variable | Planned |
| 3 | Source extension `.ambyte`, editor grammars and the scope name `source.ambyte` | Planned |
| 4 | Wire identifiers `ambyte.*/vN` as new versions, and the other `edict` values inside canonical bytes | Planned |

Rules for the stages:

- Stage 3 renames file names and editor names only. It follows the Amblicit
  Stage 3 rules for values inside canonical bytes.
- Stage 4 adds new versioned identifiers. Each existing `edict.*/vN`
  identifier keeps its meaning at its existing version. Two names must not
  produce the same canonical bytes.
- Stage 4 changes canonical bytes, digests and golden artifacts. Downstream
  consumers, such as Echo and Jedit, change after Stage 4 merges.
- New capabilities and schedules introduced by the
  [language design](./ambyte-language.md) use the `ambyte.` prefix from the
  start. They do not wait for Stage 4.
- After Stage 1 merges, the repository may move from `flyingrobots/amblicit`
  to `ambyte-lang/ambyte`. A maintainer performs the transfer and updates the
  references in Echo, Jedit and the warpspace in the same pass.

## Planned names

| Surface | Current name | Planned name | Stage |
| --- | --- | --- | --- |
| Crates (packages) | `flyingrobots-amblicit`, `amblicit-cli`, `amblicit-syntax`, `amblicit-provider-schema`, `amblicit-provider-host-wasmtime` | `ambyte`, `ambyte-cli`, `ambyte-syntax`, `ambyte-provider-schema`, `ambyte-provider-host-wasmtime` | 2 |
| Facade library | `amblicit` | `ambyte` | 2 |
| CLI binary | `amblicit` | `ambyte` | 2 |
| CLI stdin-cap environment variable | `AMBLICIT_CLI_MAX_STDIN_BYTES` | `AMBYTE_CLI_MAX_STDIN_BYTES` | 2 |
| Source extension | `.amblicit` | `.ambyte` | 3 |
| Editor scope | `source.amblicit` | `source.ambyte` | 3 |
| Tree-sitter grammar | `amblicit` in `grammars/tree-sitter-amblicit` | `ambyte` in `grammars/tree-sitter-ambyte` | 3 |
| TextMate grammar | `grammars/textmate/amblicit.tmLanguage.json`, name `Amblicit` | `grammars/textmate/ambyte.tmLanguage.json`, name `Ambyte` | 3 |
| VS Code/Cursor extension | package `amblicit-vscode`, language id `amblicit` | package `ambyte-vscode`, language id `ambyte` | 3 |
| Wire identifiers | `edict.*/vN` | `ambyte.*/vN`, new versions | 4 |
| WIT package | `edict:target-provider` | `ambyte:target-provider` | 4 |
| Repository | `flyingrobots/amblicit` | `ambyte-lang/ambyte` | after 1 |

The facade package can take the bare name `ambyte` because the owner holds it
on crates.io. On 2026-11-25 the crates.io API returned HTTP 404 for
`ambyte-cli`, `ambyte-syntax`, `ambyte-provider-schema` and
`ambyte-provider-host-wasmtime`.

## Relationships

| Relationship | Targets |
| --- | --- |
| `refines` | none |
| `supersedes` | [Amblicit name decision](./amblicit-name.md) |
| `depends_on` | [DOCS-REQ-007](../topics/documentation/README.md#durable-decision-discipline) |
| `related` | [Ambyte language design](./ambyte-language.md), [Language specification](../SPEC_edict-language-v1.md), [README](../../README.md) |
