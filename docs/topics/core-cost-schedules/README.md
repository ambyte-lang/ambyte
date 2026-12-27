# Core cost schedules

This shelf owns how Core evaluation is converted into the steps and allocated
bytes that an intent's `coreEvaluationBudget` bounds
([EDICT-LANG-COST-SCHEDULE-001]). A module is compiled and admitted under one
of two schedules.

| Schedule | Selected by | Core marker |
| --- | --- | --- |
| Copying, `edict.core-cost/v1` | Default | None |
| Shared-read, `edict.core-cost/v2` | `"coreCostSchedule": "edict.core-cost/v2"` in `edict.application/v1`, or `CompilerContext::with_core_cost_schedule(CoreCostSchedule::SharedReads)` | Required capability `core.cost.shared-reads/v1` |

## What `maxAllocatedBytes` counts

Under both schedules `maxAllocatedBytes` is cumulative logical allocation: the
sum of the size of every value built, charged when it is built and never
refunded when it dies. Three quantities stay distinct. The static bound is
what the admitter computes before running. The runtime charge is what a meter
records while running, and a runtime reports exactly the charge the schedule
specifies; the static bound never falls below it. Peak live capacity and peak
process memory (RSS) are not charges: RSS is performance evidence only, and no
deterministic peak-live logical limit exists yet.

## Copying schedule

Every evaluated value is charged at its full type size, in 64-byte cells.
Reading a local, projecting a field, indexing a list, passing an argument and
carrying fold state each cost as much as copying the whole value. This mirrors
Echo's copying pure evaluator. It is unchanged by the shared-read schedule.

## Shared-read schedule

Values are immutable and shared by reference.

- Reading a local, a parameter, a field, a list element (`listAt`) or fold
  state costs one step and allocates nothing. So do `if`, `match`, `fold`, a
  call and `fail` themselves.
- A call costs one step per parameter plus one for the result, in addition to
  the callee's body. A fold costs one step per iteration plus the step call,
  for every iteration of its bound.
- Building a value charges its shell, `cells + 1` steps and `bytes`
  allocated: a record is one cell plus one per field (64 bytes plus 64 and the
  key length per field); a list literal is one cell plus one per item, and a
  `listAppend` or `listConcat` result one cell plus one per item slot, counted
  as described below, 64 bytes each; a
  variant is seven cells and `463 + type name + case` bytes; a scalar constant
  or `listLen` result is one cell. Shared children are not charged again.
- A match payload binder costs one step; dispatch costs one step per arm plus
  one.
- Unchanged from the copying schedule: intent input and output are charged at
  full size, and every prelude call that builds a new value (byte and text
  operations, integer operations, `Option` constructors and readers) is
  charged that value's full size as steps and allocated bytes, plus its
  copying-schedule call work. Effects and
  target intrinsics keep their own rules below.
- `len(b)` and `at(b, i)` read a stored length or one octet, so their call
  work charges the byte operand `b` one cell (65 steps) instead of its bytes.
  `len` costs 129 call steps (`b`'s cell and the result's 64 bytes) and `at`
  194 (`b`'s cell, the index cell and the result's 64 bytes), each plus the
  integer it builds, whatever `b`'s bound or length. Echo charges the same
  constants at runtime (issue #423).
- `slice(b, s, e)` copies only its result, so its call work also charges `b`
  one cell instead of its bytes; its result is charged in full (issue #430).
- A comparison is charged its smaller operand's full size, not the larger's:
  byte operands of unequal length differ without a scan, so a scan never
  passes the shorter one, and the same charge bounds every other comparable
  type. Equality against a 4-byte literal therefore costs 68 steps whatever
  the other operand's bound (issue #430).

A new list shell (`listAppend`, `listConcat`) is sized by the largest length the list can provably have, when one is known, and by its declared maximum otherwise. The meter tracks length bounds through locals bound by a plain `let`, record fields, `if … then … else` and `match` expressions (the largest arm, and only when every arm proves a bound), calls to functions of the module, and folds. A list literal of `n` items has bound `n`; an append adds one and a concatenation adds the right operand's bound, both capped at the declared maximum.

A list from intent input, an element read (`listAt`), a foreign call, a variant payload or any other source has no proven bound. Neither has a local bound by a failure-mapped `let` (`let x = f(…) else …`), by an `if` with `yield` blocks, or by an effect, whatever its right side proves. Reading such a list still allocates nothing; the declared maximum is charged when `listAppend` or `listConcat` builds a new shell from it. The rationale has [worked examples](rationale.md#worked-examples).

A fold is
charged round by round under the bounds the previous round produced. Once the
state's bounds stop changing, or return to earlier values as when a step swaps
two lists, the rounds since then repeat, so the meter multiplies their cost
instead of evaluating them again. Every round of the bound and every arm's
maximum are still charged.

The same bounds size the whole-value charges that scale with a value's size:
the scan of a comparison and the copies a foreign call makes of each argument
and of its result. A list with a proven bound `n` counts `n` items, never more
than its declared maximum; a record is sized field by field, and a record
literal sums its sized fields. A value with no proven bound, or one written in
place as an `if`, `match` or `fold`, keeps its declared size, and the result is
never above that size.

The source checker admits a shared-read budget with native Target's meter in
`target_ir/fold_work/shared_reads.rs`, so source and Target minimums are equal.
Native Target applies the schedule only when Core requires the capability.
Removing the capability makes Target apply the copying schedule, which refuses
the smaller budget with `InvalidCoreIdentity`.

A call to an imported lawpack helper or a target pure intrinsic runs outside
the shared heap. Each argument is charged as a full copy in and the result as
a full copy out, as under the copying schedule, plus the callee's declared
cost template: the lawpack adapter's helper budget, or the intrinsic's
`base + perArgumentMax × operand maximum` rule. The source checker reads the
same authenticated helper and intrinsic facts that native Target receives.

Native Target's separate intrinsic-cost check follows the same loop rule:
under the shared-read schedule it charges a literal-bound `for` body once per
iteration instead of refusing an intrinsic reached from a loop. Under the
copying schedule an intrinsic inside a loop body is still refused.

The meter has no rule for an external-action request or a `for` loop over a
non-literal bound, so a shared-read module containing one is refused with
`InvalidBound`. A refused shared-read budget reports the static steps and
allocated bytes it needs.

When that work is computed and exceeds the budget, `CompilerError.budget_excess` holds a `BudgetExcess`: the required and declared steps and the required and declared allocated bytes, all exact. A refusal for unestablished work has the same stage, kind and span but no detail, so a consumer can tell the two causes apart without reading the message. A missing detail does not prove that a refusal had nothing to do with a budget. Copying-schedule refusals never carry it, because no copying check knows the whole required work, and neither do refusals of cumulative loop work or of output bytes under either schedule. Code that constructs `CompilerError` with a struct literal must initialize `budget_excess`, usually to `None`.

## Effect cost templates

An effect node is charged its provider's cost template when the target's
intrinsic catalog publishes one (`edict.target-profile.intrinsics/v3`,
`effectCostRule` on each effect intrinsic). Under the shared-read schedule the
template replaces the generic charge of that step, and no result binding or
annotation scratch is charged. The full shared-read charge of an effect step
with a template is:

```text
effect step = input expression
            + template
            + (1 step, 0 bytes)    the effect node's own step
            + (1 step, 64 bytes)   if the step maps any obstruction arm
            + each callable obstruction arm's expression
```

A template nests at most to level 10 (`steps` and `bytes` are level 0; each
nested expression, measure, type or record field is one level deeper).
Effect-cost admission and the published catalog schema use the same limit. The
schema applies it to every rule in the catalog; admission applies it to every
rule it reads, which are those of the effects the program uses. See the
[pack README](../../../fixtures/provider-contracts/effect-cost-catalog-v1/README.md).

The node step and the empty obstruction payload stay outside the template, as
in Echo's effect-body judge, which charges every node of an effect body one
step. In an intent whose body holds an effect node, each `let` is also charged
its binding type's validations (`validations` of the provider value shape, the
same measure templates use) on top of its expression and node step, because
Echo validates the bound value against its declared type there. A pure
shared-read intent's `let` is not, matching Echo's pure-intent judge. A `let` whose type the provider value shape
cannot express (text, unit, a map or a reference) therefore leaves a
shared-read effect program's work unestablished, and the program is refused
with `InvalidBound` ("shared-read Core work is unestablished") on any target,
with or without a `/v3` template; Echo has no such values and refuses it too.
The same `let` in a pure shared-read intent still compiles.

An `attempt` in such an intent is charged what Echo's shared executor charges
on its costlier path. Success binds the call's result without validating it,
so it adds nothing. A failure arm builds its payload record and encodes it as
the obstruction payload:

```text
attempt = node step (1, 0)
        + value expression
        + max over arms of:
            each payload field's expression
          + (1 + 1 + n steps, 64 + sum of (64 + name length) bytes)
                                   the record's expression step and its shell
          + copying size of the payload record's type
                                   its encoding, Echo's shape(record) scratch
```

An empty payload therefore costs (3 steps, 128 bytes). Each field adds one
keyed cell to the shell, (1 step, 64 + name length bytes), and its encoding,
the field's type at copying size plus its key: a `U64` field `at` adds
(1, 66) to the shell and (2, 130) to the encoding, besides its own
expression. A failure declares no payload types, so a field is encoded at the
type its value has, as Echo's lowerer infers it: a record-literal value is
sized structurally, so `at: { value: n }` encodes as `{ value: U64 }`, (2, 133)
more than `at: n`. (A list literal cannot be a payload field value: the source
checker refuses it without an expected type.) A `require` in such an intent is
charged the same way: its failing path builds and encodes the payload, and its
passing path adds nothing after the predicate, so the failing path is the
larger:

```text
require = node step (1, 0)
        + predicate
        + each payload field's expression
        + the payload record's expression step and shell
        + copying size of the payload record's type
```

A pure shared-read intent's `attempt` or `require` charges only its payload
fields' expressions, as before. A literal-bound loop in a shared-read intent
whose body holds an effect node is charged as warp-core's shared executor
runs it, which binds each item by sharing it and evaluates no result for the
loop body:

```text
for = node step (1, 0)
    + iterable expression                      once
    + bound × ( (1 + validations(binder type), 0)
              + each body node's charge )      per iteration
```

So the effect node step, the `let` validations, the `attempt` arm and the
`require` payload inside the body are all multiplied by the bound; the
iterable and the loop's own node step are charged once. The binder is not
charged a copy of its value and the body's `Null` result is not charged:
(2 steps, 128 bytes) per iteration less than before for a `U64` binder,
matching Echo's effect-body judge. A pure shared-read intent's loop, and
every loop under the copying schedule, still charge the binder's value and
the body result per iteration. Under the copying schedule the template is
added on top of the generic charge, so copying-schedule results are unchanged
from the first template release. A type path may step into list items with `item` and then name fields inside
the item with `then`. The path names one item's type, so its measure is a
per-item bound; see the grammar in `rationale.md`. Templates are closed `u64`
expressions over the effect's declared input and output types (`bytesMax`,
`listMax`, the provider value shape `copy` and `validations`), named
parameters, the module's costliest source helper, and
`{ helper: { parameter: name }, of: "steps" / "bytes" }`, one call to the
source helper a `helper` parameter names. Under the shared-read schedule
`helper` prices exactly the named helper; under the copying schedule it charges
the costliest helper, as `costliestHelper` does, once the named helper is known
to exist.

The `input` side of a type path names the type of the effect's input
expression when that expression establishes one (a typed local, a helper
call's return type, a field of a typed value). An input written as a record
literal, or a conditional of two literals, establishes none; its side is then
the effect's declared input type from the authenticated lawpack signature,
which the input is checked against and Echo validates the value against
before the template runs. So a literal input costs exactly what the same
literal bound by a typed `let` of the declared type costs, minus the `let`'s
own terms: its node step (1, 0), its effect-body `validations` of the type,
and the effect's local read (1, 0). Before this, such a program was refused
with "shared-read Core work is unestablished" whenever its effect had a
template (#341, jedit#410). A field projection of a record literal that holds
a list literal is still refused, by the source checker, which gives a list
literal no type without an expected one.

The catalog's top-level `parameters` map declares each parameter's field path
into the application's operation configuration (the `targetConfiguration` the
lawpack pins by digest) and its kind, `uint` or `helper`. Echo's catalog at
echo `44098b15` declares `maxEdgeScans` at `graphReads.maxEdgeScans` (`uint`)
and `selector` at `graphReads.closureSelector` (`helper`). That commit is on
Echo's unmerged draft PR #1029, not on Echo's main; Ambyte vendors the
catalog from it in `fixtures/echo-target-intrinsics-v3/` and must re-vendor it
when #1029 merges. Ambyte reads the configuration only
at the declared paths, and only for parameters a selected template uses. An
undeclared parameter, a missing value, or a value of the wrong kind refuses
the catalog with `InvalidParameter` (`TargetIntrinsicInvalidParameter` in the
application build). Pure-intrinsic admission, which the build runs first on the
same file, accepts the `parameters` key in a `/v3` catalog only; a `/v2`
catalog with it is still `MalformedCatalog`.
A `/v2` catalog is refused at admission as `MalformedCatalog` (#374): `/v3` is the one catalog version.

`admit_target_effect_costs` admits the templates of the effects a lowering
selects from the same pinned catalog as the pure intrinsics; the application
build does this whenever `target.pureIntrinsics` names a catalog, with or
without pure requirements (`required` may be omitted or empty). The catalog's
location comes only from that declaration: the profile pins the catalog's
identity and digest, and the compiler does not search the provider package.
So under the shared-read schedule a build whose program invokes an effect and
that declares no catalog is refused with `TargetIntrinsicCatalogUndeclared`;
it is never charged the generic effect step in place of the pinned templates.
The copying schedule keeps its behaviour: without a declaration it charges no
templates. The
templates reach the compiler with `CompilerContext::with_target_effect_costs`
and native Target with `TargetIrLoweringFacts::with_target_effect_costs`.
Under the copying schedule the source checker re-checks each intent with its
budget reduced by its template work; under the shared-read schedule the shared
meter charges each template where the effect node is charged. A literal-bound
loop charges its body per iteration. The [shared-read branch rule](#branches-in-shared-read-effect-bodies)
gives the bound for a branch in an effect body. A template
whose path does not resolve, or whose `helper` parameter names no source
helper in the module, is refused with `InvalidBound`. One analysis of an intent
works out the provider value shape of each type definition once per spelling of
its name (`Choice` and `pkg@1.Choice` are two), however many references reach
it; each reference is still charged, and is checked against the type depth
limit where it stands. The declared value sizes behind the meter's other
charges follow the same rule, with their own depth limit; a size under proven
list bounds is worked out separately for each path that carries a bound.

A `helper` parameter is a bare function name of the root (application)
module, the module Echo qualifies a `closureSelector` with. In a multi-module
source-closure build the linker keeps every root-module function under its
authored name and gives imported functions fresh linked names;
`LinkedSourceClosure::link_effect_costs` resolves each configured helper
through the linker's own record of root-module names, and the application
build calls it before compiling. A name that is not a root-module
function (a function of an imported module, a qualified name, or no function)
refuses admission with `InvalidParameter`
(`TargetIntrinsicInvalidParameter`). The application build reports every effect
cost refusal under the same specific `TargetIntrinsic*` category as
pure-intrinsic admission.

## Branches in shared-read effect bodies

For a `branch` in an effect body under `edict.core-cost/v2`, count the branch
node once and evaluate the predicate once. For each arm, bound the work of
its instructions only. Exclude both arms’ block result expressions, even
when the result is `null`.

Compute the static admission bound separately for each resource.

| Resource | Branch bound |
| --- | --- |
| Steps | `1 + predicate.steps + max(then.steps, else.steps)` |
| Allocated bytes | `predicate.bytes + max(then.bytes, else.bytes)` |

The branch node costs one step and allocates zero bytes. The two maxima
can come from different arms. For example, if the then arm needs 9 steps
and 64 bytes and the else arm needs 6 steps and 128 bytes, reserve 9 steps
and 128 bytes for the arms, then add the node and predicate charges.

At runtime the shared executor charges the predicate, the branch selection
and the instructions of the selected arm. It never evaluates that arm’s
block result. The [tariff/3 selection event](../../design/ambyte-tariff-3-decision.md#logical-bytes-touched)
touches the Boolean condition. The static step and allocation bounds do
not describe the tariff charge of an individual execution.

Echo’s ReplaceRange cross-check uses prepared inputs. Each row gives a
whole-program static bound for one revision of those inputs.

| Prepared fixture | Jedit source | Steps | Allocated bytes |
| --- | --- | ---: | ---: |
| [Original](https://github.com/flyingrobots/echo/pull/1342) | `cb32456` | 62,392,116 | 139,937,630 |
| [Refreshed](https://github.com/flyingrobots/echo/pull/1357) | `5c0214a` | 62,448,675 | 140,027,481 |

The [Echo fixture record](https://github.com/flyingrobots/echo/blob/f402785b64bb0ea6c4f8df529fc5e11a1fb15617/crates/warp-core/tests/fixtures/replace-range-bound-crosscheck/README.md)
identifies the source preparation for both revisions. See the rulings on
[Echo #1326](https://github.com/flyingrobots/echo/issues/1326) and
[Ambyte #454](https://github.com/ambyte-lang/ambyte/issues/454).

## Effect on the bounded-descent fixture

For `fixtures/lang/bounded-descent/avl-rope.ambyte`, measured by
`copying_schedule_keeps_the_rope_minimum_budgets` and
`shared_read_schedule_cuts_the_rope_budget_by_two_orders`:

| Schedule | Minimum steps | Minimum allocated bytes |
| --- | ---: | ---: |
| Copying | 647,943,859 | 1,805,252,203 |
| Shared-read | 1,324,669 | 11,615,315 |

## Effect on Jedit's rope modules

Measured through the public CLI with `jedit#410`'s Octets, Codec, Identity and
Rope modules (head `10b8d82`, intrinsic import retargeted to the measuring
provider's profile) and one entry intent that calls `rope.join`, `ids.leafId`
over `codec.leafAtom`, and a lawpack helper. The shared-read minimum is
exact: one step less is refused.

| Schedule | Minimum steps | Minimum allocated bytes |
| --- | ---: | ---: |
| Copying | 6,457,252,919 | 16,528,953,978 |
| Shared-read | 1,570,430 | 26,468,042 |

`join` alone needs 1,505,486 steps and 25,854,213 bytes under the shared-read
schedule. The shared-read byte figure is higher than the step figure suggests
because a list shell is charged at its declared 512-node maximum on every
append; it is still about 600 times smaller than the copying figure.

## Consumers

A consumer that executes shared-read Core must meter it at no more than this
schedule, and its static checks must use the same rules. Echo's evaluator and
provider lowerer do not yet do so; they recognise only the capabilities they
implement, so they refuse shared-read modules.

## Soundness evidence

A test-only reference evaluator
(`crates/ambyte-syntax/tests/core_cost_schedules/reference.rs`) meters this
schedule on actual values. Adversarial programs run at their minimum accepted
budgets on worst-case inputs and never exceed them; the
[test plan](test-plan.md) lists them. The [rationale](rationale.md) gives the
argument and rejected alternatives.
