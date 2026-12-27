# Collections reference model

This shelf owns the collections reference contract and its conformance plan.
The contract and executable model are under development in
[issue #290](https://github.com/ambyte-lang/ambyte/issues/290). The standalone
`ambyte-collections-model` crate currently checks whole-candidate capacity,
rejects duplicate exclusive mutations, and corroborates slot/range observations
against current state. Reads use the starting snapshot, including empty and
filtered traversals. Owner lifetime and children-range evidence guard parent
removal and child insertion. Payload replacement preserves structural ownership;
whole-candidate validation rejects missing owners and orphaned children.
Observation, normalization, admission, and copying share an operation work
budget. Traversals share a scan limit; incomplete coverage cannot establish
absence. The model crate has no production compiler consumers. Separately,
the compiler's `collections_artifact` module encodes, decodes and digests the
`slot` feature's artifacts and refuses malformed, unsupported or
unreconstructible ones; it grants no authority. The `collections_capability`
module admits a package's artifacts only when its requirement equals their
use and the target's capability offer agrees; an admitted package is the
emission path for slot lowering. The low-level slot encoder remains public. No target offers the
capability, so slot-using packages refuse. Source can name a slot place
(`{ owner, field, key }`, typed by the `ambyte.collections@1` lawpack) and
compile witnessed `get`, `add`, `replace` and `remove` to ordinary Core
effects. Each mutation carries the reading of its own place from a `get` in
the same operation, and a mutating operation closes with one `commit` that
maps the operation-level failures. The compiler refuses aliased places,
unwitnessed or foreign readings and a missing `commit` with stable kinds;
nominal lawpack types keep payloads and descriptions out of place, owner and
witness positions. For a bound input the straight-line slot lowerer derives
requests, support and normalized mutations from Core.
Snapshots and candidates retain a private world origin. Admission refuses
cross-world evidence even when numeric versions match; snapshot copies keep
their origin. This is an in-process model boundary, not a persisted identity.
Initial membership, request count, owner depth, and mutating history have fixed
model limits. Constructors refuse invalid membership; exhausted history permits
read-only corroboration. Nested request groups share the snapshot, work/scan
meters, and complete-candidate validation. Their depth and total node count are
bounded before copying. Immutable ensures coalesce exact content while retaining
work spent, validate typed acyclic closure against the captured basis plus the
complete proposal, and publish jointly with mutable changes. Weak mutable names
remain inert data. Refusals identify their logical subject and use declared
phase/identity precedence. Regrouping a complete candidate does not change the
selected duplicate place; all normalization work remains charged. A pure contract
negotiator checks version, semantic digest, and required/offered features. Its
agreement carries metadata and grants no authority. A bounded generated corpus
compares mutable schedules with an independent array/history oracle. Deliberate
capacity, empty-range, and owner-survival omissions each produce a reduced
counterexample; the three minimal traces also run as permanent regression cases.
Seventeen selected content faults also fail their designated behavior assertions,
including three partial-publication faults caught by exact snapshot comparisons.
Broader assertion calibration and the full acceptance gates remain incomplete.
The model tests alone cannot establish compiler or provider conformance.

Read the [draft contract](../../design/collections-reference-v1.md) for place
identity, ownership, snapshot reads, complete candidates, and admission.
The [test plan](test-plan.md) records the required independent oracles and
keeps unfinished cases planned until their executable evidence exists.
The [artifact contract](../../design/collections-wire-v1.md) fixes the wire
records and consumer rejection obligations. Production codecs, schema
registration, and capability advertisement belong to downstream compiler and
provider issues; the metadata checker does not implement them.

`PayloadFocus` is an inert description of one member's payload. Its `get`
and `replace` are the existing `Get` and `Replace` requests, both naming the
focused slot (plus its owner's liveness for a nested place) as their
observations; a same-value replace is still a write. The
flat `ReplaceRange` read corresponds to one such `get`, and compiling it still
produces the same Core read and Target IR bytes (#292).

The crate's [public reference](../../../crates/ambyte-collections-model/src/lib.rs)
documents its in-memory boundaries and includes executable examples for
fixed-basis reads and typed content publication. The
[agreement example](../../../crates/ambyte-collections-model/src/contract.rs)
shows how required/offered metadata produces agreement without granting
authority. Run these examples with
`cargo test -p ambyte-collections-model --doc --locked`.

The intended model is deterministic and separate from production compilation
and Echo execution. It must distinguish payload equality from write evidence,
and model conformance from production and concurrency claims.

## Bounded snapshot traversal

[Scan.ambyte](../../../fixtures/lang/collections-traversal/Scan.ambyte)
passes a list of up to eight entries to an eight-round fold. The fold counts
values. It has no handle for refreshing the snapshot or making a new read.
The traversal lawpack has a distinct manifest digest from the slot lawpack.

For a compiled intent, call
[`lower_traversal`](../../../crates/ambyte-syntax/src/compiler/collections_lowering/traversal.rs)
with the original compiler context, the operation binding and a complete
snapshot. The binding supplies the target's basis, explicit limits and
evidence for each required subject. The snapshot supplies the same basis,
the focused collection, its complete ordered storage keys and one inspected
entry per key. Only one straight-line traversal is supported. Missing coverage
refuses with `IncompleteTraversal`. Missing authority refuses with
`UnavailableTraversal`. A complete empty scan still requires range support.

For example, let key `a` store payload `b` and key `b` store payload `c`.
The `removeEqual` effect with needle `b` selects key `a`. A following
`commit` must map the operation failures. The candidate retains the range,
both slot observations, the owner for a nested collection and the children
observation for `a`. Changing either payload can invalidate the selection.

`Offer::bind` checks a consumer's independently trusted provider record
against the manifest, exact offer bytes and target profile. Only an offer
matching the basis profile, semantic digest and both required features lets
`Traversal::admit` return an encoder. A foreign target profile produces
`ProfileMismatch` before feature negotiation. The [wire contract](../../design/collections-wire-v1.md#bounded-traversal-profile)
defines the reading and candidate. Consumers must verify both at the named
basis. This compiler path does not publish an offer or run Echo.

## Membership operations

The [restock specimen](../../../fixtures/lang/collections-membership/Restock.ambyte)
uses one basis to replace a shelf's location and exchange two members of
its full items collection. Its first write adds the new item. The later
removal makes room for it. Both subsequent point reads and the iteration
still see the original contents. Replacing the shelf's location keeps the
same owning place, even when the new payload equals the old payload.

Compile the specimen with its adjacent `collections.lawpack.json`, then pass the resulting
context, Core, intent name, binding and snapshot to
[`lower_membership`](../../../crates/ambyte-syntax/src/compiler/collections_lowering/membership.rs).
The observation adapter supplies all nonempty extents and an explicit
empty extent for each empty collection accessed. Omitted observations
cannot establish absence. A consumer must independently verify completeness,
the basis, capacities and all evidence, including children of a removed
member. The compiler trusts this input only for planning.

The compiler checks up to 64 actions, 64 extents and 64 basis or final
members. A collection has up to eight members and an owner path has up
to four components. Components contain exactly a field and key. Payloads
hold only bounded bytes. The [proposal checks](../../../crates/ambyte-syntax/src/compiler/collections_lowering/membership/proposal.rs)
retain every exclusive mutation. They check domains against the original
snapshot, including emptiness at removal, then check the final membership
bound, surviving owners and capacity. A parent added by this operation
cannot witness an existing owner. The enclosing intent receives candidate
failures and the subject locates the offending place or collection.

Preparation charges repeated support observations before coalescing them.
Scan and result limits span all iterations. The work count covers preparation
only. See [the reference schedule](../../design/collections-reference-v1.md#reference-work-units)
for separate admission costs. The compiler retains the commit handlers,
canonical support, writes and net counts in memory. Even a point-only
operation using this manifest requires `membership` alongside `slot`.
Iteration also requires `traversal`. The existing artifact codec and offer
path refuse the new capability. No membership encoder, offer, admission or
publication path is provided.
