# Provider Artifact Pipeline Alpha

Status: current design and implemented boundary for issues #139, #140, #146,
and #148 under goalpost #138.

## Scope

This design records the intended first Ambyte provider boundary: a provider
package is an assembled set of generated artifacts plus provider-owned
executable components. The current slices validate a typed manifest envelope,
invoke explicitly selected in-tree lowerers through a compatibility adapter,
freeze the external WIT envelope, and validate invocation values without running
a component. Manifest-backed package resolution and consumption remain
follow-on work.

The first manifest/provenance slice includes:

- provider manifest vocabulary;
- artifact roles;
- generated artifact provenance;
- component provenance for lowerers and verifiers;
- generic envelope validation;
- fixture-backed validation tests.

The built-in compatibility slice adds:

- explicit selection of the existing in-tree Echo or git-warp lowerer;
- a borrowed request over an already-built Core module and target-lowering
  facts;
- a structured target-profile compatibility failure before invocation;
- unchanged passthrough of the existing target-lowering report; and
- executable parity evidence for Target IR values, canonical bytes, digests,
  and bundle identities.

The WIT envelope slice adds:

- the distinct `edict:target-provider@1.0.0` package identity;
- explicit protocol versions and digest-bound opaque input artifacts;
- authority-separated lowerer and verifier output requests;
- digest-free provider outputs with optional logical paths;
- typed provider diagnostics and refusal;
- deterministic response limits; and
- parser-backed structural contract evidence.

The pure invocation-validation slice adds:

- owned Rust values mirroring the lowerer and verifier WIT envelopes;
- host-authored contracts for every input artifact and semantic-input role;
- canonical-CBOR, domain, and digest binding before request validation succeeds;
- exact result, path, diagnostic, and response-limit validation;
- pairwise limit-independence checks; and
- all-or-nothing host-authored output manifests.

Out of scope:

- Echo-specific lawpack semantics;
- Wesley execution or lawpack generation inside Ambyte;
- WIT component loading;
- manifest-backed provider/lowerer resolution;
- external provider component dispatch;
- verifier execution;
- runtime execution;
- admission or registration.

## Doctrine

Lawpacks, target profiles, authority facts, provider manifests, review payloads,
and generated artifact profiles are provider artifacts. They are usually
generated from runtime-owned semantic sources by runtime-owned generators.

The lowerer and verifier are provider-owned components. They are not generated
metadata claims, and they must be identified as components in the provider
manifest.

Ambyte validates:

- manifest ABI version;
- provider identity digest lock;
- artifact identity digest locks;
- generated artifact semantic-source provenance;
- generated artifact generator provenance;
- component provenance for component roles;
- unique artifact role slots.

At the invocation boundary, Ambyte also validates:

- semantic protocol version `1.0.0`;
- complete host-authored input bindings;
- fixed and contract-supplied artifact domains;
- canonical artifact bytes and domain-separated digests;
- exact role, output, path, and diagnostic ordering;
- checked response limits on success and refusal; and
- limit-independent complete results.

Ambyte does not validate:

- Echo graph semantics;
- git-warp reducer semantics;
- lawpack export meaning;
- target-profile runtime behavior;
- lowerer correctness;
- verifier correctness;
- runtime admission or execution.

Runtime-specific correctness remains provider-owned and must eventually be
expressed as verifier evidence that Ambyte can bind without interpreting.

## Provider Flow

```text
runtime-owned semantic source
  -> runtime-owned generator
  -> generated lawpack/profile/facts/provider artifacts
                                                    \
provider-owned lowerer/verifier components --------> provider package
  -> Ambyte compiler consumption
```

For Echo, the intended downstream shape is:

```text
Echo semantic source
  -> Echo-Wesley generator
  -> generated Echo lawpack/profile/facts/manifest
                                                    \
edict-echo lowerer and verifier components --------> Echo provider package
```

In the intended external-provider flow, Ambyte sees only the resulting package
artifacts and their digest-locked provenance. Ambyte does not understand Wesley
internals and does not hardcode Echo law.

## Manifest Shape

The initial typed manifest is:

```text
TargetProviderManifest {
  api_version,
  provider,
  artifacts[]
}
```

Each artifact has:

```text
ProviderArtifactRef {
  role,
  artifact_kind,
  resource,
  source
}
```

`role` is a unique package role slot. It can distinguish multiple lawpack or
target-profile artifacts without forcing Ambyte to understand their runtime
meaning.

`artifact_kind` is a generic routing category:

- `lawpack`;
- `targetProfile`;
- `authorityFacts`;
- `providerManifest`;
- `reviewArtifact`;
- `generatedArtifactProfile`;
- `generationProvenance`;
- `artifactSchema`;
- `capabilityOffer`;
- `lowerer`;
- `verifier`.

Generated metadata roles, including `generationProvenance`, must use generated
provenance:

```text
Generated {
  semantic_source,
  generator
}
```

A `capabilityOffer` is explicit, independently trusted, and bound to its target
and compatibility contract (owner rulings 2026-12-07, W5). The manifest only
routes it. A consumer selects it with `select_capability_offer` and its own
`TrustedCapabilityOffer` record: the target (the manifest's `provider`), the
compatibility contract (the offer's generated `semanticSource`) and the exact
offer resource. A different target, no offer, more than one offer, an untrusted
offer resource or an unbound contract refuses, and a target with no offer gets
no optional capability. Binding compares the offer's `semanticSource` only; the
generator is not compared, because the offer's own digest fixes its bytes. The
crate cannot verify that a trust record is independent of the manifest, which
is the caller's obligation. The selector never derives an offer (collections admission still takes a caller-built header, tracked in #511); no offer is ever derived from a manifest, a role, a
target name or implementation behaviour.

Component roles must use component provenance:

```text
Component {
  component
}
```

All referenced resources must be digest-locked with lowercase
`sha256:<64 lowercase hex>` review strings.

## Current Fixture

The first fixture is
`fixtures/providers/echo-generated/provider-manifest.json`. It is deliberately
not an Echo semantics fixture. It is a provider-envelope fixture using
Echo-shaped coordinates to prove that lawpack, target-profile, authority-facts,
lowerer, and verifier roles can be represented without making Ambyte interpret
Echo.

## Built-in Lowerer Compatibility

`BuiltinTargetLowerer` and `lower_with_builtin_lowerer` route the current
in-tree Echo and git-warp lowerers through an explicit in-process migration
seam. The adapter validates only that the selected lowerer serves the requested
target-profile coordinate, then delegates to `lower_to_target_ir` without
reclassifying target failures or adding provider identity to semantic artifacts.

This is not a complete target provider. It does not consume a
`TargetProviderManifest`, resolve lawpack or target-profile bytes, select a
manifest-declared component, load WIT/WASM, or invent a lowerer digest. The
explicit lowerer identity supplied to contract-bundle assembly remains the
release-identity authority.

Direct and compatibility paths are required to produce byte-identical canonical
Target IR and the same `edict.target-ir.artifact/v1` digest. With identical
bundle inputs they produce identical semantic and release bundle digests;
changing only lowerer identity changes the release digest only.

## External Provider WIT Envelope

The normative component transport is
`docs/abi/edict-target-provider.wit`. Its `lowerer` and `verifier` worlds expose
one request/result function each. The transport composes existing canonical
artifact domains rather than copying their semantic schemas into WIT.

Each request carries an explicit `{ major, minor, patch }` protocol version.
Inputs use `bound-artifact`, which pairs opaque `{ domain, bytes }` transport
with a digest-locked resource reference already resolved by the host. Core and
target profile are explicit. Additional lawpack, authority-fact,
lowerability-fact, and auxiliary artifacts carry deterministic roles. Requested
outputs declare the exact role, routing kind, and artifact domain. Separate
lowering and verification output types prevent either world from claiming the
other world's evidence roles.

Every role-keyed list has one spelling: semantic inputs, requested outputs, and
returned outputs contain non-empty unique roles sorted by ascending UTF-8
bytes. Success returns exactly one output for every request, matching its
`(role, kind, domain)`, and no undeclared output. Present logical paths are
unique by exact case-sensitive UTF-8 bytes. Diagnostics use the lexicographic
tuple fixed in WIT. Response limits constrain both success and refusal. The
total byte limit is a checked `u64` sum over every provider-authored byte list
and UTF-8 string in the selected result arm; overflow or any exceeded bound is a
host-owned validation failure. Limits cannot alter the canonical result. If that
result fits two supplied limit sets, the entire selected result arm is
byte-identical.

Provider outputs deliberately omit digests. A component can return bytes and a
declared role plus an optional logical path. The pure validator checks
canonicality, domain, owning-schema compatibility through an explicitly
injected host validator, path syntax, and request binding, then recomputes output
digests and builds an authoritative output manifest only for a completely valid
success. Provider refusal is target-owned evidence; load errors, denied imports,
traps, resource exhaustion, malformed responses, binding failures, and replay
mismatches remain host-owned failures.

The earlier `edict:target-profile@1.0.0` WIT package shipped as an unhosted alpha
direction. This slice supersedes it with a new package identity because its
opaque two-argument context, single-artifact result, unused digest type, and
fine-grained RPC surface cannot satisfy the explicit provider-host boundary
without a breaking change.

## Pure Invocation Envelope Validation

`provider_invocation` mirrors the WIT transport as owned Rust values. A lowering
or verification caller supplies a separate invocation contract that fixes the
expected resource reference and domain of every input plus an explicit
`ProviderArtifactSchemaValidator`. The request validator accepts only protocol
`1.0.0`, preflights every requested output domain, and returns an opaque wrapper
that retains the validator, so result validation cannot be called with an
unchecked request or a substituted schema capability.

Core, target profile, lawpack, authority facts, and verifier Target IR use the
fixed domains `edict.core.module/v1`, `edict.target-profile/v1`,
`edict.lawpack/v1`, `edict.authority-facts/v1`, and
`edict.target-ir.artifact/v1`. The contract supplies the lowerability-fact and
auxiliary domains. Each artifact digest is SHA-256 over its decoded value in the
generic canonical frame:

```text
["edict.digest/v1", "<artifact-domain>", <decoded canonical artifact>]
```

Canonical decoding rejects noncanonical bytes and values nested beyond 128
levels. The decoded value must then validate under the immutable owning schema
selected by its domain before digest computation. The injected validator is a
trusted host capability whose contract requires total, deterministic,
side-effect-free, in-memory behavior; Rust cannot enforce those effects for an
arbitrary implementation. This slice makes that trust boundary explicit and
never substitutes generic CBOR acceptance for the capability's decision.
Runtime semantic correctness remains outside this envelope check.

Lowerer and verifier results retain separate output kinds. Successful results
must match every requested `(role, kind, domain)` exactly once and satisfy role,
path, diagnostic, canonicality, owning-schema, and response-limit rules. Refusal
is a valid target-owned result arm subject to diagnostic and limit validation.
Pairwise validation rejects limit-dependent changes when a baseline result fits
both otherwise-identical requests.

Only a fully valid success produces `ProviderOutputManifest`. The manifest binds
the invocation kind, protocol, validated inputs, requested outputs, and
host-computed output digests. It excludes response limits and diagnostics, emits
no partial identity for an invalid success, and is absent for a valid refusal.
No function in this module loads or invokes a component, reads a filesystem,
uses ambient services, or interprets Echo semantics.

## Follow-On Work

Issue #140 introduced the built-in compatibility seam, #148 froze the WIT
envelope, and #146 added the pure invocation validator described above. The
broader manifest-backed provider resolver remains future composition work.

Issue #141 tracks four native slices: #148 froze the WIT envelope, #146 added
pure envelope validation, #145 added the capability-constrained component host
plus the digest-locked concrete schema registry, and #147 added deterministic
replay and negative conformance. The #145 contract requires immutable
domain-to-schema provenance and executable registry evidence rather than an
ambient or runtime-hard-coded schema source.

Issue #142 creates the downstream Echo-owned provider implementation issues once
the Ambyte provider ABI is concrete enough to scope them accurately.
