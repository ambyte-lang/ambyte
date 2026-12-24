# Can a thread summary send your messages somewhere else?

Try adding a send to [summarizeThread](summary.ambyte). The host supplies three
messages from a thread it has already authorized. The Intent returns an
extract of the opening and latest messages. Given `Ship?`, `private`, and
`Yes`, the output is `Ship?...Yes`. The middle message is omitted from this
extract but remains visible to the Intent. Only pass it data it may see.

## 1. Read the authority

The [lawpack](lawpack.json) exports **zero effects** (`exports.effects: []`).
Its adapter binds the following profile and budget. These are excerpts.

```json
"example.thread@1.extract": {
  "core": "continuum.profile.read-only/v1",
  "semanticEffects": [],
  "budgetObligation": "example.thread@1.extractBudget",
  "targetConfiguration": { "local": "echo-config" }
}
```

```json
"example.thread@1.extractBudget": {
  "maxSteps": 64,
  "maxAllocatedBytes": 4096,
  "maxOutputBytes": 4096
}
```

The empty lists do the work here. A name like `read-only` alone would tell
you little about which reads are available. This Intent receives its data as
input and uses `basis none`. It needs no storage access.

## 2. Attempt a send

Keep the pinned lawpack and change only the body.

```text
  thread.sendMessage(input.opening) else domain.Denied;
  return { summary: input.opening + "..." + input.latest };
```

The failure arm cannot grant authority to call the operation.

## 3. Read the compiler's answer

From the repository root, run

```sh
cargo test -p ambyte-syntax --test summarize_thread cannot_send_messages -- --nocapture
```

The compiler returns this error vector (Rust debug output, unedited).

```text
[
    CompilerError {
        stage: TypeCheck,
        kind: MissingContextFact,
        message: "effect `thread.sendMessage` has no compiler context fact; imported lawpack `example.thread@1` has no authenticated effect exports",
        span: Span {
            start: 433,
            end: 486,
        },
        signature_mismatch: None,
        budget_excess: None,
    },
]
```

This is a missing authenticated export. It fails during type checking,
before any message can be sent. A known effect outside an allowed write
class would be a different error, `ProfileEffectMismatch`.

## Five questions, five independent changes

Run `cargo test -p ambyte-syntax --test summarize_thread`. The
[tests](../../../crates/ambyte-syntax/tests/summarize_thread.rs) author the
manifest, decode the bundle and adapter and check the pinned import. The
positive control evaluates the compiled result with a tiny test interpreter
that accepts only projected fields, string constants and concatenation.
Each negative control inserts one call and requires exactly one type-check
error at that call.

| Could the Intent… | Attempted effect | What enforces the limit here? |
| --- | --- | --- |
| Read the whole database? | `scanDatabase` | Only three bounded input strings are provided. No database effect is exported. |
| Send a message elsewhere? | `sendMessage` | No outbound effect is exported. |
| Modify the conversation? | `editThread` | No write effect is exported. |
| Spend $400 on inference? | `buyInference` | The extract runs locally with no inference effect. |
| Delete the account? | `deleteAccount` | No account effect is exported. |

Each input permits 128 Unicode scalars. The result permits 128 + 3 + 128 = 259.
The three ASCII dots avoid the non-ASCII literal bound discrepancy in
[#554](https://github.com/ambyte-lang/ambyte/issues/554).

## Where the evidence stops

The host must authorize the thread, enforce input bounds and control where
the result goes. This example neither retrieves messages by ID nor prevents
a caller from sending the returned text elsewhere. A paid service would need
a separate [spending policy](https://github.com/ambyte-lang/ambyte/issues/553).

This is a source-to-Core fixture. The verifier, compatibility and corpus
pins are test values. The local adapter configuration is for compiler tests
only. No Echo deployment, ingress enforcement, footprint ceiling or runtime
metering is demonstrated. There is no fallible effect in the accepted body.
