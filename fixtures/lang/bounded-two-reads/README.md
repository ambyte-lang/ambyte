# Two typed reads

`ReplaceTwoRanges.amblicit` reads two distinct declared atoms, each compared
with `==` against a plan argument, in the order read, requirement, read,
requirement. `edict.lawpack.json` is `../bounded-read/edict.lawpack.json`
with the ceilings the program needs and nothing else changed: Echo admits a
bounded read only when its operational requirement `R` fits the declared
ceilings, and the two reads need 2,097,152 read bytes and 18,884,412
allocation bytes (the retained lawpack declares 1,048,576 and 16,777,216).
`cargo xtask lowering-capture-goldens` derives `R` from the compiled program
by the evaluator's charging rule (`xtask/src/typed_read_ceilings.rs`, which
reproduces Echo's Table 31g for the one-read program: 67 steps and
`3,588 + 4M + 4E` bytes), raises each declared ceiling to it, and pins the
authored lawpack's digest in the source. The one-read lawpack is unchanged.

Under `echo.dpo@1` with the bounded-read configuration the compiler emits
`semanticBound` `{tariff: ambyte-tariff/2, units: 2097168}`, that is
`2 * (5 + 1,048,576) + 2 * (2 + 1)`. The compiler's Target IR is the golden
`fixtures/target-ir/canonical/echo-bounded-two-reads.target-ir.cbor`, written
by `cargo xtask target-ir-goldens --write`; nothing is written by hand.

The inputs of Echo's lowerer for this program (Core, lawpack, exports,
adapter, configuration, source, Target IR and result projection, as lowercase
hexadecimal) are the goldens in `fixtures/lowering/bounded-two-reads/`, written
by `cargo xtask lowering-capture-goldens --write` from the compiler's own
output. The adapter, exports, lawpack and configuration equal Echo's retained
single-read capture byte for byte. There is no executable operation package
yet: building one needs Echo's lowerer and verifier to accept N reads.
