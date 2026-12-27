# Semantic value identity

This shelf owns the semantic value identity contract,
[semantic-value-identity-v1.md](../../design/semantic-value-identity-v1.md)
(issue #291). The `ambyte_syntax::value_identity` module implements it:

- `SemanticValue` digests under `ambyte.value-identity/v1`, binding encoding,
  type, payload and typed links; target identity is not an input, and target
  storage IDs (`TargetContentRef`) are a separate type.
- `resolve` reads one node from a `ContentBasis` and distinguishes
  unavailable, malformed, digest-mismatched and mistyped content.
- `EnsureCandidate` charges [candidate work](../../design/semantic-value-identity-v1.md#candidate-work)
  cumulatively, including repeated processing and failed preparation.
  `normalize` refuses malformed,
  conflicting, missing, mistyped and cyclic content in a fixed order. Equal
  ensures coalesce into one obligation; every occurrence is kept. A target
  declares `ResourceCeilings`; exceeding one refuses with a typed
  `CeilingExceeded`.
- `lower_ensures` emits each obligation once and refuses a target that does
  not advertise `ambyte.value-identity/v1`. No current target advertises it.

The module is not yet reachable from source syntax or a provider lowering.
