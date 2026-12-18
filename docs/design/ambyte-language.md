# Ambyte Language Design

Status: proposed design, awaiting the owner's approval. Nothing in this note is
implemented. The current executable contract remains the
[language specification](../SPEC_edict-language-v1.md) and the
[topic shelves](../topics/README.md). This note is agent-written and has not had
a human editorial pass.

Dated 2026-11-25. It describes Ambyte's `main` at `2b09e4ab`, Echo branch
`feat/effect-programs-v2` at `c8c862c4`, Wesley `main` at `bfff0f9a` and
Jedit pull request 410 at `67a85dc4`.

## What this note asks you to decide

Ambyte is the next form of this language. It adds data whose layout the
compiler knows, down to the bit, and cost rules that charge a program for the
bytes it builds and not for the bytes it looks at.

The note asks for approval of four things:

1. **The data model:** packed `struct` types, `Bits<N>`, fixed arrays, tagged
   unions and a variable tail, with one canonical encoding per value
   ([Layout types](#layout-types)).
2. **Views:** references into immutable containers that are read without
   copying and cannot leave the operation ([Views](#views)).
3. **A third cost schedule** in which fixed-width operations cost one step,
   views cost nothing by size, appends cost one element, and a fold can declare
   a budget per phase ([Cost schedule](#cost-schedule)).
4. **Typed atoms:** a lawpack binds an atom type to a struct, and the runtime
   checks the bytes against it
   ([Typed atoms, nodes and edges](#typed-atoms-nodes-and-edges)).

It also lists [twenty-two open decisions](#open-decisions) with a
recommendation for each, and a [delivery plan](#delivery-plan) whose first
slice confirms the model's result in the compiler.

> **Important.** An executable model of this design, with a 16-way rope
> written for it, puts the static bound of `ReplaceRange` at 147,284 steps, 14%
> of Echo's step ceiling ([Model result](#model-result)). Today's rope has a
> compiled minimum of 422,569,326. The model is a model of a proposal. It is
> not a compiled minimum, and nothing has been compared with Echo's meter. The
> first delivery slice confirms it in the compiler.

## Why the language has to change

Jedit's rope `ReplaceRange` cannot be admitted. Echo refuses an effect frame
above 1,048,576 steps, 67,108,864 read bytes or 16,777,216 write bytes; those
are literals in `crates/warp-core/src/edict_effects/frame.rs:128-130` on the
Echo branch. The compiler's static minimum for the operation is far above the
step ceiling.

### Measured costs

Each row is an exact minimum: the compiler accepts the budget and refuses one
step below and one byte below. The compiler is Ambyte at `2b09e4ab` with Echo's
`/v3` intrinsics catalog under `edict.core-cost/v2`. The scratch programs and
drivers are listed under [Evidence](#evidence).

| Program | Steps | Bytes |
| --- | ---: | ---: |
| `ReplaceRange` as written | 422,569,326 | 266,680,880 |
| Loop bounds reduced to a small edit | 78,296,150 | 58,557,200 |
| Hand-written fixed-width node atoms, each row decoded once | 156,187,601 | 190,405,848 |
| The same, with the small-edit loop bounds | 29,788,385 | 44,122,312 |
| Typed rows, no parsing in the program | 60,948,651 | 166,515,532 |
| Typed rows, with the small-edit loop bounds | 15,888,619 | 40,407,700 |

The two "typed rows" figures are compile-side only. They assume the runtime
decodes stored atoms natively, which Echo does not do, and they needed a scratch
edit to the catalog's closure cost rule. The small-edit row for the unchanged
program was not checked one below.

No row reaches the step ceiling. The best is 15 times over.

### Where the cost comes from

The causes are rules in the cost model, not the amount of work the operation
does. The rules below are in
`crates/amblicit-syntax/src/target_ir/fold_work.rs` and
`fold_work/shared_reads.rs`.

- **Byte operations kept their copying charge.** Under the shared-read
  schedule, `len`, `at`, `slice` and `==` on bytes are still charged the size of
  their operands and results. On an atom declared `Bytes<max=4352>`, one `len`
  costs 4,487 steps and one guarded `at` costs about 9,100. Echo's runtime
  charges two steps for a byte read and then builds the one-cell result
  (`edict_pure/shared_reads/expression.rs:288` and `:329`). The static bound
  must assume the declared maximum; the runtime sees the real length.
- **There is no way to turn bytes into a number.** The prelude has no bitwise
  operators (specification, "no bitwise operators in v1"). `U8` has checked
  arithmetic, `min`, `max` and comparison, but no conversion to a wider
  integer. The rope carries a generated 1,033-line module, `Octets.edict`, whose
  `widen` function is a 256-way `if` tree. Reading one eight-byte integer costs
  86,855 steps. Encoding three of them costs 25,116.
- **A fixed-width scalar costs a 64-byte cell.** A `U64` comparison costs 65
  steps and an `Option` reader about 196, because the meter charges an
  operand's bytes as steps. Echo's meter does the same.
- **Building a record to look at a node is charged in full.** The rope reads a
  node by building an eight-field `View` record: 418 steps and 2,225 bytes each
  time. In one round of the tree rebuild, 25 such reads are 60% of the bytes.
- **A list append is charged for the whole list.** Appending one branch to the
  arena is charged 41 cells (2,624 bytes), not one element.
- **An `if` is charged at its widest arm, in each dimension separately.** A
  fold whose step is a state machine pays for its most expensive phase on every
  round. The flat-cut fold runs 88 rounds; each is charged as a round that
  builds six branches, although at most 15 rounds can do that.
- **A foreign call copies its argument at the type's maximum.** Each
  `contentAddress` call copies 12,941 bytes, although a branch atom is about 30.

The specification was also written around CBOR: stored atoms are CBOR maps with
text keys, and type definitions in a lawpack are strings such as
`"Record<end:U64,hi:U64,…>"`, parsed by two different grammars
(`core_ir.rs:296-348` and `lawpack.rs:1589-1596`).

### What the proposed rules would do

These are estimates computed from a cost trace of the best measured variant
(15,888,619 steps, 40,407,700 bytes). They are not compiled.

| Change | Steps | Bytes |
| --- | ---: | ---: |
| Measured starting point | 15.89M | 40.41M |
| Fixed-width operations at one step | 9.47M | 40.41M |
| Reads charged for the bytes read | 15.80M | 30.21M |
| Appends charged for one element | 15.83M | 36.68M |
| Cases costed by a known tag | 14.07M | 39.91M |
| All of the above together | 7.00M | 24.48M |

Two further estimates apply to the tree rebuild alone, which is 5.35M steps and
23.2M bytes of the starting point:

- A budget per phase of the fold brings it to about 2.65M steps and 10.9M
  bytes, and to about 0.75M and 5.9M with the rules above.
- A tree of 16-way nodes with cumulative lengths, of height four or less,
  brings it to about 0.53M steps and 1.5M bytes under today's rules.

Read these estimates with four cautions:

- **The single-rule rows do not add up to the combined row.** Their step
  savings sum to 8.39M, which would leave 7.50M, not 7.00M; the byte savings
  would leave 25.98M, not 24.48M. The diagnosis did not explain the
  difference. Treat the combined row as rough.
- **Most of the remainder is outside the tree rebuild.** In the combined
  estimate the rebuild is 1.10M steps, the identifier loop 0.61M, the emit loop
  1.99M, the load 1.00M and everything else 2.31M. No estimate shows the last
  three reaching the ceiling.
- **The starting point is itself hypothetical.** It assumes typed rows that
  Echo does not provide.
- **The two levers were not measured together.** The rules cut the cost of
  scalar work and reads everywhere. The wide tree cuts the number of rounds in
  the rebuild. Nothing here shows that either is enough alone, or that both are
  enough together.

Those estimates start from today's binary rope. The next section costs a rope
designed for the new rules.

## Model result

An executable model of the design is in
[`ambyte-cost-model`](./ambyte-cost-model/README.md). It is Python with no
dependencies. One program text, a 16-way rope `ReplaceRange`, is evaluated two
ways:

- **Concretely:** it runs on an in-memory store of typed atoms, nodes and
  edges, with a meter that charges by the [cost schedule](#cost-schedule) and
  enforces every runtime check this note specifies.
- **Statically:** it computes the bound a compiler would compute, from the
  program's declared types and structure and never from data. A branch is its
  predicate plus the per-dimension maximum of its arms, a phased fold is the
  sum of budget times step cost, and reads are charged declared maxima.

The model follows the cost rules of the
[reference draft](./ambyte-language-reference.md) as they stood at commit
`df03c8df`.

### The bound

| | Static bound | Ceiling | Share |
| --- | ---: | ---: | ---: |
| Steps | 147,284 | 1,048,576 | 14.0% |
| Read bytes | 1,983,123 | 67,108,864 | 3.0% |
| Built bytes | 894,692 | 16,777,216 | 5.3% |

Atom, edge and closure reads count as read bytes. Everything the program
builds counts against the smaller write ceiling, which is the cautious
assignment.

| Term | Steps | Read bytes | Built bytes |
| --- | ---: | ---: | ---: |
| Identity hashing | 35,686 | 0 | 207,240 |
| New-node construction | 34,058 | 0 | 394,001 |
| Closure read | 31,924 | 1,913,487 | 400 |
| Path gather | 23,080 | 0 | 190,900 |
| Leaf reads | 8,331 | 9,096 | 1,202 |
| Line-break count | 6,212 | 0 | 0 |
| Head and buffer | 4,586 | 60,540 | 1,461 |
| Writes | 1,953 | 0 | 98,106 |
| Everything else | 1,454 | 0 | 1,382 |

Every combination of fan-out 8, 16 and 32 with height 3, 4 and 5 fits. The
smallest is 72,463 steps at fan-out 8 and height 3; the largest is 347,789
steps, 6,863,923 read bytes and 2,720,096 built bytes at fan-out 32 and
height 5.

Charging identity hashing per byte, as Echo does today, in place of per word
gives 163,906 steps.

### What was tested

Run `python3 -m unittest` in the model's directory. 67 tests pass in about 15
seconds; the author of this note reran them and the report.

- **Correctness.** Random edits from fixed seeds, on trees from empty to
  large. An independent reference on a plain byte string predicts each edit's
  outcome, committed or a specific obstruction, and the test asserts the rope
  agrees. After each edit the rope's text, byte length, line count, tree
  invariants and content addresses are compared with the reference, and every
  stored leaf is checked to be valid UTF-8 on its own.
- **Coverage of the hard cases.** Root splits at heights 1, 2 and 3, deleting
  and replacing a whole document, a maximal insert into an empty document, and
  edits that span many leaves all commit with the right text. Edit size is not
  restricted.
- **Soundness.** For every executed edit, the runtime charge is at most the
  static bound in every dimension. The largest observed ratios are 0.818 for
  steps, 1.000 for read bytes and 0.630 for built bytes.
- **Fail closed.** A spent phase budget, a per-kind row limit, a malformed atom
  on read, a non-canonical atom on write, an out-of-range edit, a stale basis
  and others each produce the declared failure.
- **Layout.** Sizes, bit offsets that cross bytes, `Count` validity, tails and
  one encoding per value.
- **The tests' own strength.** Six deliberate defects were injected in a
  scratch copy: refusing large ranges, refusing new roots, cuts inside a
  character, a dropped arm in the static maximum, a missing root collapse and
  a missed no-op. Five failed tests immediately; the sixth survived until a
  test was added for it.

A small edit costs about 60,000 steps at run time, because reads are charged at
declared maxima. The constructed worst case costs 120,547.

### How the number moved

An earlier version of the model, built against an earlier revision of this
note, reported 416,775 steps. Bringing it to the current rules gave 147,284.
No constant was changed to reach that.

| Term | Before | Now | Cause |
| --- | ---: | ---: | --- |
| Line-break count | 249,002 | 6,212 | `countByte` replaces a word-at-a-time scan and its per-round state record |
| New-node construction | 50,164 | 34,058 | operand reads inside an operation's step; one step to unwrap an `Option` |
| Path gather | 39,952 | 23,080 | operand reads inside an operation's step |
| Closure read | 35,940 | 31,924 | identifier-only leaf rows; branch validation rises from 2 steps to 26 per row |
| Identity hashing | 33,726 | 35,686 | the edge list is copied in under the shared-read foreign-call rule |
| Leaf reads | 0 | 8,331 | two typed leaf reads, each checked with `isUtf8` |
| Everything else | 7,991 | 7,993 | |

### What it does not show

- **It is not a compiler.** No number here is a compiled minimum.
- **It was not compared with Echo.** The hashes model the shape of Echo's
  content addressing, not its bytes. The closure's deduplication, its row
  order and identifier-only rows are assumed from this note.
- **The agreement between runtime and bound is mostly built in.** Reads, the
  closure, writes and hashing are charged the same declared maxima on both
  sides, which is why the read ratio is exactly 1.000. Only branches and loops
  differ. The soundness test exercises those; it does not independently
  confirm the rest.
- **The rope differs from today's contract in four ways,** listed in the
  model's README: obstructions are reported in statement order; a no-op is
  missed when the range touches three or more leaves, or two leaves with
  different parents; the head's identifier is one content address; and a
  second anchor edge is reported as a resource limit.
- **The rope has no minimum fill, so capacity is not guaranteed.** Splits
  leave nodes at least half full, but there are no merges. The model shows
  that the operation's own edits can reach a fragmented tree that refuses a
  valid insert: at fan-out 4 and height 3, an 80-byte document of 40 two-byte
  leaves refuses a 4,201-byte insert. The bound above is for an operation with
  that limitation. A fill policy or a compaction operation has to remove it
  before this rope replaces today's, and its cost is not in the bound.
- **The static evaluator relies on the state's types fixing every bound.** It
  evaluates a loop body once from the abstract initial state. A compiler has
  to establish that property and cannot assume it.
- **Linearity is checked only on paths that run.** The model does not check
  the arena rules statically.

### Where the read bytes go

The closure read is 1,913,487 of the 1,983,123 read bytes, and almost none of
it is atom content.

| Part of the closure read | Read bytes |
| --- | ---: |
| Ranges: occurrences times edge types times 384 | 744,192 |
| Edge list and selector candidates | 690,995 |
| Occurrence list | 224,580 |
| Row list | 130,644 |
| Selector | 77,178 |
| Scans | 29,184 |
| Atoms | 15,738 |
| Fixed | 976 |

The lists are record shells charged at their declared maxima, as the
shared-read schedule charges any list of records. The ranges term is large
because the rope links child `i` with its own edge type, so a read names 17
edge types.

Identifier-only rows save 131,200 bytes, about 6%. A closure result made of
layout types, an array of small row structs plus views, would be about 958,058
bytes, half of today's. That is a sensitivity figure and not part of this
design ([open decision 22](#open-decisions)).

### What it changed in this design

Writing a real program against the design found gaps. The ones that changed a
rule:

| Finding | Change |
| --- | --- |
| The scalar rule did not say whether operand reads are charged | It now says so ([Cost schedule](#cost-schedule)) |
| No way to build a tail from several spans | A tail can be built from a list of spans |
| A sliced span kept its parent's static bound | A slice of constant width takes that width as its bound |
| Counting a byte took 60% of the steps | `countByte` and `findByte`, charged per word |
| A trailing partial word needed a byte loop | `wordAt`, zero-padded |
| A `Count` beside plain arrays allowed two encodings of one node | The rope's branch is a `Vector` of entries; the rule is stated under [Validity](#validity) |
| A rebuild read sibling atoms only to learn their identifiers | Identifier-only rows |
| Row order and what a per-kind limit counts were unspecified | Both are specified |
| Principle 1 claimed equality that branches and loops break | It is restated |
| `isUtf8` and a `Vector` literal had no stated cost or form | Both are stated |

## Decisions already made

The owner made these decisions on 2026-11-24 and 2026-11-25. This note builds
on them and does not reopen them.

| ID | Decision |
| --- | --- |
| D1 | Stored graph data becomes typed: typed atoms, typed nodes and typed edges. |
| D2 | A raw-byte struct representation is required. CBOR remains available; an author chooses per type. |
| D3 | A stored value is its field buffers back to back, exactly `sizeof` bytes. Offsets and sizes live in static type information, never in the value. |
| D4 | Variable-length data is an ordinary struct: a fixed buffer and an `end` offset relative to the field, defaulting to zero. Fields can have default initialisers. |
| D5 | Type definitions become binary. A field table replaces the definition strings. |
| D6 | Programs can read arbitrary spans of bits, without moving or copying them. A pointer is a base container with bit offsets. |
| D7 | There is no allocation, no delete and no null. Everything a pointer refers to is in a bounded container. |
| D8 | This is a new language version. The v1 restrictions on bit manipulation and `U8` arithmetic do not carry over. |
| D9 | The name is Ambyte: the language, the compiler, the command and everything else. Source files end in `.ambyte`. There is no second name. The project's GitHub organisation is `ambyte-lang`. |
| D10 | The compiler is not rewritten. Ambyte grows from the existing code and history. |

The [Ambyte name decision](./ambyte-name.md) owns D9.

## Principles

Every later section follows from these.

1. **The static bound covers the runtime charge, and agrees with it on
   sizes.** The compiler, the target's lowerer and the target's verifier
   compute the same bound for a program. The runtime never charges more. Where
   a charge depends on a size, the runtime charges the declared maximum, so
   that term is equal on both sides. Branches and loops are charged as they
   run, so the runtime total is lower than the bound. Each term is identified;
   no constant is tuned to make a number fit.
2. **A program pays for what it builds.** Looking at bytes that already exist
   costs one step whatever their size. Bytes are charged when a new value is
   built.
3. **One encoding per value.** Two equal values of a layout type have identical
   bytes. Content addressing depends on it.
4. **Everything is bounded and nothing is freed.** Every type has a size known
   at compile time. Every value built during an operation lives until the
   operation ends, so a view can never dangle.
5. **Checks happen once per region.** A region of bytes is validated when it
   becomes a typed view, and reads inside that view are unchecked. An atom is
   validated each time an operation fetches it.
6. **Old programs keep their meaning.** Existing schedules, capabilities and
   wire identifiers keep their bytes. New behaviour arrives as new
   capabilities.

## Layout types

A layout type is a type whose representation is a fixed number of bits that the
compiler knows. Layout types are new. Records, lists, maps, options and
variants keep their present meaning and their present cost.

All examples in this note are illustrative. No compiler accepts them.

### Scalars

| Type | Bits | Values |
| --- | ---: | --- |
| `Bool` | 1 | `false`, `true` |
| `U8`, `U16`, `U32`, `U64` | 8, 16, 32, 64 | unsigned |
| `I8`, `I16`, `I32`, `I64` | 8, 16, 32, 64 | two's complement |
| `Bits<N>`, `N` from 1 to 64 | `N` | unsigned, `0` to `2^N - 1` |

Every bit pattern of every scalar is a valid value.

This table gives the representation of a field. The values a program computes
with are the language's existing scalar types. Reading a `Bool` field yields
the ordinary `Bool`; the field occupies one bit. `U16`, `I8` and `I16` are new
as source types. `Bits<N>` is new.

### Arrays

`Array<T, N>` is exactly `N` values of the layout type `T`, back to back. Its
size is `N * sizeof(T)`.

`Array<U8, N>` and the existing `Bytes<exact=N>` are different types.
`Bytes<exact=N>` keeps its present meaning and its present cost in every
schedule. Two conversions connect them: viewing a `Bytes<exact=N>` value as
`Array<U8, N>` is a view, and `copy` of an `Array<U8, N>` view builds a
`Bytes<exact=N>`.

### Structs

A struct is a nominal type with named fields of layout types, in declared
order.

```text
struct Branch {
  height:     U8,
  byteLength: U64,
  lineBreaks: U64,
}
```

`sizeof(Branch)` is 136 bits. `byteLength` is at bit offset 8.

Rules:

- **Nominal.** Two structs with the same fields are different types. Records
  stay structural.
- **Declared order is the layout.** Reordering fields makes a different type.
- **Packed.** No alignment padding is inserted between fields.
- **Nested structs are inline** at their own size.
- **No recursion.** A struct cannot contain itself. This matches the existing
  rule for all types.
- **Defaults.** A field can declare a default initialiser, a constant of its
  type. A struct literal can omit a field that has one. The default is a
  convenience of the literal; it is not stored differently and is not part of
  the layout's identity ([open decision 7](#open-decisions)).

### Bit order and byte order

The layout is defined on a bit string, not on machine memory.

- Bit 0 is the most significant bit of byte 0.
- A scalar of `N` bits at offset `o` is the unsigned big-endian integer formed
  by bits `o` to `o + N - 1`.
- Signed scalars are two's complement over the same bits.

A value that crosses byte boundaries is still one read. The runtime implements
it as a shift and a mask and produces the same result on every platform.

### Sizes and whole bytes

`sizeof(T)` is in bits. `bytesof(T)` is `sizeof(T)` rounded up to a whole byte.

A layout value is padded to a whole byte only where it becomes bytes: when it
is stored as an atom, hashed, or converted to `Bytes`. The padding is at the
end, is at most seven bits, and must be zero.

### Bound parameters

A struct can take compile-time integer parameters.

```text
struct Buffer<N> {
  bytes: Array<U8, N>,
  end:   Count<N>,
}
```

A parameter is an integer bound: a literal or a lawpack constant, as `max=`
bounds are today (`BoundRef`, `ast.rs:152-161`). The compiler instantiates each
use, so `Buffer<50>` is an ordinary struct of 406 bits. Type parameters that
range over types stay refused, as they are today
(`compiler/source_types.rs:94-98`).

`Count<N>` holds `0` to `N` in the smallest number of bits that fits. When
`N + 1` is not a power of two, patterns above `N` are invalid, so `Count<N>` is
a checked type.

### Variable length inside a fixed size

Two library structs carry a length inside a fixed capacity, as D4 decided.

```text
struct Buffer<N> { bytes: Array<U8, N>, end: Count<N> = 0 }
struct Vector<T, N> { items: Array<T, N>, end: Count<N> = 0 }
```

`Vector` takes a layout type as its first parameter. It is built in; a program
cannot declare its own type-generic struct.

Each has two invariants:

- `end` is at most `N`.
- Every bit of `bytes` or `items` at or past `end` is zero.

The second invariant is what keeps one encoding per value.

### Enumerations

A layout enumeration names its width and its values.

```text
enum Kind: Bits<2> { Branch = 0, Leaf = 1 }
```

A bit pattern that is not listed is not a valid value.

### Tagged unions

A tagged union is a tag followed by one of several payload layouts.

```text
union Node: Bits<1> {
  Branch(Branch) = 0,
  Leaf(LeafHeader) = 1,
}
```

Its size is the tag plus the largest payload. The bits after a smaller payload
are zero. A `match` on a union yields a view of the payload that is present.

A union is the right form when the alternatives are stored inline, for example
as array elements. For stored atoms, prefer one atom type per alternative
([Typed atoms](#typed-atoms-nodes-and-edges)): the atom's type identifier
already says which layout it holds, and no atom pays for the largest case.

### Tails

The last field of a struct that is stored as an atom can be a tail.

```text
struct Leaf {
  lineBreaks: U32,
  text: tail Array<U8, max=4096>,
}
```

A tail is written `tail Array<U8, max=N>`: a sequence of whole bytes, from
none to `N`. It is a layout form of its own, not the value type `Bytes`. It takes
whatever bytes follow the fixed fields. Its length is the atom's length minus
the fixed part, so no length is stored and no padding exists. A `Leaf` holding
ten bytes of text is a 14-byte atom.

Rules:

- The fixed fields before a tail must total a whole number of bytes. A struct
  whose fixed part ends inside a byte cannot have a tail.
- A struct with a tail has no `sizeof`. It has a fixed size and a maximum
  size, both known at compile time. Wherever this note charges `bytesof` a
  value, a tailed struct is charged its fixed size plus the static bound of
  the bytes placed in its tail.
- It cannot be an array element, a union payload or a field of another
  struct. It can be an arena element; see
  [Appending without copying](#appending-without-copying).
- A tail is built from one span or from a list of spans laid end to end. The
  build fails, as an `Option`, when they total more than the tail's maximum.
- A tail's bytes are not checked beyond their length. A type that needs its
  tail to be UTF-8 says so in the program, with `isUtf8`.

### Validity

A layout type is **plain** when every bit pattern of its size is a valid value.
Scalars, arrays of plain types and structs of plain fields are plain. The
three-field `Branch` above is plain.

A layout type is **checked** when some patterns are invalid. The checks are
fixed by the type and nothing else:

| Type | Check | Cost |
| --- | --- | --- |
| Layout enumeration | the value is listed | 1 step |
| `Count<N>` where `N + 1` is not a power of two | the value is at most `N` | 1 step |
| Tagged union | the tag is listed; the bits after the payload are zero; the payload is valid | 1 step, plus one step per 64 unused bits, plus the payload |
| `Buffer<N>`, `Vector<T, N>` | `end <= N`; the bits past `end` are zero | the check of `Count<N>`, plus one step per 64 bits of capacity, plus the elements' checks |
| Any type, when validated from bytes | the length fits and the pad bits are zero | 1 step, charged once per validation |

A struct is checked if any field is. Its check is the sum of its fields'
checks. The cost of validating a type is therefore a compile-time constant.

A `Count` field beside a plain array does not make the array's unused elements
canonical: elements past the count could hold anything and still be valid, so
one logical value would have several encodings and several identifiers. Use a
`Vector`, whose check covers its unused part. A node with several per-child
values holds one `Vector` of entry structs, not several parallel arrays.

There are no user-written invariants on layout types in this design
([open decision 8](#open-decisions)).

## Views

A view is a reference to bits that already exist. D6 and D7 define it.

```text
view = (base container, bit offset, bit end)
```

`View<T>` is a view of exactly `sizeof(T)` bits, typed as the layout type `T`.
`Span<max=N>` is an untyped view of at most `N` bytes whose length is known at
run time.

Offsets and lengths of views are in bits. A `Span` states its maximum in bytes
because atoms and `Bytes` values are byte strings; a span always covers whole
bytes of its base unless it was narrowed with `range`.

### Why a view is always valid

- **Values are immutable.** Nothing a view refers to can change.
- **A view keeps its container alive.** A view holds a counted reference to
  its base, as shared values in Echo's runtime already do
  (`shared_reads/value.rs:18-28`). The container cannot be released while a
  view of it exists.
- **There is no null.** An empty span has offset equal to end and is a valid
  value. Absence is `Option`, as it is today.

So a view needs no lifetime rule inside an operation.

A program can therefore keep every container it has touched until the
operation ends. The budget has to cover that. Every byte a program can retain
has been charged once: built values when they are built, and atoms when they
are read, at the static bound of their type
([Cost schedule](#cost-schedule)). The memory an operation can hold is bounded
by its built bytes plus its read bytes.

### Where a view can be held

| Place | Allowed |
| --- | --- |
| A `let` binding, a function parameter, a function result | yes |
| A field of a record, a variant payload, a list element, an `Option` | yes |
| A fold's state, when the state is a record | yes |
| A field of a struct, an array element, an arena element | no |
| The graph, the operation's output, an obstruction payload | no |

The fourth row follows from D3: a struct is exactly its field buffers, and a
view is a reference, not bytes. The fifth row is the rule that **a view cannot
leave the operation.** A program that wants to store what a view covers copies
it into a value, and pays for the bytes.

Where a view is held in a record, a variant, a list or an `Option`, it occupies
one cell, exactly as a scalar does in the shared-read schedule. `Option<View<T>>`
is the existing `Option` of a one-cell value.

### Reading through a view

| Expression | Result | Check |
| --- | --- | --- |
| `v.field`, scalar field | the scalar's value | none; the offset is a constant |
| `v.field`, struct, array or tail field | a view of the field | none |
| `a[i]`, constant `i` | element `i` | the compiler checks `i < N` |
| `a.get(i)`, runtime `i` | `Option` of element `i` | one comparison |
| `v.bits(offset, width)`, constants | `Bits<width>` | the compiler checks the range |
| `s.range(start, end)`, runtime bit offsets that are whole bytes | `Option<Span>` | endpoint alignment, order and bounds |
| `s.byteRange(start, end)`, runtime byte offsets | `Option<Span>` | one comparison |
| `s.take(start, width)`, constant `width` | `Option<Span<max=width>>` | one comparison |
| `s.wordAt(i)` | the `U64` at byte `8 * i`, zero-padded past the end | none |
| `s.countByte(b)`, `s.findByte(b)` | a count; an `Option` of an offset | none |
| `s.as<T>()` | `Option<View<T>>` | the length, then the checks of `T` |
| `copy(v)` | a new value of type `T` | none |

Out of bounds therefore has three forms, and none of them is a trap:

1. **Constant offsets into a container of known size** are checked by the
   compiler. A bad read does not build.
2. **Runtime offsets** return an `Option`. The program must say what happens
   when it is empty, exactly as it does for a failed effect today.
3. **A checked cast** validates a region once and gives a typed view. Every
   read inside it is of the first form.

A slice made with `range` or `byteRange` keeps its parent's static bound,
because its width is known only at run time. `take` gives a slice a smaller
bound, so later charges follow the slice and not its parent.

A read never clamps, wraps or returns zero in place of an error. `wordAt` is
the one deliberate exception: it is defined to zero-fill, so a scan can read
whole words up to the end of a span. The existing
guarded form, `at(b, i)` under a literal `i < len(b)` test, stays valid for
`Bytes`. The `Option` forms replace it for views.

### Views and the existing value model

A view of a list element or a record field already exists in the shared-read
schedule as a free local read. This design gives the same property to bytes
and layout types, where it is missing: today `slice` copies its range into a
new buffer and keeps the operand's declared bound
(`shared_reads/expression.rs:292-308`).

## Operations

D8 lifts the v1 restrictions. Each operation below is one step on values of at
most 64 bits.

| Group | Operations |
| --- | --- |
| Bitwise | `&`, `\|`, `^`, `~` |
| Shifts | `<<`, `>>` with a count below the width; a count of the width or more does not build when constant and returns zero when not |
| Width conversion | `widen` to a larger scalar, always defined; `narrow` to a smaller one, returning `Option` |
| Arithmetic on every integer width | the existing checked forms, `min`, `max` and comparisons, extended to `U8`, `U16`, `Bits<N>` and the signed types |
| Wrapping arithmetic | `wrappingAdd`, `wrappingSub`, `wrappingMul` |
| Selection | `select(condition, a, b)`: both operands are already evaluated |
| Table lookup | indexing a constant `Array` |
| Counting | `popcount`, `leadingZeros`, `trailingZeros` |

`select` and constant tables exist because of how branches are charged. A
branch is charged the larger of its arms. A `select` has no arms.

Building a struct from its fields is a single operation. That replaces every
hand-written encoder: the rope's `be8`, `header` and `Octets.edict` are not
needed.

## Appending without copying

A program that builds a result one element at a time needs an append that costs
one element. Today `listAppend` is charged for the whole list, and Echo's
runtime does copy a header of every existing reference.

`Arena<T, N>` is an append-only sequence of at most `N` values of the layout
type `T`.

```text
let arena = Arena<Branch, 128>.new();
let (next, index) = arena.push(node);
```

- **Creating an arena reserves and charges its whole capacity:**
  `N * bytesof(T)` bytes, once. The storage never moves, so views of elements
  stay valid. An arena created inside a fold's step is charged on every round,
  so create arenas outside folds and carry them in the state.
- **`T` can have a tail.** Each slot is then reserved at the type's maximum
  size, and an element records its actual length.
- **`push` costs the steps to build the element and no further bytes.** It
  returns the arena and an `Option` of the new element's index. A push onto a
  full arena returns the arena unchanged and `none`.
- **`arena.get(i)` returns an `Option<View<T>>`** and `arena.len()` its length.
  Neither consumes the arena.

### The single-use rule

In-place append is sound only if no one else holds the arena. The language
makes an arena **linear**: there is always exactly one live handle to it.

- `push` consumes the handle and returns a new one. Using the old binding
  afterwards does not build.
- Passing an arena to a function consumes it. A function that takes an arena
  must return it, or it is gone.
- An arena can be a field of a record. That record is then linear too, with
  the same rules. A fold's state can be such a record: each round receives the
  state and must return it.
- Reading another field of a linear record, or calling `get` or `len` on its
  arena, does not consume the record. Taking the arena out of the record does.
- A handle that is consumed and not returned is dropped. That is allowed: a
  function can return only part of a linear record, a phased fold that fails
  drops its state, and `stop` returns the state as the fold's result. Views of
  a dropped arena's elements stay valid, because each view holds a reference
  to the storage.
- In an `if` or a `match`, each arm can consume the arena at most once. If any
  arm consumes it, the binding is dead after the branch, and the arms that keep
  it must return it through the branch's result.
- An arena cannot be an operand of `select`, a list element, a variant payload,
  an `Option` payload, a struct field or an array element.
- An arena cannot be copied. A program copies its elements into a `Vector` to
  get a value it can store.

Views of elements are not handles. They can be taken before a later push and
stay valid after it, because elements never change and the storage never
moves.

This is the first ownership rule in the language
([open decision 4](#open-decisions)).

## Folds with phase budgets

Today `fold(initial, step, N)` charges all `N` rounds, each at the cost of the
step's most expensive path. A step that is a state machine pays its worst phase
every round.

A phased fold names the phases and bounds each one.

```text
fold(start, 88) on phase fails Exhausted {
  Descend max 15 => descendStep,
  Pop     max 15 => popStep,
  Base    max 15 => baseStep,
  Up      max 28 => upStep,
  Down    max 15 => downStep,
  Done           => stop,
}
```

- `phase` is a field of the state whose type is an enumeration, and 88 is the
  total number of rounds allowed.
- Each round reads the phase, checks that phase's budget, and then runs its
  step. A step whose budget is spent is not run.
- A spent budget, or `total` rounds without reaching `stop`, fails the fold
  with the failure it names. The fold is an expression that can fail, like a
  function declared `fails`, and the caller maps the failure to an obstruction
  with the existing `else` form. Nothing has been written at that point,
  because effects are recorded as intents and admitted afterwards.
- `stop` ends the fold. Rounds after it are not run and not charged.

The static cost is the sum over phases of the phase's budget times its step's
cost, plus one step per round for the dispatch and one for the final `stop`.
A step returns a new state, so building the state is part of each
step's cost: a state with few fields, holding views and indices, keeps every
round cheap. It is an upper bound because the runtime enforces each budget before
it runs the step. When `total` is smaller than the sum of the budgets, the
bound is looser than it could be and still sound; tightening it is a later
refinement.

The plain `fold` keeps its meaning.

## Typed atoms, nodes and edges

### What changes in the runtime's model

Echo's store documents atom bytes as opaque: they "must not be treated as
hidden skeleton structure" (`attachment.rs:179-180`). An atom type is an
identifier with set membership and no layout (`edict_effects/schema.rs:28-80`).
D1 changes that rule deliberately, for atom types that opt in.

### Binding a type to an atom

A lawpack declares, for each typed atom, its layout.

| Declared | Meaning |
| --- | --- |
| Atom type name | a coordinate such as `jedit.text@3.BranchAtom` |
| Layout | a struct coordinate, or `cbor` for an untyped atom |
| Node types that can carry it | as the graph schema lists today |

The atom's 32-byte type identifier is derived from its coordinate and the
digest of its layout. Changing the layout therefore produces a new identifier,
and bytes written under the old layout are never read under the new one.

The layout digest covers what determines the bytes: each type's kind and size,
each field's type, offset and end, enumeration values, union tags and tail
bounds. It does not cover field names or default initialisers. Renaming a
field or changing a default leaves identifiers and stored data unchanged
([open decision 7](#open-decisions)).

Echo keeps the table from atom type to layout in its graph schema, beside the
existing table from node type to atom types.

### The layout descriptor

D5 replaces definition strings with a binary table. A descriptor is itself a
layout value, so the language describes its own types.

```text
struct FieldEntry { name: Buffer<48>, type: U32, offset: U32, end: U32 }
```

A type table is a sequence of type entries: each has a kind, a size, and its
fields, cases or element. Type references are indices into the table. The
table's digest identifies the set of layouts.

The descriptor is the single source of truth for a layout. The compiler
computes field offsets from it, the runtime checks and slices atoms with it,
and host bindings are generated from it.

Field names are carried for diagnostics and binding generation. They are not
part of the stored value.

### Checked on write and on read

A typed atom is validated both when it is written and when it is read.

- **On write,** admission validates the atom: its length, the checks of its
  type and its zero padding. A value that fails is refused before it is
  stored. This keeps one encoding per value, so identifiers are well defined.
- **On read,** the runtime runs the same checks before it hands the program a
  typed view. An atom that fails is the existing `storageMalformed` failure.

The read check is not skipped, because validation on write cannot be relied
on. A typed atom's identifier is 32 bytes that any writer can supply. Echo has
several ways to store an atom: `EnsureNode`, `CreateNode` and `ReplaceAtom`
from a package under any profile and schedule, including `echo.dpo@1`
packages whose schema knows nothing of layouts, and host, import and test
paths outside effect programs. A package that does not declare the layout can
store arbitrary bytes under the identifier.

The read check is fixed by the type, so its cost is known at compile time. It
is small for some types and not for others:

- For a plain type, the check is the length: one step.
- The 16-way `Branch` in [the rope example](#the-rope-under-this-design) costs
  26 steps: its length, its count, and one per 64 bits of its 16 entries.
- A tail adds nothing beyond the length.
- A `Buffer` or `Vector` field costs one step per 64 bits of its capacity on
  every read, because its unused part must be zero. A `Buffer<4096>` field is
  513 steps per read. An atom that is read often should hold variable data in
  a tail, not in a `Buffer`.
- A union costs one step per 64 unused bits, plus its payload's checks.

The runtime charges a typed read the type's maximum size in bytes, whatever
the atom's actual length. A leaf holding ten bytes is charged as a full leaf.
That is the price of a bound the compiler can state, and per-kind row limits
keep it from spreading to rows of other kinds.

Skipping the read check for atom types whose every write path validates is a
possible later optimisation ([open decision 9](#open-decisions)).

### Content addressing

A content node's identifier is already a hash over the warp, the node type,
the attachment digest and the node's sorted edges. The attachment digest is a
hash over the atom type identifier, the atom's length and its raw bytes
(`content_address_v1.rs:14-26`). Packed bytes hash unchanged. One encoding per
value makes the hash well defined, and the layout digest inside the atom type
identifier ties the hash to the layout.

A typed write takes a value or a view. Writing an arena element is charged the
write's bytes once; it is not also a `copy`.

The identity intrinsics take a view of the atom. They copy nothing. Arguments
that are not views, such as a list of edges, keep the shared-read rule for a
foreign call. Their step
charge follows the view's static bound, so hashing a 17-byte branch is charged
three steps for its bytes, where today it is charged for a 12,941-byte copy.

### Reading atoms

An atom read returns a typed view of the stored bytes. The runtime fetches the
atom and checks it; the program copies nothing. The read is charged the type's
checks in steps and the atom's static maximum in bytes, because the fetched
atom stays alive while any view of it does.

The closure read names the atom kinds it expects and a row limit for each.

```text
let read = text.closure({
  nodeId: head, edgeTypes, guide, maxDepth: 5,
  kinds: { Branch: 40, Leaf: 8 },
});
```

Each row carries its node identifier and its atom as a variant of typed views,
one case per expected kind.

```text
type Atom = variant { Branch(View<Branch>), Leaf(View<Leaf>) };

let length = match row.atom {
  Branch(b) => b.cumLength[0],
  Leaf(l)   => l.text.len(),
};
```

A row whose atom is of no expected kind, or fails its kind's check, fails the
read with `storageMalformed`. A read that meets more rows of a kind than its
limit fails with the existing node-bound failure.

Three points the read has to fix, because programs depend on them:

- **Order.** Rows are in breadth-first order from the start node. A node's
  children follow the order of the read's edge types, then the order of their
  targets.
- **What a limit counts.** A per-kind limit counts distinct nodes. A node
  reached twice is one row, as it is today. Occurrences keep their own list
  bound.
- **Identifier-only rows.** A read can ask for a kind's rows without their
  atoms: `kinds: { Branch: 40, Leaf: ids 32 }`. Such a row carries the node's
  identifier and kind and no view, and is charged no atom bytes. A program
  that rebuilds a branch needs the identifiers of the children it does not
  touch, and has no use for their contents.

**Static cost.** The compiler cannot know which kind a given row has, so the
per-kind limits are what bound the read. The read is charged, for each kind,
its row limit times that kind's checks in steps and its row limit times that
kind's maximum size in bytes. Forty branches and eight leaves are charged as
forty branches and eight leaves, not as forty-eight leaves. Without per-kind
limits every row would have to be charged at the largest kind, which is the
cost this design exists to remove.

The row's `atom` variant holds a view, so it occupies one cell whatever the
kind. A `match` on it costs what a `match` on a variant costs today.

This is the largest change on the runtime side. Echo's closure returns one
homogeneous row list with one byte bound for every row
(`edict_read/graph.rs:160-163`), and edges and occurrences refer to rows by
index. The closure's row shape is
checked in five places across three crates and pinned by the catalog digest
(`edict_read/graph.rs:154-185`, the lowerer's `bounded_read/relation/graph.rs`
and `read_cost.rs`, the verifier's `bounded_read/audit/graph.rs` and
`read_charge.rs`).

### Typed nodes and edges

A node type already limits which atom types it can carry, and an edge type
already limits its source and target node types. Typed atoms complete D1 for
nodes.

Edges carry no payload in Echo today (`record.rs:39`). This design does not add
one. A value that belongs to a parent-child relationship, such as a child's
byte length, goes in the parent's atom, where the closure's selector can read
it from the parent row ([open decision 10](#open-decisions)).

## Cost schedule

Ambyte adds a third schedule. The copying schedule and the shared-read schedule
keep their rules and their bytes. A build selects the new schedule the way it
selects shared-read today, and the module records it as a required Core
capability, so a target that does not know it refuses the program.

The table gives the rule for each construct. Constructs not listed keep their
shared-read rule. "Words" means 64-bit words, rounded up.

| Construct | Steps | Bytes |
| --- | --- | --- |
| Operation on scalars of at most 64 bits: arithmetic, comparison, bitwise, shift, `select`, conversion; reads of local operands and literal operands included | 1 | 0 |
| Unwrap an `Option` with `else`, `default` or `match` | 1 | 0 |
| `wordAt`, `take` | 1 | 0 |
| `countByte`, `findByte` | 1 per word of the span's static bound | 0 |
| Read a scalar field through a view | 1 | 0 |
| Make or narrow a view; project a struct, array or tail field | 1 | 0 |
| `range`, `byteRange` or `get` with runtime bounds | 1 | 0 |
| `as<T>()` | 1, plus the checks of `T` | 0 |
| Compare two views or byte strings | 1, plus 1 per word of the longer static bound | 0 |
| `isUtf8` on a span | 1 per word of the span's static bound | 0 |
| Build a struct or array value | 1 per scalar field or element; 1 per word of each field or tail span copied from a view, at its static bound | `bytesof` the value; for a tail, the smaller of its bound and its operands' total static size |
| `copy(v)` | 1 per word | the static maximum size of the value |
| Create an arena | 1 | `N * bytesof(T)` |
| `Arena.push` | 1, plus the steps to build the element | 0 |
| Hold a view in a record, a variant, a list or an `Option` | as a scalar in the shared-read schedule | one cell |
| Identity intrinsic on a view | the intrinsic's base, plus 1 per word of the view's static bound | the intrinsic's result |
| Phased fold | sum over phases of budget times step cost, plus 1 per round it can run, plus 1 | sum over phases of budget times step bytes |
| Typed atom read | 1, plus the checks of the type, plus the template's base | the type's maximum size |
| Closure read | per kind: row limit times 1 plus the kind's checks, for kinds read with their atoms; plus the template's base and selector terms | per kind: row limit times the kind's maximum size; plus the row, edge and occurrence lists at their declared maxima, as today |
| Typed atom write | 1, plus the checks of the type, plus the template's base | `bytesof` the value |

Points about the table:

- **The step unit changes meaning for scalars.** Today a `U64` is a 64-byte
  cell and comparing two costs 65 steps, in the compiler and in Echo's meter.
  Charging one step is a change to both, made together.
- **Comparison is charged at the longer bound.** Two byte strings of different
  lengths can be told apart in one step, but a static rule that depended on
  that would be charging for the lucky case.
- **Reads are charged bytes.** A view copies nothing, but the atom behind it
  is fetched and retained. Charging its maximum size is what makes the
  retention bound in [Views](#views) hold.
- **A defaulted field is a field.** A struct literal that omits it is charged
  as if it were written.
- **Operand reads are inside every row's steps.** The shared-read schedule
  charges each local read one step and builds a cell for each integer literal.
  Under this schedule, reading a local operand or using a literal operand
  costs nothing beyond the row it appears in.
- **The leading 1 on validation** is the length and padding check. The checks
  of the type are the rest.
- **A `Vector` or `Buffer` literal is zero-filled past its end** by the
  build, so every built value is canonical.
- **Branches keep the per-dimension maximum.** It is sound, and with views and
  `select` the arms are small. The compiler does not gain range analysis in
  this design ([open decision 6](#open-decisions)).
- **Read bytes and built bytes.** Echo has separate ceilings for read bytes
  and write bytes; the compiler reports one byte figure. This note does not
  settle which ceiling each row above counts against
  ([open decision 1](#open-decisions)).
- **The constants are proposals.** Each is a count of a named thing: fields,
  words, bytes built. The cost prototype fixes them against what the runtime
  does, and the principle that the static bound equals the runtime charge
  decides any disagreement.

## Interactions with the existing language

| Question | Answer in this design |
| --- | --- |
| Can a record, a variant or a list hold a layout value? | Yes. It is held by reference and occupies one cell, like any shared value. |
| Can a struct hold a record, a list, a variant or a view? | No. Struct fields are layout types only. |
| Can a lawpack constant be a layout value? | Yes. A constant `Array` is what a table lookup indexes. Its bytes are part of the lawpack. |
| Is there `==` on structs and arrays? | Yes, as a comparison of their bytes, charged per word. One encoding per value makes it equality of values. |
| Is there `match` on an integer? | No. `match` stays on variants and enumerations. A program branches on an integer with `if` or indexes a constant table. |
| How do `Bytes` and `String` relate to layout types? | `Bytes` is unchanged. A span can view a `Bytes` value. `String` is not a layout type; text is stored as bytes and checked with `isUtf8`, as today. |
| Can a view point into the operation's input? | Only into its `Bytes` fields. The input stays CBOR-shaped ([open decision 12](#open-decisions)). |
| Do the two older schedules see layout types? | No. A module that uses a layout capability requires the third schedule. |

## Where types are declared

The owner proposed declaring types in GraphQL SDL and generating Ambyte from
them through Wesley. An earlier note in this repository,
[Schema as source of truth codegen](./schema-as-sot-codegen.md), deferred a
schema generator and said that a future one should take a schema or canonical
value model owned by the language as its source of truth, "not GraphQL
semantics".

Both can hold. The layout descriptor is the Ambyte-owned canonical model the
earlier note asked for. Anything that produces a descriptor is a front end.

| Front end | Produces | Status in this design |
| --- | --- | --- |
| `struct`, `enum` and `union` declarations in Ambyte source | a descriptor | required: programs must be able to name layout types |
| GraphQL SDL with layout directives, through a Wesley generator | the same descriptor, plus Ambyte declarations and host bindings | a later slice |

That note's reopen criteria are now met: Echo needs the layouts in Rust and
Jedit needs them in TypeScript.

What is known about Wesley's fit, from a partial reading of `0.3.0-alpha.4`:

- It preserves field declaration order in its IR, and order is part of its
  schema hash.
- Unknown directives pass through as data, so layout directives need no change
  to Wesley's core.
- It has no fixed-width integers, bit fields, fixed arrays, enumeration values
  or tag widths. Each needs a directive.
- GraphQL fields are nullable by default. A layout front end must reject a
  nullable field or define it.
- Echo's provider generator does not use SDL for these types today; it takes a
  hand-written JSON semantics file.

The recommendation is to build the Ambyte declarations and the descriptor
first, and the SDL front end when host bindings are generated
([open decision 11](#open-decisions)).

## What stays as it is

- **CBOR artefacts.** Core modules, Target IR, lawpacks, provider packages and
  contract packs keep their canonical CBOR encodings and digests. They are
  read at build time, not once per row.
- **The existing value model.** Records, lists, maps, options and variants
  keep their meaning. Variants are implemented today, with `match`, and stay
  the right form for program-level alternatives that are not stored.
- **The two existing cost schedules,** byte for byte.
- **Frozen artefacts.** `echo.dpo@1` and the `/v1` and `/v2` catalogs keep
  their bytes.
- **Effect boundary values.** Operation input, output and obstruction payloads
  stay CBOR-shaped in this design. A layout value crossing the boundary is
  carried as its bytes ([open decision 12](#open-decisions)).

## The rope under this design

The [model](#model-result) implements the types in this section and reports
the costs above.

```text
struct Entry { cumLength: U64, cumBreaks: U32 }

struct Branch {
  height:   U8,
  children: Vector<Entry, 16>,
}

struct Leaf {
  lineBreaks: U32,
  text: tail Array<U8, max=4096>,
}
```

- **Branches are 16-way and store cumulative lengths.** A tree of height four
  holds 65,536 leaves. An edit descends four levels and rebuilds one path.
- **A branch read is a view.** Finding the child that holds a byte offset is a
  scan of 16 integers at one step each.
- **A leaf is as long as its text.** Reading its line-break count is one step.
- **The closure selector reads the parent's cumulative lengths** and never
  decodes a child.
- **The closure read declares its kinds:** at most a path's worth of branches
  and a few leaves, so the read is charged for small branches and few leaves.
- **New nodes go into two arenas,** one for branches and one for leaves. A
  leaf slot is reserved at the leaf's maximum size. Each later loop runs over
  one arena, so no loop mixes layouts.
- **No codec.** `Codec.edict` and `Octets.edict` are not needed.

Child links stay as graph edges, as they are today. A 16-way node has 16 edges,
so each new branch needs up to 16 edge writes and its identity hash covers 16
edge entries. That is a real cost of the wide layout, and the prototype has to
measure it.

The [model](#model-result) implements this rope, with one path-copying splice
in place of today's two cuts and two joins, and no minimum fill. Its exact
shape, its fill policy and a compaction operation are rope design decisions
for Jedit ([open decision 21](#open-decisions)).

## Versions and compatibility

### How Ambyte's features are versioned

The repository already versions language features as Core capabilities, not as
a language number: `core.variant/v1`, `core.fold/v1` and
`core.cost.shared-reads/v1` are examples, and a target accepts only the
capabilities it knows (`target_ir.rs:994-1008`). The shared-read schedule was
added this way, leaving the copying schedule untouched.

Ambyte's features arrive the same way. Each group is a capability that a module
requires only if it uses the feature.

| Capability | Covers |
| --- | --- |
| Layout types | structs, `Bits<N>`, arrays, layout enumerations, unions, tails, bound parameters |
| Views | `View`, `Span`, checked casts |
| Bit operations | the operations table |
| Arenas | `Arena` and the single-use rule |
| Phased folds | per-phase budgets and `stop` |
| The third cost schedule | the cost table |
| Typed atoms | the lawpack binding and descriptors |

No source file declares a language version today, and this design does not add
one. A module that uses none of the capabilities compiles exactly as it does
now.

Every identifier this design adds uses the `ambyte.` prefix. Identifiers that
already exist move to `ambyte.` in the rename's last stage; see the
[name decision](./ambyte-name.md).

### Echo

Echo keeps one current version of each structure
(`AGENTS.md`, "One Current Version"). `echo.dpo@1` is frozen. `echo.dpo@2` is
unreleased and is revised in place: its catalog gains the typed-atom effects
and the new cost rules, and everything pinned to it is regenerated. A new
`echo.dpo@3` would need an exception from the owner and is not proposed.

Each new primitive has to be added in the Core model, the parser, both
evaluators, the meter, and the static rules of the lowerer and the verifier.
The existing judgment tests, which hold the three to the same verdict on a
shared corpus, are the control for that.

### Stored data

No stored data exists in the new layouts. Layouts do not evolve in place: a
changed layout is a new atom type with a new identifier. A migration is a
program that reads the old type and writes the new one.

## Delivery plan

Each slice is one pull request or a short series in one repository, and leaves
its `main` working. A later slice names the earlier ones it needs.

Two facts shape the order:

- **The compiler can lead.** A capability that no target accepts yet changes
  nothing for existing programs, so compiler slices can merge before Echo
  supports them.
- **Echo merges are expensive.** Each change to `echo.dpo@2` regenerates the
  catalog, the profile and everything pinned to them, and promotes the
  provider components. That has cost one or two continuous-integration rounds
  of about an hour per merge. The Echo work is therefore grouped into three
  slices, not one per feature.

| # | Slice | Repository | Outcome and check | Needs |
| --- | --- | --- | --- | --- |
| 1 | Cost prototype | Ambyte, on a branch that is not merged | The compiler's meter accepts scratch forms of the proposed rules, and the model's rope is costed at an exact minimum. **Check:** the minimum is compared with the model's bound term by term, and with the three ceilings. | none |
| 2 | Layout types and the descriptor | Ambyte | Every layout kind: structs, `Bits<N>`, arrays, enumerations, `Count`, bound parameters, unions and tails; `sizeof`; the binary descriptor and its digest. **Check:** golden layouts, including bit offsets that cross bytes, and rejections for each invalid pattern. | 1's result |
| 3 | Views, bit operations and the third schedule | Ambyte | `View`, `Span`, checked casts, the operations table and the cost table, as capabilities. **Check:** out-of-bounds programs fail to build or return `Option`; a view placed where it is not allowed fails to build; exact minima for a corpus. | 2 |
| 4 | Arenas and phased folds | Ambyte | The linear rule, arena costs, per-phase budgets and `stop`. **Check:** each misuse in [the single-use rule](#the-single-use-rule) fails to build; exact minima. | 3 |
| 5 | Echo: values, operations, views and the schedule | Echo | The runtime kinds, both evaluators, the meter, and the static rules of the lowerer and the verifier for slices 2 and 3. **Check:** the corpus is admitted at exactly the compiler's minimum and refused one below, and lowerer, verifier and runtime reach one verdict. This is the first test of principle 1. | 3 |
| 6 | Echo: arenas and phased folds | Echo | The same, for slice 4. **Check:** as slice 5, plus a spent budget yields the declared failure and the over-budget step does not run. | 4, 5 |
| 7 | Typed atoms: lawpack format | Ambyte | The atom-to-layout binding and the descriptor in the lawpack; typed read and write effects in the catalog format. **Check:** a contract pack that Echo can load through its schema registry. | 2 |
| 8 | Echo: typed atoms and the closure | Echo | The layout table in the graph schema, validation on write and on read, typed views from reads, per-kind row limits. **Check:** a malformed atom is refused on write and reported on read; the closure is charged per kind. | 5, 7 |
| 9 | The rope | Jedit | The rope rewritten on the new types. **Check:** the oracle rows of Jedit pull request 410, and admission under the ceilings. | 6, 8 |
| 10 | SDL front end | Wesley and Ambyte | Layout directives and a generator. **Check:** generated declarations and host bindings reproduce the descriptor digest. | 2 |
| 11 | The rename | all | The staged rename in the [name decision](./ambyte-name.md). | none |

What slice 1 adds to the model:

- **A compiled number.** The model applies the cost table by hand-written
  structure. Slice 1 applies it in the compiler's meter, to the same rope, and
  the two bounds should agree term by term. A disagreement is a defect in one
  of them.
- **It still cannot show the runtime agrees.** Slice 5 is the first evidence
  that Echo charges what the compiler bounds, and slice 9 the first for the
  rope.

## Open decisions

Each needs the owner's answer. The recommendation is the note's default if the
design is approved without comment on that item.

1. **Do the ceilings stand, and which bytes count against which?** Echo's
   limits are 1,048,576 steps, 64 MiB of read bytes and 16 MiB of write bytes.
   The compiler reports one byte figure. *Recommendation:* keep the ceilings;
   the model fits at 14%, 3% and 5%. Count reads against the read ceiling and
   everything built against the write ceiling, as the model does.
2. **Is slice 1 the gate?** The model says the design fits with room to
   spare. *Recommendation:* still yes. Approve the design as a direction, and
   approve slices 2 onward once slice 1 reproduces the model's bound in the
   compiler.
3. **Bit and byte order.** *Recommendation:* most significant bit first and
   big-endian, as this note specifies. It matches how integers are written and
   how network formats are defined.
4. **The linear rule for arenas.** It is the first ownership rule in the
   language. The alternative is a runtime uniqueness check, which cannot give
   a static bound. *Recommendation:* adopt the rule, limited to arenas and the
   records that hold them.
5. **Charging an arena's capacity at creation.** The alternative is to charge
   each push, which needs storage that can grow without moving.
   *Recommendation:* charge at creation. It is simple and it is what the
   runtime would reserve.
6. **Branch costing.** Should the compiler track value ranges so that a
   branch on a known tag is charged only its reachable arm?
   *Recommendation:* not now. Per-kind row limits, an arena per layout and one
   loop per layout remove the cases the measurements found.
7. **What the layout digest covers.** *Recommendation:* the bytes only. Field
   names and defaults are outside it, so renaming a field or changing a
   default never changes an identifier or stored data.
8. **User invariants on layout types.** *Recommendation:* none in this
   design. The checks are fixed by the type, which keeps validation cost a
   compile-time constant.
9. **Skipping the read check.** This design validates a typed atom on every
   read. Skipping it would need every write path in Echo to validate.
   *Recommendation:* keep the read check. It costs one step for a leaf and 26
   for a 16-way branch. It is expensive for a type with a large `Buffer` or
   `Vector`, which is a reason to prefer tails in atoms.
10. **Edge payloads.** *Recommendation:* none. Keep relationship data in the
    parent's atom.
11. **SDL.** *Recommendation:* the descriptor is the source of truth; Ambyte
    declarations come first and the Wesley front end follows as slice 10.
12. **Layout values at the effect boundary.** *Recommendation:* carry them as
    bytes for now, and revisit when a host needs typed input.
13. **`Bool` fields as one bit.** It keeps a struct of flags compact and makes
    the field plain. The alternative is one byte with only `0` and `1` valid.
    *Recommendation:* one bit.
14. **Where a view can be held.** This design allows records, variants, lists
    and `Option`, and forbids structs, arrays and arenas.
    *Recommendation:* as specified. The alternative, views in `let` bindings
    and parameters only, is simpler to implement and would make fold states
    carry indices in place of views.
15. **Per-kind row limits on the closure read.** They are what bound the
    read's static cost. The alternative is one limit and every row charged at
    the largest kind. *Recommendation:* per-kind limits.
16. **`Bytes<exact=N>` and `Array<U8, N>` as separate types.**
    *Recommendation:* separate, with the two conversions. Merging them would
    change the cost of existing programs.
17. **Phased folds or more analysis.** The alternative to declared budgets is
    for the compiler to infer how many rounds each phase can run.
    *Recommendation:* declared budgets. They are enforced, and so sound
    without an analysis.
18. **Integer `match`.** *Recommendation:* do not add it. Enumerations cover
    the uses in this note.
19. **Decided, not open: the source extension.** Every source file ends in
    `.ambyte`. No other extension is accepted alongside it.
20. **Identifier-only closure rows.** They change what the closure read
    returns. *Recommendation:* adopt them. Without them a rebuild reads every
    sibling's atom to learn its identifier.
21. **The rope's fill policy.** The model has no minimum fill, and its own
    edits can reach a tree that refuses a valid insert. A rope with merges
    reads more rows; a compaction operation is separate work. This is Jedit's
    decision. *Recommendation:* settle it in slice 9, and do not treat the
    model's bound as covering it.
22. **A closure result made of layout types.** The closure's lists of records
    are most of its read bytes. Rows, edges and occurrences as arrays of small
    structs would about halve them. *Recommendation:* not now. The bound fits
    without it, and it widens the largest runtime change.
23. **Identity hashing per word or per byte.** Echo charges per byte today;
    this design charges per word. The difference is 16,622 steps in the
    model. *Recommendation:* per word, since hashing works a block at a time,
    and confirm against Echo's implementation in slice 5.

## Prior art

This design borrows from existing systems. A survey on 2026-11-24 read five
primary sources; the other rows rest on recall and are marked.

| Idea | Source | Verified |
| --- | --- | --- |
| Offsets in the schema, not the value | Simple Binary Encoding; EverParse | no |
| A checked cast, then unchecked reads | the Linux BPF verifier's packet bounds check | yes |
| The same, for typed views of bytes | `zerocopy` and `bytemuck` in Rust | no |
| Views of arbitrary bit ranges without copying | Erlang bit syntax and sub-binaries | no |
| `bit<N>` fields, most significant bit first | P4 header types | no |
| A tag and a separate store per case | Apache Arrow dense unions | yes |
| Canonical form by forbidding unspecified bytes | Cap'n Proto canonicalisation; Arrow's unspecified padding as the counter-example | yes |
| Append-only evolution | Cap'n Proto field numbering | yes |
| A text tree of wide nodes with summaries | the Xi editor rope; Zed's `SumTree` | no |

Two pitfalls from that survey shaped this design. Stored pointers need
traversal limits because they can alias; Cap'n Proto specifies one. Views that
are never written to storage avoid the problem. Machine-dependent bit fields, as in C, are
not portable; the layout here is defined on a bit string.

The owner's TurtlGraph specification contributed three conventions: reserved
bytes that must be zero, a kind byte with reserved ranges, and small indices in
place of full identifiers inside one structure.

## Evidence

The measured minima of today's rope come from scratch programs outside any
repository. They cannot be reproduced from this repository. The author kept a copy of the
drivers, variants and traces outside it; slice 1 reproduces what matters here.

| Evidence | What it is |
| --- | --- |
| Per-term breakdown of the unchanged program | a traced build of the compiler at `e306ecc9` on a copy of the rope |
| The encoding variants and the typed-row variant | scratch copies of the rope's ten modules, each compiled at an exact minimum with `2b09e4ab` |
| The rule-by-rule diagnosis and the estimates | arithmetic over the trace of the typed-row, small-bounds variant |
| The briefs on the compiler, Echo and Wesley | read-only reviews at the commits named at the top of this note |
| The model result | [`ambyte-cost-model`](./ambyte-cost-model/README.md) in this repository; `python3 report.py` prints every number |

The compiler brief read `docs/SPEC_edict-language-v1.md`, the cost-schedule
shelf and `crates/amblicit-syntax`. The Echo brief read `crates/warp-core` and
`crates/echo-wesley-gen` on the branch.

## Limits of this note

- **Nothing is implemented in the compiler or the runtime.** Every code block
  is illustrative. The model is Python that follows this note's rules; it is
  evidence about the design, not an implementation of it.
- **The model's bound depends on assumptions about Echo** that were not
  checked against its code: the closure's deduplication, its row order and
  the exact bytes of its hashes.
- **One of the model's findings is about Echo today.** Echo's closure cost
  template charges the selector once per recorded edge, while the selector
  appears to run once per edge scanned. If so, the current static bound can be
  below the runtime charge. This was read, not tested, and needs checking in
  Echo.
- **The estimates are estimates.** The "all rules" figure, the phase-budget
  figure and the wide-node figure were computed by hand from one trace, and
  the single-rule figures do not reconcile with the combined one.
- **No cost in the cost table has been compared with a runtime.** The table
  states what the runtime must be built to charge.
- **The scratch variants were checked for compiling and costing only.** None
  was run against Jedit's oracle rows, and their node identifiers differ from
  the committed ones.
- **Wesley was read in part.** Its schema-delta rules, its TypeScript emitter
  and its open pull requests were not read.
- **The review of this note checked 20 of its code citations** and confirmed
  17. One statement was wrong, two were incomplete and one line reference was
  off by a few lines; all four were corrected. The specification's operator table lists
  no conversion for `U8`, and the rope's 256-way `widen` function exists to
  supply one. It could not check the measured minima,
  the Wesley claims or the lowerer and verifier file list.
- **Echo was read on an unmerged branch.** Echo pull request 1029 is a draft;
  `main` lacks the shared executor and the cost templates.
- **The runtime's real work per operation was not measured.** The claim that
  one step is a fair charge for a fixed-width operation rests on reading the
  interpreter, not on timing it.
- **Trademark and domain checks for the name are not done.** The
  [name decision](./ambyte-name.md) lists what was checked.
- **This note does not specify grammar.** Syntax in the examples shows intent.
  The [reference draft](./ambyte-language-reference.md) states the grammar,
  the layout algorithm and the rules precisely; the specification change in
  slice 2 fixes them.

## Relationships

| Relationship | Targets |
| --- | --- |
| `refines` | none |
| `supersedes` | none |
| `depends_on` | [Language specification](../SPEC_edict-language-v1.md), [Core cost schedules](../topics/core-cost-schedules/README.md), [DOCS-REQ-007](../topics/documentation/README.md#durable-decision-discipline) |
| `related` | [Ambyte language reference draft](./ambyte-language-reference.md), [Ambyte name decision](./ambyte-name.md), [Schema as source of truth codegen](./schema-as-sot-codegen.md), [v2 obligation-closure design note](./v2-obligation-closure.md) |
