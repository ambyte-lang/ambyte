# Two typed reads

`ReplaceTwoRanges.amblicit` reads two distinct declared atoms, each compared
with `==` against a plan argument, in the order read, requirement, read,
requirement. `edict.lawpack.json` is a byte-for-byte copy of
`../bounded-read/edict.lawpack.json`, so the source imports the same lawpack.

Under `echo.dpo@1` with the bounded-read configuration the compiler emits
`semanticBound` `{tariff: ambyte-tariff/2, units: 2097168}`, that is
`2 * (5 + 1,048,576) + 2 * (2 + 1)`. The compiler's Target IR is the golden
`fixtures/target-ir/canonical/echo-bounded-two-reads.target-ir.cbor`, written
by `cargo xtask target-ir-goldens --write`; nothing is written by hand.

There is no executable operation package yet: building one needs Echo's
lowerer and verifier, which compute `U` for one read only.
