# Catalog-v3-only provider contract publication

This cumulative publication is the
[effect-cost-catalog publication](../effect-cost-catalog-v1/README.md) with one
root narrowed: `intrinsics-document`, bound to the `target-profile-intrinsics`
contract, admits only `edict.target-profile.intrinsics/v3` catalogs (issue
#374). A `/v2` catalog, the superseded version, is refused. The compiler
admits and its tests produce only `/v3` catalogs, so exactly one catalog wire
version exists. The publication also carries the Target IR schema's
`? semanticBound` field and its comment as of Echo ruling C015.

The rules of a v3 catalog, the effect-cost depth limit and the shape-only
scope of the CDDL are unchanged; the
[effect-cost-catalog README](../effect-cost-catalog-v1/README.md) states them.

The pack coordinate remains `edict.provider-contract-pack.cddl@1` and the
manifest API version remains `edict.provider-contract-pack/v1`. Consumers
select the exact CDDL/manifest pair and verify its schema digest.

This is a new pack identity, not an in-place regeneration. The convention:
regenerate in place only before publication, or when regeneration reproduces
the published bytes exactly; publication under a consumer-addressable
identity freezes the payload and its digest-bearing manifest, and any byte
change, including a CDDL comment, requires a new identity.
`effect-cost-catalog-v1` is frozen at its bytes at compiler `aa8c7cbf`, which
a live consumer head pins (the `a21de8c2` to `aa8c7cbf` change predates this
convention; later in-place rewrites, `d04403e7…` at `75f78f51` and
`d7745547…` on a superseded candidate, are provenance only), and
`frozen_contract_packs_keep_their_bytes`
(`crates/amblicit-provider-schema/tests/frozen_contract_packs.rs`) pins every
frozen pair by SHA-256.

Run `cargo xtask provider-contract-pack --write` to regenerate this current
pair. `cargo xtask provider-contract-pack --check` and `cargo xtask verify`
check it.
