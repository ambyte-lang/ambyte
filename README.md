# Ambyte

***Use only as declared.***

**A programming language with explicit authority, bounded computation, and deterministic semantics.**

> **ambit** (n.): the scope, extent, or bounds of something.
>
> **Ambyte** (n.): computation within declared bounds.

An Ambyte operation declares what it may observe, what it may change, how much work it may perform, and how it may fail. The compiler checks those declarations against imported law and produces digest-bound artifacts that a runtime can review, admit, and replay.

**Agents can invent new tools without inventing new authority.**

Ambyte is in alpha. Not every specified guarantee is implemented; see [Status](#status).

[Read the book](https://ambyte-lang.github.io/ambyte/) · [Download the PDF](https://ambyte-lang.github.io/ambyte/Ambyte.pdf) · [Book source](book/README.md)

## Why Ambyte?

A function's signature describes its interface, not its authority.

```typescript
async function summarizeThread(threadId: string): Promise<string> {
  const messages = await db.messages.findMany({ threadId });         // unbounded read
  await analytics.track("summarized", { threadId, messages });       // network, with the data
  await db.threads.update({ id: threadId }, { readAt: new Date() }); // write, and the clock
  return summarize(messages);
}
```

The signature says `string → Promise<string>`. It says nothing about how much the function may read, where that data may go, what state may change, or which outside observations shape the result. None of these violates the function's type. They are behaviors its type does not express, so whatever limits them lives outside the signature: review, convention, a sandbox. When an agent writes or calls the function, review may never happen.

A common answer is a fixed catalog of pre-approved tools. Ambyte moves the limit into the definition: an operation reaches effects only through imported, digest-locked law, and the compiler checks every effect the body uses against the profile the intent declares. The same rules apply whether the author is a human, an agent, or another program.

## Hello, Ambyte

[`fixtures/lang/bounds/bounded-hello.ambyte`](https://github.com/ambyte-lang/ambyte/blob/main/fixtures/lang/bounds/bounded-hello.ambyte):

```graphql
package examples.hello@1;

use lawpack hello.optics@1 digest "sha256:0000000000000000000000000000000000000000000000000000000000000000" as hello;

type HelloInput = {
  name: String<max=256>,
};

type HelloReading = {
  message: String<max=512>,
};

intent sayHello(input: HelloInput)
  returns HelloReading
  profile hello.readOnly
  basis none
  budget <= hello.tinyBudget
  where input.name != ""
{
  let message = "hello, " + input.name;
  return { message };
}
```

The zero digest is a fixture placeholder, not the identity of a published lawpack. Building a deployable artifact requires resolving the declared dependencies.

| Clause | Declares | Checked |
| --- | --- | --- |
| `use lawpack … digest` | The law this program runs under, pinned by content hash. | Digest shape is grammar: a malformed one is a parse error. |
| `String<max=256>` | A maximum length for values of this type. | `check` refuses an unbounded scalar. |
| `profile hello.readOnly` | The effects this intent may perform. | At compile, against authority facts from the pinned lawpack. |
| `basis none` | The state or history it reads: none. | `check` refuses an intent with no `basis`. |
| `budget <= hello.tinyBudget` | A ceiling on work. | `check` refuses a missing budget; compile checks static cost against it. |
| `where input.name != ""` | A refinement of the accepted input. | A target ingress obligation: validate before the atomic application begins. The predicate is committed to by the Core IR digest. |

Bounds are arithmetic, not annotations. The compiler derives `String<max=263>` for `"hello, " + input.name`: seven Unicode scalar values from the literal plus at most 256 from the input.

## What refusal looks like

A type with no bound:

```graphql
package examples.unbounded@1;
type Bad = { name: String };
```

```json
{"command":"check","input":{"kind":"source","name":"unbounded.ambyte"},"kind":"UnboundedScalar","schema":"edict.cli.diagnostic/v1","severity":"error","span":{"end":55,"start":43},"stage":"semantic","type":"diagnostic"}
```

There is no warning tier. An unbounded scalar is an error, as is an intent without a `budget` or `basis`.

An effect beyond the declared profile:

```graphql
intent t(input: Input) returns Output
  profile p.readOnly
  basis none
  budget <= p.tiny
{
  target.replace(input.id) else domain.WriteRejected;
  return { id: input.id };
}
```

Given authority facts that class `target.replace` as a write and `p.readOnly` as read-only, compilation fails at type check with `ProfileEffectMismatch`. Given no facts at all, it fails with `MissingContextFact`: `profile` and `budget` are claims, and the compiler invents nothing to resolve them.

## Who checks what

Declaration is not authorization. Verification is not admission. Admission is not execution. Each stage has one owner, and the compiler does not decide whether an operation runs.

```mermaid
flowchart LR
    A["Source"] -->|compiler| B["Core IR\nruntime-neutral"]
    B -->|"compiler, via a pinned target profile"| C["Target IR"]
    C -->|provider| D["Verified package"]
    D -->|target runtime| E["Admission and execution"]
```

| Property | Where it is enforced today |
| --- | --- |
| Every variable-sized scalar bounded; `budget` and `basis` present | `check` |
| Lawpack digest well-formed | Parser |
| Effects within the declared profile | Compiler, given authority facts |
| Static cost within declared budget | Compiler, for bounded loop work, declared helper costs, and source functions. It does not infer every primitive allocation or byte-copy cost. |
| Deterministic Core IR | Compiler: identical source, digests, context facts, version, and options produce byte-identical Core IR |
| Input values fit their types at ingress | Runtime. Compilation alone does not enforce it. |
| Admission and execution | Runtime, such as [Echo](https://github.com/flyingrobots/echo) |
| Authored `footprint` ceiling | Not yet. The clause parses and is not checked. |
| A mapping for every domain-mappable failure | Not yet. Only the mappings the author supplies are checked. |

A successful build is evidence about the compiler and provider checks. It does not prove runtime behavior, and it does not give permission to run.

## Design invariants

| Invariant | Meaning |
| --- | --- |
| No ambient authority | No implicit access to host capabilities. A timestamp is an input; a clock is a capability. Outside observations enter as explicit inputs or through declared effects governed by imported law. |
| Deterministic | All observations that influence computation are explicit. Deterministic compilation is implemented; deterministic execution is the target runtime's obligation. |
| Bounded | Loops walk finite, bounded collections. Recursion is refused. |
| Failure is a value | A domain-mappable effect failure maps to a named obstruction the caller can match. There are no exceptions. |
| Atomic | A conforming target applies an intent as one unit or leaves target state unchanged. |
| Runtime-neutral | Core IR has no nodes, rows, keys, or commits. A target profile owns storage and lowering. |
| Evidence is not authority | Digests and certificates record what was checked. The runtime decides admission. |

The [language specification](https://github.com/ambyte-lang/ambyte/blob/main/docs/SPEC_edict-language-v1.md) states each as a numbered invariant.

## The four bounds

Ambyte's design bounds a computation in four dimensions. Compiler-side authority checking is implemented for the supported subset. The other three are planned.

| Bound | Question | Posture |
| --- | --- | --- |
| **Authority** | *What may I do?* A program uses only its explicit inputs and the law it imports by digest. It proposes a change; the runtime decides whether to admit it. | Compiler-side checks exist. Runtime authorization belongs to the target. |
| **State** | *What may exist?* Things are created by adding them to a collection and deleted by removing them. No raw pointers, no orphans. | Planned |
| **History** | *What was true?* Ask what a reading was at an earlier basis and receive the answer with its evidence. | Planned |
| **Possibility** | *What would become true?* Preview what an operation would change without changing anything. | Planned |

## What Ambyte is not

| Ambyte is not… | The distinction |
| --- | --- |
| A blockchain contract language | Ambyte is designed independently of any ledger, consensus mechanism, or storage model. |
| OPA/Rego | A policy language asks whether an action is allowed. Ambyte states what the operation does, so policy has something real to evaluate. |
| Sandboxed Rust or TypeScript | A sandbox can hide effects behind function names. Ambyte effects are declared, imported, and mapped. |
| A general-purpose language | Ambyte trades unrestricted expressiveness for analyzability. Ambyte states the law that computation must obey. |
| An approval bypass for agents | Authoring an operation confers no right to execute it. |

## Status

**Works today**

- Parser, semantic validation, and the compiler spine to Core IR: pure records, bounded control flow, imported helpers, source functions, and the annotated effect subset.
- Canonical CBOR encodings and digests for Core IR and Target IR, with reviewed golden fixtures.
- Target IR lowering for `echo.dpo@1`, and for `gitwarp.ref_crdt@1` as review artifacts only.
- Provider components in a WASM host with no capabilities and fixed limits.
- Tree-sitter and TextMate grammars, and a VS Code/Cursor extension.
- End to end on Echo at pinned commits: [Hello Echo](https://github.com/flyingrobots/hello-echo/tree/ee45716e8839efa14798b3e9e35c87538f456b25).

**Not yet**

- Lowering of every v1 language feature, and execution of `echo.span-ir/v3` on Echo.
- Footprint ceilings and exhaustive obstruction mapping.
- Trusted authorship of lawpacks and target profiles; participant admission policy.
- State, History, and Possibility.

[`ROADMAP.md`](https://github.com/ambyte-lang/ambyte/blob/main/ROADMAP.md) has the detail. To assess compiler-to-runtime support, use exact commits and producer locks, not release names.

## Getting started

Build the CLI (Rust 1.100.1+, not on crates.io):

```sh
git clone https://github.com/ambyte-lang/ambyte && cd ambyte
cargo build -p ambyte-cli       # produces target/debug/ambyte
```

The CLI reads JSONL requests on stdin and writes JSONL. To reproduce the refusal above:

```sh
printf '%s\n%s\n' \
  '{"schema":"edict.compiler.settings/v1","type":"compilerSettings","operation":"check"}' \
  '{"schema":"edict.compiler.input/v1","type":"compilerInput","kind":"source","name":"unbounded.ambyte","source":"package examples.unbounded@1;\ntype Bad = { name: String };\n"}' \
  | target/debug/ambyte
```

It exits `1` after the diagnostic and a status record. The three operations are `check`, `build`, and `project`; the [CLI topic](https://github.com/ambyte-lang/ambyte/blob/main/docs/topics/cli/README.md) defines each record and exit code.

## Go deeper

- [Language specification](https://github.com/ambyte-lang/ambyte/blob/main/docs/SPEC_edict-language-v1.md): syntax, types, effects, Core IR, invariants.
- [Target profile ABI](https://github.com/ambyte-lang/ambyte/blob/main/docs/SPEC_edict-target-profile-abi-v1.md): what a runtime must declare to accept Ambyte artifacts.
- [Lawpack authoring guide](https://github.com/ambyte-lang/ambyte/blob/main/docs/topics/lawpack-authoring/README.md)
- [Architecture](https://github.com/ambyte-lang/ambyte/blob/main/ARCHITECTURE.md) and the [documentation router](https://github.com/ambyte-lang/ambyte/blob/main/docs/README.md)
- [Contributing](https://github.com/ambyte-lang/ambyte/blob/main/CONTRIBUTING.md)

---

*Apache-2.0 · Part of the [Continuum](https://github.com/flyingrobots/continuum) project.*
