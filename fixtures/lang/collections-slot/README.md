# Collections slot source specimens

`collections.lawpack.json` authors the `ambyte.collections@1` lawpack: slot
place types, `get`, `add`, `replace`, `remove` and `commit`, and a fixture
adapter for the placeholder target `ambyte.collections-fixture@1`, which only
exists so the compiler can prepare the lawpack. `SlotOperations.amblicit` and
`ReadSlot.amblicit` pin its manifest digest and compile to Core
(`crates/amblicit-syntax/tests/collections_slot_source.rs`). The rules they
follow are ruling R9 in `docs/design/collections-reference-v1.md`.
