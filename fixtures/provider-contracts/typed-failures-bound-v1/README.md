# Typed-failures-bound provider contract publication

This cumulative publication is the
[typed-failures publication](../typed-failures-v1/README.md) plus one Target
IR arm and nothing else: the optional `? semanticBound: semantic-bound` field
of `target-ir-intent-common` and the `semantic-bound` rule with its comment
(Echo rulings C008, C012 and C015). The CDDL differs from `typed-failures-v1`
only by those 16 lines; the manifest differs only in the embedded schema and
its digest. Its catalog root is unchanged: `intrinsics-document` admits only
`edict.target-profile.intrinsics/v2` catalogs, exactly as `typed-failures-v1`
does, and refuses `/v1` and `/v3` catalogs.

The generator embeds the retained typed-failures target-profile schema
(`fixtures/target-profile/pre-effect-cost-target-profile.cddl`) in place of
the target-profile ABI source, and the current Target IR schema. The compiler
itself still admits `/v2` and `/v3` catalogs; `/v3` is published only by the
frozen [`effect-cost-catalog-v1`](../effect-cost-catalog-v1/README.md).

The pack coordinate remains `edict.provider-contract-pack.cddl@1` and the
manifest API version remains `edict.provider-contract-pack/v1`. Consumers
select the exact CDDL/manifest pair and verify its schema digest.

This is a new pack identity, not an in-place regeneration. The convention:
regenerate in place only before publication, or when regeneration reproduces
the published bytes exactly; publication under a consumer-addressable
identity freezes the payload and its digest-bearing manifest, and any byte
change, including a CDDL comment, requires a new identity. No older identity
carries the `semanticBound` arm: `effect-cost-catalog-v1` is frozen at its
bytes at compiler `aa8c7cbf` (CDDL `ca33e999…`, which a live consumer head
pins; the `a21de8c2` to `aa8c7cbf` change predates this convention; later
in-place rewrites, `d04403e7…` at `75f78f51` and `d7745547…` on a superseded
candidate, are provenance only), and `frozen_contract_packs_keep_their_bytes`
(`crates/amblicit-provider-schema/tests/frozen_contract_packs.rs`) pins every
file of every frozen pack by SHA-256.

Run `cargo xtask provider-contract-pack --write` to regenerate this current
pair. `cargo xtask provider-contract-pack --check` and `cargo xtask verify`
check it.
