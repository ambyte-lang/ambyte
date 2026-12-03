# Target IR Topic

Status: current HEAD contract.

This chapter describes Edict's target IR generation boundary. Target IR is the
first target-owned artifact after typed Core. It is selected by an explicit
target profile and remains participant-neutral: producing Target IR does not
execute a runtime, admit a bundle, or mutate participant state.

## Current Contract

Unsigned `core.integer.add<U32/U64>` requires independently checked operand
types and an upper-bound proof that its sum fits the declared width. Literal
and nested sums compose bounds; dominating conjunctive comparisons contribute
limits in either direction, including positive expression-level conditional arms.
Missing or disjunctive proof refuses raw Core with
`InvalidCoreIdentity` and no Target artifact. Source compilation is not proof
at this boundary. Provider and runtime support remain separate. [TIR-REQ-056]

The compiler computes the semantic bound `U` of a bounded typed read with
`typed_read_semantic_bound`, under `ambyte-tariff/2` and over Echo ruling
C008's domain checks D1 to D7, widened from one read to a straight-line
sequence of N >= 1 reads: `echo.dpo@1.node-atom-read` steps of distinct input
fields, each bound to a `Bytes` type of maximum `M_i` whose obstruction arms
are argument-free calls, each followed by its own terminal `==` requirement
whose operands are that read binding and one input field, in the order read,
requirement, read, requirement; no reads in branches, loops or calls; no input
constraints, pure bindings or external action requests. `U` is
`sum(5 + M_i) + 3N` (for N = 1, `(5 + M) + 2 + 1`), added event by event with checked `u64`
arithmetic; any other intent refuses with `UnsupportedConstruct`, and overflow
refuses with `Overflow`. The module documentation classifies every field and
variant an intent can carry. The helper cannot see D8 (`graphReads`) or the
lowering ceilings `maxReads` and `maxReadBytes`, which are configuration
outside the intent; the lowerer and Echo's admission must enforce them.
[TIR-REQ-082]

The council's ruling on flyingrobots/amblicit#394 and flyingrobots/echo#1100
narrows and settles the calculation. (V1) It does not validate the read's
`obstructionFailures` list: a reordered, duplicated or unmatched list gives
the same bound, and the list's structure is the decoders' to validate. (V2)
It prices a read only when its type text `X` resolves, under the consuming
Core's coordinate `C`, by one of two cases: `X` has no `.` and the table
defines `X` but not `C.X`; or `X` is `D.N`, with `N` nonempty, for exactly
one imported coordinate `D` other than `C` and is a table key (whatever other
keys exist). Every text that begins with `C` and a dot, an empty suffix
included, is refused first, before any imported qualifier is considered.
In both, the
definition is `Bytes` with `max` and no `min`. Intrinsic and reserved bare
constructor names (including the wire spelling
`edict.external-action.request/v1`) are never a read type, even with a table
entry under that name. Several imports of one coordinate (aliases of one
lawpack) count as one qualifier when they share one digest, compared as a
canonical digest (hexadecimal case does not matter); two digests, or two
distinct qualifying coordinates, refuse. "Qualified by `D`" is decided
from the Core's imports, exactly as the compiler qualifies imported
(`<import>.<suffix>`) and local (`C.<name>`) types, and as Echo's calculation
does. So in v0 no inline structural read type (`Bytes<max=…>` and its other
spellings) and no explicit minimum (even 0) carries a bound; every refusal
is `UnsupportedConstruct (OneRead)`. The compiler's general type lookup is
unchanged. (V3) Two calculations agree when they return the same complete
tagged value, `UnsupportedTariff`, or `InvalidBound` with the same subreason;
the named domain rule is diagnostic, and C008 fixes no order among D1 to D8.
[TIR-REQ-084]

Lowering writes that bound into the intent as `semanticBound`, a map of
exactly `tariff` (the text `ambyte-tariff/2`) and `units` (`U` as an unsigned
integer), in the one current Target IR schema (`? semanticBound` in
`target-ir-intent-common`; Echo ruling C008, Table 55). Which intents carry
it is decided by Echo ruling C012 from the lowering configuration, not from
the program: after its digest check, the application build classifies the
configuration it selected, for a build that proceeds to provider lowering
(`classify_lowering_configuration`, with Echo's
lowerer predicate: target profile `echo.dpo@1`, `apiVersion`
`echo.operation-lowering-configuration/v1`, `programKind`
`compiler-produced-bounded-read/v1`; `graphReads` by key presence) and lowers
with that `ProgramKindFact` (`lower_to_target_ir_for_program_kind`). A
bounded-read configuration that declares no `graphReads` requires the field;
an effect configuration (even with the same read intrinsic), a bounded-read
configuration that declares `graphReads`, and any other kind get none, and
the calculation is not run. Paths without a
configuration (`lower_to_target_ir`, the `project` command, the
configuration-free goldens) emit no field; that is not evidence of another
kind. An external-action build never reaches a lowerer: it is not
classified and carries no field. A bounded read submitted as one has no
typed request and is refused as `ExternalActionRequestUnavailable`; a program
with a typed request and a callable step, such as a read, is refused as
`MixedApplicationExecution`. The binding check runs first: configuration
bytes that are not canonical CBOR fail there with
`NonCanonicalApplicationArtifact`, and bytes that do not match the adapter's
digest with `TargetConfigurationMismatch`. Under `echo.dpo@1`, a bound
configuration that is not a map, has no text `apiVersion`, or is an Echo
lowering configuration without a text `programKind`, then fails
classification with `TargetConfigurationInvalid`. A
bounded-read configuration that declares `graphReads` (key presence) carries
no bound and the calculation is not run, as the owner decided proposal N2 on
flyingrobots/echo#1097; the decision is one function in `emitted_bound`. For
an intent that requires the field, presence follows the bound's domain (Echo
ruling C015, which amends C012 rule 4). Emission first checks D3's range `1..=67,108,864`, the limit of
Echo's read decoder, on every `echo.dpo@1.node-atom-read` step typed through
one of C013 V2's two named-type cases to `Bytes` with `max` and no `min`; only
those reads are range-checked. The range
is a validity condition of the program, not of membership (C015 rule 3 and
Table 56e): a read maximum outside it refuses with `InvalidBound` and the
detail `UnsupportedConstruct (OneRead)`, even for a program that is also
outside the domain, and before any arithmetic, so it is never reported as
`Overflow`. A read whose type that resolver does not resolve so (an inline
`Bytes<max=…>`, an explicit `min`, a type qualified by the consuming Core) has
no maximum to check and is outside the domain by D3's shape. Emission then
decides membership with the calculation's domain checks: D1, D2, D3's type
shape, and D4 to D8. A program that fails any of them (`UnsupportedConstruct`)
is outside the domain: its intent is emitted with no `semanticBound` and the
build proceeds, as for two in-range reads, a `!=` requirement, or a source
function, fold or list in the requirement. Membership is that check alone; it never reads a
carried `semanticBound`. A program inside the domain gets the computed bound,
never zero units; when the calculation refuses it (`Overflow`,
`MissingPrice`), lowering also refuses with `TargetLoweringFailureKind::InvalidBound`,
whose detail is the calculation's `InvalidBound` message naming the
subreason, and emits no artifact. Neither calculation refusal can be reached from
emission today: `ambyte-tariff/2` prices every event of the domain, and
inside D3's range the sum is at most 67,108,872. The
calculation itself (`typed_read_semantic_bound`) still accepts any `M`, for
C008's calculator-level vectors. The tariff is the constant
`SemanticBoundTariff::AmbyteTariff2`; no compiler input names a tariff, and
`SemanticBoundTariff::from_identifier` refuses any other identifier, such as
the oracle's `ambyte-oracle-tariff/1`, with `UnsupportedTariff`. Until Echo
publishes a provider schema with the field, a bounded read built through
Echo's published provider fails the schema check that runs before its lowerer.
`U` measures tariff units; it is not Core work, and the Core step and
allocation checks stay as they are. [TIR-REQ-083]

Echo admits a bounded read only when its operational requirement `R` fits the
ceilings the package declares, so a lawpack for a typed-read program must
declare ceilings at least `R`. The compiler derives `R` from the compiled
program by the evaluator's charging rule (`xtask/src/typed_read_ceilings.rs`),
not from a hand-set number: for the retained one-read program it gives Echo's
Table 31g (67 steps, `3,588 + 4M + 4E` allocation bytes), and for the two-read
program 164 steps, 18,884,412 allocation bytes and 2,097,152 read bytes.
`cargo xtask lowering-capture-goldens` raises the two-read lawpack's declared
ceilings to that and pins the authored lawpack's digest in the source; the
one-read lawpack is unchanged. [TIR-REQ-085]

The current target IR implementation is deliberately narrow:

- selected target profile: `echo.dpo@1`, `echo.dpo@2`, or
  `gitwarp.ref_crdt@1`;
- selected Target IR artifact domain: `echo.span-ir/v1`, explicitly ordered
  `echo.span-ir/v2`, explicitly structured `echo.span-ir/v3`, or
  `gitwarp.commit-reducer-ir/v1`; `echo.dpo@2` selects only
  `echo.span-ir/v2` and `echo.span-ir/v3`;
- selected source/Core shape: source-ordered pure `let` bindings, the first
  supported effectful Core effect node, Echo `require` guard requirements, and
  typed external-action request data; under the explicitly selected
  `echo.span-ir/v3` domain only, also bounded `for` loops over a Core `List`
  and statement-only branches (external-action requests refuse under
  `echo.span-ir/v2` and `echo.span-ir/v3`);
- selected outcome: a deterministic target-owned review artifact with canonical
  `edict.canonical-cbor/v1` bytes and a reviewed
  `edict.target-ir.artifact/v1` digest;
- selected failure mode: stable structured target-lowering errors before any
  target artifact is emitted.

The `amblicit_syntax` crate exposes `lower_to_target_ir`,
`TargetIrLoweringFacts`, `TargetLoweringReport`, `TargetIrArtifact`,
`TargetIrSemanticClosure`, `TargetEffectSignatureFact`, `TargetIrPureBinding`,
`TargetIrExternalActionRequest`,
`encode_target_ir_artifact`, `digest_target_ir_artifact`, and stable
`TargetLoweringFailureKind` values. The lowerer consumes an already-built
`CoreModule` and explicit target-lowering facts supplied by the caller. It does
not read target facts from ambient environment, discover runtimes, or fetch
registries.

Because `CoreModule` is publicly constructible, Target first invokes the shared
whole-module Core type-integrity judgment and consumes its opaque borrowed
witness. Invalid or unresolved type references in any named definition—even an
unused one—or any type-bearing graph surface return one
`InvalidCoreIdentity` failure before Target or result-projection artifact
construction. Target-specific graph and authority checks run only after that
shared border succeeds. The border expands named definitions under the
occurrence's real depth budget, so table order or a prior shallow validation
cannot make an over-depth type lowerable. The built-in provider compatibility
seam delegates to this exact path. [TIR-REQ-044] [TIR-REQ-045]

The crate also exposes `BuiltinTargetLowerer`, `BuiltinLowererRequest`, and
`lower_with_builtin_lowerer` as an
in-process migration seam for the existing Echo and git-warp lowerers. Selection
is explicit and bound to the lowerer's target-profile coordinate. A mismatch
rejects before invocation; once matched, the complete direct
`TargetLoweringReport` passes through unchanged. Tests prove the direct and
compatibility paths produce identical Target IR artifacts, canonical bytes, and
digests. This adapter does not resolve provider manifests, load components, or
define general target plugin dispatch. [TIR-REQ-013]

For Target IR with an explicit Core/lawpack semantic closure,
`TargetLoweringReport` also carries one compiler-owned result-projection
artifact per supported intent and a separate per-intent failure map for results
outside the first closed projection language. This does not make projection
support a precondition for general Target IR consumers. The public
application-build route separately requires exactly one admitted projection and
fails closed on any projection failure. Legacy Target IR that intentionally
omits semantic closure retains empty projection and failure maps plus
byte-identical Target IR encoding. The projection artifact is outside the
Target IR digest preimage and has its own canonical schema and domain-framed
identity; its contract is defined by the
[Result Projections topic](../result-projections/README.md).

`TargetIrLoweringFacts::from_lowerability_report` derives the effect-to-intrinsic
lowering table from accepted native lowerability reports.
The derived facts use the target-profile coordinate and operation profile from
the lowerability report, along with the obstruction coordinates proven by that
report. The caller supplies a prevalidated target-profile reference, and the
bridge rejects references whose coordinate does not match the lowerability
report or whose digest is missing or malformed. Repeated identical native effect
selections are coalesced. Rejected lowerability reports cannot build
target-lowering facts. The v0.9 bridge is native-only: it consumes selected
native effect support for the explicitly supported Echo and git-warp target
profiles and does not perform adapter-chain search or general target plugin
dispatch.

Target-lowering facts also carry the operation profiles selected by
lowerability. A Core intent whose `required_operation_profile` is absent from
that explicit set rejects before Target IR is emitted.

For the supported Echo and git-warp slices, each supported Core effect node
becomes a deterministic Target IR step that records:

- the source Core effect coordinate;
- the effect result binding;
- the selected target intrinsic;
- the structured Core input expression;
- sorted obstruction failure keys and their structured obstruction arm values.

Each supported Core external-action request instead becomes one
`externalActionRequests` entry. It preserves the operation, input and settlement
types, schemas, input, scope, basis, budgets, reconciliation law, compiler-owned
binding, deterministic request id, and fixed awaiting-settlement posture. It
does not emit a target step or target intrinsic. Before copying the request, the
lowerer resolves its settlement metadata and requires the binding to be an
`ExternalActionRequest` with a structurally equivalent settlement type in both
directions. [TIR-REQ-031]

For the supported Echo slice, each supported Core `require` node before any
target step becomes a deterministic Target IR requirement that records:

- the requirement id;
- the structured Core predicate;
- a terminal or `continueObstructed` failure disposition;
- the stable obstruction reason kind and canonical reason payload fields.

git-warp does not currently claim Target IR requirement support. A Core module
with `require` nodes selected for git-warp rejects before artifact emission with
`TargetLoweringFailureKind::UnsupportedTargetFeature`.

In `echo.span-ir/v1`, intent-level Target IR requirements are pre-step guards. A Core `require` after
an emitted target step rejects with
`TargetLoweringFailureKind::UnsupportedTargetFeature` before artifact emission.
If the requirement predicate or reason payload references a local produced by an
earlier target step, lowering uses the same stable failure kind with a more
specific step-output-dependency detail. Selecting v1 never silently upgrades
that contract.

## Explicit ordered execution

`echo.span-ir/v2` under `echo.dpo@1` preserves straight-line interleaving of
effects, pure bindings, and guards. It uses `kind: "orderedTargetIrArtifact"`
and requires `executionOrder` on every intent. That list references each id
in `pureBindings`, `steps`, and `requirements` exactly once, in source order.
Instructions remain in their existing tables; the order list does not duplicate
their payloads. The result is evaluated after the ordered sequence succeeds.
[TIR-REQ-050]

For example, an effect `t.step.0`, derived binding `t.binding.0`, and dependent
guard `t.require.0` produce this review field:

```json
{"executionOrder": ["t.step.0", "t.binding.0", "t.require.0"]}
```

Core-to-Target validation still independently checks types, exact local
identities, lawpack signatures, input-only metadata authority, and
producer-before-consumer availability. Canonical encoding additionally rejects
missing, duplicate, foreign, or forward-dependent order entries, inconsistent
local references, order fields under legacy domains, and v2 without an order.
Predicate and obstruction payload dependencies count too. Input references must
be consistent with one another; their declared type is established by Core
validation, not inferred from the order table. Reordering independent valid
instructions changes the artifact digest. The existing Core semantic closure,
basis, constraints, budget, and result are preserved. [TIR-REQ-050]

The published CDDL has a separate ordered root with a required order list.
Basis and pure bindings still require semantic closure. Schema validation
establishes structural shape; the encoder and Core validator establish the
permutation, dependencies, and type authority. External-action requests,
statement branches, and loops are not supported by this first ordered contract.
There is no runtime execution or atomicity implementation in this compiler
change. [TIR-REQ-050]

Selection is explicit in `TargetIrLoweringFacts::target_ir_domain`, the CLI
projection `target.irDomain`, or a validated lawpack adapter's
`acceptedTargetIr`. A provider must independently support the new contract;
changing an adapter coordinate is not evidence of provider support. Existing
v1 artifacts, digest fixtures, and protected pre-step refusals remain unchanged.
The public CLI exposes the order and referenced pure bindings in review data.

The [Jim consumer witness](../../../scripts/consumer-witnesses/README.md) keeps
the original read/guard source body and demonstrates both boundaries: v1
refuses at Target lowering; an experimental v2 selection reaches the pinned
old Echo provider's schema gate and refuses before provider execution or
package publication. It does not repin Jim or claim a released Echo v2 target
contract. [TIR-REQ-050]

### Target profile `echo.dpo@2`

`echo.dpo@2` is Echo's effect profile. It selects the same ordered
`echo.span-ir/v2` contract described above by default, and the structured
`echo.span-ir/v3` contract (see [Structured control flow](#structured-control-flow))
when the projection `target.irDomain` or adapter `acceptedTargetIr` names it.
No other domain is selected under it: `echo.span-ir/v1` and the git-warp
domain refuse with `UnsupportedTargetIrDomain`. Its effect intrinsics are named
`echo.dpo@2.*` under both domains. An `echo.dpo@1.*` intrinsic under
`echo.dpo@2`, or an `echo.dpo@2.*` intrinsic under `echo.dpo@1`, refuses with
`UnsupportedTargetIntrinsic` and no artifact, inside loops and branches too.
[TIR-REQ-067]

Lowering and the canonical encoder use one selection table for the ordered
and structured domains. The encoder admits an ordered or structured artifact
only when its `targetProfile` selects that domain: `echo.span-ir/v2` and
`echo.span-ir/v3` under `echo.dpo@1` or `echo.dpo@2`. `echo.dpo@1` and
`gitwarp.ref_crdt@1` selection and bytes are unchanged. The only new refusal
under `echo.dpo@1` is the v3 step-intrinsic check described under
[Structured control flow](#structured-control-flow), which lowering never
triggers. [TIR-REQ-067] [TIR-REQ-080]

A public application build whose lawpack adapter accepts `echo.dpo@2` lowers
through Target and hands `echo.span-ir/v2`, or `echo.span-ir/v3` when the
adapter accepts it, to the selected provider. Whether that provider accepts it
is the provider's contract; Amblicit ships no `echo.dpo@2` provider components.
Provider support for v3 under `echo.dpo@2` is tracked by
flyingrobots/echo#947. [TIR-REQ-067]

The in-process `BuiltinTargetLowerer` seam is unchanged and serves only
`echo.dpo@1` and `gitwarp.ref_crdt@1`; a request for `echo.dpo@2` through it
refuses with `TargetProfileMismatch`. The application build does not use that
seam. [TIR-REQ-013]

## Structured control flow

`echo.span-ir/v3` under `echo.dpo@1` or `echo.dpo@2` extends the v2 execution
order with bounded `for` loops over a Core `List` and statement-only branches.
It uses `kind: "structuredTargetIrArtifact"` and requires `executionOrder` on
every intent. The order is a tree: an instruction entry is the text id of a pure
binding, step or requirement in the existing tables; a control entry is a map.
[TIR-REQ-060] [TIR-REQ-067]

Every v3 step, at any depth, names an intrinsic in the namespace of the
artifact's `targetProfile` (`echo.dpo@1.*` or `echo.dpo@2.*`). Lowering refuses
any other with `UnsupportedTargetIntrinsic`. The canonical encoder refuses a
supplied v3 artifact that breaks this with `UnsupportedValue`, and result
projection emission and verification refuse it with `CoreTargetMismatch` and
subject `<intent>.targetIntrinsic`. v1 and v2 encoding does not check this.
Obstruction key names are checked only at lowering, against the adapter's
failure mappings and declared obstruction coordinates (`MissingObstruction`,
`AmbiguousObstructionMapping`); a supplied artifact carries no mapping, so the
provider stays responsible for them. [TIR-REQ-080]

This section owns the implemented v3 canonical-format decisions. They refine
the v2 execution order and the language's bounded-loop and structured-control
rules without replacing either.

| Relationship | Targets |
| --- | --- |
| `refines` | [TIR-REQ-050](#explicit-ordered-execution), [EDICT-LANG-LOOP-001](../../SPEC_edict-language-v1.md#loops), [I-016](../../SPEC_edict-language-v1.md#i-016-structured-control-flow-and-bounds) |
| `supersedes` | none |
| `depends_on` | [Core IR contract](../core-ir/README.md#current-contract), [Target IR schema](../../abi/edict-target-ir.cddl) |
| `related` | [TIR-REQ-060](./test-plan.md#structured-control-flow-267), [Provider contract publication](../providers/README.md#current-contract), [Result projections](../result-projections/README.md#current-contract) |

The example below is abridged and is not valid JSON. The `{...}` placeholders
replace two Core values: `binder` is a Core `local-ref` and `iterable` is a Core
`core-expr`, encoded as `docs/abi/edict-target-ir.cddl` defines them.

```text
{"executionOrder": [
  {"kind": "for", "id": "t.for.0", "binder": {...}, "iterable": {...},
   "bound": {"kind": "literal", "value": 4}, "body": ["t.step.0"]}
]}
```

A `for` entry carries the Core binder, iterable and bound exactly; a `branch`
entry carries the Core predicate and `then`/`else` entry arrays. Control ids are
`<intent>.for.<n>` and `<intent>.branch.<n>`, numbered per kind in source
pre-order; instruction ids continue the intent tables, so a loop body's effect
appears once in `steps` however many elements the loop visits. The Core
evaluation budget is copied unchanged and no effective cardinality is derived,
following spec invariant I-016. [TIR-REQ-060]

The iterable is evaluated once at loop entry in the enclosing scope. The binder
is in scope only in the body. Locals a body introduces are available to later
entries of the same body, are fresh per iteration, and are not visible after
the loop. A branch predicate is evaluated in the enclosing scope and each arm
has its own scope. Obstruction-arm binders stay scoped to their arm, as in v2.
[TIR-REQ-060]

Core-to-Target validation covers nested blocks under v3: types, closed
authority, block local tables, unique identities across the intent, binder
identity, obstruction-binder freshness (an arm binder may not reuse the input,
a visible local, a loop binder or any identity already introduced in the
intent, and is itself recorded intent-wide so no sibling arm, later loop binder
or producer reuses it, while references to it stay scoped to its arm), iterable
shape (a list whose items fit the binder, with a literal bound no smaller than
its maximum), totality and intrinsic cost; a reused obstruction binder has the
stable detail `obstruction_binder_not_fresh`. Failures are
`InvalidCoreIdentity` with no artifact. The canonical encoder independently
requires every table instruction exactly once in the whole tree, nonempty
unique control ids disjoint from instruction ids, loop binders, obstruction
binders and producer bindings that are each introduced once across the whole v3
intent, and scoped producer-before-consumer references; it refuses with
`CanonicalErrorKind::UnsupportedValue`. [TIR-REQ-060]

Lowering encodes a v3 artifact before returning it and never reports
`Lowered` for one its own encoder refuses. Each control level adds a map and an
array of canonical nesting, so the wire limit `MAX_CANONICAL_NESTING_DEPTH`
(128) is reached long before the Core graph depth; that refusal is
`UnsupportedCoreNode` detail `canonical_nesting_depth`. Any other encoder
refusal would be a validation gap and refuses as `InvalidCoreIdentity` detail
`structured_artifact_unencodable`. Both name the first such intent and return
no artifact. For
a closure-free intent whose innermost block is empty, 62 nested statement
branches with a `true` predicate or 61 nested loops over a field of the input
are the deepest that lower. When a semantic closure requires the Core module
digest, a Core module too deep to encode refuses earlier, with
`InvalidCoreIdentity`. An `all` or `any`
with no values anywhere in a v3 intent (a branch or requirement predicate, a
loop iterable, or any other expression that carries a predicate, such as an
`if`) violates the Core schema: v3 lowering refuses it with
`InvalidCoreIdentity` detail `empty_predicate_aggregate`, and the v3 encoder
refuses it with `UnsupportedValue`. v1 and v2 encoding is unchanged. Under v3,
an ordered comparison (`<`, `<=`, `>`, `>=`) anywhere in an intent must compare
integers, per the closed operator set: lowering resolves both operand types and
refuses any other pairing with `InvalidCoreIdentity` detail
`inadmissible_comparison_operator`. Under v3 the same rule applies to every
source function in the module, including its preconditions, each judged in its own scope, so a helper
reached directly or through another helper cannot carry one. The v3 encoder has
no type table, so it refuses an ordered comparison only when an operand is
provably non-integer from the artifact itself (a non-integer constant, a record
or list, or a local of a builtin non-integer type), with `UnsupportedValue`.
Both walks bound operand classification by the canonical nesting depth and run
their depth-guarded traversal first. [TIR-REQ-060]

Value-yielding branches refuse with `UnsupportedCoreNode` detail
`branch_binding`; a loop body or arm whose Core block result is not null refuses
with `control_block_result`; external-action requests refuse with
`ordered_external_action_request`, as under v2. A loop whose bound is a
coordinate refuses with `coordinate_loop_bound` at any nesting depth: Target
has no authenticated constant values, so it cannot prove that the coordinate's
value covers the iterable maximum and fails closed until such evidence exists.
The v3 encoder independently refuses a `for` entry with a coordinate bound
(`UnsupportedValue`), and the current provider contract publication admits only
a literal `bound`. Literal bounds are unaffected. v1 and v2 still refuse `For` and `Branch` with
details `for` and `branch`, keep their exact bytes, and the v2 encoder refuses
control entries. [TIR-REQ-060]

Selection is explicit through the same paths as v2. The current provider
contract publication adds the v3 schema root, and its phased
`targetIrArtifact` shapes refuse the `echo.span-ir/v2` and `echo.span-ir/v3`
domains, so an ordered or structured document cannot drop its required
`executionOrder` by claiming the phased kind. Prior publications are
unchanged, including their unrestricted phased domain.
Result projections admit a v3 intent whose result uses the application input
or root-scope pure/effect bindings, after checking Core/order correspondence
(the Core body's nested instructions must match the Target `executionOrder`
tree node for node); loop and branch locals cannot become result sources (see
[result projections](../result-projections/README.md#structured-target-v3-bodies)).
The public application-build route therefore binds a verified v3 projection
into provider inputs. As of Echo `089c849f`, Echo's provider checks the Target
IR domain exactly and admits only v1 and v2, so a public build of a structured
operation still fails at the provider; structured support is tracked by Echo
#947. This is compiler evidence only, with no runtime loop or branch execution.
Issue #267 asks that the loop bound be charged against an effect budget; Edict
declares no effect budget today (`targetBudget` is unimplemented), so the bound
is preserved as Core data and the Core step budget is unchanged. [TIR-REQ-060]

## Shared expression and identity validation

Each Target IR intent also preserves an explicit Core basis expression when
present, the Core input constraints, Core evaluation budget, source-ordered
pure bindings, source-ordered requirements, source-ordered effect steps, and
structured Core result expression for the supported slice. Each pure binding
retains its exact compiler local, Core expression, and deterministic intent-local
identity. The lowerer neither evaluates nor duplicates helper calls and
conditionals. Malformed Core with a dangling, conflicting, forward, self, or
duplicate pure binding fails with `InvalidCoreIdentity` before Target IR exists.
Pure conditional predicates independently prove reference closure, compatible
operand types, and fixed-width integer domains at this boundary, including when
a conditional is nested inside string-shape derivation. Supported pure calls,
including `core.string.concat`, contribute their bounded result type to operand
comparison instead of falling through to literal-only inference. String
concatenation accepts valid raw or NFC bounded operands, including mixed
canonicalizations, and derives the compiler-defined raw UTF-8 result with the
checked sum of their maxima. [TIR-REQ-035] Conditional operands also validate
their nested predicate and compute a bounded least-upper-bound for their branch
results. An exact shared named reference is retained; otherwise the result uses
the canonical structural meaning rather than choosing a branch's provenance.
Byte intervals join their lower and upper bounds component-wise. Lists
recursively join their item shapes and take the wider collection maximum, while
equal-key structural records recursively join each field. This `join`
judgment is distinct from predicate `comparable`: a direct comparison is lawful
only when the complete left shape fits the right or the complete right shape
fits the left. It cannot synthesize a byte union or choose a different
compatibility direction for each record field. Structural Core judgments share
the compiler's finite 128-level type-depth boundary and one Core parser/renderer.
The depth theorem is computed over fully expanded acyclic meaning; named edges
cost zero, structural child edges cost one, and contextual depth is checked at
each use rather than cached as a boolean verdict.
Intrinsics and canonical structural records, lists, options, maps, capability
references, and external requests resolve from syntax; any such `core.types` key
rejects as an identity redefinition before artifact construction. [TIR-REQ-027]
[TIR-REQ-029] [TIR-REQ-032] [TIR-REQ-033] [TIR-REQ-037] [TIR-REQ-038]
[TIR-REQ-042] Field projection uses the same structural record inference. A
direct record or record-valued conditional can therefore supply a field without
inventing a name for its base; predicates, branches, and the selected field
still pass the same recursive type checks. [TIR-REQ-036]
Each imported non-intrinsic pure call must also match exactly one helper fact projected
from a validated lawpack export. Those facts expose read-only identity and
signature accessors but cannot be constructed or mutated by an external caller.
Target lowering checks the canonical coordinate, complete non-generic signature,
exact digest-locked owning lawpack, and independently reconstructs the exact
reachable named-type closure from the signature roots. Structural constructors
are traversed transparently and never need fictitious lawpack ownership. Every
named parent or leaf must remain below the exact lawpack and match caller Core;
missing, extra, foreign, or type-definition-substituted helper evidence rejects
as `InvalidCoreIdentity`; fabricated facts are unrepresentable at the public
API. [TIR-REQ-034] Before copying any expression-bearing Core surface, the lowerer
also traverses intent basis and constraints, requirement predicates and reason
payloads, effect inputs and obstruction values, and every external-request
value. Local references must be available in source order, scalar and declared
types must remain valid, and every executable call must pass the same exact
source-function or lawpack-helper check. The current Core obstruction arm's nonempty,
zero-argument call-shaped constructor remains an opaque application value in
that specific position; adding arguments makes it executable and subjects it to
helper authority. Empty `All` and `Any` aggregates reject through this same
predicate judgment on every copied surface, matching the Core wire schema's
one-or-more cardinality. Effect-failure binder types are checked structurally
against their enclosing effect and failure coordinates. None of these checks
recognize application nouns or verbs. [TIR-REQ-025] [TIR-REQ-039] Before the
supported graph judgment runs, one recursive identity preflight rejects empty
identities in every local table and producer class, including obstruction and
loop binders and nested branch blocks. The canonical encoder also
rejects any local identity produced by more than one pure binding, target step,
or external-action request, and reserves the implicit application-input identity
from those explicit producers, so every downstream result reference remains
unambiguous. This records authored basis, preconditions, evaluation limits, pure
computation, guard dispositions, and success-output semantics without resolving
a runtime basis, executing Echo, or admitting a bundle. [TIR-REQ-018]
[TIR-REQ-019] [TIR-REQ-020] [TIR-REQ-021] [TIR-REQ-022] [TIR-REQ-023]
[TIR-REQ-024] [TIR-REQ-026] [TIR-REQ-028] [TIR-REQ-034] [TIR-REQ-040]

Lawpack-aliased effects have an additional typed authority gate. Validated
lawpack preparation is the only constructor for an effect-signature fact; the
fact binds the source alias to the canonical export, exact manifest digest,
non-generic input/output signature, and resolved exported-type closure. The
compiler checks source calls against that signature for early diagnostics, and
Target validation independently requires exactly one matching fact, reconstructs
the same exact reachable named closure used for helpers, and checks an input that
fits the exported input plus an exported output that fits the result binding.
Missing, extra, duplicate, foreign, value-substituted, or type-definition-
substituted evidence rejects before a Target artifact exists. Native
lowerability facts remain a separate non-lawpack path. [TIR-REQ-030]
[TIR-REQ-043] [TIR-REQ-045]

When any intent has an explicit basis or pure binding, the Core module imports a
lawpack, or the Core module imports a requestable capability, the artifact carries a
`TargetIrSemanticClosure`. The closure binds the exact canonical Core
coordinate/digest plus coordinate-keyed, lowercase digest-locked lawpack and
capability sets. Equivalent resource order and duplicate identical references
canonicalize to the same Target IR identity. Conflicting resources, an empty
source Core coordinate, an unidentifiable Core, a basis-bearing artifact without
its closure, or a request operation absent from the capability closure rejects
before Target IR identity exists. [TIR-REQ-015] [TIR-REQ-017]

Canonical Target IR uses an intentional artifact-envelope value model rather
than Rust struct serialization. The reviewed digest is SHA-256 over canonical
CBOR for:

```text
["edict.digest/v1", "edict.target-ir.artifact/v1", <canonical Target IR value>]
```

The canonical value includes the artifact's own domain, digest-locked target
profile resource, non-empty source Core coordinate, optional semantic closure,
sorted intent map, optional explicit basis expressions, input constraints, Core
evaluation budget, source-ordered pure bindings and exact expressions,
source-ordered requirements, requirement predicates and failure dispositions,
source-ordered target steps, source-ordered external requests, sorted
obstruction failure keys and arms, and structured Core result expression. Target
profile and semantic-closure digests are strict artifact
references: missing digests and non-lowercase `sha256:<64 hex>` review strings
reject before hashing.

Reviewed Echo and git-warp Target IR byte/digest goldens live under
`fixtures/target-ir/canonical/`. `cargo xtask target-ir-goldens --check`
regenerates them from executable lowering and canonical encoding, and
`cargo xtask verify` includes that check.

[`edict-target-ir.cddl`](../../abi/edict-target-ir.cddl) defines the
`target-ir-artifact` root from that canonical value shape. The provider contract
pack assembles it with the common and Core rules it references, verifies the
complete rule closure, and checks both reviewed Target IR artifacts through the
compiled root. This is structural wire-schema evidence for valid
lowering-produced artifacts; the lowerer and encoder continue to own semantic
identifier validity and canonical ordering or deduplication of set-like
fields. The schema has separate closed and legacy artifact variants, so an
external artifact carrying an explicit basis cannot validate after its semantic
closure is removed. [TIR-REQ-014] [TIR-REQ-015]

Bundle assembly can now consume a real `TargetIrArtifact` through
`assemble_contract_bundle_from_target_ir`. That path computes
`targetIrDigest` from canonical Target IR bytes and writes the same digest into
the manifest, recomputes the expected semantic closure from the exact supplied
Core, and requires both the artifact closure and bundle lawpack set to match.
Standalone canonical Target IR encoding provides deterministic structural
self-validation; it cannot reconstruct dependencies that a caller erased from
an in-memory artifact. The computed assembly path is the separate
cross-artifact corroboration boundary. The supplied-reference assembly path
remains available for already-digested external artifact graphs, but the
computed Target IR path has no caller-supplied target IR digest field.

Selecting a target profile outside the explicit supported set rejects with
`TargetLoweringFailureKind::UnsupportedTargetProfile`. Selecting an unsupported
Target IR domain rejects with
`TargetLoweringFailureKind::UnsupportedTargetIrDomain`. Selecting Echo without a
digest-locked target-profile reference, or selecting git-warp without a
digest-locked target-profile reference, rejects with
`TargetLoweringFailureKind::UndigestedTargetProfile`. Supplying a Core module
with an unsupported ABI rejects with
`TargetLoweringFailureKind::UnsupportedCoreAbi`. Supplying a Core module with
floating imports rejects with `TargetLoweringFailureKind::UndigestedCoreImport`.
Supplying unsupported Core capability flags rejects with
`TargetLoweringFailureKind::UnsupportedCoreCapability`. Supplying Core nodes
outside the supported pure binding, effect, external-request, and Echo
requirement shapes
rejects with
`TargetLoweringFailureKind::UnsupportedCoreNode`. Under `echo.span-ir/v3`, bounded
`for` loops and statement-only branches are also supported shapes, and
external-request nodes reject as they do under `echo.span-ir/v2`. Supplying a target-specific
Core feature that the selected target does not support rejects with
`TargetLoweringFailureKind::UnsupportedTargetFeature`. Missing or ambiguous
effect lowering facts, non-Echo target intrinsics, missing operation-profile
support, and obstruction keys absent from the selected target facts also reject
before any artifact is emitted. A Core intent with no target-owned pure bindings,
requirements, steps, or external requests, or a Core module with no intents, rejects with
`TargetLoweringFailureKind::NoTargetSteps`. Under `echo.span-ir/v3` this holds
for the whole order tree: an intent whose loops and branches contain no
instruction (for example only an empty branch or an empty loop) refuses with
`NoTargetSteps`, and the v3 encoder refuses an intent with no instruction. Duplicate target-lowering facts are
ambiguous only when they match an effect used by the Core module being lowered;
unrelated duplicate facts do not block the supported artifact.

## Deferred

The following are not implemented by this slice:

- Echo runtime execution;
- Echo verifier completeness;
- admission generation;
- general target-lowering plugin dispatch;
- git-warp runtime execution, commit object creation, and CRDT reducer
  verification;
- Echo runtime receipts for first-class resumable obstruction strands;
- Echo request admission, adapter execution, and settlement resumption;
- additional target profiles beyond Echo and git-warp;
- v2 chained or composite adapter resolution;
- provider and runtime execution of structured v3 intents (Echo #947);
- value-yielding branches, `Map` iteration, and an effect budget charged by
  loop bounds.

The verification matrix is tracked in [test-plan.md](./test-plan.md).

## List literal boundary

A Core `list` expression fits its declared `List<T, max=N>` only when it has at
most `N` elements and each element independently fits `T` with available
authority. Target checks this without trusting the source compiler: excess
elements, wrong element types, foreign locals and non-list binding types refuse
with `InvalidCoreIdentity` and no artifact. These checks do not claim runtime
list evaluation. [TIR-REQ-058]

## Target pure intrinsic boundary

Target accepts a call to a target pure intrinsic only against facts pinned to
exactly the lowering target profile and a matching digest-locked target import,
with the contract's arity, argument fit and result type. It recomputes each
call's cost itself from operand bounds it establishes: a literal's size, the
larger branch of a conditional, or the resolved type maximum. A nested block's own bindings are in scope for its calls, and an intrinsic
call inside a loop body, direct or through a helper, is refused rather than
charged once. The refusal is judged by the call's presence, not its cost, so an
admitted intrinsic whose cost rule is zero is refused there too. Helper calls are
charged to the calling intent, with each helper body metered from a fresh
expression depth and call height bounded separately. Unknown coordinates, type
arguments, wrong arity, unaccepted arguments, missing or foreign facts, a
source function claiming an intrinsic coordinate, and budgets below the
recomputed cost refuse with `InvalidCoreIdentity` and no artifact. These checks
do not claim provider or runtime execution. [TIR-REQ-059]

## Byte-length boundary

`core.bytes.length` accepts exactly one operand and one exact operand type
coordinate resolving to bounded structural Bytes, and returns U64. Target
validation independently checks local authority, operand shape, exact type
coordinate, and result compatibility before emitting a pure binding or result
projection. It does not trust the source compiler's earlier checks. Forged
signatures, dangling operands, coordinate substitution, and narrowed result
widths reject with `InvalidCoreIdentity` and no target artifact. Runtime
interpretation remains a separate consumer obligation.

Byte-length type inference reuses the operand's validated coordinate instead of
performing separate authority and type walks. A deterministic test-only counter
bounds repeated validation through nested conditional predicates; public tests
also reject an unavailable local hidden in the innermost length call. These
checks do not claim a bound on every compiler pass. [TIR-REQ-048] [TIR-REQ-049]

## Byte UTF-8 predicate boundary

`core.bytes.isUtf8<OperandType>(bytes)` retains exactly one structural byte
coordinate and one operand, producing Bool. Target validation independently
checks the operand's authority, exact coordinate and result compatibility.
Forged arity, substituted coordinates, foreign locals and non-Boolean binding
results refuse with `InvalidCoreIdentity` and no artifact. A nested slice still
requires the existing totality proof in its evaluation scope. These checks do
not claim provider or runtime UTF-8 execution. [TIR-REQ-055]

## Byte count boundary

`core.bytes.count<OperandType>(bytes, b"x")` retains exactly one structural byte
coordinate, one operand and one constant needle of exactly one byte, producing
U64. Target validation independently checks the operand's authority, exact
coordinate, needle shape and result compatibility. Forged arity, substituted
coordinates, empty, multi-byte or non-constant needles, foreign locals and
non-U64 binding results refuse with `InvalidCoreIdentity` and no artifact.
Target's own unsigned-addition proof bounds the count by the structural operand
maximum and refuses sums that could exceed the width. These checks do not claim
provider or runtime execution. [TIR-REQ-057]

## Byte-slice boundary

`core.bytes.slice<OperandType>(bytes,start,end)` takes one exact structural byte
coordinate and three operands, including two U64 endpoints. Its result is
`Bytes<max=N>` for the resolved operand maximum N. Target inference validates
each operand once per inference call and independently checks local authority,
endpoint widths and the conservative result bound.

A separate Target-owned totality walk requires `start <= end <= len(bytes)`
from exact conjunctive input evidence, positive expression-level conditional
arm comparisons, or unconditional equal/zero relations.
Within an ordered `All`, each child must be total before its predicate becomes
proof for later children. The walker retains borrowed predicate references,
not cloned Core trees. Reordering a partial expression before its proof refuses
with `InvalidCoreIdentity`. This scope is confined to the conjunction: separate
input constraints retain their canonical set encoding and cannot justify one
another or the earlier basis. [TIR-TP-084]
It traverses all expression-bearing intent locations. Basis predicates and each
separate input predicate start without assumptions from other input constraints.
Forged signatures, missing proofs,
foreign locals and incorrect proof scope reject with `InvalidCoreIdentity` and
no artifact. This walk is shared with subtraction, while the Target proof
routine remains independent from the source compiler. [TIR-REQ-051]

Public Core integrity validation rejects graph nesting beyond 128 edges before
Target traversal. The totality walker independently applies that same ceiling,
carrying one depth counter across expression/predicate transitions and nested
blocks rather than resetting it at a node-family boundary. Over-limit totality
checks fail closed. [TIR-REQ-052]

The existing Call schema carries the operation without changing wire shape or
prior canonical identities. This compiler capability supplies no UTF-8 or rope
semantics, runtime slice execution, or byte-copy budget charging. A provider may
accept and package the preserved call while the evaluator still lacks execution
support; a successful build or verifier report does not discharge those consumer
obligations.

## Byte-concatenation boundary

This section owns the implemented byte-concatenation lowering decision.

`core.bytes.concat<LeftType,RightType>(left,right)` carries two exact structural
byte coordinates and ordered operands. Target independently checks both arities,
resolves both byte bounds without unwrapping nominal types, and infers each
operand once per inference call to validate its coordinate and local authority.
The checked sum of maxima yields `Bytes<max=L+R>`; positive minimum and exact
length are not inferred. Overflow, forged signatures, unavailable operands,
or incompatible destination bounds return `InvalidCoreIdentity` with no
artifact. [TIR-REQ-053]

| Relationship | Targets |
| --- | --- |
| `refines` | [EDICT-LANG-LEN-001](../../SPEC_edict-language-v1.md#refined-scalar-types) |
| `supersedes` | none |
| `depends_on` | [`COREIR-REQ-002`](../core-ir/README.md#current-contract), [TIR-REQ-044](#current-contract) |
| `related` | [`CSPINE-REQ-043`](../compiler-spine/test-plan.md#bounded-byte-concatenation), [TIR-REQ-053](./test-plan.md#bounded-byte-concatenation) |

The existing Call encoding carries this generic operation. It does not add
text interpretation, application limits, byte-copy charging, or evaluator
execution. An accepted provider package is separate evidence from runtime
support for the preserved call.

## Unsigned subtraction boundary

The target lowerer recognizes `core.integer.subtract<U32/U64>` with exactly two
same-width operands. A target-owned Core walk independently checks that each
subtraction is total from identical operands, zero, ordered constants, or exact
operand order in conjunctive input predicates or a positive expression-level
conditional arm. It does not invoke the source
compiler's proof routine. Basis and input predicates are checked without using
those predicates as already-established evidence. Disjunctive and negated
predicates do not authorize subtraction.

This is Target IR validation, not provider acceptance or Echo execution. The
adversarial cases and public application witness are tracked under TIR-REQ-046
and issue #212; producer locks remain unchanged. An isolated Jim application
copy with a guarded deleted-byte-count expression builds successfully through
the pinned provider, while execution through the original Echo evaluator still
returns `UnsupportedProgram`.

Operand type inference validates each nested subtraction once per type walk,
including operands reached through conditionals and record fields. A returned
type coordinate includes integer-literal and local-reference validation;
comparison shape inference reuses that judgment instead of validating the same
subtree again. Test-only visit counters check this work bound without elapsed-time
thresholds. Public lowering tests retain rejection of nested overflowing,
negative-unsigned, and malformed integer literals. The existing canonical
container nesting ceiling still applies. [TIR-REQ-047]


## Source-owned function authority

Source calls resolve against the complete Core function table, separately from
imported lawpack facts. Independent Target checking validates every function's
ordered local frame, binding/result types, exact call signature and totality,
including definitions unused by intents. A source/imported authority collision
refuses. Core preflight rejects cycles and source paths over 128 frames; this
is not a proof of combined imported runtime depth. [TIR-REQ-054]

Calls, ordered arguments and conditional/pre-body placement are copied without
inlining. Any nonempty source-function table forces the semantic closure to bind
the exact complete Core digest, even for a require-only intent without imports
or a basis. Existing `NoTargetSteps` and result-projection restrictions remain.
Provider schema admission and pure/read runtime function execution require the
consumer to select and implement the new published contract explicitly.

## Byte lookup and expression-level conditional proofs

`core.bytes.at<OperandType>(bytes, index)` requires the same byte operand
coordinate, a U64 index and a U8 result. Target independently proves strict
`index < len(bytes)` for the same operand, or a constant index below its declared
minimum length. A maximum alone cannot prove presence. The proof is reconstructed
from caller-supplied Core; source acceptance is not trusted.

Expression-level `CoreExpr::If` arms extend enclosing facts with their selected
predicate truth. Positive arm comparisons also prove the domains of subtraction,
addition and slicing; swapping their arms must refuse independently of the source
compiler. These operations retain their existing conservative proof rules:
negated and disjunctive facts do not establish their bounds. Byte lookup also
recognizes strict inequalities implied by a false predicate and the false prefix
of lazy `Any`. Facts are scoped to the evaluated arm or lazy operand.

Statement-level and branch-yield `CoreNode::Branch` forms, and `require`, do not
extend the proof facts. The supported expression is `if ... then ... else ...`.
Provider admission, input enforcement and runtime execution remain separate gates.
[TIR-REQ-061]

## Checked variant construction

Variant expressions are checked against the exact resolved union identity,
selected case and required payload. Target rechecks payload expression types,
integer widths, bounds, nominal contracts and available locals from untrusted
Core. The same identity rule applies through helper calls and local references,
so a structurally identical union cannot substitute for the declared one.
Executable witnesses cover payload scope/cycle checks, graph depth, byte-lookup
totality and exact helper-call argument/return identity. Dedicated payload
mutation witnesses for intrinsic-cost, operator-admissibility and execution-order
traversals remain planned in TIR-TP-118. [TIR-REQ-062]

This is native Target IR validation and lowering. Provider acceptance, runtime
variant values, runtime matching, recursion and variant-valued external result encoding
are separate implementation gates.

Target requires `core.variant/v1` whenever the Core type table contains a variant,
including unused declarations. Missing capability metadata refuses as
`InvalidCoreIdentity` before unknown capabilities are checked; after that check,
unknown names and versions refuse as `UnsupportedCoreCapability`. The capability list remains hash-significant.

Native Target lowering can retain internal variant bindings, but result-projection
emission and independent verification reject variant-bearing output graphs of
otherwise projectable source leaves with `OutputShapeMismatch`. Constructor
expressions themselves refuse earlier with `UnsupportedExpression`. This includes projecting an entire aggregate containing a
variant. Direct, record and list outputs have executable refusal witnesses;
scalar-output controls still project. A refusal is recorded separately in
`result_projection_failures`, so the native Target artifact may remain available.
A module with no target-owned steps still refuses as `NoTargetSteps`, regardless
of whether its input is variant-typed. [TIR-REQ-062]

A variant-typed input can flow through a source helper while a scalar output
retains its result projection. This native Target witness does not establish
provider admission or runtime input decoding. [TIR-REQ-062]

### Exhaustive match expressions

Native Target independently checks the scrutinee's variant identity, exact case
coverage, payload binder types, lexical scope and each arm's result type.
Record-valued matches retain their field shapes. Type, authority, totality,
intrinsic-cost and execution-order traversals enter each arm's scope; cost
bounds take the maximum alternative after the single scrutinee cost. The
canonical wire form was already reserved in `edict-core.cddl`; `core.variant/v1`
continues to identify the variant type inventory. This does not establish that
an older provider accepts matching. [TIR-REQ-063]

Match expressions in basis and reason payloads must have compatible result
shapes even though those metadata positions do not supply an expected type.
This independent judgment includes lists and records containing lists; empty
list literals take their element shape from nonempty peers. It does not extend
the comparison language. [TIR-REQ-063]

For costed intrinsic arguments, a match establishes its byte/list bound from
its largest arm, with payload references resolved in that arm's scope. Empty
list literals contribute zero. This retains the intrinsic meter's existing
conditional-bound rule for match alternatives. [TIR-REQ-063]

Field and type recovery use value-capable match shapes rather than requiring
all sibling fields to be comparison operands. A scalar field remains available
when a matched record also contains an unrelated empty or nonempty list literal.
Direct list-match comparisons remain outside the comparison language.
[TIR-REQ-063]

Match coordinate inference derives the scrutinee type once and reuses it when
arm-coordinate joining needs structural fallback. An invalid nested scrutinee
propagates refusal without restarting inference through that same subtree.
Deterministic public-lowering tests bound coordinate visits for valid and invalid
chains at depths 4 and 12; they do not establish whole-compiler complexity.

## Bounded fold validation

The independent meter also applies to modules requiring `core.list/v1`, including
intents without a fold. Native Target recognizes typed list length, access,
append and concatenation calls, derives each result from the validated operand
coordinates, and rechecks strict access/capacity guards on the exact operands.
Length and access permit compatible widening of outer capacity and structural
item bounds. Access still requires a strict guard against the actual length of
that operand; a claimed capacity cannot replace its length in the guard.
List append preserves its declared capacity. Concatenation requires identical
item coordinates and checks the sum of independently reconstructed operand
maxima. Both operands must retain their exact capacities and semantically
equivalent item types; widening compatibility alone cannot authorize a larger
claimed operand type. Structural record names may differ when their fields and
bounds agree in both directions. Conditional and matched joins can also render
the common structural record type when neither named type contains the other.
Append and concatenation reuse each independently validated operand coordinate
for compatibility and capacity checks. Nested call chains therefore avoid
duplicating inference at every level; separate totality and guard checks remain.
Wider enclosing result bounds remain permitted. Changed nominal element
identity, weaker/removed guards, narrower operand bounds and sum overflow refuse.
Conditional and matched record projections preserve declared list item coordinates.
The meter derives storage from validated structural field shapes for anonymous
nested records as well as named types, with checked arithmetic and depth limits.
Operand validation and full bounded storage/copy costs include nested payloads;
checked arithmetic and step/storage budgets are enforced independently of source
estimates. The simple length specimen's native bound is 294 steps and 1,350 bytes;
either one-unit-short budget refuses. These are native compiler artifacts, not
provider execution evidence. [TIR-REQ-066]

Native Target recognizes `core.fold/v1` and checks a source step with matching
parameter/return coordinates and an initial value compatible with that state.
A wrong initial value can pass shared Core structural integrity and still fail
Target with `InvalidCoreIdentity`. [TIR-REQ-064]

For modules requiring `core.fold/v1`, native Target independently reconstructs
conservative Core evaluation steps and allocated bytes for each intent. It
charges initial evaluation, transitive source calls, parameter/result validation,
every iteration (including a done/terminal state), nested folds and value storage.
Sized intrinsic operands derive fold maxima from the validated state type.
All addition and multiplication are checked; unknown work or an exceeded ceiling
refuses `InvalidCoreIdentity` without an artifact. Imported helper budgets come
from the exact validated lawpack adapter, not estimates in Core. [TIR-REQ-065]

A fold-capable module declares `core.fold/v1`; every intent in that module uses
this native accounting model, even if an individual intent does not reach a fold.
A portable value cell is an accounting unit of 64 bytes, not a measurement of
host allocator usage. Runtime soundness must be established against the eventual
executing consumer separately.

Portable accounting uses 64-byte value cells, bounded byte/text/list storage,
record keys, variant metadata and maximum branch work. Payload-bound matches
include surrounding-frame storage. An Option value is one presence cell plus its
item. Fold-capable modules currently refuse types outside this accounting
subset (map/capability/request values), symbolic
collection-loop bounds and external-action request nodes. Modules without the
fold capability retain their existing cost checks. Native bounds are conservative
and can reject a compiler-accepted operation near its budget ceiling.

`Lowered` remains a native compiler result. Provider/runtime execution, independent
provider verification, effect execution costs, output encoding limits and runtime
admission retain their separate authorities; this meter does not establish the
full #268 runtime contract or the authored rope cutover.

## Integer operation validation

Native Target derives the result of `core.integer.checked*`, `core.integer.min`
and `core.integer.max` itself: the single type argument must be `U8`, `U32` or
`U64` and both operands must independently have that type. Checked calls return
`Option<T>` and need `core.option/v1`; `min` and `max` return `T`. All are
total. Target recomputes `min`/`max` upper bounds for addition proofs from the
Core it receives and charges these calls as scalar arithmetic. Runtime results
are a provider gate. [TIR-REQ-081]

## Option validation

Native Target admits `core.option/v1` and derives the result of each
`core.option.*` call itself from its item type argument: `some` checks its value
against the item, `isSome` and `unwrap` require an operand whose independently
derived type is `Option` of exactly that item, and `default` also checks its
fallback. A missing capability, forged item coordinate, wrong operand, wrong
fallback or wrong arity refuses `InvalidCoreIdentity` without an artifact.
[TIR-REQ-075]

`core.option.unwrap` is total only on a local that a dominating `isSome` fact
names: an expression-if `then` arm, the right operand of a conjunction, or the
`then` block of a statement branch. Statement-branch presence is held apart
from the general facts and read only by `unwrap`, so byte, list, arithmetic and
function-precondition proofs keep their existing rule.
Branch-yield bindings still refuse `branch_binding` in every domain. Source
refinement is not trusted. These are native judgments; provider acceptance and
runtime Option values are separate gates. [TIR-REQ-075]

## Function preconditions

Target judges source-function preconditions itself rather than trusting the
compiler. Each precondition must be a total, typed predicate whose only locals
are the function's parameters, with no source-function call, fold or match.
Each function body is judged total with its preconditions as facts. Every call
to a precondition-bearing function, in an intent or another function,
instantiates each precondition with the call's arguments and must prove it
from the facts that dominate the call, by the specification's order proof or
an identical fact. A fold whose step carries preconditions refuses. Any failure
refuses with `InvalidCoreIdentity`, so Core that drops a precondition its body
needs, adds one its callers do not establish, or reads a non-parameter local is
refused. Target IR carries the call; the precondition stays in the Core the
artifact's semantic closure digests. [TIR-REQ-068]
