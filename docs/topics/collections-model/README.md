# Collections reference model

This shelf owns the collections reference contract and its conformance plan.
The contract and executable model are under development in
[issue #290](https://github.com/ambyte-lang/ambyte/issues/290). The standalone
`amblicit-collections-model` crate currently checks whole-candidate capacity,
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
intended emission path, though the artifact encoder stays public and no
compiler caller exists yet. No target offers the
capability, so slot-using packages refuse. Source can name a slot place
(`{ owner, field, key }`, typed by the `ambyte.collections@1` lawpack) and
compile witnessed `get`, `add`, `replace` and `remove` to ordinary Core
effects. Each mutation carries the reading of its own place from a `get` in
the same operation, and a mutating operation closes with one `commit` that
maps the operation-level failures. The compiler refuses aliased places,
unwitnessed or foreign readings and a missing `commit` with stable kinds;
nominal lawpack types keep payloads and descriptions out of place, owner and
witness positions. Lowering these effects to Target IR is still to come.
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
This checkpoint is not a conforming model or a compiler/runtime collections
capability.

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

The crate's [public reference](../../../crates/amblicit-collections-model/src/lib.rs)
documents its in-memory boundaries and includes executable examples for
fixed-basis reads and typed content publication. The
[agreement example](../../../crates/amblicit-collections-model/src/contract.rs)
shows how required/offered metadata produces agreement without granting
authority. Run these examples with
`cargo test -p amblicit-collections-model --doc --locked`.

The intended model is deterministic and separate from production compilation
and Echo execution. It must distinguish payload equality from write evidence,
and model conformance from production and concurrency claims.
