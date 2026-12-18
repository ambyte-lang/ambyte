# Collections slot source specimens

`collections.lawpack.json` authors the `ambyte.collections@1` lawpack: slot
place types, `get`, `add`, `replace`, `remove` and `commit`, and its adapter
for Echo's `echo.dpo@2` profile, whose target artifact is
`ambyte.collections.artifact/v1` (ruling W7 in
`docs/design/collections-wire-v1.md`). `echo-collections-offer.json` is the
collections offer Echo publishes in flyingrobots/echo#948; it binds the
lawpack's manifest digest and the `slot` feature. Echo does not publish it
yet, so a consumer of today's Echo supplies no offer and refuses. `SlotOperations.amblicit` and
`ReadSlot.amblicit` pin its manifest digest and compile to Core
(`crates/amblicit-syntax/tests/collections_slot_source.rs`), then lower to
admitted candidates (`crates/amblicit-syntax/tests/collections_slot_lowering.rs`). Candidate lowering handles straight-line bodies only: a slot effect under a
branch or loop is refused with the typed `SlotEffectUnderControl`, as a limit of
the current lowering and not a language law (owner rulings 2026-12-07, W6). The rules they
follow are ruling R9 in `docs/design/collections-reference-v1.md`.
