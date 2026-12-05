# Semantic value identity v1

Status: **contract with a compiler implementation** for
[issue #291](https://github.com/ambyte-lang/ambyte/issues/291). It builds on
the [collections reference contract](collections-reference-v1.md), rulings R4
and R5. The implementation is the `value_identity` module of
`amblicit-syntax`. No current target advertises the capability, so nothing is
lowered for a provider yet.

## Purpose and boundary

An authored immutable value needs one identity that every target agrees on,
so that two programs, two targets or two runs can say "the same value". That
identity is the **semantic digest**. It is separate from:

- **Target storage identity.** Echo's `ContentAddressV1` (issue #260, vectors
  in `crates/amblicit-provider-schema/tests/content_address_v1_vectors.rs`)
  is computed by the target, inside a warp, from the target's own atom and
  edge encoding. It is a storage key. A semantic digest is never relabelled as
  a storage ID and a storage ID is never accepted where a semantic digest is
  required (`TargetContentRef` and `SemanticDigest` are distinct types with no
  conversion).
- **Occurrence identity.** The same value at two paths in one candidate is two
  occurrences of one value. Digest equality says the values are equal; it
  never merges the occurrences.

Out of scope: Echo storage enforcement, garbage collection, recovering deleted
data by digest, and incarnation references.

## The digest

A semantic value has three parts:

- `type`: the authored type identity, a non-empty UTF-8 text such as
  `rope.Leaf`.
- `payload`: a canonical value (`edict.canonical-cbor/v1` data model).
- `links`: an ordered list of typed immutable links. A link is the pair
  (expected type, semantic digest of the target).

Its canonical value is the four-element array

```text
["edict.canonical-cbor/v1", <type>, <payload>, [[<expected type>, <32-byte digest>], ...]]
```

and its digest is SHA-256 over the shared Ambyte digest frame

```text
["edict.digest/v1", "ambyte.value-identity/v1", <canonical value>]
```

encoded with each member at its own canonical root (the same frame as Core
module and Target IR digests). So the inputs are:

| Input | Where it enters | Changing it changes the digest |
| --- | --- | --- |
| Domain | `"ambyte.value-identity/v1"` | yes |
| Version | the `/v1` suffix of the domain | yes |
| Encoding | first array element | yes |
| Type | second array element, and each link's expected type | yes |
| Value | payload and link digests | yes |
| Target, warp, storage location | not an input | no |

The `edict.` identifiers are cited as they are until the planned identifier
rename (collections ruling R2); that rename changes every semantic digest and
is accepted, since no semantic digest is published before it.

The **stored form** of a value is the canonical CBOR of its canonical value.
Decoding the stored form and recomputing the digest is the only way to accept
content under a claimed digest.

## Typed links and resolution

A typed link names a digest and the type the reader expects there. Resolving
it is an explicit, bounded read of one node from the content basis available
to the candidate. The outcomes are distinct:

| Outcome | Meaning |
| --- | --- |
| `Resolved` | Content is present, decodes, re-digests to the link's digest and has the expected type |
| `Unavailable` | No content under that digest in the basis |
| `Malformed(Decode)` | Bytes are not canonical CBOR of the four-element shape, or exceed a bound |
| `Malformed(DigestMismatch)` | Bytes decode but re-digest to a different digest |
| `WrongType` | Content verified, but its type differs from the link's expected type |

Resolution never follows links transitively. No witnessed read of a mutable
name exists in this version; that read belongs to the collections operations; a reader that needs a child
resolves its link explicitly. Mutable names (place names, keys) inside a
payload are inert data: no resolution or closure step reads them, and an
absent mutable target does not affect identity, resolution or closure.

## Ensure candidates

An `ensure` proposes the presence of exact immutable content. A candidate
collects ensures, each at an authored occurrence path, then normalizes the
whole candidate against a content basis.

Work. Each `ensure` of a compiler-digested value is charged `1 + link count`
units when it is made, including a repeated identical ensure; an
`ensure_stored` of imported content is charged one unit, since its links are
unknown until it decodes. Normalization charges one unit per request for its
decode, and closure charges one unit per edge it checks, for every request
kind. Each charge precedes the step it covers. The charge never shrinks
when ensures coalesce (ruling R4). A request that would exceed the declared
work limit refuses with `WorkExhausted` before it is recorded.

Normalization, in this order, on the whole candidate:

1. **Decode** each request's stored form (`Malformed(Decode)`), in request
   order.
2. **Integrity.** Two requests that claim one digest with different stored
   bytes are `ConflictingDefinition`, naming the least such digest. Equal
   requests coalesce into one obligation.
3. **Closure**, over the union of obligations and basis, visiting obligations
   in digest order and links in their authored order: a link to content in
   neither is `Unavailable`; content of the wrong type is `WrongType`;
   re-entering an active node is `Cycle`. A new parent may link a new child
   in the same candidate, in either request order. A basis node reached by
   closure is verified and its own links are closed too: the basis is not
   trusted to be closed. A basis node that does not verify refuses here as
   `Malformed` naming that node, since closure cannot continue through it.
4. **Digest verification** of every obligation (`Malformed(DigestMismatch)`).

Closure precedes digest verification so that a cyclic claimed graph is named
as a cycle. A verified graph cannot be cyclic without a SHA-256 preimage, so
in practice cycles and conflicting definitions only arise from content that
arrives with a claimed digest (`ensure_stored`), never from values the
compiler digests itself (`ensure`).

Bounds: at most 64 requests (so at most 64 obligations), 256 distinct nodes
visited by one closure (obligations plus basis, which also bounds its depth),
16 links per value (Echo's
outgoing-edge ceiling) and 1,048,576 stored bytes per value (Echo's atom
ceiling). Exceeding one refuses with `BoundExceeded` before the work it
bounds. A compiler value that cannot be canonically encoded refuses with
`Unencodable`, also before any charge; a refused request is not recorded.
Bound, work and encoding failures name no subject.

The normalized result keeps:

- the obligations, one per distinct digest, in digest order;
- every occurrence (path, digest) in request order, so shared content at two
  paths keeps both occurrences;
- the work actually charged.

## Emission and capability

The semantic capability is `ambyte.value-identity/v1`. Lowering a normalized
candidate checks the target's advertised capabilities first and refuses with
`CapabilityRefused` if the target does not name it. No current target names
it. On a supporting target, lowering emits each normalized obligation exactly
once, in digest order (ruling R4: a duplicate in the emitted stream is a
lowering defect, which Echo would refuse with `DuplicateEffectTarget`). Two
equal ensures therefore give one emitted item, while the reported work counts
both requests.

## Rulings

Owner-delegated rulings made on 2026-12-05 while the council was unavailable.
Each is marked **codex re-review queued**.

**V1. Digest frame and inputs** (codex re-review queued). Reuse the existing
`edict.digest/v1` frame with domain `ambyte.value-identity/v1`, and put the
encoding name and type inside the value. Rationale: one framing rule for all
Ambyte digests; encoding and type must both separate digests, and putting
them in the value keeps the domain a pure version tag. Rejected: a bare
SHA-256 of the payload (equal payloads of different types would collide); a
new frame (one more rule to audit).

**V2. Target identity is not an input** (codex re-review queued). The
semantic digest is target-independent; the target derives its own storage ID.
Rationale: semantic identity must agree across targets, and Echo's
`ContentAddressV1` already binds warp and storage layout. Rejected: hashing
the target profile into the digest (two targets could never agree a value is
equal).

**V3. Failure order: decode, integrity, closure, digest** (codex re-review
queued). See normalization above. Rationale: integrity and closure are
whole-candidate properties reported with a stable subject (the least digest);
closure before digest verification names a cyclic claimed graph as a cycle.
Rejected: verify first (a cycle among claimed digests would be reported only
as a mismatch, hiding the structural fault).

**V5. Basis content is verified, not trusted** (codex re-review queued).
Closure re-digests and walks every basis node it reaches. Rationale: the
basis is whatever content the reader could see, and a reader has no proof it
was admitted closed. Rejected: treating basis nodes as closed leaves (accepts
a basis child whose own links dangle).

**V6. Target warp identity is excluded, not vectored** (codex re-review
queued). Issue #291 asks the vectors to distinguish target warp identity.
Since V2 makes target identity a non-input, the evidence is that two targets
emit identical digests and bytes, and `TargetContentRef` is a separate type.
No vector compares a semantic digest with an Echo `ContentAddressV1`: that ID
is computed by Echo's intrinsic over a different preimage, and equality of
the two would be a coincidence, not a property. Rejected: a cross-vector that
proves only that two hash preimages differ.

**V7. Closure is bounded by visited nodes** (codex re-review queued). One
closure visits at most 256 distinct nodes and refuses `BoundExceeded`
beyond that. Rationale: basis content can be an arbitrarily deep chain, and
work limits are caller-declared, so only a fixed bound keeps the walk from
exhausting the stack. Rejected: relying on the work limit alone (a large
declared limit still overflowed the stack in review).

**V4. Work schedule** (codex re-review queued). `1 + links` per compiler
ensure (one for imported content), then one unit per request plus one per
checked edge in normalization. Two equal leaf ensures cost 4; a new parent
with its new leaf costs 6. Rationale:
the same shape as the collections model's schedule, charged before the work
it covers, and never refunded for coalescing. Rejected: charging per emitted
obligation (would make deduplication free, contradicting R4).
