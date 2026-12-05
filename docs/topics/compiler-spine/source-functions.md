# Source-owned pure functions

This reference describes the implemented compiler profile for source functions.
It does not declare provider or runtime support.

## Declarations and calls

A source function has ordered typed parameters, a declared return type,
immutable `let` bindings and one terminal `return`:

```amblicit
fn assembleFragments(left: Bytes<max=8>, right: Bytes<max=8>) -> Bytes<max=16> {
  let bytes = left + right;
  return bytes;
}
```

This is the function in the compiler-built
[Jim range-assembly fixture](../../../fixtures/lang/functions/range-assembly.amblicit).
The compiler resolves all function signatures before checking bodies, so a
function can call one declared later. Zero parameters are allowed. Calls are
first-order and nongeneric: functions cannot be passed as values or instantiate
type arguments. Supported parameter/result types are the compiler's bounded
scalar, record, list, variant and authenticated nominal families; this adds `Bool` as an
explicit type reference as well as Boolean value and predicate composition.
Exhaustive nonrecursive variant match expressions are supported, including
arm-local payload bindings. Option lowering and recursive functions remain
unsupported. Arithmetic
and byte operations retain their separately documented bounded subsets.

Each body has a fresh lexical environment. Parameters and earlier local bindings
are visible; caller locals, later bindings and another function's locals are
not. Duplicate names and shadowing of module or prelude names reject. All
bodies are checked even if no intent calls them. Effects, requests, reads,
`for` statements, statement conditionals, `require`, `guarantee`, assertions, statements
after return and missing returns reject. Assertions are not silently erased:
this profile has no function-body proof-node lowering.
Unsupported and post-return statement diagnostics identify the offending
statement; a missing return identifies the function declaration. Well-typed
non-Boolean predicate operands report `ExpectedPredicate` after expression
typing, while malformed expressions retain their own typing diagnostics.

A call retains its arguments once each in source order. It does not inline the
body, discard an unused argument, duplicate a reused argument, or lift a call
out of a conditional, predicate, basis or obstruction payload. Runtime support
must evaluate arguments left to right exactly once before entering the fresh
callee frame. `if` and ordered `All`/`Any` predicates retain lazy evaluation.
Boolean-valued expressions use existing Core `If` and predicate forms; Boolean
values in predicate position compare with `true`.

## Preconditions

A function may state `where` preconditions between its return type and body,
as in [Jedit's reproducer](../../../fixtures/lang/functions/function-precondition.amblicit):

```amblicit
fn cut(bytes: Bytes<max=8>, start: U64, end: U64) -> Bytes<max=8>
  where start <= end, end <= len(bytes), start <= len(bytes)
{
  return slice(bytes, start, end);
}
```

The compiler checks the preconditions once, after collecting signatures and
before any body, each assuming the ones before it. They are Boolean predicates
over the parameters and may use imported or intrinsic pure functions such as
`len`, but not source functions, `fold` or `match`. The body is checked with
them as facts, which is what proves `slice` above.

A call such as `cut(input.bytes, input.start, input.end)` replaces each
parameter with its argument and must prove the result from the facts that
dominate the call: the intent's `where`, the enclosing function's own
preconditions, an enclosing `if … then … else` arm, or the left operand of an
`&&`. An order such as `start <= end` is proven like a subtraction's operand
order; any other predicate must appear among those facts. A call that is not
proven refuses with `UnprovenPrecondition` at the call and names the first
unproven `where.N`. Nothing is evaluated at runtime and no cost is charged. A
function with preconditions cannot be a `fold` step. The language
specification's Function Preconditions section is the normative rule.

## Bounded state fold

`fold(initial, step, N)` is a special first-order prelude expression. `step`
names a source helper with exactly one parameter and the same declared return
type. It is a compile-time helper reference, not a function value or closure.
The initial state uses ordinary argument compatibility: record fields are
structurally compatible, while distinct nominal variants cannot substitute.
An initial value may have a tighter bound than the step state: for
example, `b""` fits `Bytes<max=8>`. The step parameter and return coordinates
still must be identical; the initial value does not narrow later iterations.
N must be a U64-suffixed literal such as `3u64`; runtime values, named constants
and lawpack-bound coordinates refuse. `fold` is reserved: functions, parameters
and locals cannot declare that name.

```amblicit
package iteration.state@1;
type State = { done: Bool };
fn step(state: State) -> State { return { done: !state.done }; }
fn run(initial: State) -> State { return fold(initial, step, 3u64); }
```

Core retains one initial expression, the source step coordinate, the bound and
state type under `core.fold/v1`. Initial state is evaluated once, followed by
exactly N ordered applications. With zero iterations the result is the initial
state, but the step's signature, authority and acyclic dependency graph still
must be valid. The compiler charges repeated step work and transitive calls
with overflow-checked multiplication, including per-iteration overhead.

Authenticated source-closure linking recognizes `fold` and resolves its static
step through the same hygienic function-name mapping as an ordinary call. The
step may be local or imported from another source module; linking does not turn
callback values or runtime bounds into valid fold arguments.

There is no early exit. A step that returns its input unchanged still runs
for all N iterations. Pure source helpers cannot read state or
emit effects, including inside this form. Effect-emitting `for` remains a
separate mechanism. The existing recursive-call prohibition includes step
references even at zero bounds.

Native Target checking independently validates the initial value, source helper
and state compatibility. For fold-capable modules it also reconstructs conservative
Core step and allocation bounds from Core types and authenticated imported costs,
including transitive calls and checked nested iteration arithmetic. In effect
obstruction arms, a nonempty nullary constructor remains an annotation rather
than a pure helper call. The cost model charges its label and typed failure
binder; arguments and type arguments do not receive this exception. Normal
expressions still require callable authority, and the allocation ceiling still
applies. A fold can therefore consume a preceding effect result without
misclassifying its obstruction annotations, including at bound zero.

A native `Lowered` result does not establish runtime admission. Provider
acceptance and runtime execution are separate consumer obligations. The Jim
persistent-rope and its oracle suite remain downstream work.

## Variant match expressions

A value expression such as `match value { Empty => b"", Data(payload) => payload }`
checks every declared case exactly once and gives each payload binder a scope
limited to its own arm. A payload can be discarded: `Data => b""` is valid. Without a declared
expected result type, a bare integer arm takes its width from typed peer arms,
independent of arm order. A match whose arms are all bare integers still needs
an expected type.
Statement-form matching remains outside the pure function profile. The canonical
CDDL match expression existed before the Rust `CoreExpr::Match` representation.

Binder identities are positional within their lexical scope. Sibling arms can
reuse `match.0` and `$match0`; consumers must resolve these identities within the
arm environment, rather than treating them as module-global symbol keys.

Compiler acceptance does not establish provider support. In the 2026-10-31 witness against the Echo #941
provider, the public compiler witness's source-function control compiles, while
adding a match-bearing function refuses with `ProviderLowererRefused`, detail
`UnsupportedSemantics`, subject `core.source-functions`. That subject does not
mean all source functions are unsupported. Provider expression validation and
runtime execution remain separate gates; `core.variant/v1` alone is not evidence
that a provider implements matching.

## Authority and identity

`CoreModule.functions` is a map from local function names to `CoreFunction`:
ordered `params`, `returnType`, and a pure `body` containing ordered `locals`,
`bindings` and `result`. Calls name `module-coordinate.function-name`. The
function table is source-owned executable authority. It is separate from the
lawpack-owned signature/cost facts supplied through compiler context.
An imported call still needs its exact digest-locked owning lawpack, signature,
type closure and cost evidence; a similarly named source definition cannot
manufacture that authority. A shared package coordinate is not a namespace
ban: a source function can call a disjoint imported export in that package.
Source-graph membership comes from the declared function table; imported calls
still require their independently authenticated facts.

An empty table is omitted from canonical Core. Existing function-free bytes
remain unchanged. Nonempty tables authenticate signatures, bodies and callees;
changing an unused definition changes module identity. Parameter/local names
are replaced by deterministic positional identities, so alpha-renaming those
names preserves bytes. Function names remain semantic coordinates.

Public Core validation checks type references, binder identity, ordered lexical
availability, source-call arity, recursion and source-call height. Independent Target
validation also checks each binding/result type, complete call authority and
partial-operation totality, including unused function bodies. Caller input
proofs do not establish a function body's totality. Source-owned executable
code always makes Target bind the complete source Core digest, including a
require-only intent with no imports, basis or pure bindings.

## Conservative compiler budgeting

The compiler uses checked `u64` arithmetic and completed callee summaries.
A leaf source function has call height one; the limit is 128 source function
frames. Every caller adds the completed suffix height, including suffixes
visited earlier. Cycles and over-limit paths reject. Cost summaries charge
repeated call occurrences; the graph is not expanded into an exponential tree.
The graph scan also limits source-body expression occurrences to 65,536.

For modules containing functions, the current portable compiler convention
charges expression/predicate visits, function entry, argument/result and local
binding validation, bounded value storage/copies, intrinsic operand validation,
byte/text comparison work and bounded concatenation/slice copies. Value storage
uses 64 abstract bytes per value cell, plus bounded payload and child storage;
records include field-key cells and UTF-8 key bytes. Strings reserve up to four
UTF-8 bytes per scalar. Input validation/copy, output validation/encoding
scratch and a conservative definite-length CBOR output maximum are included.
CBOR integer/header bounds reserve at most nine bytes; Boolean output is one.
The independent ordinary-result check uses exact definite-length header widths
and declared integer widths. Both checks must pass. The source-function estimate
can be more conservative; it does not replace the universal ordinary-result
check. Portable value-storage cells are 64 bytes. These cells are accounting
units, not host pointer widths or a proof of physical backend allocation.
These are conservative compiler accounting units, not a claim about any
backend's physical allocator or an exact instruction count.

Variant temporaries reserve a conservative record-shaped value: six metadata
cells (the container, type/case values and keys, and a payload key), the 15 bytes
of metadata keys, the exact type coordinate, the longest case name, and the
maximum payload cells and bytes across all cases. An absent payload reserves
one null cell conservatively. All arithmetic is checked. This is an accounting
model, not a new wire representation. Variant-valued intent result encoding is
still unsupported. [CSPINE-REQ-062]

Sequential costs add; mutually exclusive branches use component-wise maxima
of their complete costs; bounded loops multiply body work. Both operands of a
short-circuit Boolean connective contribute to its worst-case estimate without
making runtime evaluation eager. Imported helper steps, allocation and output
costs compose into the same three budget dimensions. Overflow, missing owned
cost evidence or exceeding a declared operation budget returns `InvalidBound`
or the existing missing-fact diagnostic before Core is emitted.

The source-function accounting profile cannot bound `ExternalActionRequest`
values, including requests nested in nominal types, records, lists or variants. Such
shapes return `UnsupportedSourceShape` in parameters, results, expressions and
intent inputs/outputs when a module contains source functions. Even adding an
unused function can expose this limitation. Function-free request-bearing
modules retain their existing behavior; genuine numeric bound overflow still
returns `InvalidBound`.

Graph diagnostics carry their function owner separately from the descriptive
Core failure path. Module-wide work exhaustion has no function owner; a
function named `work` or `expression` does not acquire an unrelated failure.

The compiler's source-call height and expression depth are separate measures.
Imported facts do not expose imported body height. Passing this compiler check
therefore does not prove a combined source-to-imported call depth, provider
schema depth, or target runtime meter bound. A provider must independently
validate the complete authenticated source/lawpack graph and its own admitted
type, depth and cost model. It can refuse unsupported types such as `Bool`,
`String` or `List` even when source compilation succeeds. No Echo runtime
acceptance follows from the compiler's 64-byte convention or 128-frame limit.

## Target and application boundaries

Target lowering still requires an executable intent body node. A return-only
intent retains `NoTargetSteps`; functions do not inject dummy nodes. Existing
result projection restrictions also remain: placing a computed value in an
authored `let`, then returning that local or a record of locals, permits the
existing projection contract. A direct call or conditional result can compile
to Core and Target yet lack a supported application result projection.

The function-bearing Core schema is a separately selected
[source-functions publication](../../../fixtures/provider-contracts/source-functions-v1/README.md).
The prior [v1 publication](../../../fixtures/provider-contracts/v1/README.md)
remains intact. Old provider manifests continue selecting their exact schema;
they must explicitly refuse a function-bearing Core request instead of ignoring
executable definitions. Echo provider verification and pure/read runtime support
are separate consumer work; Jim domain operations remain authored Ambyte.
