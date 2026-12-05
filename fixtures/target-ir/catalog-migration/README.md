# Catalog migration witness

`v2-era.core.cbor` and `v2-era.target-ir.cbor` are the canonical Core module
and Target IR of the `ids` intent in
`crates/amblicit-syntax/tests/target_pure_intrinsic.rs` (`compile(ID, NODE,
1_000_000)`, lowered with `facts()`), produced by the compiler at commit
`75f78f51` from its `/v2` catalog (catalog digest
`sha256:3dbb4aab6e5bbd68dc9a27e8110ac5959a725f7bbb30d22de3ac105af4e85dec`)
under the target profile pin `sha256:111…1`. They were written by a temporary
test that printed the encoded bytes; no code on this branch produced them.

`catalog_migration_changes_only_the_profile_identity` compares them with the
same intent built from the `/v3` catalog.
