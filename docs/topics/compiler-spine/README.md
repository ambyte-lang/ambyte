# Compiler Spine Topic

Status: current HEAD contract.

This chapter describes the executable compiler-spine stages that exist today.
The spine is the path from parsed source AST to in-memory Core IR. The lowerer
does not embed canonical bytes or hashes into Core modules, and it is not a hash
freezer, target lowerer, or admission tool.

## Public Surface

The public compiler-spine surface lives in `amblicit_syntax`:

- `validate_surface` checks context-free source-AST invariants.
- `resolve_module` resolves source names that can be resolved from the module
  plus explicit compiler context facts. [CSPINE-REQ-001]
- `type_check` builds a typed module boundary distinct from source AST.
  [CSPINE-REQ-002]
- `lower_core` lowers the typed initial subset to in-memory Core IR.
  [CSPINE-REQ-003]
- `compile_to_core` runs the full executable path:
  `validate_surface -> resolve_module -> type_check -> lower_core`.
  [CSPINE-REQ-004]

`CompilerContext` is intentionally explicit. Source clauses such as
`profile hello.readOnly` and `budget <= hello.tinyBudget` do not magically
become Core facts; the caller must supply deterministic profile and budget facts
before the resolver can produce Core-ready metadata. [CSPINE-REQ-005]
The caller must also supply deterministic write-class facts for operation
profiles and imported effect calls before the compiler can check profile/effect
compatibility. [CSPINE-REQ-009]
Those first compiler context facts may be supplied with builder methods or by
loading explicit authority-facts files through
`load_compiler_context_from_authority_fact_files`. Canonical
`edict.authority-facts/v1` bytes decode to the same validated document model and
enter the same `compiler_context_from_authority_facts` path. [CSPINE-REQ-010]

## Current Contract

A bare call in an intent body that resolves to an exact nongeneric semantic
effect reports
`EffectWithoutFailureMapping`, rather than classifying it as an unresolved pure
helper. The diagnostic names the domain-mappable failures and retains the call span.
Generic semantic effects and effects in pure contexts, including source-owned
functions and intent clauses, report `UnsupportedSourceShape` rather than
recommending an unavailable effect binding. Explicit effect type arguments
also report `UnsupportedSourceShape` in mapped and bare forms. Effect calls
with zero or multiple arguments report the same unsupported shape before map guidance. Mapping guidance is enabled only
while checking an intent body and is restored afterward. Every bare exact
effect call also checks the current profile permission before map guidance,
including direct or nested returns.
A zero-failure effect, whose authenticated signature declares no failures,
binds without a map when it is the whole value of an annotated `let`; Core and
Target IR carry its node with an empty obstruction map. Inside a larger
expression it still reports `EffectWithoutFailureMapping`, naming that binding
form. Echo's five mutation intrinsics are such effects.
An unknown effect in an explicit effect binding retains `MissingContextFact`
and lists available effects from its exact imported owner and source alias.
A bare unknown call retains `UnresolvedFunction`; the compiler does not infer
whether an unknown coordinate denotes an effect or a pure helper. Unrelated write-class facts do not
become exported capability guidance. Available names describe authenticated
signatures in the supplied compiler context. When those signatures are absent,
the diagnostic reports missing export information; it does not claim the
lawpack exports nothing. Valid mapped calls remain unchanged.
Before failure-map guidance, the compiler checks the effect argument and its
authenticated input type. Wrong types and unresolved argument expressions retain
their primary diagnostic kinds and spans.
Authenticated signatures supply contextual input types in mapped and bare calls,
including scalar and record integer literals. Predicate operands carry a separate
effect-output requirement, so non-Boolean direct and conditional effect values
report `ExpectedPredicate` before map guidance. Ordinary nested operand typing
retains its existing constraints. A bare effect also checks its
output against any surrounding expected type before map guidance.
Guidance lists only `domainMappable` failure coordinates. Effects with no such
coordinates report the current unsupported no-map binding shape. Validated empty
export surfaces are distinguished from absent authentication information; declared
but unprojected exports are not described as an empty lawpack.
[CSPINE-REQ-047]

Conditional expressions check compatible branch shapes, and concatenations retain
the complete enclosing bound through nested operands, before an authenticated
effect receives mapping advice. Type-only probes read exact exported shapes;
they neither authorize an effect nor construct a Core effect value. [CSPINE-REQ-047]

Every ordinary result has a checked canonical-CBOR size bound within the
intent's `maxOutputBytes`. This check applies without source functions. It
includes record keys, definite-length headers, fixed-width integer maxima,
list cardinality, authenticated nominal representations, and four UTF-8 bytes
per possible Unicode scalar. An excess or arithmetic overflow reports
`InvalidBound` before Core exists. [CSPINE-REQ-046]

A direct `ExternalActionRequest` result remains protocol data under the existing
external-action contract. This ordinary-result check does not infer its wire
size. Ordinary results containing nested opaque requests report
`UnsupportedSourceShape`. Request-only protocol evidence remains separate from
canonical result-projection evidence. [CSPINE-REQ-046]


`source_linker::link_source_closure` links an authenticated witness into a
separate immutable compiler-owned surface. `LinkedSourceClosure::compile`
accepts explicit compiler context facts and maps compiler failures back to the
original package and source-local byte span. Original source bytes and closure
identity remain unchanged. [CSPINE-REQ-051]

Source-module aliases expose only the named dependency's own types and pure
functions. They do not implicitly re-export transitive imports. Every unit's
definitions are checked, including unused functions. A library cannot capture
an application's declarations, and library parameters/local bindings cannot
collide with unrelated application names. Imported intent entries refuse as
`ImportedIntent`; the root owns application entry declarations. [CSPINE-REQ-051]

The linker chooses deterministic fresh compiler names for
declarations other than root-module functions, external import aliases and
lexical bindings, preserving root
entry names, root-module function names, field labels and runtime member
access. A root function and an imported function may share an authored name;
only the imported one is renamed, so a lowering configuration's
`closureSelector` names a root function directly. Source-owned record identities remain
`package@version.Type`, independent of the importing application; root record
table keys retain their original source names. Source declarations cannot use
renaming to shadow reserved types or redeclare imported callable/type authority.
Type-constructor height is limited to 128 independently of statement/expression
frames; active lexical traversal and flattened member paths are also bounded.
Built-in `ExternalActionRequest` types and bare capability request callees
remain supported. Authored namespace calls, including `core.*`, require an
import owned by that same source module. These checks grant no runtime
authority. Public application/provider closure
consumption remains a separate requirement. [CSPINE-REQ-051]

Acyclic source `type Choice = variant { Empty, Data(Payload) };` declarations
enter the existing Core variant graph. Case names and optional payload references
retain their exact named identity, including original coordinates after source
module linking. Case/declaration order does not change canonical Core meaning;
aliases remain transparent. Zero-case variants (`variant {}`), duplicate case names, unresolved
payloads, cycles and expansion excess refuse. Every case consumes source work,
including payloadless cases. Compiler type checking reports each independent
unresolved payload at its case span and never emits a partial variant type. The
source linker retains its single-error API, as for records. Variant payloads consume structural depth just as
record fields do. [CSPINE-REQ-061]

Constructors such as `Choice::Empty` and `Choice::Data(value)` preserve exact
variant identity, case and optional payload through Core. Payload types, widths,
bounds and nominal identities are checked. Variant helper storage uses checked,
conservative bounds; genuine size overflow remains `InvalidBound`.
Recursive variants and variant-valued intent result sizing remain
unsupported. Provider acceptance and runtime execution are separate gates.
[CSPINE-REQ-062]

`enum Spine { Boundary, Range }` declares payload-free cases. Core has no enum
kind, so the compiler's enum encoding is a named Core `Variant` whose cases carry
no payload; it requires `core.variant/v1` like any variant. Source keeps the two
case syntaxes apart (`EDICT-LANG-ENUMVARIANT-001`): `Spine.Range` selects an enum
case, also through a transparent alias or a linked module (`spine.Spine.Range`),
while `Spine::Range` refuses `TypeMismatch`, as does `Choice.Empty` on a
variant. An unknown case refuses `UnknownField`. Enum matches follow the variant
coverage rule and cannot bind a payload. [CSPINE-REQ-075]

`Option<T>` is the structural Core `Option` type. The prelude calls `some(v)`,
`none()`, `isSome(o)`, `default(o, f)` and `unwrap(o)` lower to typed Core calls
`core.option.<name><T>(...)`, whose single type argument is the item
coordinate, and add the hash-significant `core.option/v1` capability. `some` and
`none` accept an explicit `<T>`. Otherwise `some` takes its item type from an
expected Option type or its value, and `none()` from an expected Option type or
a typed peer: the other arm of an expression `if`, another `match` arm, or
the other block of a branch-yield `if`; with neither it refuses
`UnsupportedSourceShape`. Mismatched payloads, fallbacks, type arguments and
non-Option operands refuse `TypeMismatch`. `isSome`, `unwrap` and `default` are
protected prelude names: no function, parameter or local may use them. Ordered
comparisons (`<`, `<=`, `>`, `>=`) on Option, enum or variant values, or on records
and lists that contain one, refuse `TypeMismatch`. Option conditional and match
joins refuse unless one actual arm type contains the other's; a wider expected
result guides constructors but preserves the actual joined item. Option-valued intent results refuse
`UnsupportedSourceShape`, as variant-valued results do. [CSPINE-REQ-076]

The checked forms `checkedAdd`, `checkedSub`, `checkedMul`, `checkedDiv` and
`checkedRem` take two operands of one unsigned width (`U8`, `U32` or `U64`) and
lower to `core.integer.<name><T>(a, b)`, which returns `Option<T>` and adds
`core.option/v1`. They never reject on operand values: overflow, underflow and a
zero divisor are the `none` case, which the caller handles with the Option
prelude, for example by mapping it to a variant case or to an obstruction with
`require isSome(sum) else ...`. `min` and `max` lower to `core.integer.min<T>`
and `core.integer.max<T>` and return `T`; a later bare addition sees the smaller
operand bound for `min` and the larger for `max`. A bare literal operand takes
its width from its peer or the expected type. Mixed widths refuse
`TypeMismatch`; other operand types, wrong arity and type arguments refuse
`UnsupportedSourceShape`. All seven names are protected prelude names. Signed
checked forms are not implemented. [CSPINE-REQ-078] [CSPINE-REQ-079]

`unwrap(x)` compiles only where `isSome(x)`, alone or as a conjunct of an `&&`
chain, refines the same local `x` (`EDICT-LANG-OPTION-REFINE-001`): the right
operand of `&&` and the `then` branch of an expression, statement or
branch-yield `if`. It refuses `UnsupportedSourceShape` everywhere else,
including `else` branches, later statements, alias locals, field paths, helper
calls and an intent body guarded only by a `where` clause. Inside a `where`
constraint, `isSome(x) && ...` refines its own right operand, as every `&&`
does. Native Target rechecks the same presence fact on the
exact local. Provider acceptance and runtime execution are separate gates.
[CSPINE-REQ-077]

Exhaustive `match value { Empty => fallback, Data(payload) => payload }`
expressions lower to the match form already reserved by the Core CDDL. Every declared case must
appear exactly once. Optional payload bindings are lexical to their own arm;
payloadless cases cannot introduce one. Arm results must have compatible types.
Canonical references are independent of source binder spelling. Scrutinee work
is counted once and alternative work uses the largest arm bound. Dispatch and
storage are charged even without helper declarations: if any arm binds a
payload, the compiler conservatively reserves the whole scrutinee storage bound.
Recursive calls hidden in arms remain invalid. These cost bounds are compiler
contracts; native Target independently validates match types, scope, totality
and intrinsic costs, but does not independently meter dispatch or payload
storage. Neither boundary establishes provider or runtime execution.
[CSPINE-REQ-063]

Every variant declaration in the finished Core type table adds the hash-significant
`core.variant/v1` capability, including unused or source-linked declarations.
Target requires this capability for variant type tables and independently checks
constructor identity, payload types, scope and totality. Missing metadata refuses
with `InvalidCoreIdentity`; unknown capabilities still refuse without an artifact. Other Target restrictions still apply, including result projection.
[CSPINE-REQ-061, CSPINE-REQ-062]

Source `type Alias = Target;` declarations are transparent spellings for
currently lowerable targets. They introduce no new nominal authority or Core
type table entry. Aliases retain bounded representations and the exact owning
contract of an imported nominal type. Forward aliases and record dependencies
resolve before checking function signatures and intent bodies. [CSPINE-REQ-052]

Source type dependencies are acyclic, with at most 128 declarations on a path
and fully expanded structural height at most 128, including inline constructors,
cached alias targets and record fields. A scalar has height zero; a list adds
one and a nonempty record adds one above its greatest field. Height 128 is
accepted and 129 refuses as `InvalidBound`. Staged `resolve_module` then
`type_check` also refuses duplicate source type declarations as
`SurfaceValidation`. Unsupported string canonicalization refuses as
`UnsupportedSourceShape`, even in an unused alias. Source reference traversal and
cumulative source-defined declaration expansion each have a 65,536-unit ceiling.
A scalar or opaque imported reference costs one expansion unit; list/map/option
constructors add one plus their children; a record adds one plus its fields.
A variant adds one plus every case and the expansion weight of each payload.
References to source-defined types use their complete expansion weight on every
occurrence. This bounds source-defined DAG expansion before shape construction;
it is not a physical allocator metric or a replacement for imported-type and
runtime budgets. Cycles, missing types and exceeded bounds refuse structurally.
[CSPINE-REQ-052]

`source_closure::resolve_source_closure` authenticates an explicitly supplied
root and complete dependency set without filesystem lookup. Module imports pin
the exact `edict.source/v1` digest of each dependency. The witness retains exact
UTF-8 bytes and parsed surfaces, rejects invalid, duplicate, missing,
substituted, disconnected and cyclic source inputs, and bounds unit count,
aggregate source bytes and every import path. Its canonical closure bytes and
identity are independent of supplied dependency order. [CSPINE-REQ-050]

Closure authentication grants no execution authority and does not link or
type-check the units. Public application builds still accept one source;
`compile_to_core` requires source-module imports to be resolved before use.
The [source-closure contract](../../SPEC_edict-language-v1.md#source-compilation-closures)
defines source pins, artifact framing and fixed ceilings.

Source byte literals lower to `CoreValue::Bytes` with an exact decoded-length
type. Equivalent escape spellings produce identical semantic Core digests;
declared result byte bounds remain enforced. [CSPINE-REQ-049]

Source-owned pure functions compile with signatures collected before bodies,
isolated lexical frames, ordered immutable bindings and one terminal return.
Calls stay explicit and retain ordered arguments, including arguments unused
by the callee. Every definition is checked, including unused definitions.
The [source-function reference](source-functions.md) explains authority,
canonical identity, conservative budgeting and target restrictions.
[CSPINE-REQ-044] [CSPINE-REQ-045]

A source function may state `where` preconditions after its return type. They
are checked once as Boolean predicates over the parameters, before any body,
and become facts in the function's own body, so subtraction and `slice` there
can be proven. Every call instantiates them with its argument expressions and
must prove each one from the facts that dominate the call, or it refuses with
`UnprovenPrecondition` at the call span. Preconditions add nothing to Core
intents or costs, and a precondition-bearing function cannot be a fold step.
[CSPINE-REQ-068] [CSPINE-REQ-069] [CSPINE-REQ-070]

Boolean `&&` and `||` predicates lower to ordered Core `All` and `Any` forms
where predicate checking is used: input constraints, statement conditionals,
requirements, branch-yield conditions, and pure conditionals. This preserves
predicate structure at source-to-Core; it does not claim target execution
support. Conjunction supplies positive input-domain proof evidence. Within an
expression-level `if`, the selected arm also receives its predicate truth.
Byte lookup additionally recognizes the false prefix of lazy `||`; subtraction,
addition and slicing do not derive bounds from negated or disjunctive facts.
[CSPINE-REQ-039]

The prelude call `len(value)` lowers for bounded structural `Bytes`, including
exact and zero-length bounds and authenticated imported byte aliases. It
returns U64 and retains the operand's exact coordinate in
`core.bytes.length<OperandType>(value)`. It takes one value and no authored
type arguments. Wrong operand families, malformed calls, and incompatible
result widths reject with structured compiler errors. String scalar length,
list length, and implicit nominal unwrapping are not implemented by this slice.
The target validates the emitted primitive independently; compilation alone
does not establish runtime support or execution evidence.
[CSPINE-REQ-040]

`isUtf8(bytes)` takes one bounded structural byte operand and no authored type
arguments, retaining its exact coordinate in `core.bytes.isUtf8<OperandType>`
and returning Bool. It is a reserved prelude name, including through authenticated
source-module linking. Wrong operand families, signatures and result types reject.
The source-function cost bound includes operand validation and conservative scan
work using the complete bounded operand storage. Direct intent calls also
contribute their declared byte maximum to the static step bound, including
metadata predicates; sequential calls add and lazy branches use a maximum.
A helper scan is counted in its function summary and is not charged again at
the call site. This compiler evidence does not
execute UTF-8 validation. [CSPINE-REQ-053]
The byte requirement reaches authenticated effect outputs before failure-mapping
advice, so a record-valued effect reports its primary `TypeMismatch`. [CSPINE-REQ-047]

`count(bytes, b"x")` takes one bounded structural byte operand, a byte literal of
exactly one decoded byte, and no authored type arguments. It lowers to
`core.bytes.count<OperandType>(bytes, b"x")`, retaining the operand coordinate
and the counted byte, and returns U64. It is a reserved prelude name, including
through authenticated source-module linking. Unsigned addition proofs bound the
result by the operand maximum. The cost bound charges one complete scan of the
bounded operand storage, once, whether the call is direct or inside a helper.
This compiler evidence does not execute the count. [CSPINE-REQ-056]

A list literal `[a, b]` is checked against its expected `List<T, max=N>`, from a
binding annotation, a parameter, a record field or a return type. It has at
most `N` elements, each checked against `T`, and lowers in source order to Core
`{ kind: "list", values: [...] }`; order and duplicates are hash-significant.
Excess elements reject with `InvalidBound`, a wrong element or non-list expected
type with `TypeMismatch`, and a literal with no expected list type with
`UnsupportedSourceShape`. Under an enclosing call that already failed, the
literal reports only its elements' own errors. Effect calls inside a literal
reject as in record literals. [CSPINE-REQ-057]

Bounded immutable worklists have four reserved prelude operations. For
`xs: List<T,max=N>`, `listLen(xs)` returns `U64`, `listAt(xs,index)` returns `T`,
and `listAppend(xs,value)` returns the same bounded list type. Access requires
a dominating strict proof `index < listLen(xs)` for the exact operands; append
requires `listLen(xs) < Nu64` for the exact list and declared capacity. Expression
branches and ordered short-circuit predicates carry these facts. A weak bound,
another list/index, an alias, or a non-dominating disjunction does not suffice.
The compiler does not introduce a throwing operation or a new Option protocol.
An authored closed variant can represent `Missing` or `Full`, as in the
[public worklist specimen](../../../fixtures/lang/functions/bounded-worklist.amblicit).
Byte `len` and `at` retain their existing meaning. [CSPINE-REQ-066]

`listConcat(left,right)` requires identical item coordinates and returns a
structural list whose maximum is the checked sum of the operand maxima. A
smaller result annotation refuses even if particular inputs happen to be short.
Append checks the value using existing item compatibility and preserves the
capacity so it can accumulate inside an invariant `fold` state. These operations
take no authored type arguments; list literals still need an explicit expected
list type, such as a prior annotated binding. Index width is U64. Capacity/sum
overflow and bounded work overflow refuse; nested values and nominal variant
elements retain their types. [CSPINE-REQ-066]

Modules using these operations declare `core.list/v1`. Capability discovery is
followed by one complete metered checking pass, including earlier intents,
record-shorthand reads, operand validation, nested value storage/copy work and
all fold iterations. Bounded `for` accounting includes each generated binder
and null block result, the enclosing node, and selected statement-branch frames.
Bare Boolean predicates include their generated equality comparison work.
Predicates used as Boolean values also include the selected constant's evaluation
and storage. Match-result joins retain declared record item coordinates for
guarded append operands, including named and nested list types.
Each `require` includes its Core node step as well as predicate and arm work,
including when repeated inside bounded loops.
Shorthand obstruction payloads include their synthesized local reads.
Payload-binding matches charge the complete typed block frame, including later
locals and surrounding scopes, plus payload-cell work. Nested binders, helper
calls and fold repetitions retain those charges. Source bounds may conservatively
exceed the independently reconstructed native bounds.
Effect bindings include receipt, obstruction binder/annotation and node work;
generated obstruction locals also participate in copied match frames.
Native Target independently checks the emitted calls and
work budgets. Compiler/Target projections do not establish executable provider
support; Echo #946 owns that consumer work. Intent results retain their existing
canonical result-projection restrictions. [CSPINE-REQ-066]

`slice(bytes, start, end)` lowers bounded raw bytes and U64 endpoints to
`core.bytes.slice<OperandType>(bytes,start,end)`. Its result keeps the operand
maximum and drops positive minimum/exact length, since empty slices are valid.
Operand type failures point to the wrong byte or endpoint expression; two wrong
endpoints receive separate `TypeMismatch` diagnostics. [CSPINE-REQ-042]
The compiler requires exact evidence of `start <= end <= len(bytes)` from
conjunctive input constraints or unconditional equal/zero relationships. It
does not infer aliases or transitive orders. Positive expression-level `if` arms
also supply comparison facts, scoped to that arm; statement-level branches and
`require` do not. Within an
ordered `&&` predicate, checked left predicates may establish the domain of
later predicates. Separate input constraints remain a canonical set and cannot
justify one another or the earlier basis. Conjunction proof facts do not escape
into another expression. Missing
proof rejects with `UnsupportedSourceShape`; wrong operands or output bounds
reject with `TypeMismatch`. Raw byte slicing has no UTF-8 semantics.
[CSPINE-REQ-041]

Bounded structural byte operands also support `left + right`, preserving order
as `core.bytes.concat<LeftType,RightType>(left,right)`. The result is conservatively
`Bytes<max=L+R>`, where L and R are the operand maxima. Exact or positive minimum
bounds do not propagate to the result. A sum beyond U64 rejects with
`InvalidBound`; incompatible operands or a narrower result destination reject
with `TypeMismatch`. Nominal types are not implicitly unwrapped, and this does
not add integer addition. [CSPINE-REQ-043]
The [canonical lowering decision](../target-ir/README.md#byte-concatenation-boundary)
records its refinement and contract relationships.

This compiler boundary carries the declared budget and finite result maximum.
It does not claim whole-program primitive allocation inference or runtime byte
copy charging. Public `project` can expose the source-produced artifacts;
application `build` also crosses a provider packaging and verification boundary.
A provider can preserve the Core/Target call in an executable-package artifact
without its consumer evaluator implementing that call. Successful packaging or
an accepted verifier report therefore does not establish slice execution,
input-constraint enforcement, or runtime byte-copy charging.

- The subset lowerable to Core is deliberately narrow: local record, acyclic variant and enum type declarations, `Option<T>` values with the Option prelude, and transparent aliases,
  first-order nongeneric source functions, one-parameter intents, `profile`, `basis none` or one input-derived explicit
  basis, `budget <=`, `where` predicates, pure `let` bindings, one annotated
  effectful `let ... else` shape, lowerable `require ... else` obstruction
  arms, `return`, bounded strings and bytes, booleans, fixed-width integers,
  field access, record literals, equality predicates and boolean `&&`/`||`
  connectives, bounded string and byte concatenation, and
  pure conditional expressions whose branches have compatible bounded types,
  and branch-yield lets whose isolated blocks use already-supported
  statements and produce compatible bounded values. Statement conditionals
  lower to isolated branch blocks, and literal- or
  coordinate-bounded loops lower over bounded lists when the resolved cap
  covers the list maximum and cumulative sequential/nested loop work stays
  within the operation step budget.
  [CSPINE-REQ-006] [CSPINE-REQ-011] [CSPINE-REQ-017] [CSPINE-REQ-023]
  [CSPINE-REQ-025] [CSPINE-REQ-026]
- The fixed-width source scalar set is `I32`, `I64`, `U8`, `U32`, and `U64`.
  Explicitly suffixed literals retain their exact width and signedness;
  bare literals inherit an unambiguous expected width from supported comparison,
  annotation, and record-return contexts. Unconstrained bare literals, overflow,
  negative unsigned values, and cross-width assignments reject in type checking;
  signed minima are accepted through unary-negative literal folding. Byte
  forms lower while preserving these bounds and identities:

  | Source form | Lowered byte bounds | Preserved Core identity |
  | --- | --- | --- |
  | `Bytes<max=N>` | `max=N`, with no minimum | Structural byte type |
  | `Bytes<exact=N>` | Closed interval `min=N,max=N` | Structural byte type |
  | Digest-bound imported lawpack alias | Bounds supplied by the exported definition | Nominal exported coordinate |

  `U8` preserves the exact 0 through 255 domain in source types, contextual
  literals and `u8` suffixes, including source-helper results. Negative,
  overflowing and cross-width values refuse before Core. U8 arithmetic and
  participant runtime acceptance remain separate work.

  [CSPINE-REQ-019] [CSPINE-REQ-021] [CSPINE-REQ-033] [CSPINE-REQ-059]
- `at(bytes, index)` returns `U8` and lowers to `core.bytes.at<OperandType>`.
  Its `U64` index needs a strict bound on the exact byte operand: `index <
  len(bytes)` (or the reversed comparison), or a constant below a declared
  minimum length. A byte maximum alone never proves a byte exists. Conditional
  expression arms and short-circuit operands add their dominating predicate truths
  to the enclosing constraints;
  a proof for another operand, index or arm cannot authorize the lookup. Target
  independently rechecks signature and totality on untrusted Core. Source-module
  linking preserves U8 and the `at` prelude, whose name cannot be shadowed.
  Provider admission and runtime execution require separate evidence.
  [CSPINE-REQ-060]
- Same-width `U32`/`U64` addition lowers to `core.integer.add<T>(left, right)`
  when literal bounds, zero identity, or dominating input constraints establish
  that the sum fits its width. Positive expression-level `if` arm predicates also
  contribute bounds within that arm. Conjunctions contribute upper bounds; disjunctions
  and negations do not. Nested sums compose those bounds. Unproved overflow
  refuses instead of wrapping. Signed and mixed-width sums are outside this
  subset. Bounded string and byte concatenation keep their existing meaning.
  This is source-to-Core behavior, not a provider/runtime acceptance claim.
  [CSPINE-REQ-055]
- Same-width `U32`/`U64` subtraction lowers to
  `core.integer.subtract<T>(left, right)` when the operands are identical,
  the subtrahend is zero, literal operands are ordered, or a checked input
  constraint directly establishes the required order. Positive expression-level
  `if` arms also supply the required order within that arm. Conjunctions supply
  evidence; disjunctions and negations do not. Within `&&`, the checked left
  predicate can prove the right operand's domain. These temporary facts are
  restored afterward; completed input constraints also justify the intent body.
  Evidence is cleared between intents, including failed bodies.
  Signed and mixed-width subtraction remain outside this subset. This is a
  source-to-Core contract, not target execution support. [CSPINE-REQ-038]
- An explicit basis expression is checked in the pure pre-body environment
  containing the intent parameter, before body locals exist. The typed
  expression is preserved in Core; this is authoring evidence, not runtime
  basis resolution or admission. [CSPINE-REQ-020]
- Core lowering produces structured in-memory `CoreModule` values with module
  coordinate, imports, types, source functions, intents, input constraints, budgets, locals,
  ordered nodes, and result expressions. Public `lower_core` runs the shared
  whole-module Core type-integrity judgment before returning, so a caller-built
  `TypedModule` cannot bypass the source checker and publish invalid Core. That
  shared judgment measures depth after named expansion and applies the cached
  expansion height at every emitted occurrence rather than trusting a prior
  shallow use. [CSPINE-REQ-003] [CSPINE-REQ-037]
- A source type declaration must classify under Core's shared reference grammar
  as a named identity. Intrinsics and reserved bare structural constructors
  reject with `ReservedTypeIdentity` at the declaration span. Compiler-produced
  `core.types` contains authored local named definitions and exact authenticated
  imported named definitions only: record fields live in their parent
  definition, and no `Type.field` or equivalent scratch entry enters Core
  identity. [CSPINE-REQ-037]
- Resolver/type-checker failures use stable `CompilerErrorKind` and
  `CompilerStage` values. Tests assert those structured values rather than
  diagnostic prose. [CSPINE-REQ-007]
- Effectful source bodies are checked against the resolved operation profile's
  allowed write classes before Core lowering. A write-class effect under a
  read-only profile rejects with `ProfileEffectMismatch`. [CSPINE-REQ-009]
- The first lowerable effectful body shape is an annotated
  `let name: Type = effect(arg) else { failure(binder) => Obstruction };`
  where `effect` is an untyped plain dotted callee. It lowers to a semantic
  Core effect node with the effect coordinate, input expression, result binding,
  and deterministic obstruction map. [CSPINE-REQ-011] [CSPINE-REQ-014]
  [CSPINE-REQ-015]
- A branch-yield `let` lowers to a Core branch with one optional result binding;
  each selected block retains its own locals, effects, and yielded result.
  The accepted shape is:

  ```amblicit
  let name = if predicate {
    supported_statement;
    yield value;
  } else {
    yield other_value;
  };
  ```

  Incompatible branch results reject before Core exists. Unsupported effect
  calls and bare effect statements still reject with stable compiler stage and
  kind identities before Core lowering. Bare-integer width inference memoizes
  successful yield-block shapes within one compilation, so nested valid
  branches do not cause exponential repeated checking. Compatible byte ranges
  join by independently taking the minimum lower bound and maximum upper bound;
  for example, `Bytes<min=2,max=4>` and `Bytes<min=3,max=5>` infer
  `Bytes<min=2,max=5>` in either branch order. This least-upper-bound affects
  unannotated branch inference only and does not weaken exact or annotated
  assignment checks.
  [CSPINE-REQ-032] [CSPINE-REQ-035]
  [CSPINE-REQ-012]
- Duplicate failure keys in an obstruction map reject with
  `DuplicateObstructionFailure` before Core lowering. [CSPINE-REQ-013]
- Each obstruction binder for an imported effect receives the exact
  authenticated failure-payload type from the effect signature closure. The
  compiler does not synthesize an `effect.failure` coordinate; a missing or
  unresolved payload root rejects before Core. [CSPINE-REQ-037]
- Lowerable `require ... else <obstruction>` statements lower to Core
  terminal require-failure arms, and
  `require ... else continue obstructed { reason: ... }` lowers to a preserved
  obstruction require-failure arm. Duplicate preserved-obstruction payload
  fields reject with `DuplicateObstructionPayloadField` before Core digesting.
  [CSPINE-REQ-017] [CSPINE-REQ-018]
- File-backed authority facts can supply the same profile, budget, profile
  write-class, and effect write-class facts consumed by the compiler spine.
  [CSPINE-REQ-010]
- Pure-helper calls resolve only from compiler facts owned by an exact imported
  lawpack. The preparation path derives those facts, including primitive or
  bounded exported signature types, from the validated export closure, while
  Core records the canonical helper coordinate. Missing helpers, substituted
  import digests, mismatched source aliases or export suffixes, incompatible
  arguments, unowned or digest-substituted cost facts, and missing cost templates
  reject before Core. Conservative helper steps, allocation, and output costs
  add across sequential calls, take the component-wise maximum across exclusive
  branches, and multiply through enclosing bounded loops. Helper steps and
  structural loop work combine on each control-flow path before exclusive
  branch maxima are selected, preserving branch correlation under the shared
  operation step budget. Imported type-alias traversal rejects beyond a
  deterministic depth of 128 rather than risking unbounded recursion. Every
  resolved named helper parameter, return type, or reachable named child enters
  the emitted Core type closure even when no application declaration names it.
  Inline records and other structural constructors use Core's shared canonical
  renderer and are traversed without being interned as names. Synthesized record
  literals and conditional joins therefore expose deterministic, branch-order-
  independent structural references; no `anonymous.record` scratch coordinate
  crosses into Core. The imported lawpack digest remains the helper
  implementation, cost, and named-closure identity.
  [CSPINE-REQ-024]
  [CSPINE-REQ-029] [CSPINE-REQ-031] [CSPINE-REQ-034] [CSPINE-REQ-036]
- Coordinate loop bounds resolve only from explicit compiler facts. Exact
  lawpack preparation projects exported `U32` and `U64` constants through the
  source alias, uses their numeric values for static soundness and budget
  checks, and preserves their canonical exported coordinates in Core.
  [CSPINE-REQ-027]
- The lowerer output carries no embedded canonical bytes, exact digest, target
  IR, or admission fields. Canonical encoding is a separate Core IR surface, and
  reviewed golden bytes and exact digests are separate Core IR artifacts.
  [CSPINE-REQ-008]

The authored mutation witnesses compare actual public lawpack authoring and
compilation results. A changed helper body changes the exact import and Core
identity; source-only conditional, loop-bound, and loop-body changes also move
Core identity. An old source pin rejects the changed helper closure. These
witnesses establish compiler behavior: the current Target lowerer still rejects
a Core `for` node with `UnsupportedCoreNode` and emits no Target artifact.
[CSPINE-REQ-023] [CSPINE-REQ-024] [CSPINE-REQ-025]

## Target pure intrinsics

A consumer admits target pure intrinsics with `admit_target_pure_intrinsics`:
exactly the contracts it requires, at exact contract versions, from catalog
bytes whose digest equals a pin the consumer supplies. Both the target and the
catalog reference must be fully digest-locked. Unknown, effectful, generic or
incomplete contracts, unresolved or foreign types at any depth, and provider
records that are not structurally closed are refused. Admitted facts enter the
compiler with `with_target_pure_intrinsic`. The [application CLI](../cli/README.md#target-pure-intrinsic-declarations)
loads explicitly requested contracts from a catalog pinned by its selected target
profile and supplies those facts to both compiler and Target IR lowering.

Source calls an admitted intrinsic as `alias.name(...)` only through an exact
digest-locked `use target` import of the intrinsic's own profile; a missing,
unpinned or different import leaves the call unresolved. The call lowers to a
Core call on the canonical intrinsic coordinate with no type arguments. Argument
types are ceilings: narrower operands of the same family are accepted and wider
ones refused. Each call is charged `base + sum(coefficient * operandMax)` from
the operand bounds the compiler established, a literal's own size or the larger
branch of a conditional of literals, including inside source functions. A
source function may not take an admitted intrinsic's coordinate. The compiler
charges intrinsic calls inside loop bodies per iteration; Target lowering
refuses them in v1. Admission refuses a required coordinate named twice.
[CSPINE-REQ-058]

## Deferred

The following are not implemented by this compiler-spine slice:

- target-profile lowering;
- obstruction exhaustiveness against target/lawpack failure facts;
- effect obstruction payload lowering;
- bare effect-statement lowering;
- shape/lawpack schema loading;
- full lawpack or target-profile manifest loading beyond authority-facts
  documents;
- full source language lowering.

Those items remain assigned to later lowerability/admission milestones.

The verification matrix is tracked in [test-plan.md](./test-plan.md).

A direct authenticated bare effect used as a comparison operand is checked against its typed peer before failure-map guidance. The requirement uses symmetric comparability, preserving ordinary comparison compatibility. Existing integer-literal inference remains unchanged. This rule covers direct effect calls; it does not establish general recovery for multiple invalid operands or dependent bindings.

When the peer of a direct authenticated effect comparison is an unsuffixed integer literal, the compiler validates the effect's guards and exported output first. Non-integer outputs report TypeMismatch. Numeric outputs provide the peer literal's width and range check before failure-map guidance. Signed and unsigned literal inference otherwise retains its existing rules.
## Failed binding recovery

The compiler keeps lexical failure markers separate from typed local values. A failed let binding removes any value for that name in its scope and marks dependent uses as unavailable. Cloned branch environments retain those markers without leaking them back to the outer scope. No failure marker has a Core value, local reference, or type. Source-level shadowing remains rejected by surface validation; the explicit public type-check phase also recovers safely on an invalid shadowed AST.

When one yield arm fails, a surviving arm still reports its independently known mismatch with an available binding annotation. Records continue checking independent siblings after a failed value. Statement branches are checked even when their condition fails, and annotated yield branches and concatenation operands are checked independently. Invalid composites produce no typed value. A syntactically present failed return differs from an absent return, preventing a redundant missing-return error. A truly absent return retains its error.

Obstruction payload shorthand suppresses dependent reads of failed locals while genuinely unknown names still fail. Logical and comparison predicate operands, require failure arms and source-function statements retain their independently checkable causes after earlier failures. A record containing an unavailable field still reports an incompatible non-record annotation. These checks collect diagnostics without constructing missing Core parts.

Both real contextual-yield branches and pure-conditional arms are checked despite earlier failures. Scalar and record yields retain peer literal-width context in either branch order despite unrelated statement errors. Shape probes remain observational and never publish diagnostics or replace authoritative branch checks. Authored record and payload keys retain their identity independently of successfully typed values; missing or extra closed-record fields and duplicate payload fields remain diagnosable. Unsigned subtraction keeps independently checkable operand errors without inventing an underflow proof.

Invalid annotations retain independently checkable initializer errors in intent, source-function and yield bindings. A scoped unavailable-context check suppresses only unsuffixed integer-width errors that need that missing annotation; explicit suffix range failures and later independent statements retain their errors. Imported arguments with unavailable parameter types retain independent expression errors without acquiring a substitute expected type. Later source/imported helper arguments are checked after a failed peer, and failed external-action requests poison their binders. Request annotations, operations, authority, basis, budgets and resource references are checked independently before a request node is constructed. No missing annotation supplies a substitute type or authorizes a binding. At the public type-check boundary, poisoned callee roots cannot fall through to source or imported helper resolution; their argument expressions still retain independent failures.

Byte slices check all operands before constructing a value or proving bounds. Failed loop iterators retain independent body errors with their binder unavailable; when the iterator type is known but its bound fails, body diagnostics use the real item type without constructing a loop. Failed effect inputs and invalid receipt annotations still permit independent obstruction-map checks using existing effect facts and discarded diagnostic locals. A rejected effect profile also preserves independent binding diagnostics; its arguments and receipt annotation are checked, and no effect local or Core node is constructed for the rejected profile.

Intrinsic concatenation and byte-input requirements remain active even when an outer annotation is unavailable. The UTF-8 predicate uses the same intrinsic byte requirement as length and slice, so an invalid outer annotation cannot suppress a non-byte operand error. Missing outer context does not make integer operands admissible to concatenation, slice or length. Direct numeric predicates retain their existing ExpectedPredicate refusal. Comparison operands retain their intrinsic width requirements through unavailable outer annotations, including conditional and record contexts.

The complete recovery requirement remains planned. Implemented cases establish only their named evidence. The test plan records the complete requirement as planned and names the implemented cases; passing those cases does not establish the remaining paths.

[CSPINE-REQ-054]

## Effect signature mismatch detail

Explicit mapped effect bindings report `TypeMismatch` at the exact call span when their argument or receipt annotation differs from the exact exported signature. `CompilerError.signature_mismatch` identifies the source effect, input or receipt boundary, typed structural path, and expected/actual self-describing bounded types. Record fields use lexical depth-first first-difference order. List-length incompatibility identifies the list itself; a compatible length with an incompatible item descends through a `listItem` segment. Nominal types retain their distinct coordinates. A missing field has no actual type; an extra field has no expected type. Compatibility rules are unchanged, and independent later errors remain visible.

This is an implementation-crate Rust API addition: code constructing `CompilerError` with a struct literal must initialize `signature_mismatch`, usually to `None`. The curated facade adds no named re-export of the new context types. Bare-call classification and dependent-error suppression remain separate work.

[CSPINE-REQ-048]

Field selectors on authenticated bare effect results are checked against the exported record shape before mapping advice. Chained selectors retain their enclosing expected value, predicate, or comparison requirement. Missing fields report UnknownField; selection from a non-record reports TypeMismatch. The span identifies the failing selector. Valid result selections still require an explicit mapped effect binding, and no effect result is synthesized in Core.

Concatenation checks authenticated effect outputs for string-or-bytes membership before mapping advice. Length and slice require bytes. These requirements also follow exported field projections; a valid projected string still requires effect failure mapping.

Unsigned subtraction checks authenticated effect outputs for U32/U64 and any available expected operand type before mapping advice. Exported field projections retain the same requirement. Accepted pure subtraction still requires its existing no-underflow proof.

For concatenation with a direct or field-projected effect operand, the opposite operand is checked against the authenticated output family before mapping advice. A diagnostic-only compiler copy checks the peer when the left effect has no value; only independent errors leave that copy. No effect output is fabricated as a typed value.

Enclosing string or bytes requirements propagate through concatenation operands, including nested concatenations. Length and slice therefore reject a string concatenation before advising how to map an effect within it; known pure operands retain the same family requirement.
Source and imported helper calls retain independent supplied-argument diagnostics
after an argument-count mismatch. Known parameter positions retain their type
context; extra arguments are checked without inventing an expected type. Invalid
calls produce no Core value. [CSPINE-TP-164]

When helper resolution fails, supplied arguments still retain independent
diagnostics without an expected parameter type. Poisoned dependencies remain
suppressed and the compiler constructs no call. [CSPINE-TP-165]

Supported branch-yield bindings check effect profiles while checking each
branch, rather than rejecting the whole binding during a recursive preflight.
A disallowed mapped effect leaves independent sibling diagnostics visible;
predicate and yielded-value profile checks still reject disallowed effects.
[CSPINE-TP-166]

Duplicate failure-map keys reject the complete map while retaining independent
arm diagnostics. Every source arm is checked, including a duplicate that would
otherwise be overwritten by key indexing. These diagnostic checks allocate no
obstruction locals and publish no recovered map; valid maps retain their
existing canonical ordering and Core output.

String concatenation uses checked maximum-bound addition and reports
`InvalidBound` if the sum exceeds U64. This also applies when recovery visits
an independent concatenation after another operand failed; no wrapped bound or
recovered value is constructed. A sum equal to U64's maximum remains representable.

Duplicate obstruction payload fields retain independent value/name diagnostics
in both terminal and continuing failure arms. A duplicate explicit value or
shorthand is still checked, while poisoned-name reads remain suppressed. Any
duplicate keeps the complete payload map invalid; checked values do not make
that map eligible for Core publication.

Explicitly annotated pure conditional expressions retain both the enclosing type and authenticated effect peer compatibility before failure-map guidance, as exercised by CSPINE-TP-174.

Conditional effect diagnostic probes preserve available enclosing types, including nested literal conditionals and record fields. Probes traverse peer expressions without launching further conditional peer probes. The twenty-level invalid-source deadline regression catches the previous repeated-probe explosion; this is a regression bound rather than a general compilation-time guarantee (CSPINE-TP-175 and CSPINE-TP-176).
