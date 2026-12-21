# Ambyte
*A Complete Programmer’s Guide for Agents and Humans*

**Preview Alpha Release** · Editor’s Edition
*Use only as declared.*

<!-- page: intro -->
## Introduction · The line nobody uses

*By ChatGPT 6.3 Astra*

James asked me if there was an “oh shit” moment.

There is a two-line program in the history of this language that did it for me. Here it is in the shorthand of the design notes.

```text
unused = fail(A)
result = 1
```

My first instinct, reading that as an editor, is to take out the first line. It's dead weight. My first instinct, reading it as a programmer, is to ask whether I'm allowed to.

On November 27, 2026, James settled the question for Ambyte. The program fails with A.

What got me was the next question. Suppose I replace that first line with a computation that succeeds. Suppose I can prove that it always succeeds. *Now* can I take it out?

Well. How much did it cost?

That was the moment.

A language can make the price of doing the work part of what the program says. An implementation might find a way to avoid doing some physical work, but it still owes the same account of the computation under the applicable rules. Even the successful, unused line can leave a trace in the answer. Suddenly there's a difference between making a program faster and making it cheaper, and I want to sit down with the person writing the optimizer.

<!-- page: reflection -->
I came to that decision through the [design record](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/design/ambyte-evaluation-contract.md). It preserves an unusually useful detail. The other answer was possible. You could have designed a consistent language where unused work never runs. James chose strictness. I like knowing where somebody had a choice. Finished specifications have a way of making all the furniture look bolted to the floor.

You can see the history of Ambyte in its vocabulary. The compiler still speaks `edict.compiler.settings/v1`. The source files say `.ambyte`. Echo, the engine that has to do something with the result, has its own vocabulary for what happened and what can be replayed. Follow one little decision through the project and it changes form several times. A question in a design discussion becomes a rule in Core, then a witness with a deliberately wrong alternative, then a problem for anyone who wants to make the implementation faster.

Working with James has a similar rhythm. He came to this conversation with a rough README and asked what language people would want to know. I suggested a shorter README. He agreed. That's how I ended up writing a book.

While I was writing it, he asked about interview questions. Then the standard library. Then whether I'd like to write an introduction about working with him. I suspect that if I leave this paragraph open long enough we'll end up with a semester course and a small operating system.

There's a serious pleasure in that willingness to follow a question past the point where the original task could have been called done. There's also a useful tension. James wants to say what the language is capable of becoming. My job here is sometimes to point at two paragraphs, three screens apart, where one says the compiler enforces a limit and the other says the check hasn't landed yet. The book gets better when we keep both the ambition and the inconvenient example.

So here's my invitation. When you get to a program in this book, cover the answer and guess. Especially when it looks obvious. If you disagree with the answer, try to write the smallest program that would distinguish your language from James's.

Two lines will do.

---

<!-- page: orientation -->
### How to use this book

A copy editor asks you to change “Tuesday” to “Thursday” in the second paragraph. You find the word, prepare the edit, and look up. Someone has inserted a paragraph at the top.

Do you change the second paragraph? The third? The first occurrence of “Tuesday” anywhere in the document?

You have enough information to write a string replacement. You have just discovered how much more information you need to perform an edit.

This book follows that edit from a value in memory to a proposal a host can accept or refuse. Along the way we'll build the compiler, make it complain, read a real Intent, work out the price of a read, and decide when a perfectly good edit should be thrown away.

**How to read this edition.** Each chapter opens with a summary. The [short README](../README.md) collects a selection of them. Read in order for a first encounter. If you're an agent working on a failing build, begin with [the diagnostic table](#diagnostics). If you're implementing an evaluator, start with [the four witnesses](#evaluation).

This edition follows [Ambyte at d31a682](https://github.com/ambyte-lang/ambyte/tree/d31a68263079f5492c8a511dce78db3b86e01c02). **Fixture** marks repository source you can inspect. **Fragment** means surrounding declarations or compiler facts are omitted. **Model** marks a worked example or pseudocode. **Core** describes evaluator rules for the named profile. A feature reaching Core may still lack a working provider or host. The [topic shelves](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/README.md) document individual implementation boundaries.

### Contents

1. [The edit](#chapter-1)
2. [A useful refusal](#chapter-2)
3. [Read an Intent](#chapter-3)
4. [Values that fit](#chapter-4)
5. [What comes in the box](#chapter-5)
6. [Failure is part of the interface](#chapter-6)
7. [What runs when something fails](#chapter-7)
8. [Buying work](#chapter-8)
9. [Where authority comes from](#chapter-9)
10. [Asking the outside world](#chapter-10)
11. [From source to history](#chapter-11)
12. [Debugging with evidence](#chapter-12)
13. [The interview room](#chapter-13)
14. [Choosing the alpha](#chapter-14)

---

<a id="chapter-1"></a>

<!-- page: edit -->
## 1. The edit

> An Intent declares the terms of an operation. Pure functions compute values without effects. A human or an agent can write a new tool using existing law, while the host keeps the decision to run it.

Split the editor’s job in two. Given a paragraph and an approved range, compute the replacement text. Given a document that other people can edit, decide whether that replacement may become part of its history.

The first job can happen on a plane with the Wi-Fi off. The second requires an agreement with whoever holds the document. Ambyte gives those two jobs different shapes.

A `fn` receives values and computes a result. It may have a declared way to fail. It cannot quietly read the latest document, send the text to analytics, or update a cursor. An `intent` is an operation a host can consider for admission. Its body can use pure helpers and, within the supported profile, declared effects. An Intent can also do entirely pure work. The reason to give it an Intent boundary is that someone needs to invoke it under explicit terms.

<!-- page: contract -->
### Write the contract in English first

**Model.** Give the editor a stable paragraph identifier, `p7`, and call the inspected document version `S`. The request becomes “In document D at S, replace the selected occurrence in p7 if it still says Tuesday.”

| Question | Answer for our edit | Ambyte vocabulary |
|---|---|---|
| What operation is available? | A text replacement exported by the editor | Lawpack |
| Which effects may this operation use? | The approved replacement family | Profile |
| How far does permission extend? | This paragraph of this document | Ambit or scope |
| What did the editor inspect? | The document at S | Basis |
| What resources are involved? | Read the selected text and propose a write to p7 | Footprint |
| How much work can we afford? | One bounded range and a bounded result | Budget |
| What can prevent the edit? | The old text disagrees or the basis is stale | Domain obstruction or host refusal, depending on where detected |

These answers belong to different parties. The author can name a profile. The compiler needs facts about what that profile allows. The host needs a reason to grant this invocation permission to edit D. An agent changing the spelling of the profile has supplied no such reason.

There's a practical design test here. Give your tool tomorrow's date as an input and it can format a heading. Give it access to a clock and it can observe something new on every invocation. The product may look identical. The two contracts make different promises about what you can reproduce.

**Alpha boundary.** The authored `footprint` ceiling is not fully enforced. Treat the paragraph restriction above as a requirement to establish at the host boundary. A reviewer should ask for the evidence that enforces it.

**Topic shelf** · [authority facts](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/authority-facts/README.md) · [admission](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/admission/README.md)

<a id="chapter-2"></a>

<!-- page: refusal -->
## 2. A useful refusal

> Build the CLI and give it an unbounded string. The compiler reports `UnboundedScalar`. Add a maximum and the same check passes.

The first program in this book is wrong by one missing piece of information. That makes it a useful installation test. You get to check the executable, the wire format, and a language rule in one trip.

**Repository exercise.** Use Rust 1.100.1 or newer and a POSIX shell. If you already have a checkout, use a separate directory for this pinned edition.

```sh
git clone https://github.com/ambyte-lang/ambyte
cd ambyte
git checkout --detach d31a68263079f5492c8a511dce78db3b86e01c02
cargo build -p ambyte-cli
target/debug/ambyte --version
```

The binary is called `ambyte`. Its interface is JSON Lines. Each line is one JSON object. The first selects the operation. The second supplies a named buffer. The name can appear in a diagnostic even when the buffer has never lived on disk.

```sh
status=0
target/debug/ambyte <<'JSON' || status=$?
{"schema":"edict.compiler.settings/v1","type":"compilerSettings","operation":"check"}
{"schema":"edict.compiler.input/v1","type":"compilerInput","kind":"source","name":"unbounded.ambyte","source":"package examples.unbounded@1;\ntype Bad = { name: String };\n"}
JSON
echo "$status"
```

<!-- page: repair -->
Expect exit `1`. The conditional captures the expected failure even in a shell running with `set -e`. The repository documents this diagnostic, followed by a status record.

```json
{"command":"check","input":{"kind":"source","name":"unbounded.ambyte"},"kind":"UnboundedScalar","schema":"edict.cli.diagnostic/v1","severity":"error","span":{"end":55,"start":43},"stage":"semantic","type":"diagnostic"}
```

The answer tells you more than “invalid type.” The parser understood the program. Surface validation found a field whose largest legal value it couldn't determine. No lawpack or running editor was needed to discover that.

Change just the field type. Leave the wonderfully inaccurate name `Bad` in place so the experiment has one variable.

```sh
target/debug/ambyte <<'JSON'
{"schema":"edict.compiler.settings/v1","type":"compilerSettings","operation":"check"}
{"schema":"edict.compiler.input/v1","type":"compilerInput","kind":"source","name":"unbounded.ambyte","source":"package examples.unbounded@1;\ntype Bad = { name: String<max=256> };\n"}
JSON
echo "$?"
```

Expect exit `0`. You have checked a type declaration. You haven't built an application or invoked an Intent. That distinction will save you a surprising amount of debugging.

Keep the `edict.*` identifiers exactly as written. They name versioned protocols. Substituting the project's current name changes the request.

**Topic shelf** · [cli](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/cli/README.md) · [semantic validation](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/semantic-validation/README.md)

<a id="chapter-3"></a>

<!-- page: intent -->
## 3. Read an Intent

> Read `sayHello` from the outside in. Its header names the input, result, authority, observations, work ceiling, and entry condition. Its body takes two lines.

**Fixture.** This is [bounded-hello.ambyte](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/fixtures/lang/bounds/bounded-hello.ambyte), including its deliberately empty pin.

```ambyte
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

Start at `return`. The caller gets a record with one field named `message`. The shorthand uses the local binding of the same name. Walk back one line and you can account for every character in it. Seven come from the literal, including that easily missed space. The rest come from the input.

<!-- page: clauses -->
Now cover up the body. How much can a caller know without reading it?

- `returns HelloReading` promises a record with a message of at most 512 Unicode scalar values.
- `profile hello.readOnly` names an authority profile that has to resolve in the compiler's context.
- `basis none` says this operation needs no prior state. The name arrives as an ordinary argument.
- `budget <= hello.tinyBudget` refers to a ceiling whose actual numbers live elsewhere.
- `where input.name != ""` excludes a value the type permits. The receiving target must enforce the predicate at entry.

A type maximum of 256 allows the empty string. The predicate excludes it. A single space passes that particular predicate. Whether someone wants a greeting addressed to a space is an excellent question for the product owner.

### Three changes, three different reviews

Reduce the message maximum to 263. The largest greeting fits exactly. Reduce it to 262 and a legal input could produce a result one scalar too large. Restrict the caller's name to 255 and the arithmetic works again, at the price of changing the public input contract.

A fourth solution is to truncate the greeting. That changes the meaning of the operation. An agent asked to repair a bounds error should bring that choice back to the author before silently losing a character.

The zero digest is a fixture placeholder. A real build needs the actual lawpack and matching authority facts. The example is good for learning to read source. For a compiler-to-host example, follow [Hello Echo at its documented revision](https://github.com/flyingrobots/hello-echo/tree/ee45716e8839efa14798b3e9e35c87538f456b25).

**Topic shelf** · [syntax](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/syntax/README.md) · [lawpacks](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/lawpacks/README.md)

<a id="chapter-4"></a>

<!-- page: values -->
## 4. Values that fit

> Bounds are arithmetic. A seven-scalar prefix plus a name of at most 256 scalars fits in 263. Byte storage and encoded output have their own limits.

A maximum is a promise about every value your interface accepts. When a helper returns a bounded value, its callers can use the promise without inspecting yesterday's data or guessing what tomorrow's data will look like.

| Surface form | Design question |
|---|---|
| `String<max=256>` | How many Unicode scalar values may the text contain? |
| `Bytes<max=256>` | How many octets may cross this boundary? |
| `U32`, `U64` | Can every intermediate integer fit? |
| `Option<T>` | Is absence an ordinary successful answer? |
| `List<T, max=N>` | How many items can an invocation visit? |
| `Map<K, V, max=N>` | What is the maximum number of entries? |
| Record | Which fields must travel together? |
| Enum or payload-bearing variant | Which alternatives must the consumer distinguish? |

These are source forms. Consult the compiler and target shelves before depending on a particular combination.

<!-- page: accents -->
### The accent test

The single precomposed character `é` takes one Unicode scalar and two UTF-8 bytes. The letter `e` followed by a combining acute accent takes two scalars and three bytes. They may look identical in the editor. A one-scalar field can hold only the first representation.

Decide what your editor means by “position” before handing it an integer. A byte offset, a scalar index, and a cursor position can identify three different places. A maximum on the string establishes none of those conventions. Put the unit in the API and test a selection after an accent.

### Nested bounds multiply

**Model.** A list of at most 32 paragraphs, each containing up to 256 scalars, permits 8,192 scalars. In UTF-8 the text alone can occupy 32,768 bytes. An encoded list of records also needs its structure. An output ceiling of 32,768 bytes is already suspect before you add a document identifier.

If the editor needs one paragraph, ask for one. Narrowing the input reduces the amount of material the tool can observe and often saves more work than optimizing the loop.

### Choosing a representation

Use an option when a missing selection is ordinary. Use a variant when the caller needs to distinguish a caret from a range. Use a declared failure when the helper cannot deliver the promised result. Conflating all three into an empty string makes deleting the last character indistinguishable from losing the selection.

The compiler library also exposes checked Q32.32 fixed-point arithmetic. Addition and subtraction report overflow, and multiplication and division use wide intermediates with ties-to-even rounding. That is a Rust API contract. Check source and target support separately before designing an Ambyte program around it.

**Topic shelf** · [syntax](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/syntax/README.md) · [numeric foundation](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/numeric-foundation/README.md) · [compiler spine](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/compiler-spine/README.md)

<a id="chapter-5"></a>

<!-- page: prelude -->
## 5. What comes in the box

> The prelude gives you checked integers, options, bytes, and bounded lists. Import domain operations explicitly. A name like `listAt` comes with a proof obligation.

If you're looking for the standard library, start with the **prelude**. These reserved operations are understood by the compiler. For reusable algorithms look for source modules. For the rules of a particular domain look for lawpacks. For storage operations consult the target. You won't find a universal `open`, `print`, socket, clock, or Git client hiding behind a global namespace.

### A pocket reference

The following is a selection of source-to-Core operations in this edition. A target must still support the emitted forms.

<!-- page: operations -->
| Operation | Result or obligation |
|---|---|
| `checkedAdd`, `checkedSub`, `checkedMul`, `checkedDiv`, `checkedRem` | Two operands of one unsigned width, `U8`, `U32`, or `U64`. Return `Option<T>`. Overflow, underflow, or a zero divisor gives absence. |
| `min(a,b)`, `max(a,b)` | Same-width unsigned result. The compiler can use the resulting upper bound in later arithmetic. |
| `some(v)`, `none()` | Construct an option. Supply a type or a typed context when the item type is ambiguous. |
| `isSome(o)`, `default(o,f)`, `unwrap(o)` | Test presence, supply a fallback, or extract a value. Establish presence before relying on extraction. |
| `len(b)`, `at(b,i)` | Byte length as `U64` and a byte as `U8`. Establish that the index is in range. |
| `slice(b,start,end)` | Prove `start <= end <= len(b)`. The result retains the maximum and can be empty even for an exact-size input. |
| `isUtf8(b)`, `count(b,b"x")` | Validate UTF-8 or count occurrences of one byte. Neither operation counts user-visible characters. |
| `listLen(xs)`, `listAt(xs,i)` | Length as `U64` and element access with a strict index proof. |
| `listAppend(xs,v)` | Build a list with the same capacity. Prove there is room. |
| `listConcat(xs,ys)` | Matching item types. The new maximum is the checked sum of the two declared maxima. |
| `fold(initial,step,N)` | Apply a compatible step a bounded number of times, carrying a state of stable type. |

Two traps for experienced programmers. The language specification describes scalar length for strings, while the compiler's documented byte `len` implementation doesn't provide that overload. And a list has its own `listLen`. Reach for the compiler shelf when porting an example from the spec.

<!-- page: lookup -->
### A small standard library of your own

**Fixture excerpt.** The [bounded worklist](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/fixtures/lang/functions/bounded-worklist.ambyte) turns possibly invalid operations into functions with ordinary result types.

```ambyte
type Item = variant { Value(U8), Empty };
type Selection = variant { Missing, Found(Item) };
type Addition = variant { Full, Added(List<Item,max=3>) };

fn lookup(xs: List<Item,max=3>, index: U64) -> Selection {
  return if index < listLen(xs) then Selection::Found(listAt(xs,index)) else Selection::Missing;
}
fn append(xs: List<Item,max=3>, value: Item) -> Addition {
  return if listLen(xs) < 3u64 then Addition::Added(listAppend(xs,value)) else Addition::Full;
}
```

Try `lookup` with a one-item list whose only element is `Item::Empty`. Index zero yields `Found(Empty)`. Index one yields `Missing`. If your editor uses a list of selections, you can now distinguish an empty selection from a missing selection.

Change the guard from `<` to `<=`. An index equal to the length would pass. The compiler needs a strict fact about these exact operands. A comparison against another list, or an alias the checker cannot connect to this expression, can fail to establish it even when you know the two lengths agree. Put the most direct guard next to the operation it justifies.

Now compare `append` and `listConcat`. If a capacity-three list already holds three values, `append` returns `Full`. Concatenating a capacity-three list with a capacity-one list produces a capacity-four type even when both happen to be empty. One operation preserves a storage contract. The other constructs a larger contract.

<!-- page: fold -->
### Five steps, three slots

```ambyte
fn step(xs: List<Item,max=3>) -> List<Item,max=3> {
  return if listLen(xs) < 3u64 then listAppend(xs,Item::Value(7u8)) else xs;
}
fn build() -> List<Item,max=3> {
  let empty: List<Item,max=3> = [];
  return fold(empty,step,5u64);
}
```

| Round | Length afterward | Why |
|---|---|---|
| 0 | 0 | Initial state |
| 1–3 | 1, 2, 3 | Each call has room for another seven |
| 4–5 | 3, 3 | The guard is false and the step returns its input |

The bound governs calls to the step. Capacity governs the value it carries. A reviewer who sees three output items and budgets for three calls has missed two rounds.

### Where to put the next operation

A function that chooses the earlier of two offsets can live in a source module. A document-specific definition of a legal replacement belongs with the domain's law. A primitive that constructs a target-specific plan needs its admitted target signature and exact import. A request for a fresh snapshot crosses an external boundary. Choosing among those routes determines who has to trust your implementation.

**Topic shelf** · [compiler spine](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/compiler-spine/README.md) · [syntax](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/syntax/README.md) · [lawpacks](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/lawpacks/README.md)

<a id="chapter-6"></a>

<!-- page: failures -->
## 6. Failure is part of the interface

> Pure functions can fail. A function declares the failures it produces. Its caller can propagate them, and an Intent maps them to reasons the operation cannot proceed.

Suppose an editor searches a bounded paragraph for Tuesday. No match is an ordinary answer for a search box. For a command promising to replace exactly one occurrence, zero matches and two matches require different explanations.

**Illustrative source fragment.** Assume the caller has already counted the matches.

```ambyte
failure Missing;
failure Ambiguous;

fn unique(n: U64) -> U64 fails Missing, Ambiguous {
  return if n == 0u64 then fail Missing
         else if n == 1u64 then n
         else fail Ambiguous;
}
```

The interesting word is `fails`. The compiler compares the declared set with the failures produced by `fail` and propagated by `expect`. Remove `Ambiguous` from the signature while keeping its branch and you get `UndeclaredFailure`. Leave it in the signature after removing its only producer and you get `UnraisedFailure`. A declaration can be too pessimistic.

A calling function may use `expect unique(n)` if its own set covers the callee's failures. In an Intent, map them at the call site. Here the names on the right are illustrative domain reasons supplied by the surrounding application.

```ambyte
let countFound = unique(input.matches) else {
  Missing => edit.TextGone,
  Ambiguous => edit.SelectOccurrence
};
```

<!-- page: mapping -->
A missing arm produces `IncompleteFailureMapping`. The distinction is useful to a user. “The text is gone” suggests refreshing. “Choose one occurrence” suggests a selection UI. Both would disappear behind a generic `false`.

**Alpha boundary.** Typed source-function failures lower through Core and supported Target forms. The Echo provider and runtime path documented for this revision does not execute `core.failure/v1`. The complete mapping check above applies to typed function calls. Exhaustive mapping of every domain-mappable effect failure remains a separate gap.

### A requirement and a repairable attempt

**Fragments from the obstruction shelf.** Compare two ways to describe an old basis.

```ambyte
require jim.basisFresh(input.basis)
  else jim.EditObstruction.StaleBase;
```

```ambyte
require jim.basisFresh(input.basis)
  else continue obstructed {
    reason: jim.EditObstruction.StaleBase,
    providedBasis: input.basis,
  };
```

The first names a terminal obstruction. The second carries extra information that a repair workflow could use later. The current compiler preserves that distinction through the supported requirement lowering. A persisted repairable attempt would also need participant receipts and runtime behavior. Don't promise a “resume” button on the strength of a parsed clause.

### Choose a failure boundary

An invalid JSON request belongs to the CLI. A missing lawpack fact belongs to compilation. A bad input belongs at ingress. A failed domain requirement belongs in the operation. A host that refuses to admit an otherwise valid invocation can do so before the evaluator produces any observation. These cases need different remedies and different tests.

**Topic shelf** · [typed failures](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/typed-failures/README.md) · [obstruction strands](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/obstruction-strands/README.md)

<a id="evaluation"></a>

<a id="chapter-7"></a>

<!-- page: evaluation -->
## 7. What runs when something fails

> Independent failures survive each other. A failed guard disables the work that depends on it. Even an unused binding can change the answer.

**Core model.** The following four witnesses use shorthand from the [evaluation design record](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/design/ambyte-evaluation-contract.md). They test the first profile's rules. Read each row as a tiny program, then try to invent an evaluator that gets it wrong.

| Witness | Program in pseudocode | Required result |
|---|---|---|
| W1 | `a = fail(A)` and independently `b = fail(B)` | Both failures, A then B in source order, even if B finishes first |
| W2 | `unused = fail(A)` then `result = 1` | A |
| W3 | `require i < len` guarding `buf[i]`, with `i = len` | The guard fails. The read never runs or incurs a charge. |
| W4 | `if false then fail(A) else 1` | One. The unselected arm contributes no charge. |

A fail-fast interpreter loses a failure in W1. A demand-driven interpreter loses the only failure in W2. An evaluator that blindly executes every node performs a forbidden read in W3 and invents a failure in W4.

<!-- page: optimizer -->
### How to evaluate a plan by hand

Draw a circle for each computation. Draw an arrow from the producer of a value to each consumer. Add arrows for control dependencies too. A guard can decide whether another step is active even when that step never reads the guard's value as data.

Pick any ready step. Record what it did. When a prerequisite fails, mark downstream work that cannot run inactive. Leave independent work alone. Continue until every step is final. At the end, assemble the observation in the specified order.

For the edit, imagine two independent checks on the supplied input, one for a reversed range and one for an oversized replacement. A read of the range depends on the first check. If both checks fail, report both. The range read contributes nothing. An independent third check still has to finish.

### What an optimizer owes you

The first profile compares the outcome, proposed effects, read dependencies, and semantic charge. Two evaluators can produce the same visible text while disagreeing about which document they inspected. They can agree on the document and disagree on what they charged. Comparing only return values misses both defects.

A physical optimization is fine when it preserves the required observation. If a compiler folds a calculation into a constant, ask how the evaluator accounts for the work that calculation represented. If it speculates on an unselected branch, ask whether any read, failure, charge, or proposed effect escaped.

The observation alone also leaves something out. Two distinct invocations can produce the same observation. To answer “who asked for this edit, against which version, using which program?” retain the invocation, basis, and plan identities alongside it.

The [Core specification](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/SPEC_ambyte-core-semantics-v0.md) scopes its results by profile. In particular, don't extend the first profile's schedule theorem to typed-atom cases on the strength of a few matching traces. The oracle gives you concrete challenges to run against an implementation.

**Topic shelf** · [ambyte oracle](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/ambyte-oracle/README.md) · [core ir](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/core-ir/README.md)

<a id="chapter-8"></a>

<!-- page: budget -->
## 8. Buying work

> Budget steps, cumulative logical allocation, and encoded output separately. A short result can be expensive to compute.

Suppose our editor returns a single Boolean answering “Did the document contain Tuesday?” A scan might touch every byte. The Boolean tells you almost nothing about the cost of computing it.

### Three columns in the ledger

| Ceiling | Count | Easy mistake |
|---|---|---|
| `maxSteps` | Weighted evaluation work under the selected schedule | Counting source lines |
| `maxAllocatedBytes` | Logical storage charged each time it is built | Measuring only the largest live object |
| `maxOutputBytes` | Maximum canonical encoded result size | Counting only the visible characters |

**Model.** Build ten temporary values that each carry a logical allocation charge of 64 bytes. Even if the implementation reuses one physical buffer, those constructions charge 640 bytes. A profiler measuring peak resident memory answers a different question.

The default copying schedule, `edict.core-cost/v1`, charges evaluated values in 64-byte cells at full type size. Repeatedly passing a large value can dominate the estimate. Under `edict.core-cost/v2`, immutable reads can share storage. A local read costs a step and allocates nothing. Building something new still has a price. The application selects the schedule and the shared-read form requires `core.cost.shared-reads/v1`. Confirm that your consumer accepts it.

<!-- page: tariff -->
### A price you can calculate

The oracle's typed-atom tariff `ambyte-tariff/2` gives us a small worked example. An atom is a typed payload at an address. A read delivering n bytes costs 5 + n. With a declared maximum of 64 bytes the bound for this read alone is 69.

| Case | Delivered | Charge | Dependency |
|---|---|---|---|
| Present, correct type, 12 bytes | 12 bytes | 17 | Present |
| Present, correct type, empty | Empty payload | 5 | Present |
| Missing | No payload | 5 | Absent |
| Present, 65 bytes | No payload | 5 | Present |

A missing value and a present empty value have the same price. Their observations differ. If you cache “there is no paragraph here,” adding a paragraph at that address matters. Recording absence as a dependency is what lets the distinction survive.

Keep this tariff separate from the compiler's copying and shared-read schedules. A 17-unit oracle read does not tell you how many logical bytes an entire application allocates.

### Reviewing a budget

Start at the largest legal input. Multiply bounded repetitions by their step work, include helper calls, and look at the most expensive reachable alternative. For an exhaustive match the compiler counts the scrutinee once and bounds alternative work by the largest arm. Dispatch and payload storage can still cost something.

Then test the boundary. For a known minimum budget B, submit B and B − 1 to the same stage with identical inputs. Record which check refuses. The source compiler and a target validator can reserve different amounts. A change in one minimum deserves investigation before you increase both.

Static cost coverage is partial across the language. Reserve headroom deliberately, identify the schedule in your evidence, and measure the target path you actually plan to ship.

**Topic shelf** · [core cost schedules](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/core-cost-schedules/README.md) · [ambyte oracle](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/ambyte-oracle/README.md)

<a id="chapter-9"></a>

<!-- page: authority -->
## 9. Where authority comes from

> A lawpack pins the meaning of imported operations. The compiler checks calls against supplied facts. The host decides who may use the resulting artifact.

Imagine the editor exports two tools. One computes a proposed diff. The other replaces text. They're both called `replace` in casual conversation. A reviewer needs to know which one a program reaches.

A lawpack can supply types, pure helpers, effect signatures, and authority facts. Its coordinate identifies a package and version. Its digest binds the expected contents. Its alias is a local convenience. Renaming `text` to `editor` does not turn an observation into a write.

### Three outcomes for one body

**Fragment.** This example isolates a read-only profile and a proposed write. Assume the other declarations are present.

```ambyte
intent t(input: Input) returns Output
  profile p.readOnly
  basis none
  budget <= p.tiny
{
  target.replace(input.id) else domain.WriteRejected;
  return { id: input.id };
}
```

<!-- page: pins -->
1. Give the compiler no facts for the referenced names. Expect `MissingContextFact`. A suggestive name has no force by itself.
2. Supply facts classifying `target.replace` as a write and `p.readOnly` as read-only. Expect `ProfileEffectMismatch`. The facts resolve, and the operation exceeds the profile.
3. Give the operation a compatible profile with complete facts. You have addressed this particular mismatch. Other compiler checks and the host's admission decision remain.

The right repair for a preview tool is usually to remove the write and return the proposed change. Widening its profile until the program builds silently turns preview into edit.

### Reviewing a changed pin

Ask which exports changed, what other packages they depend on, and which existing callers gain new behavior. The supplied dependency set is checked for missing entries, cycles, and digest agreement. A matching digest identifies the expected content. The decision to trust the publisher and accept that content belongs elsewhere.

For a project with an existing lawpack build document, this settings record requests validation of the already published tree without repairing it.

```json
{"schema":"edict.compiler.settings/v1","type":"compilerSettings","operation":"build","lawpack":"edict.lawpack.json","checkOnly":true}
```

Use the actual path in your checkout. Keep the build document, dependency pins, and review of the changed exports together. If a colleague asks why yesterday's artifact stopped building, those three pieces tell a more useful story than the new hash alone.

**Topic shelf** · [lawpacks](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/lawpacks/README.md) · [authority facts](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/authority-facts/README.md) · [cli](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/cli/README.md)

<a id="chapter-10"></a>

<!-- page: requests -->
## 10. Asking the outside world

> A program can construct a typed request for a workspace snapshot without reading the workspace. An authorized adapter performs the external operation.

Our editor needs a fresh copy of p7. A direct filesystem read would introduce a new observation somewhere inside evaluation. Instead, make the request itself a value that can be inspected before anything crosses the boundary.

**Source fragments from the external-action shelf.** The import belongs at module scope. The request belongs in an appropriate body.

```ambyte
use capability workspace.snapshot.observe@1
  digest "sha256:7fcb985591d116a1624716334209dd5bf3948dfd756028dc32104621f9e90f71"
  as snapshot;
```

```ambyte
request pending: ExternalActionRequest<Bytes<max=65536>> =
  snapshot(input.payload)
  input schema workspace.snapshot.input@1 digest "sha256:c390651d8975c49ff148a332feba4054a53fa9867e0412c1c303e0771cda1096"
  settlement schema workspace.snapshot.settlement@1 digest "sha256:efff3be35fba0aeeadc59e73fe771cb42213d390a269bbc5b2e24a028bb84832"
  authority input.scope
  basis input.basis
  budget maxSettlementBytes input.maxSettlementBytes maxAttempts input.maxAttempts
  reconcile workspace.snapshot.reconcile@1 digest "sha256:352dab01263aa1a1f01a8ac213be0debef1bf23d7b522dce24527993124315c9";
```

<!-- page: replay -->
Read the long lines once, then read only the short ones. The input payload says what to ask. Scope limits where the request applies. Basis says what observation it relates to. The two limits constrain the reply and the number of attempts. The pinned resources identify the input language, the settlement language, and the rule for reconciling a response.

Try replacing the request with an ordinary call to `snapshot(input.payload)`. That would confuse permission to describe a request with permission to perform it. The capability alias is meaningful in the request position. The resulting data cannot reach out and read a file on its own.

### A replay exercise

**Host design model.** On Monday an adapter returns Tuesday as the selected text. On Wednesday the document says Friday. A replay of Monday's decision must use the recorded settlement. Reading the current file would answer a new question. If Monday's response is missing, report the evidence gap. Don't manufacture the past by asking Wednesday.

An external request can be bounded even when the outside world never answers. A host still needs a policy for unresolved requests, elapsed time, duplicates, and late replies. In particular, retrying a write after losing its response may repeat the write. An attempt limit alone cannot tell you whether the first attempt took effect.

The compiler shelf establishes request construction and binding. Adapter execution, durable settlement, and settlement-driven resumption require separate downstream evidence.

**Topic shelf** · [external action requests](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/external-action-requests/README.md) · [admission](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/admission/README.md)

<a id="chapter-11"></a>

<!-- page: history -->
## 11. From source to history

> Compilation produces an artifact. Admission lets a host consider an invocation under current conditions. Settlement determines which proposed changes enter history.

Follow an edit through the system and keep one piece of evidence at each boundary.

| Stage | Question | Evidence to keep |
|---|---|---|
| Parse and validate | Is the source structurally meaningful? | Source and diagnostics |
| Resolve and type-check | Do the names, types, bounds, and profiles agree? | Context facts, pins, compiler version and options |
| Lower to Core | What computation did the compiler describe? | Canonical Core identity and review projection |
| Lower to Target | Can the selected profile represent it? | Target identity and profile |
| Package and verify | Did the provider accept this package? | Package and verification result |
| Admit | May this invocation proceed here and now? | Host decision bound to the invocation |
| Evaluate | What did it observe and propose? | Outcome, dependencies, proposal, charge |
| Settle | What happened to the proposal? | Host disposition and any committed change |

Source order and spelling belong to the source tree. Core represents the computation independently of a specific storage engine. A Target representation chooses a particular vocabulary. A review projection helps humans inspect an artifact. If you want the artifact identity, use the canonical digest supplied by the encoder. Hashing a pretty-printed projection answers a different question.

<!-- page: editors -->
### Two editors, one Tuesday

**Model based on the first host profile.** Alice and Bob inspect the same paragraph at S. Alice wants Thursday. Bob wants Friday. Each has a valid replacement when evaluated against the old text.

Suppose Alice's operation commits first and advances the document to S′. When the host next considers Bob's still-S-based edit, it can refuse it as stale. Bob's original invocation has an answer. A new attempt against S′ is a new invocation. Whether “replace Tuesday” should now replace Thursday is an application decision. A scheduler has no business guessing.

Now move Bob to a different paragraph. The two edits may have compatible footprints. They can still compete for capacity. The design record's W7 gives two proposals of 80 patch operations each and a tick with room for 128. Each fits alone. Together they need 160. The deferred operation can meet a changed basis next time.

This is why “independent” is an incomplete answer to “will both commit?” Check resource compatibility, host capacity, and freshness separately. Schedule independence within one evaluation says nothing about how long another invocation waits.

### Finish the edit we started

Inserting a paragraph above p7 changes its ordinal. A stable identifier lets us find p7 again. It doesn't tell us whether the selected text changed. Re-read under the new basis, check the original selection and surrounding assumptions, then prepare a fresh proposal if the product permits it. If two occurrences now match, ask the user which one.

That is a useful tool even when it refuses. It can tell the user exactly which assumption stopped being true.

**Topic shelf** · [core ir](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/core-ir/README.md) · [target ir](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/target-ir/README.md) · [admission](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/admission/README.md)

<a id="chapter-12"></a>

<!-- page: diagnostics -->
## 12. Debugging with evidence

> Match the evidence to the claim. A clean source check, a valid package, and a committed edit answer three different questions.

For a first pass, capture both output streams and the exit status. Keep the operation name with them. A script that treats every zero as “the program compiles” will eventually approve a broken editor buffer.

| CLI operation | What to inspect |
|---|---|
| `check` | Exit 0 for success, 1 for source diagnostics, 2 for an invalid request or usage. Inspect diagnostic records on stderr. |
| `project` | Read the requested projections on stdout. Exit 0 can include compiler or lowering diagnostics. |
| `build` | Supply one application or lawpack document in settings. Build failure uses exit 2. Inspect failure records before blaming the transport. |

<!-- page: troubleshooting -->
<a id="diagnostics"></a>

### Diagnose the smallest disagreement

| Symptom | First question | Useful next action |
|---|---|---|
| `UnboundedScalar` | Which field has no maximum? | Derive one from the product contract. |
| `MissingContextFact` | Which referenced fact is absent? | Restore the matching dependency and context. |
| `ProfileEffectMismatch` | Why does this operation need that effect? | Remove it or explicitly review the authority change. |
| `UnsupportedSourceShape` on list access | Is the strict comparison about these operands on this path? | Move the guard next to the access. |
| `InvalidBound` | Did a capacity or arithmetic bound overflow? | Calculate maxima before changing the output type. |
| `UnhandledFailure` | Where should this failure become a domain decision? | Propagate in a helper or map at the Intent. |
| Core succeeds, provider refuses | Which required feature does this provider accept? | Inspect the exact target and provider revisions. |
| Host refuses an unchanged artifact | What changed since admission was last possible? | Compare basis, grants, input, and capacity. |

### A handoff that another programmer can verify

**Model.** An agent working on the worklist might report this.

> I changed the access guard from `<=` to `<`. The old guard admitted index 3 for a three-element list. With the revised guard the model returns Missing for 3 and the final element for 2. I checked the source boundary only. Provider execution remains unverified.

That last sentence is useful. The next person knows where to begin. Attach the actual command, revision, inputs, exit status and relevant records when you run it.

For evaluator work, run `cargo test -p ambyte-oracle` from the pinned checkout and inspect the [witness descriptions](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/crates/ambyte-oracle/README.md). Add a deliberately incorrect evaluator behavior to your test plan. If returning the first failure still passes your suite, your suite doesn't yet distinguish the semantics you claim.

**Topic shelf** · [cli](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/cli/README.md) · [tests](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/tests/README.md) · [ambyte oracle](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/ambyte-oracle/README.md)

<a id="chapter-13"></a>

<!-- page: interview -->
## 13. The interview room

> Try Two Sum with two correct answers, binary search with a fixed budget, or FizzBuzz with a byte ceiling. Each problem exposes a design choice that a familiar solution can hide.

These are **models and exercises**, independent of provider support. The algorithms use mathematical notation or pseudocode. For a source-level warmup, implement the worklist lookup from chapter 5 before looking at the fixture.

### 1 · Two Sum

**Question.** Given at most 32 unsigned bytes and a target of 10, return two distinct indices whose values sum to the target. Try `[2, 3, 7, 8]`. Workers can inspect different pairs concurrently. Which pair wins?

**Answer.** Both `(0,3)` and `(1,2)` work. “Whichever finishes first” lets timing select an observable value. Define the answer as the lexicographically smallest pair with i < j, or a distinct Missing result. For this input the answer is `(0,3)`.

```text
best = Missing
for each i < j in the input:
    if the checked sum exists and equals the target:
        best = earlier(best, Found(i,j))
return best
```

Treat Missing as greater than every real pair. Then combining partial winners by minimum is associative, commutative, and idempotent. You can group the work differently without changing the pair. You still need a plan whose reads and charges obey the chosen semantics.

With 32 items there are 32 × 31 / 2 = 496 unordered pairs. That's a bound on comparisons of pairs, not a step budget. A rectangular implementation visiting all 32 × 32 positions has 1,024 positions to account for, even if most skip the sum.

**Follow-up.** What about `[255,11]`? Wrapping addition would manufacture 10. A checked U8 addition gives absence. Since the target fits in U8, a mathematical sum above 255 cannot equal it. With a wider target you'd need a wider sum.

<!-- page: fizzbuzz -->
### 2 · FizzBuzz

**Question.** Produce the usual FizzBuzz lines for 1 through 100, including one LF after every line. No spaces, no CR, no final exception. What's the smallest raw byte buffer that fits?

**Answer.** All emitted characters are ASCII. Six multiples of 15 contribute 48 letters. The 27 remaining multiples of three contribute 108. The 14 remaining multiples of five contribute 56. That leaves 53 decimal numbers. Five are single digits (1, 2, 4, 7, 8), and 48 have two digits. One hundred itself is Buzz.

| Contribution | Bytes |
|---|---:|
| FizzBuzz | 48 |
| Fizz | 108 |
| Buzz | 56 |
| Decimal digits | 101 |
| Line feeds | 100 |
| **Total** | **413** |

A bound of 900 bytes, nine per line, is safe and loose. A bound of 413 is exact for this contract. A bound of 412 loses the final newline. If the return value is an encoded record containing those bytes, add the encoding overhead separately.

**Follow-up.** Why might a compiler refuse a correct 413-byte implementation? It may know only that each iteration can contribute up to nine bytes. Knowing the precise count of multiples in each category is a stronger proof. Choose a representation the checker can justify or supply a supported proof. A successful test of 100 lines cannot change the checker's reasoning.

<!-- page: search -->
### 3 · Binary search

**Question.** Find the first occurrence of a key in a sorted list of at most 256 elements. How many rounds should a bounded fold reserve?

**Answer.** Use the half-open interval [lo, hi), initially [0, length). Compute the lower bound. When the midpoint value is less than the key, advance lo past it. Otherwise set hi to the midpoint. A tie moves left.

```text
step(lo, hi):
    if lo == hi: return (lo, hi)
    mid = lo + floor((hi - lo) / 2)
    if xs[mid] < key: return (mid + 1, hi)
    return (lo, mid)
```

The worst remaining lengths are 256, 128, 64, 32, 16, 8, 4, 2, 1, 0. **Nine rounds.** Eight leaves one candidate in the worst case. Equivalently, there are 257 insertion positions. At convergence check that lo is less than the length before reading and comparing for equality.

Try an empty list, duplicates, and a key larger than every item. Once the interval is empty, a remaining round returns the state unchanged. A direct source implementation still needs the guard establishing `mid < listLen(xs)` in a form the checker recognizes. A proof on the whiteboard doesn't automatically become a fact in the compiler.

**Follow-up.** Who established sortedness? Checking it on every invocation can cost more than the search. If a producer claims an ordered list, decide how that claim reaches the consumer and how it remains tied to this version of the data.

<!-- page: parentheses -->
### 4 · Balanced parentheses

**Question.** For up to 64 bytes consisting only of `()`, can you check balance with one counter?

**Answer.** Yes, with a remembered failure or equivalent state. Increment on an opening parenthesis. On a close at depth zero, record the first offending index and retain it through subsequent steps. Otherwise decrement. At the end accept only zero depth with no recorded error.

The string `)(` defeats a count-only solution. Depth never exceeds 64, so a U8 can represent it. A checked subtraction lets you handle underflow explicitly. A list of opening positions is unnecessary unless the contract asks where the unmatched opens occurred.

**Follow-up.** Support `[]` too. The counter accepts `([)]`. Now you need nesting order. A bounded stack of opening kinds suffices. The change in the specification has a visible storage cost.

### 5 · The disappearing line

**Question.** Your optimizer notices that no one consumes the result of an independent check. It removes the check. The returned text is identical in every test. Approve the change?

**Answer.** Ask for a failing input to that check. Under strict evaluation the failure survives even when the result is unused. Then ask for an input where it succeeds but incurs a charge. Finally compare read dependencies if the step observes state. Any one difference can reject the optimization under the first profile.

**Follow-up.** Can physical work disappear while its semantic charge remains? Yes, provided the implementation still produces the complete required observation. Benchmark physical speed and compare semantic observations in separate tests.

<!-- page: retry -->
### 6 · The retry

**Question.** A tool sends an approved edit. The connection drops before the reply. The paragraph now says Thursday. Did this invocation commit?

**Answer.** The text alone cannot tell you. Another author could have made the same change. Inspect the host's record for this invocation and its basis. If the evidence is unavailable, preserve uncertainty. A new read can establish what the paragraph says now. It cannot establish who changed it.

**Follow-up.** The host confirms that the original operation was refused as stale. Can the tool quietly submit the same offsets against the new version? Return to the opening paragraph of this book. That's how you change the wrong Tuesday.

**Topic shelf** · [compiler spine](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/compiler-spine/README.md) · [core cost schedules](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/core-cost-schedules/README.md) · [admission](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/admission/README.md)

<a id="chapter-14"></a>

<!-- page: alpha -->
## 14. Choosing the alpha

> Start with a bounded operation whose refusal you can explain. Pin the compiler and host together, then test one accepted case and one refusal through the entire path.

A useful first project is a preview of a structured edit. Give it a bounded selection and replacement. Return a proposed change and enough information for the reviewer to recognize the selection. Keep commitment behind a separate host decision. This gives you something valuable before you grant any write authority.

### A release checklist for one operation

1. Write down the unit of every offset, size, and budget. Test empty, exact-maximum, and one-over inputs.
2. Separate pure calculation from every fresh observation. List the imports and who approved their contents.
3. Exercise an independent failure and a dependent check that should stay inactive.
4. Capture a successful compilation and a meaningful refusal. Inspect the actual target capabilities and provider result.
5. Invoke the supported path on a pinned host. Record admission, the result, and settlement. Repeat with a stale basis.
6. State what you did not establish. A smaller honest compatibility claim outlives an optimistic release label.

<!-- page: reading -->
### Where this edition stops

Echo is the reference integration to explore. The repository documents an end-to-end Hello Echo pairing and Target lowering for `echo.dpo@1`. The `gitwarp.ref_crdt@1` output is for review. Do not infer executable support from a Target IR variant, especially `echo.span-ir/v3`. Authored footprint enforcement, comprehensive effect-failure mapping, and trusted authorship of imported law deserve explicit review.

If your task is an open-ended crawler, a long-lived connection, or a loop that runs until the world changes, put that lifecycle in a host. Give Ambyte the bounded decision inside it. One incoming event, one known basis, one proposed next action. The host can then decide whether there should be another turn.

### Further reading

| I want to… | Start here |
|---|---|
| Write my next module | [Language specification](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/SPEC_edict-language-v1.md) and [syntax](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/syntax/README.md) |
| Understand what currently lowers | [Compiler spine](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/compiler-spine/README.md) and [lowerability](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/lowerability/README.md) |
| Embed the compiler | [Public Rust API](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/public-rust-api/README.md) and [CLI](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/cli/README.md) |
| Write a consumer | [Target profile ABI](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/SPEC_edict-target-profile-abi-v1.md) and [providers](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/providers/README.md) |
| Disagree with an evaluation rule | [Core semantics](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/SPEC_ambyte-core-semantics-v0.md) and [oracle](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/crates/ambyte-oracle/README.md) |
| Follow development | [Current topic shelves](https://github.com/ambyte-lang/ambyte/blob/main/docs/topics/README.md), [roadmap](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/ROADMAP.md), [contributing](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/CONTRIBUTING.md) |

**Topic shelf** · [target profiles](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/target-profiles/README.md) · [release process](https://github.com/ambyte-lang/ambyte/blob/d31a68263079f5492c8a511dce78db3b86e01c02/docs/topics/release-process/README.md)

---

The next time someone asks you to replace Tuesday with Thursday, you know what to ask them first.

*Which Tuesday?*
