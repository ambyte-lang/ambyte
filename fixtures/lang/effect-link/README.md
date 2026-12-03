# `link` effect program fixture

`FollowLink.edict`, `edict.lawpack.json` and `edict.application.json` are Echo's
`crates/warp-core/tests/fixtures/edict-effect-graph-read/source/` at Echo
`25d2c6d1`. One change: the lawpack's adapter declares `keyTemplates` for its
two graph effects, the C019 key templates of the `ambyte-tariff/3` decision's
rule 4 (`docs/design/ambyte-tariff-3-decision.md`). With them, the declaration
the compiler builds for `link` is Echo's hand-written `link_declaration()` in
`crates/warp-core/src/edict_effects/keys_tests.rs`, and its `effectBound` is
2,674 units of `ambyte-tariff/3`
(`crates/amblicit-syntax/tests/effect_bound_emission.rs`).
