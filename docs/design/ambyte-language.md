# Ambyte Language Design

Status: proposed design, awaiting the owner's approval. Nothing in this note is
implemented. The current executable contract remains the
[language specification](../SPEC_edict-language-v1.md) and the
[topic shelves](../topics/README.md). This note is agent-written and has not had
a human editorial pass.

Dated 2026-11-25. It describes Amblicit `main` at `2b09e4ab`, Echo branch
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
   copying and cannot be stored ([Views](#views)).
3. **A third cost schedule** in which fixed-width operations cost one step,
   views cost nothing by size, appends cost one element, and a fold can declare
   a budget per phase ([Cost schedule](#cost-schedule)).
4. **Typed atoms:** a lawpack binds an atom type to a struct, and the runtime
   checks the bytes when they are written
   ([Typed atoms, nodes and edges](#typed-atoms-nodes-and-edges)).

It also lists [fourteen open decisions](#open-decisions) with a recommendation
for each, and a [delivery plan](#delivery-plan) whose first slice is a cost
prototype that can refute the design cheaply.

> **Important.** The measurements in this note do not show that the rope
> operation fits under Echo's ceilings with this design. They show which rules
> cause the cost, and they give estimates for the new rules. The first delivery
> slice exists to replace those estimates with compiled numbers before any
> runtime work starts.

## Why the language has to change

Jedit's rope `ReplaceRange` cannot be admitted. Echo refuses an effect frame
above 1,048,576 steps, 67,108,864 read bytes or 16,777,216 write bytes; those
are literals in `crates/warp-core/src/edict_effects/frame.rs:128-130` on the
Echo branch. The compiler's static minimum for the operation is far above the
step ceiling.

### Measured costs

Each row is an exact minimum: the compiler accepts the budget and refuses one
step below and one byte below. The compiler is Amblicit `2b09e4ab` with Echo's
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
  charges two steps for a byte read
  (`edict_pure/shared_reads/expression.rs:281-330`). The static bound must
  assume the declared maximum; the runtime sees the real length.
- **There is no way to turn bytes into a number.** The prelude has no bitwise
  operators and no `U8` arithmetic (specification, "no bitwise operators in
  v1"). The rope carries a generated 1,033-line module, `Octets.edict`, whose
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

So the language rules are necessary and not sufficient. The rope also needs a
shallower tree. Whether the result fits is a question the cost prototype
answers ([Delivery plan](#delivery-plan), slice 1).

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
| D9 | The language and the compiler are both named Ambyte. Source files end in `.ambyte`. The project's GitHub organisation is `ambyte-lang`. |
| D10 | The compiler is not rewritten. Ambyte grows from the existing code and history. |

The [Ambyte name decision](./ambyte-name.md) owns D9.

## Principles

Every later section follows from these.

1. **The static bound equals the runtime charge.** The compiler, the target's
   lowerer, the target's verifier and the runtime compute the same charge for
   the same program. Each term is identified; no constant is tuned to make a
   number fit. This is the rule the effect-cost work already follows.
2. **A program pays for what it builds.** Looking at bytes that already exist
   costs one step whatever their size. Bytes are charged when a new value is
   built.
3. **One encoding per value.** Two equal values of a layout type have identical
   bytes. Content addressing depends on it.
4. **Everything is bounded and nothing is freed.** Every type has a size known
   at compile time. Every value built during an operation lives until the
   operation ends, so a view can never dangle.
5. **Checks happen once.** A region of bytes is validated when it enters the
   typed world, and reads inside it are unchecked.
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

### Arrays

`Array<T, N>` is exactly `N` values of the layout type `T`, back to back. Its
size is `N * sizeof(T)`. `Bytes<exact=N>` is `Array<U8, N>` and the two are
interchangeable.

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

`Count<N>` is `Bits<k>` for the smallest `k` that holds `0` to `N`.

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
  lineBreaks: U64,
  text: tail Bytes<max=4096>,
}
```

A tail takes whatever bytes follow the fixed fields. Its length is the atom's
length minus the fixed part, so no length is stored and no padding exists. A
`Leaf` holding ten bytes of text is an 18-byte atom.

A struct with a tail has no `sizeof`. It has a fixed size and a maximum size,
both known. It cannot be an array element, a union payload or a field of
another struct.

### Validity

A layout type is **plain** when every bit pattern of its size is a valid value.
Scalars, arrays of plain types and structs of plain fields are plain. `Branch`
is plain.

A layout type is **checked** when some patterns are invalid. The checks are
fixed by the type and nothing else:

| Type | Check | Cost |
| --- | --- | --- |
| Layout enumeration | the value is listed | 1 step |
| Tagged union | the tag is listed; the bits after the payload are zero; the payload is valid | 1 step, plus one step per 64 unused bits, plus the payload |
| `Buffer<N>`, `Vector<T, N>` | `end <= N`; the bits past `end` are zero | 1 step, plus one step per 64 bits of capacity |
| Whole-byte padding | the pad bits are zero | 1 step |
| Struct with a tail | the atom is at least the fixed size and at most the maximum | 1 step |

A struct is checked if any field is. Its check is the sum of its fields'
checks. The cost of validating a type is therefore a compile-time constant.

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

### Why a view is always valid

- **Values are immutable.** Nothing a view refers to can change.
- **Nothing is freed during an operation.** Atoms read from the graph, the
  operation's input, constants and every value the program builds live until
  the operation ends. The bytes budget bounds how much that can be.
- **There is no null.** An empty span has offset equal to end and is a valid
  value. Absence is `Option`, as it is today.

So a view needs no lifetime rule inside an operation. It can be bound, passed
to a function, returned from one and held in a fold's state.

One rule keeps this true: **a view cannot leave the operation.** It cannot be
written to the graph, returned as the operation's output or placed in an
obstruction payload. A program that wants to store what a view covers copies
it into a value, and pays for the bytes.

### Reading through a view

| Expression | Result | Check |
| --- | --- | --- |
| `v.field`, scalar field | the scalar's value | none; the offset is a constant |
| `v.field`, struct, array or tail field | a view of the field | none |
| `a[i]`, constant `i` | element `i` | the compiler checks `i < N` |
| `a.get(i)`, runtime `i` | `Option` of element `i` | one comparison |
| `v.bits(offset, width)`, constants | `Bits<width>` | the compiler checks the range |
| `s.range(start, end)`, runtime bounds | `Option<Span>` | one comparison |
| `s.as<T>()` | `Option<View<T>>` | the length, then the checks of `T` |
| `copy(v)` | a new value of type `T` | none |

Out of bounds therefore has three forms, and none of them is a trap:

1. **Constant offsets into a container of known size** are checked by the
   compiler. A bad read does not build.
2. **Runtime offsets** return an `Option`. The program must say what happens
   when it is empty, exactly as it does for a failed effect today.
3. **A checked cast** validates a region once and gives a typed view. Every
   read inside it is of the first form.

A read never clamps, wraps or returns zero in place of an error. The existing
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
let (next, index) = arena.push(node);
```

- `push` costs one step and `bytesof(T)` bytes.
- `arena.get(i)` returns an `Option<View<T>>`.
- Elements already pushed never change, so views of them stay valid.
- **The old arena cannot be used after a push.** The compiler rejects a second
  use of `arena` once `next` exists. That single-use rule is what lets the
  runtime append in place, and it is the only place the language tracks
  ownership.

An arena is a value of the operation. It can sit in a fold's state. It cannot
be stored as an atom; a program copies it to a `Vector` to store it.

The single-use rule is new to the type checker
([open decision 4](#open-decisions)).

## Folds with phase budgets

Today `fold(initial, step, N)` charges all `N` rounds, each at the cost of the
step's most expensive path. A step that is a state machine pays its worst phase
every round.

A phased fold names the phases and bounds each one.

```text
fold(start, total = 88) on state.phase {
  Descend max 15 => descendStep,
  Pop     max 15 => popStep,
  Base    max 15 => baseStep,
  Up      max 28 => upStep,
  Down    max 15 => downStep,
  Done           => stop,
}
```

- `state.phase` is a layout enumeration field of the state.
- Each round runs the step of the current phase.
- The runtime counts rounds per phase. A phase that exceeds its budget fails
  the fold with a declared obstruction; it is not undefined.
- `stop` ends the fold. Rounds after it are not run and not charged.

The static cost is the sum over phases of the phase's budget times its step's
cost, and at most `total` rounds. It is sound because the runtime enforces each
budget.

The plain `fold` keeps its meaning.

## Typed atoms, nodes and edges

### What changes in the runtime's model

Echo's store documents atom bytes as opaque: they "must not be treated as
hidden skeleton structure" (`attachment.rs:184`). An atom type is an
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
digest of its layout descriptor. Changing the layout therefore produces a new
identifier, and bytes written under the old layout are never read under the new
one.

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

### Check on write, trust on read

- **On write,** admission validates a typed atom: its length, the checks of its
  type and its zero padding. A value that fails is refused before it is
  stored. Content nodes are immutable and every write passes this check, so
  every stored atom of a typed atom type is valid.
- **On read,** the runtime checks only that the atom's length fits the type,
  which is one comparison. A mismatch is the existing `storageMalformed`
  failure.

A program therefore pays for a type's checks when it writes the value, and one
step when it reads it. This depends on no other writer being able to store an
atom of that type unchecked ([open decision 9](#open-decisions)).

### Content addressing

A node's identifier is already a hash over the atom type identifier and the raw
atom bytes (`content_address_v1.rs:14-26`). Packed bytes hash unchanged. One
encoding per value makes the hash well defined, and the layout digest inside
the atom type identifier ties the hash to the layout.

The identity intrinsics take a view of the atom. Their copy charge is the
view's size, so hashing a 17-byte branch is charged for 17 bytes.

### Reading atoms

An atom read returns a view of the stored bytes. Nothing is copied into the
program's memory.

The closure read returns rows that carry a view and a small kind index.

```text
struct NodeRow {
  nodeId: Array<U8, 32>,
  kind:   U8,
  atom:   Span<max=4352>,
}
```

`kind` is the atom type's position in the read's list of expected atom types.
The program selects the layout with it.

```text
match row.kind {
  0 => row.atom.as<Branch>(),
  1 => row.atom.as<Leaf>(),
}
```

A branch row costs what a branch costs. No row is sized at the largest atom,
because a view has no size-dependent cost.

This is the largest change on the runtime side. The closure's row shape is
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
shared-read rule.

| Construct | Steps | Bytes |
| --- | --- | --- |
| Operation on scalars of at most 64 bits: arithmetic, comparison, bitwise, shift, `select`, conversion | 1 | 0 |
| Read a scalar field through a view | 1 | 0 |
| Make or narrow a view; project a struct, array or tail field | 1 | 0 |
| `range` or `get` with runtime bounds | 1 | 0 |
| `as<T>()` | the checks of `T` | 0 |
| Compare two views or byte strings | 1 per 64 bits of the shorter static bound | 0 |
| Build a struct or array value | 1 per field or element | `bytesof` the value |
| `copy(v)` | 1 per 64 bits | `bytesof` the value |
| `Arena.push` | 1 | `bytesof(T)` |
| Hold a view in a struct, a fold state or a record | 0 | 24 |
| Identity intrinsic on a view | the intrinsic's base, plus 1 per 64 bits of the view's static bound | the intrinsic's result |
| Phased fold | sum over phases of budget times step cost, plus 1 per round | sum over phases of budget times step bytes |
| Atom read | the template's base | 0 |
| Atom write | the checks of the type, plus the template's base | `bytesof` the value |

Three points about the table:

- **The step unit changes meaning for scalars.** Today a `U64` is a 64-byte
  cell and comparing two costs 65 steps, in the compiler and in Echo's meter.
  Charging one step is a change to both, made together.
- **Branches keep the per-dimension maximum.** It is sound, and with views and
  `select` the arms are small. The compiler does not gain range analysis in
  this design ([open decision 6](#open-decisions)).
- **The constants are proposals.** Each is a count of a named thing: fields,
  64-bit words, bytes built. The cost prototype fixes them against what the
  runtime does, and the principle that the static bound equals the runtime
  charge decides any disagreement.

## Where types are declared

The owner proposed declaring types in GraphQL SDL and generating Ambyte from
them through Wesley. An earlier note in this repository,
[Schema as source of truth codegen](./schema-as-sot-codegen.md), deferred a
schema generator and said that a future one should have "an Edict-owned schema
or canonical value model, not GraphQL semantics" as its source of truth.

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
- **Frozen coordinates.** `echo.dpo@1`, the `/v1` and `/v2` catalogs and every
  `edict.*/vN` identifier keep their bytes.
- **Effect boundary values.** Operation input, output and obstruction payloads
  stay CBOR-shaped in this design. A layout value crossing the boundary is
  carried as its bytes ([open decision 12](#open-decisions)).

## The rope under this design

This section is a worked example, not a measured result.

```text
struct Branch {
  count:     Count<16>,
  height:    Bits<3>,
  cumLength: Array<U64, 16>,
  cumBreaks: Array<U32, 16>,
}

struct Leaf {
  lineBreaks: U32,
  text: tail Bytes<max=4096>,
}
```

- **Branches are 16-way and store cumulative lengths.** A tree of height four
  holds 65,536 leaves. An edit descends four levels and rebuilds one path.
- **A branch read is a view.** Finding the child that holds a byte offset is a
  scan of 16 integers at one step each.
- **A leaf is as long as its text.** Reading its line-break count is one step.
- **The closure selector reads the parent's cumulative lengths** and never
  decodes a child.
- **New nodes go into two arenas,** one for branches and one for leaves. Each
  later loop runs over one arena, so no loop mixes layouts.
- **No codec.** `Codec.edict` and `Octets.edict` are not needed.

Child links stay as graph edges, as they are today. A 16-way node has 16 edges,
so each new branch needs up to 16 edge writes and its identity hash covers 16
edge entries. That is a real cost of the wide layout, and the prototype has to
measure it.

Whether the two flat-cut folds become one splice pass, as the estimate assumes,
is rope design work in Jedit. It is outside this note.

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

Capability and schedule identifiers are new and use the `ambyte.` prefix.
Existing `edict.` identifiers keep their names and bytes.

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

| # | Slice | Repository | Outcome and check |
| --- | --- | --- | --- |
| 1 | Cost prototype | Ambyte, on a branch | The compiler's meter accepts scratch forms of the proposed rules. A scratch rope with 16-way struct nodes is costed at an exact minimum. **Check:** the minimum is reported against all three ceilings. This slice can refute the design. |
| 2 | Layout types and descriptors | Ambyte | `struct`, `Bits<N>`, `Array`, enumerations, bound parameters, `sizeof`; the binary descriptor and its digest. **Check:** golden layouts, including bit offsets that cross bytes. Needs slice 1's result. |
| 3 | Bit operations | Ambyte, then Echo | The operations table in the compiler and in Echo's evaluators and meter. **Check:** the judgment tests agree at exact minima. |
| 4 | Views and checked casts | Ambyte, then Echo | `View`, `Span`, `as`, `range`; the rule that a view cannot leave the operation. **Check:** out-of-bounds programs fail to build or return `Option`; judgment tests. Needs 2. |
| 5 | The third cost schedule | Ambyte and Echo together | The cost table, as a capability. **Check:** a corpus admitted at exactly the compiler minimum and refused one below, as the effect programs are today. Needs 3 and 4. |
| 6 | Arenas | Ambyte, then Echo | `Arena` and the single-use rule. **Check:** a second use fails to build; append cost is one element. Needs 5. |
| 7 | Phased folds | Ambyte, then Echo | Per-phase budgets and `stop`. **Check:** exceeding a budget yields the declared obstruction. Needs 5. |
| 8 | Unions and tails | Ambyte | Tagged unions and the tail field. **Check:** canonical-form rejections for non-zero unused bits. Needs 2. |
| 9 | Typed atoms | Echo, then Ambyte's lawpack format | The atom-to-layout table, check on write, view on read, the closure row. **Check:** a malformed atom is refused on write; the closure cost is charged per row kind. Needs 4, 5 and 8. |
| 10 | The rope | Jedit | The rope rewritten on the new types. **Check:** the oracle rows of Jedit pull request 410, and admission under the ceilings. Needs 6, 7 and 9. |
| 11 | SDL front end | Wesley and Ambyte | Layout directives and a generator. **Check:** generated declarations and host bindings match the descriptor digest. Needs 2. |
| 12 | The rename | all | The staged rename in the [name decision](./ambyte-name.md). Independent of the slices above. |

Slice 1 comes first because it is small and decisive. If the prototype's
minimum is still far above the ceilings, the design changes before any runtime
work is spent on it.

## Open decisions

Each needs the owner's answer. The recommendation is the note's default if the
design is approved without comment on that item.

1. **Do the ceilings stand?** Echo's limits are 1,048,576 steps, 64 MiB of
   read bytes and 16 MiB of write bytes. *Recommendation:* decide after slice
   1 reports. The measured byte minima in this note are single totals; which
   limit each part counts against has not been separated.
2. **Is slice 1 the gate?** *Recommendation:* yes. Approve the design as a
   direction, and approve implementation of slices 2 onward only after slice 1
   shows a compiled minimum.
3. **Bit and byte order.** *Recommendation:* most significant bit first and
   big-endian, as this note specifies. It matches how integers are written and
   how network formats are defined.
4. **The single-use rule for arenas.** It is the first ownership rule in the
   language. The alternative is a runtime uniqueness check, which cannot give
   a static bound. *Recommendation:* adopt the rule, limited to `Arena`.
5. **Phased folds or more analysis.** The alternative to declared budgets is
   for the compiler to infer how many rounds each phase can run.
   *Recommendation:* declared budgets. They are enforced, and so sound without
   an analysis.
6. **Branch costing.** Should the compiler track value ranges so that a
   branch on a known tag is charged only its reachable arm?
   *Recommendation:* not now. Separate arenas and one loop per layout remove
   the cases the measurements found.
7. **Defaults and hashing.** Is a default part of a layout's identity?
   *Recommendation:* no. A default is a convenience of the struct literal, so
   changing one never changes stored bytes or identifiers.
8. **User invariants on layout types.** *Recommendation:* none in this
   design. The checks are fixed by the type, which keeps validation cost a
   compile-time constant.
9. **Trust on read.** It requires that every write of a typed atom is
   validated. *Recommendation:* adopt it, and have Echo refuse a typed atom
   type on any write path that does not validate.
10. **Edge payloads.** *Recommendation:* none. Keep relationship data in the
    parent's atom.
11. **SDL.** *Recommendation:* the descriptor is the source of truth; Ambyte
    declarations come first and the Wesley front end follows as slice 11.
12. **Layout values at the effect boundary.** *Recommendation:* carry them as
    bytes for now, and revisit when a host needs typed input.
13. **`Bool` as one bit.** It makes `Bool` plain, and a struct of flags
    compact. The alternative is one byte with only `0` and `1` valid.
    *Recommendation:* one bit.
14. **The file extension of v1 sources.** Amblicit `main` uses `.amblicit`;
    Jedit's rope still uses `.edict` from an older pin.
    *Recommendation:* `.ambyte` for all source once the rename's third stage
    lands, with no dual-extension period.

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
cannot be stored avoid the problem. Machine-dependent bit fields, as in C, are
not portable; the layout here is defined on a bit string.

The owner's TurtlGraph specification contributed three conventions: reserved
bytes that must be zero, a kind byte with reserved ranges, and small indices in
place of full identifiers inside one structure.

## Evidence

Measured numbers come from scratch programs outside any repository. They were
in the session scratch directory when this note was written and may not
persist; slice 1 reproduces what matters in the repository.

| Evidence | What it is |
| --- | --- |
| Per-term breakdown of the unchanged program | a traced build of the compiler at `e306ecc9` on a copy of the rope |
| The encoding variants and the typed-row variant | scratch copies of the rope's ten modules, each compiled at an exact minimum with `2b09e4ab` |
| The rule-by-rule diagnosis and the estimates | arithmetic over the trace of the typed-row, small-bounds variant |
| The briefs on the compiler, Echo and Wesley | read-only reviews at the commits named at the top of this note |

The compiler brief read `docs/SPEC_edict-language-v1.md`, the cost-schedule
shelf and `crates/amblicit-syntax`. The Echo brief read `crates/warp-core` and
`crates/echo-wesley-gen` on the branch.

## Limits of this note

- **Nothing is implemented or compiled.** Every code block is illustrative.
- **The estimates are estimates.** The "all rules" figure, the phase-budget
  figure and the wide-node figure were computed by hand from one trace.
- **The scratch variants were checked for compiling and costing only.** None
  was run against Jedit's oracle rows, and their node identifiers differ from
  the committed ones.
- **Wesley was read in part.** Its schema-delta rules, its TypeScript emitter
  and its open pull requests were not read.
- **Echo was read on an unmerged branch.** Echo pull request 1029 is a draft;
  `main` lacks the shared executor and the cost templates.
- **The runtime's real work per operation was not measured.** The claim that
  one step is a fair charge for a fixed-width operation rests on reading the
  interpreter, not on timing it.
- **Trademark and domain checks for the name are not done.** The
  [name decision](./ambyte-name.md) lists what was checked.
- **This note does not specify grammar.** Syntax in the examples shows intent.
  The specification change in slice 2 fixes it.

## Relationships

| Relationship | Targets |
| --- | --- |
| `refines` | none |
| `supersedes` | none |
| `depends_on` | [Language specification](../SPEC_edict-language-v1.md), [Core cost schedules](../topics/core-cost-schedules/README.md), [DOCS-REQ-007](../topics/documentation/README.md#durable-decision-discipline) |
| `related` | [Ambyte name decision](./ambyte-name.md), [Schema as source of truth codegen](./schema-as-sot-codegen.md), [v2 obligation-closure design note](./v2-obligation-closure.md) |
