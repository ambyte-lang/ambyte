# Collections reference contract v1

Status: **contract with an executable reference model** for
[issue #290](https://github.com/ambyte-lang/ambyte/issues/290). The executable
model checks capacity, duplicate exclusive mutations, snapshot slot/range
observations, ownership, operation work/scan limits, nested evaluation, typed
immutable ensures, and structured failure subjects/precedence. Independent
fixtures and bounded generated traces exercise these laws. Three retained
counterexamples fail when the `calibration` feature disables the capacity,
empty-range-support or owner-survival guard (`tests/calibration.rs`, run by
`--all-features`). This document does not add a compiler capability or claim
that an Echo provider accepts collections.

## Purpose and boundary

This contract gives subsequent compiler and runtime work one independently
testable meaning for places, ownership, snapshot observations, and atomic
candidates. The reference model is a deterministic Rust workspace crate,
with no dependency from the production compiler or provider. It is an oracle
for this bounded contract, not a replacement execution engine.

The design input is the collections v2 note (*places, payloads and witnessed
optics*, 2026-10-22), SHA-256
`fbc898f3237264f25fad1132aee7b05b9c23403cf72a7b64d5cdcb5f3b5aac28`.
This page and its conformance plan retain the required semantics without
requiring access to the original document.

## Representation decisions

1. **Lawpack meanings, neutral Core machinery.** Membership, ownership,
   content interpretation, permitted changes, and domain obstructions belong
   to a versioned lawpack contract. The generic Core concepts are bounded
   observation, pure values, candidate construction, basis binding, and
   costs. This issue specifies their correspondence; it does not introduce
   Core nodes, source syntax, a new provider ABI, or general optic composition.
2. **Three distinct artifacts.** A description names a bounded focus and its
   permitted operations, but carries no authority. A reading binds observed
   values and support to a basis. A candidate binds proposed changes and
   complete support to that basis. Passing a reading as data does not make
   its observations current.
3. **Operation-level candidate failures.** Capacity, owner survival, duplicate
   mutations, and content closure are checked on the complete candidate.
   Their failures belong to the operation outcome. An individual `add` site
   cannot catch a candidate-wide capacity failure. A stable logical subject
   identifies the offending place, collection, or content obligation; source
   adapters may attach a location without changing that attribution.
4. **Versioned semantic capability.** `ambyte.collections/v1` names this
   bounded semantic contract. The [artifact contract](collections-wire-v1.md)
   fixes description, reading, candidate, and outcome records using existing
   canonical encoding. The pure reference negotiator checks exact version,
   semantic digest, and feature agreement. It confers no authority. Production
   codecs and compiler/provider registration are downstream work; this profile
   is not advertised by current targets. Unknown versions must refuse. A
   candidate artifact binds its version, basis, complete support, declared
   limits, ordered requests, and normalized candidate. Model values are not
   provider packages.

## Rulings for the downstream issues

These are owner-delegated rulings made on 2026-12-05 while the council was
unavailable. Each one is marked **codex re-review queued**; a later council
review may reopen it. Each names the child issue that depends on it.

**R1. Lawpack meanings over neutral Core machinery** (codex re-review queued).
Decision 1 above is binding for #292–#296: no new Core node kinds for
membership, ownership or content. Rationale: Core already has bounded
observation, candidates and costs; putting collection law in a versioned
lawpack keeps Core small and lets Echo admit the profile as one capability.
Rejected: collection primitives in Core (every target would have to implement
them, and changing them would change Core's version); an unversioned library
convention (no capability to refuse).

**R2. New wire identifiers use the name Ambyte** (codex re-review queued).
The artifact version is `ambyte.collections.artifact/v1` and the semantic
contract is `ambyte.collections/v1`. Existing identifiers such as
`edict.canonical-cbor/v1` are cited as they are until the planned identifier
rename. Rationale: nothing has published these two identifiers, so naming them now
avoids renaming them later. This does not make collections artifacts stable
across the planned identifier rename: the artifact digest input starts with
`edict.digest/v1` and uses `edict.canonical-cbor/v1`, so every collections
artifact digest changes when those are renamed. That migration is accepted;
before it, no collections artifact is published. Rejected: the old prefix for
consistency with neighbouring identifiers (one more identifier to rename).

**R3. One candidate is one Echo admission** (codex re-review queued). Echo
(echo#948–#951) admits a whole normalized candidate in one tick or refuses it
with no application-state change. Rationale: capacity, owner survival and
content closure are properties of the whole candidate, so partial admission
cannot be checked. Rejected: per-request admission with rollback (exposes
intermediate states and makes failure attribution order-dependent).

**R4. Equal ensures are coalesced by Ambyte before emission** (codex
re-review queued). The contract coalesces equal immutable ensures during
normalization and keeps their work charges. Echo keeps rejecting a duplicate
ensure inside one emission: Echo's "one effect per slot" rule refuses two
identical `EnsureNode` effects on one target with `DuplicateEffectTarget`
(Echo `docs/architecture/authored-operation-effects.md`, conformance row W2;
the outcome kind is in `crates/warp-core/src/echo_operation/effect_outcome.rs`). The rope work
chose on 2026-12-03 to keep that rule. So lowering (#291,
#295) must emit each normalized content obligation once; a duplicate in the
emitted stream is a lowering defect, not a valid candidate. Rationale: both
rules hold at once, and Echo's check stays a cheap integrity guard. Rejected:
relaxing Echo's rejection (hides lowering bugs); refusing equal ensures in the
contract (forces authors to deduplicate shared subtrees by hand).

**R5. Symbolic content IDs in the model; identity owned by #291** (codex
re-review queued). The model's `ContentId` values are fixtures, not digests.
#291 defines semantic value identity and its relation to Echo
`ContentAddressV1` in [semantic-value-identity-v1.md](semantic-value-identity-v1.md); #260 owns the production identity law. Rationale: the
collection laws do not depend on the digest function. Rejected: computing
`ContentAddressV1` in the model (couples the oracle to one target's storage).

**R6. v1 forbids a new owner plus its child in one candidate** (codex
re-review queued). Adding a member requires its owner in the basis.
Rationale: it keeps owner-survival a basis check and matches Echo's per-tick
admission. A rope edit that splits a node creates new immutable content
(ensures), not new mutable owners, so the rope path (jim-editor#390) does not
need it. Rejected: same-candidate owner creation (needs candidate-internal
ordering, deferred to a later version).

**R7. Coverage gate for this issue** (codex re-review queued). The new crate
must meet the 90% line target (it measures 98.36%). The workspace-wide
shortfall (86.82%) predates this change, and the 89 existing files are
unchanged; it is not a gate for #290. Rejected: blocking the contract on
unrelated legacy coverage.

**R8. Canonical owners** (codex re-review queued). This page owns the
semantics; [the artifact contract](collections-wire-v1.md) owns the wire
shape; the [conformance plan](../topics/collections-model/test-plan.md) owns
the cases. Child issues cite these files, not the private design note.
The corpus is written against the model's Rust API. echo#950 runs it against
Echo by porting each conformance row (initial state, requests, expected
outcome, support and resulting state) to Echo fixtures through the compiled
profile; the row identifiers stay the same so results map one to one.

**R9. Slot operations in source** (codex re-review queued). Source reaches
slots through the `ambyte.collections@1` lawpack's effects, under R1. A place
is a typed record `{owner, field, key}`: `owner` is the nominal owner path,
`field` and `key` are typed, and nothing is concatenated. `get(place)` returns
a reading `{seen, value}`, where `value` is `Option<Payload>` (present or
absent) and `seen` is a nominal witness. A missing owner, unavailable authority
and incomplete coverage are the read's failures `ownerMissing`, `unavailable`
and `incomplete`, never absence (W1). `add`, `replace` and `remove` take the
place and the `seen` of a `get` of that same place in the same operation, and
declare only their per-site failures. A mutating operation closes with one
top-level `commit` after its last mutation; `commit` alone declares
`capacity`, `duplicateMutation` and `ownerSurvival` (decision 3). The compiler
refuses two mutations of one statically equal place (`SlotPlaceAlias`), a
witness that is not such a reading (`ForeignSlotReading`) and a missing or
partial `commit` (`UndeclaredOperationFailures`); nominal `Owner`, `Seen` and
`Description` types refuse payloads and copied descriptions in those
positions (`TypeMismatch`). A place whose `let` chain is longer than 64
steps refuses as `SlotPlaceAlias`. Places equal only at run time, including
one place mutated on every iteration of a loop, are left to candidate
normalization (`duplicateMutation` on `commit`). Source may place slot
effects under branches and bounded loops; only the current candidate lowering
refuses them, with the typed `SlotEffectUnderControl`, as a documented limit and
not a language law (owner rulings 2026-12-07, W6). Rationale: every check uses the existing effect,
failure-map and nominal-type machinery, and the witness makes each mutation's
observation explicit in Core for #293 to lower into candidate support
(ruling W6 in [the artifact contract](collections-wire-v1.md)).
Rejected: operation-level failures on the intent header (new syntax);
mutations without a witness (a reading could not be tied to its basis).
The specimens are in `fixtures/lang/collections-slot/`.

**R10. The first description is a model value over existing requests**
(codex re-review queued; #292). The smallest description form is
`PayloadFocus`, a plain-data value in the reference model naming one member's
payload. Its `get` and `replace` are the model's existing `Get` and `Replace`
requests, and both laws name the same observations: the focused slot and,
for a nested place, its owner's liveness, which keeps the root context. It has no
source syntax, Core node, Target IR field or provider ABI. Rationale: R1 keeps
collection meaning out of Core, and a specimen that only renames existing
requests cannot add a read or authority by construction. Rejected: source
syntax for descriptions (decides the surface before the laws are tested); a
general optic type with composition (excluded by #292).

## Identity and state

A canonical place is the tuple of owner identity, owning-collection field,
and canonical key. Namespaces and type identity are part of the tuple's
interpretation. String concatenation is not a canonical encoding. Two access
descriptions that resolve to the same tuple designate one mutation target.

A place identifies a location. Removing and later re-adding a member reuses
that place; it does not prove occupant continuity. Incarnation-sensitive
references are outside this version. Stored names are weak data: resolution
against mutable state is an explicit read that may establish absence.

Each model world owns a private live-origin handle. Snapshots and candidates
retain that handle; admission first refuses `BasisMismatch` when it belongs to
another world, even if the candidate is empty or both worlds have identical
membership and version numbers. Snapshot cloning preserves the handle. Worlds
cannot be cloned into independently mutable copies. Comparing handles uses
object identity without exposing an address, serializing it, or ordering by it.
This is the model's in-process authority boundary, not a production world ID,
content digest, or wire basis encoding. Bounds and origin checks are constant
preflight checks outside the reference work-unit schedule.

An enduring object has a stable owner location. Moving it changes its location
payload and membership records in one candidate; it does not relocate the
object's owning collections. A member's payload excludes its owning
collections. Payload copy or replacement cannot copy, erase, or transfer
structural ownership.

Immutable semantic content identity, target storage identity, and root/path
occurrence identity remain separate. The model may use frozen symbolic
content identities to exercise closure and immutability; such evidence does
not establish a digest algorithm or Echo's `ContentAddressV1` law, owned by
[issue #260](https://github.com/ambyte-lang/ambyte/issues/260).

## Observation and proposed changes

Evaluation fixes a basis. Every read and traversal uses that snapshot,
including reads after buffered writes. `add` followed by `get` still sees
absence; `remove` followed by `get` still sees the original payload.

| Operation | Snapshot meaning | Required support |
| --- | --- | --- |
| `get` | Observe a member's payload or established absence | Owner existence and slot observation |
| `add` | Propose filling an absent slot | Live owner, slot absence, collection cardinality |
| `replace` | Propose a payload-only update | Live owner, member observation, every input read |
| `remove` | Propose removing a member | Presence, emptiness of owned collections, owner guards |
| `iter` | Observe entries in canonical key order | Range, including empty ranges, and every inspected payload |
| `ensure` | Propose immutable content presence | Exact typed content, complete proposed content closure |

Entry keys are authoritative storage keys, independent of payload fields.
A filtered traversal preserves support for inspected entries excluded from
the result. Scan bounds cover physical inspections, including nonmatching
entries; a result limit alone is insufficient. Nested evaluation consumes
one shared operation budget. A failed or partial observation never becomes
an absence witness.

The model represents nested evaluation with `Action::Group`. Every group uses
the same snapshot, work meter, and scan count. Group entry costs one work unit;
only leaf requests enter the complete mutation candidate. Consequently aliases
across groups still refuse, and a full collection can exchange members across
groups. Nesting does not start a transaction or admit an intermediate candidate.

The observation result distinguishes established absence, unavailable basis
or authority, incomplete observation due to bounds, and conflict. Expected
domain obstructions are distinct from integrity failures.

## Normalize, validate, admit

Normalization permits at most one exclusive mutation per canonical place.
Two identical replacements are still two exclusive mutations and refuse.
Equal immutable ensures coalesce, while already spent work remains charged.
Conflicting typed content under one content identity is an integrity failure.
Derived cardinality updates aggregate once per collection.

Candidate validation checks the complete normalized proposal:

- Presence and absence agree with the observed basis.
- A removed owner has empty owning collections in the basis. Removing its
  children earlier in the same candidate does not satisfy `NotEmpty`.
- Every member left in the candidate has a live owner in that candidate.
- Adding a member requires its owner to exist in the basis. Creating a new
  owner and populating it in the same candidate is unsupported in v1.
- Capacity uses `basis_count - removals + additions`. A full collection may
  exchange a member in one candidate. Intermediate grouping does not change
  this result.
- The complete proposed immutable graph is typed and acyclic. A new parent
  may refer to a new child in that candidate. Mutable names remain inert
  data and cannot be traversed as immutable links.
- All observation, normalization, validation, and copying work stays within
  the declared operation limits.

Admission corroborates the recorded support against current state. The
initial contract serializes membership changes per collection. A different
key is not proof of independence: capacity and range support may conflict.
Unrelated state changes need not invalidate a candidate, but a stale slot,
range, owner, or invariant observation cannot be admitted as current.

Only a fully admitted candidate changes application state. Failure leaves the
application state untouched while retaining the attempt's outcome and work
evidence. Same-value replacement still produces write evidence. The model's
receipt demonstrates its own transition only; it is not an Echo Tick, WAL,
durability, recovery, or production-authority witness.

## Deterministic outcomes

### Immutable-content model

The conformance model uses explicit symbolic `ContentId(u8)` values,
not digest computation. `Content` is a leaf payload, an ordered branch of typed
content references, or a weak mutable place name. A reference names both an ID
and an expected content kind. A weak name remains data even when its mutable
target is absent; closure validation never resolves it as an immutable edge.

`Ensure(id, content)` proposes presence of exact immutable content. Identical
ensures coalesce into one normalized obligation without refunding work. Two
different values or kinds under the same ID are `ContentIntegrity`. Existing
content is append-only; mutable place operations cannot address this namespace.

Each candidate retains the immutable-content basis needed for closure. A new
parent may name a newly ensured child in either request order. Missing children,
wrong reference kinds, and cycles refuse with `ContentMissing`, `ContentType`,
and `ContentCycle`. Content added by another operation after preparation cannot
repair a missing child in the candidate's basis. Concurrent identical ensures
can both succeed while only the first publishes content. Conflicting concurrent
ensures refuse the later admission without changing either namespace.

The model permits 64 immutable nodes and four references per branch, separately
from the mutable-member bound. Branch lengths are checked before copying. The
effective basis-plus-proposal graph is bounded before closure traversal; each
node is visited once and each ordered edge is checked. A world with exhausted
mutation history may corroborate an identical existing ensure, but cannot
publish new content. A receipt reports the number of newly published content
nodes; a candidate exposes its normalized obligations for conformance checks.

The fixtures fixed this work schedule before implementation. An ensure request
costs one visit, then one unit plus its reference count for copying its value,
then the same one-plus-reference-count charge for normalization. Retaining the
content basis costs one unit plus its reference count per existing node. At
admission, each normalized obligation costs one integrity check, each effective
graph node costs one visit, each of its edges costs one precharged inspection,
and each newly published content node costs one publication unit. Existing
identical nodes cost no publication units. All charges precede the work or
publication they cover. Therefore an empty-world leaf ensure costs six units;
two identical leaf ensures cost nine while publishing one node; a one-edge new
parent plus its new leaf costs 15. Budgets one short must refuse atomically.

Immutable and mutable proposals are validated and charged before either is
published. A failure in either namespace preserves the entire world. These
fixtures establish model behavior only; the production identity law remains
owned by issue #260.

### Payload focus description

A `PayloadFocus` names one member's payload. It is inert: building, copying or
comparing it reads nothing, proposes nothing and carries no world origin, so
it is not bound to the world it was built beside and grants no authority.
Interpretation happens only in `prepare` and `admit`.

| Description operation | Model request | Observation named | Laws |
| --- | --- | --- | --- |
| `get()` | `Get(place)` | `Slot(place)`, plus `Owner(owner)` when nested | Reads the basis snapshot, also after a buffered write in the same operation |
| `replace(v)` | `Replace(place, v)` | `Slot(place)`, plus `Owner(owner)` when nested | put-get: the next snapshot reads `v`; get-put: writing back the value read is still a write that advances the slot's version and makes older readings stale |

Pure payload equality never erases a write. Two puts through one description
(or a copy of it) are two exclusive mutations and refuse.

**Interpretation of the flat text operation.** The existing flat
`ReplaceRange` source (`fixtures/lang/bounded-read`, copied from Echo) reads
one stored fact with the lawpack effect `text.readFact(input.address)` and
compares it with the expected bytes. As a description, that is one
`PayloadFocus` on the root-level fact at `input.address`, used only through `get`: its one
observation corresponds to that one lawpack read, whose support is the read's
own footprint. The description lowers to nothing new. The compiler still emits
the same Core and the same Target IR bytes (golden
`fixtures/target-ir/canonical/echo-bounded-read.target-ir.cbor`), so the
result, bounds and observed read set are unchanged. The correspondence itself
is documented, not tested: the tests separately guard the flat Target IR bytes
and one Core read, and the model's single observation for a root focus. It is
not a compiler pass, and it makes
no claim about persistent-rope correctness.

### Structural envelope

The reference model uses a fixed small-state envelope: at most 64 live members
across all collections, 64 request nodes in one operation (including groups),
four nested groups, four components in an owner path, and 128 successful
mutating admissions in one world. These numbers
bound the conformance model, not the compiler language or an Echo resource limit.
Initial membership and snapshots are constructed outside operation work
accounting; their sizes are bounded independently.

`World::new` returns a structured failure instead of publishing invalid initial
state. It consumes no more than 65 input members, rejects duplicate places,
requires every immediate owner to exist, and checks collection capacity after
collecting membership. A child may appear before its owner in the input.
`Place::child` and `Place::children` refuse depth five before copying the path.
Total request-node count and group depth are checked before evaluation or
request copying. The structural walk stops after at most 64 accepted nodes or
at the first oversized child list; it does not traverse an unbounded tree.
Admission validates the final live
member count, so remove-plus-add remains possible at the limit.

Every successful mutating admission advances history, including same-value
replacement. Refusals and read-only corroboration do not consume that history.
After 128 mutations the world still admits read-only candidates, but refuses
another mutation with `ModelBound` before changing state. Retaining at most four
initial support tokens per member and four changed tokens per request gives a
conservative bound of 33,024 retained version entries: `64 * 4 + 128 * 64 * 4`.
The model retains tombstones within that envelope; it does not evict evidence
and accidentally make an old reading current. This is a count bound, not a
claim about allocator bytes or production retention policy.

### Reference work units

The fixtures specified these costs before the meter was implemented. These are
bounded model steps, not an Echo gas schedule or a wall-clock prediction.
One unit covers a bounded request visit (including a group entry), a support observation (including a
repeat), a copied payload, an inspected traversal entry, an exclusive-request
normalization, a corroborated support token, a mutation's domain check, a
copied baseline member, a proposed mutation, a resulting member's invariant
check, or one distinct updated version token. Removal additionally pays for
every member inspected to establish owned-collection emptiness. Read-only
admission corroborates support without copying application state.

For an add to an empty root collection, preparation costs four units: request,
slot observation, range observation, and normalization. Admission costs eight:
two corroborations, domain check, proposed mutation, final-member check, and
three version updates (slot, range, owner lifetime). The whole operation costs
12; budget 11 must refuse before changing application state.

Scanning three nonmatching root entries costs eight preparation units (request,
range, three inspections, three slot observations) and four corroborations.
A result filter does not reduce that work. Two traversals of a one-member
owned collection spend 12 preparation units and corroborate three distinct
tokens, totaling 15. Their physical scan count is two against one shared limit.
A scan-limit refusal is incomplete observation, never established absence.
Successful model receipts and failures retain the work actually spent; a
refused step does not execute or consume additional work. The structural
envelope bounds initial state, request count, group and owner depth, and retained
history. Two nested traversals of one root member, first excluded and then
selected under two groups, cost 11 preparation units and two corroborations.
Work budget 12 refuses admission; scan limit one refuses during the second
traversal with eight units spent. Immutable-content work follows the schedule
above and shares the same operation meter.

### Failure ordering

`Failure.subject` identifies an `Operation`, `Place`, `Collection`,
`Support` fact, or immutable `Content` ID. It is diagnostic data, not authority.
Every refusal from `prepare` or `admit` belongs to that whole operation, even
when its subject is one member. A source adapter must attach the enclosing
operation's source location; it must not turn a capacity or closure refusal
into a catchable result at an individual `add` or `ensure` site. The standalone
model has no source files, spans, or compiler adapter.

Preparation has this precedence:

1. Structural envelope preflight (`Operation`).
2. Evaluation in authored depth-first request order. An unavailable owner names
   its `Place`; incomplete traversal names its `Collection`. Work exhaustion
   always names `Operation` and immediately stops the performed step.
3. Exclusive-mutation normalization, selecting the least duplicate `Place`
   after charging every mutation. It precedes immutable ensure normalization.
4. Ensure normalization, selecting the least conflicting `Content` ID after
   charging every ensure. Repeated identical ensures still spend work.

Admission first checks world origin (`Operation`), then corroborates support in
the derived `Support` order: slots, ranges, owners, children, with canonical
identity order inside each variant. A conflict names that exact support fact.
Next come mutation domains in canonical place order, the final membership
bound, owner survival in canonical child-place order, capacity in canonical
collection order, content integrity in content-ID order, content bounds, typed
acyclic closure, history bounds, and the final publication reservation.
Domain and owner-survival failures name the affected member `Place`; capacity
names the offending `Collection`; content integrity names its `Content` ID.

Closure visits the union of basis/proposal roots in content-ID order and each
node's references in `(target ID, expected kind)` order. It reports the first
failed step of that canonical depth-first traversal: missing or mistyped target,
or re-entered active node, as `Content`. This traversal order is explicit; it
does not promise the globally least bad target across unvisited subgraphs.
Branch values retain their original reference sequence for integrity equality.

Every metered phase can stop at `WorkExhausted` before discovering a later
obstruction. Model/history bounds name `Operation`. Therefore equivalent
grouping preserves logical obstruction selection when both evaluations finish,
but can consume different work and exhaust at a different step. Constructor
and place-builder errors are outside operation attribution: constructor input
duplicates use input order, then canonical membership validation; bounds name
`Operation`. Initial orphan and duplicate errors name `Place`, capacity names
`Collection`. The public-API fixtures in `failure_attribution.rs` exercise these
subjects and precedence rules; they do not establish compiler source mapping.

## Evidence required to finish this issue

The [conformance plan](../topics/collections-model/test-plan.md) retains all
16 original rows plus snapshot-ownership and observation distinctions.
Independent fixtures supply initial state, operations, expected outcome,
expected support, and expected resulting state. Their expectations precede the
implementation; the test plan records the scoped RED/GREEN evidence.

The corpus must detect three deliberately broken interpretations: omitted
capacity checks, omitted empty-range support, and omitted owner-survival
checks. Bounded generated traces supplement these fixtures and retain a
minimal counterexample. Neither generated agreement nor model conformance
establishes compiler/provider/runtime conformance or concurrency precision.

The implementation must pass the repository's required checks and independent
review before this contract is considered the completed #290 deliverable.
