# Ambyte Language Reference Draft

Status: draft reference for a proposed design. Nothing here is implemented, and
no compiler accepts this syntax. The current executable contract remains the
[language specification](../SPEC_edict-language-v1.md). This draft is
agent-written and has not had a human editorial pass.

Dated 2026-11-25, against Ambyte's `main` at `2b09e4ab`.

## Purpose and scope

The [Ambyte language design](./ambyte-language.md) explains what Ambyte adds
and why. This draft states the same additions precisely enough to implement
and test: grammar, typing rules, the layout algorithm, evaluation, cost rules
and the layout descriptor.

It covers only the additions. Everything else in the language keeps its
specified meaning. Where this draft and the design note disagree, the design
note's intent wins and this draft is wrong.

The words MUST, MUST NOT and MAY state requirements on a conforming compiler or
runtime.

The design note writes several operations as methods and operators, such as
`s.as<T>()` and `a & b`. This draft uses prelude functions, such as
`viewAs<T>(s)` and `bitAnd(a, b)`, for two reasons: the implemented prelude is
function-based, and new operator tokens do not fit the specification's
grammar without changing it. A `>>` token, for example, would break nested
type arguments such as `View<Array<U8, 4>>`. The spelling is not settled; the
meaning is.

## Lexical additions

```ebnf
int-suffix    = "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" ;
```

No new operator tokens and no new reserved words are added.

`struct`, `union`, `tail`, `on` and `stop` are contextual keywords, in the way
`failure`, `fails`, `fail` and `expect` already are. Each is a keyword only in
the position the grammar below names, and an ordinary identifier elsewhere.

## Grammar

The rules below add to the specification's grammar. A rule written `=/` adds
alternatives to an existing rule. `bound-ref`, `type-ref`, `type-args`,
`qual-ident`, `upper-ident`, `ident`, `int-lit`, `expr`, `postfix` and
`primary` are the specification's.

```ebnf
declaration     =/ struct-decl | layout-enum-decl | union-decl ;

struct-decl     = "struct" , upper-ident , bound-params? ,
                  "{" , struct-field* , "}" ;
bound-params    = "<" , ident , { "," , ident } , ">" ;
struct-field    = ident , ":" , ( layout-ref | tail-ref ) ,
                  field-default? , ","? ;
field-default   = "=" , expr ;
tail-ref        = "tail" , "Array" , "<" , "U8" , "," ,
                  "max" , "=" , bound-ref , ">" ;

layout-enum-decl = "enum" , upper-ident , ":" , bits-ref ,
                   "{" , layout-enum-case , { "," , layout-enum-case } ,
                   ","? , "}" ;
layout-enum-case = upper-ident , "=" , int-lit ;

union-decl      = "union" , upper-ident , ":" , bits-ref ,
                  "{" , union-case , { "," , union-case } , ","? , "}" ;
union-case      = upper-ident , ( "(" , layout-ref , ")" )? , "=" , int-lit ;

layout-ref      = scalar-layout | bits-ref | count-ref | array-ref
                | buffer-ref | vector-ref | qual-ident , bound-args? ;
scalar-layout   = "Bool" | "U8" | "U16" | "U32" | "U64"
                | "I8" | "I16" | "I32" | "I64" ;
bits-ref        = "Bits" , "<" , bound-ref , ">" ;
count-ref       = "Count" , "<" , bound-ref , ">" ;
array-ref       = "Array" , "<" , layout-ref , "," , bound-ref , ">" ;
buffer-ref      = "Buffer" , "<" , bound-ref , ">" ;
vector-ref      = "Vector" , "<" , layout-ref , "," , bound-ref , ">" ;
bound-args      = "<" , bound-ref , { "," , bound-ref } , ">" ;

type-ref        =/ layout-ref | view-ref | span-ref | arena-ref ;
view-ref        = "View" , "<" , layout-ref , ">" ;
span-ref        = "Span" , "<" , "max" , "=" , bound-ref , ">" ;
arena-ref       = "Arena" , "<" , layout-ref , "," , bound-ref , ">" ;

type-args       = "<" , type-arg , { "," , type-arg } , ">" ;
type-arg        = type-ref | bound-ref ;

postfix         = primary , { field-access | call-suffix | type-call-suffix
                            | index-suffix } , phase-suffix? ;
index-suffix    = "[" , bound-ref , "]" ;
phase-suffix    = "on" , ident , "fails" , qual-ident ,
                  "{" , phase-arm+ , "}" ;
phase-arm       = upper-ident , "max" , int-lit , "=>" , qual-ident , ","?
                | upper-ident , "=>" , "stop" , ","? ;
```

Notes on the grammar:

- **Declarations.** `struct` and `union` are keywords only at the start of a
  `declaration`, when an `upper-ident` follows.
- **Layout enumerations.** `enum Name :` begins a layout enumeration. `enum
  Name {` remains the specification's enumeration.
- **Struct values have no literal syntax of their own.** A record literal in a
  position whose expected type is a struct builds that struct, as a record
  literal under a type annotation does today. A list literal in a position
  whose expected type is an `Array` builds that array. A union value is
  written with the specification's `variant-lit`, and a layout enumeration
  case with the specification's enumeration case syntax. This adds no
  ambiguity with `if` and `match` blocks.
- **Defaults.** A `field-default` is an `expr` that the compiler MUST be able
  to evaluate at compile time.
- **Type arguments.** `type-args` gains bound arguments, so that
  `arenaNew<Branch, 13>()` parses with the existing `type-call-suffix`.
- **Indexing.** `index-suffix` takes a compile-time bound only. Indexing with
  a runtime value uses `get`.
- **Phased folds.** A phased fold is a call to `fold` with two arguments, the
  initial state and the total, followed by a `phase-suffix`. `on` is a keyword
  only immediately after such a call, and `stop` only as a phase arm's target.
  A compiler MUST reject a `phase-suffix` after any other expression.
- **Tails.** `tail` is a keyword only at the start of a struct field's type.

## Layout

### Sizes

`sizeof(T)` is a compile-time integer, in bits.

| `T` | `sizeof(T)` |
| --- | --- |
| `Bool` | 1 |
| `U8`, `I8` | 8 |
| `U16`, `I16` | 16 |
| `U32`, `I32` | 32 |
| `U64`, `I64` | 64 |
| `Bits<N>` | `N`, with `1 <= N <= 64` |
| `Count<N>` | the least `k` with `2^k > N`, with `1 <= N < 2^64` |
| `Array<T, N>` | `N * sizeof(T)`, with `N >= 1` |
| `struct` without a tail | the sum of its fields' sizes |
| layout `enum E: Bits<N>` | `N` |
| `union U: Bits<N>` | `N` plus the largest payload size; a case without a payload has payload size 0 |
| `Buffer<N>` | `8 * N + sizeof(Count<N>)` |
| `Vector<T, N>` | `N * sizeof(T) + sizeof(Count<N>)` |

`bytesof(T)` is `sizeof(T)` divided by 8 and rounded up.

A compiler MUST reject a layout type whose size exceeds `2^32 - 1` bits, a
struct with no fields, a struct that contains itself directly or through
other layout types, a tail that is not a struct's last field, and a struct
with a tail used as a field, an array element or a union payload.

A struct with a tail has no `sizeof`. Its **fixed size** is the sum of the
fields before the tail and MUST be a multiple of 8. Its **maximum size** in
bytes is the fixed size divided by 8, plus the tail's bound.

### Offsets

The offset of a struct's first field is 0. The offset of each later field is
the previous field's offset plus the previous field's size. Element `i` of an
array is at offset `i * sizeof(T)`. A union's tag is at offset 0 and every
payload is at offset `sizeof(tag)`.

`Buffer<N>` is `struct { bytes: Array<U8, N>, end: Count<N> }`.
`Vector<T, N>` is `struct { items: Array<T, N>, end: Count<N> }`.

### Bit string

A layout value of size `S` is a string of `S` bits, numbered from 0.

- An unsigned scalar of `N` bits with value `v` occupies `N` consecutive bits
  holding the `N`-bit binary representation of `v`, most significant bit
  first.
- A signed scalar holds its two's complement representation the same way.
- `Bool` holds `1` for `true` and `0` for `false`.
- A layout enumeration holds its case's value as an unsigned scalar.
- A union holds its tag, then the present case's payload, then zero bits up to
  the union's size.

### Bytes

The bytes of a layout value are its bit string followed by zero bits up to a
multiple of 8, taken eight at a time. Bit `8k` of the string is the most
significant bit of byte `k`.

The bytes of a struct with a tail are the bytes of its fixed part followed by
the tail's bytes.

A runtime MUST produce these bytes on every platform.

### Validity

A bit string is a valid value of `T` when:

| `T` | Condition |
| --- | --- |
| scalar, `Bits<N>` | always |
| `Count<N>` | its value is at most `N`. A `Count` does not constrain any other field; only `Buffer` and `Vector` tie a count to unused elements |
| layout enumeration | its value is one of the declared case values |
| `Array<T, N>` | every element is valid |
| struct | every field is valid |
| union | the tag is a declared case value, the payload is valid, and every bit after the payload is zero |
| `Buffer<N>` | `end` is valid and every byte of `bytes` at index `end` or above is zero |
| `Vector<T, N>` | `end` is valid, every element below `end` is valid, and every bit of `items` at element index `end` or above is zero. Elements at or above `end` are checked for zero only, never as values of `T` |

A byte string is a valid encoding of `T` when its length is `bytesof(T)`, its
bit string is valid, and its padding bits are zero. For a struct with a tail,
the length MUST be at least the fixed size and at most the maximum size, and
the fixed part MUST be valid.

Two valid encodings of `T` that denote the same value are identical. A
compiler MUST reject a declaration for which that would not hold: duplicate
case values in an enumeration or union, and a case value that does not fit the
tag.

### Check cost

`checks(T)` is a compile-time integer, in steps.

| `T` | `checks(T)` |
| --- | --- |
| scalar, `Bits<N>` | 0 |
| `Count<N>` where `N + 1` is a power of two | 0 |
| `Count<N>` otherwise | 1 |
| layout enumeration with `2^N` cases | 0 |
| layout enumeration otherwise | 1 |
| `Array<T, N>` | `N * checks(T)` |
| struct | the sum of its fields' checks |
| union | 1, plus one per 64 bits of the largest unused region, plus the largest payload's checks |
| `Buffer<N>` | `checks(Count<N>)`, plus one per 64 bits of capacity |
| `Vector<T, N>` | `checks(Count<N>)`, plus `N * checks(T)`, plus one per 64 bits of capacity. This bounds the work for any `end` |

Validating a byte string as `T` costs `1 + checks(T)` steps: one for the length
and the padding, and the rest for the type. A type with `checks(T) = 0` is
**plain**.

## Types and typing rules

### Categories

| Category | Types | New |
| --- | --- | --- |
| Value types | the specification's types | no |
| Layout types | everything `layout-ref` derives | yes |
| View types | `View<T>`, `Span<max=N>` | yes |
| Arena types | `Arena<T, N>` | yes |

Scalar layout types are also value types. `Bool`, `U8`, `U32`, `U64`, `I32`
and `I64` are the specification's types; `U16`, `I8`, `I16` and `Bits<N>` are
added as value types with the same operations.

### Where each category can appear

| Position | Value | Layout | View | Arena |
| --- | --- | --- | --- | --- |
| `let`, parameter, result | yes | yes | yes | yes |
| Record field, variant payload | yes | yes | yes | record field only |
| List element, `Option` payload | yes | yes | yes | no |
| Struct field, array element, union payload | no | yes | no | no |
| Arena element | no | yes | no | no |
| Lawpack constant | yes | yes | no | no |
| Operation input | yes | as bytes | no | no |
| Input of a typed atom effect | yes | as a value or a view | yes | no |
| Input of any other effect | yes | as bytes | no | no |
| Effect output | yes | as a view | yes | no |
| Operation output, obstruction payload, stored atom | yes | as bytes | no | no |

A compiler MUST reject a program that places a type where this table says no.

A linear record, defined under [Linearity](#linearity), follows the Arena
column in every row. It cannot be a list element or an `Option` payload, so no
aliasing path leads to an arena through a container.

A layout value in a value position is held by reference and counts as one cell,
as any shared value does.

### Structs are nominal

Two struct declarations are different types even when their fields are equal.
The same holds for layout enumerations and unions. A struct with bound
parameters is instantiated per distinct argument list; `Name<50>` and
`Name<51>` are different types.

### Bound parameters

A bound parameter is a compile-time integer. It MAY appear wherever a
`bound-ref` is allowed inside the declaration. A use of the struct MUST supply
one `bound-ref` per parameter. A compiler MUST reject a parameter used as a
type.

### Defaults

A `field-default` is a constant expression of the field's type. A struct
literal MAY omit a field that has one; the compiler supplies the default. A
literal MUST supply every other field exactly once. A tail field has no
default; an omitted tail is empty.

### Conversions

| From | To | Form | Kind |
| --- | --- | --- | --- |
| `Bytes<exact=N>` value | `View<Array<U8, N>>` | `viewBytes(b)` | view |
| `Bytes<max=N>` value | `Span<max=N>` | `span(b)` | view |
| `View<T>`, `T` not `Array<U8, N>` | value of `T` | `copy(v)` | build |
| `View<Array<U8, N>>` | `Bytes<exact=N>` | `copy(v)` | build |
| `Span<max=N>` | `Bytes<max=N>` | `bytes(s)` | build |
| value of `T` | `View<T>` | implicit | view |
| scalar | wider scalar of the same signedness | `widen<T>(x)` | scalar |
| scalar | narrower scalar | `narrow<T>(x)`, an `Option` | scalar |

There is no implicit conversion between scalar widths, between signed and
unsigned, or between `Bytes` and `Array<U8, N>`.

### Linearity

A type is **linear** when it is an arena type or a record type with a linear
field.

For every binding `x` of a linear type, on every control path:

1. `x` is **consumed** by passing it as an argument, returning it, placing it
   in a record literal, spreading it into a record literal, using it as the
   receiver of `arenaPush`, or binding it to another name.
2. After `x` is consumed, any use of `x` MUST be rejected.
3. Reading a field of `x` that is not linear, and calling `arenaGet` or
   `arenaLen` on `x` or on a linear field of `x`, do not consume anything.
4. Moving a linear field out of a record `x` consumes that field only. The
   other fields of `x` stay readable. After any field has been moved out, `x`
   as a whole MUST NOT be passed, returned, spread or rebound.
5. In an `if` or a `match`, each arm is checked separately. An arm that does
   not complete, because it returns, fails or ends in a failed `require`, is
   ignored. After the branch, `x` is consumed if any completing arm consumed
   it. The handle then continues only as part of the branch's result, so a
   completing arm that does not consume `x` MUST still yield it there.
6. A linear value MUST NOT be an operand of `select`, MUST NOT appear in more
   than one argument of one call, and MUST NOT be passed to `fold` except as
   the state or a field of it.
7. A consumed value that is not returned is dropped. Dropping is allowed.

A view of an arena element is not linear. It remains valid after the arena is
consumed or dropped.

## Evaluation

Each form below states its result. None can trap.

### Field and element access

| Form | Operand | Result |
| --- | --- | --- |
| `v.f`, `f` a scalar field | struct value or `View<S>` | the field's value |
| `v.f`, `f` a struct, array, union or tail field | struct value or `View<S>` | a view of the field; a `Span` for a tail |
| `a[c]`, `c` constant | array value or view | element `c`; the compiler MUST reject `c >= N` |
| `get(a, i)` | array value or view, `i: U64` | `some` of element `i`, or `none` when `i >= N` |
| `get(v, i)` | `Vector<T, N>` value or view | `some` of element `i`, or `none` when `i >= v.end` |
| `match u { Case(p) => … }` | union value or view | the arm for the present case, with `p` a view of the payload |

An element or field that is a scalar is returned as its value. Any other is
returned as a view.

### Spans

A span covers whole bytes: it starts and ends on a byte boundary, so
`bitLen(s)` is always `8 * len(s)`. No operation makes a span that starts or
ends inside a byte, so every byte operation below is defined on every span.
Reads of fewer than eight bits go through `loadBits` and `bits`.

| Form | Result |
| --- | --- |
| `len(s)` | the span's length in bytes, a `U64` |
| `bitLen(s)` | the span's length in bits, `8 * len(s)` |
| `range(s, start, end)`, bit offsets | `some` span of bits `start` to `end - 1`, which is bytes `start / 8` to `end / 8 - 1`, or `none` unless `start` and `end` are both multiples of 8 and `start <= end <= bitLen(s)`; the result keeps the static bound of `s` |
| `take(s, start, width)`, `width` a constant byte count | `some` `Span<max=width>` of bytes `start` to `start + width - 1`, or `none` unless they are inside `s` |
| `wordAt(s, i)` | the `U64` formed by bytes `8 * i` to `8 * i + 7` of `s`, with zero for any byte past its end |
| `countByte(s, b)` | the number of bytes of `s` equal to `b`, a `U64` |
| `findByte(s, b)` | `some` byte offset of the first byte equal to `b`, or `none` |
| `byteRange(s, start, end)` | `range(s, 8 * start, 8 * end)`, with `none` on overflow |
| `bits(v, offset, width)`, constants | the `Bits<width>` at that offset of a layout value or view; the compiler MUST reject a range outside `sizeof` |
| `loadBits(s, offset, width)`, `width` constant | `some` `Bits<width>`, or `none` unless `offset + width <= bitLen(s)` |
| `viewAs<T>(s)` | `some` `View<T>` when the span's bytes are a valid encoding of `T`, otherwise `none` |
| `content(b)` | for a `Buffer<N>` value or view, the span of its first `end` bytes |

### Building

| Form | Result |
| --- | --- |
| struct literal | `some` value of the struct; a tail takes one `Bytes` or `Span` operand, or a list of them laid end to end. A literal with a tail is an `Option`, `none` when the operands total more than the tail's bound; a literal without a tail is the value itself |
| `[e, …]` in a position typed `Array<T, N>` | an array of exactly `N` elements; the compiler MUST reject another count |
| `E.Case` for a layout enumeration | the case |
| `U::Case(p)` for a union | the union value |
| `buffer<N>(s)` | `some` `Buffer<N>` holding the span's bytes, or `none` when it is longer than `N` |
| `copy(v)` | a value equal to what the view covers |

Every built value is a valid value of its type. A `Buffer` or `Vector` literal
is zero-filled past its `end`. A tail's bytes are not validated beyond their
length.

### Scalar operations

For operands of one scalar type `T` of `N` bits:

| Form | Result |
| --- | --- |
| `bitAnd(a, b)`, `bitOr(a, b)`, `bitXor(a, b)`, `bitNot(a)` | bitwise, on `N` bits |
| `shl(a, n)`, `shr(a, n)`, `n: U64` | the shift when `n < N`: logical for unsigned types, arithmetic right shift for signed. Otherwise zero, for signed operands too; a constant `n >= N` does not build |
| `wrappingAdd`, `wrappingSub`, `wrappingMul` | the result modulo `2^N` |
| `select(c, a, b)` | `a` when `c`, else `b`; both operands are evaluated first |
| `popcount`, `leadingZeros`, `trailingZeros` | a `U64` |
| `widen<U>(a)`, `narrow<U>(a)` | as the conversions table states |

The specification's checked arithmetic, `min`, `max` and comparisons apply to
every scalar type. Bare `+` and `-` keep their specified proof obligations and
extend to every unsigned scalar type.

### Equality

`==` and `!=` are defined on two values or views of the same layout type and
on two spans. They compare bytes. Two spans of different lengths are unequal.

### Arenas

| Form | Result |
| --- | --- |
| `arenaNew<T, N>()` | an empty arena |
| `arenaPush(a, v)` | the pair of the arena and `some` index of the new element, or the arena unchanged and `none` when it holds `N` elements |
| `arenaGet(a, i)` | `some` view of element `i`, or `none` when `i` is not below the length |
| `arenaLen(a)` | the number of elements, a `U64` |

An element, once pushed, never changes. A view of it remains valid for the
rest of the operation.

### Phased folds

`fold(init, N) on f fails F { arms }` has the type of `init`. `N` is the
total. That type
MUST be a record with a field `f` whose type is an enumeration, and the arms
MUST name each case of that enumeration exactly once. Each step function MUST
have the state's type as its parameter and its result.

Evaluation keeps a round counter and a counter per phase, all starting at 0,
and a state starting at `init`.

1. Read the phase from the state's field `f`.
2. If its arm is `stop`, the fold's result is the state.
3. If the round counter equals `N`, the fold fails with `F`.
4. If the phase's counter equals its `max`, the fold fails with `F`.
5. Add one to both counters, apply the arm's step function to the state, and
   repeat from step 1.

A failure runs no further step. A fold that can fail is an expression with a
typed failure, and its caller maps the failure as it maps a failing function
call.

## Cost rules

These rules define the third schedule. A build that selects it MUST record the
schedule's capability in the Core module. A program that uses a layout, view,
arena or phased-fold capability MUST select it.

`words(x)` is the size of `x` in bits divided by 64 and rounded up; for a type
with a tail or a span it is taken over its maximum size. `maxBytes(x)` is the
static maximum size in bytes of the type of a view, span or value `x`; for
`Span<max=N>` it is `N`. Constructs not
listed keep their shared-read rule.

| Construct | Steps | Bytes |
| --- | --- | --- |
| scalar operation, comparison, `select`, `widen`, `narrow`, including reads of local operands and literal operands | 1 | 0 |
| unwrapping an `Option` with `else`, `default` or `match` | 1 | 0 |
| `wordAt`, `take` | 1 | 0 |
| `countByte`, `findByte`, `isUtf8` on a span | `words` of the span's static size | 0 |
| scalar field read; `bits`, `loadBits` | 1 | 0 |
| view projection; `a[c]`, `get`, `range`, `byteRange`, `content`, `span`, `viewBytes`, `len`, `bitLen` | 1 | 0 |
| `viewAs<T>(s)` | `1 + checks(T)` | 0 |
| `==`, `!=` on layout values, views or spans | `1 + words` of the larger static size | 0 |
| struct or array literal | 1 per scalar field or element, plus `words` of each aggregate field or tail operand copied in, at its static size | `bytesof` the value, or the fixed size plus the smaller of the tail's bound and the operands' total static size |
| union literal, `buffer<N>` | 1, plus `words` of the payload or bytes copied in | `bytesof` the value |
| `copy(v)`, `bytes(s)` | `words` of the value | `maxBytes(v)`, `maxBytes(s)` |
| `arenaNew<T, N>()` | 1 | `N` times `bytesof(T)`, or `N` times the maximum size for a tailed `T` |
| `arenaPush(a, v)` | 1, plus the steps to build `v` if it is a literal, or `words(v)` if it is copied from a view | 0 |
| `arenaGet`, `arenaLen` | 1 | 0 |
| a view held in a record, variant, list or `Option` | as a scalar in the shared-read schedule | one cell |
| identity intrinsic with a view argument | the intrinsic's base, plus `words` of the view's static size; other arguments keep the shared-read foreign-call rule | the intrinsic's result |
| phased fold | the sum over phases of `max` times the step's steps, plus `rounds + 1` | the sum over phases of `max` times the step's bytes |
| typed atom read | `1 + checks(T)`, plus the effect's base | the type's maximum size |
| typed atom write, from a value or a view | `1 + checks(T)`, plus the effect's base | the value's `bytesof`, or its fixed size plus the tail's static bound; no separate `copy` |
| closure read | for each kind, its row limit times `1 + checks(T)`; plus the effect's base and selector terms | for each kind, its row limit times the kind's maximum size; plus the row, edge and occurrence lists at their declared maxima |

The runtime MUST NOT charge more than these rules bound. Where a rule names a
static size or a maximum, the runtime charges that size, not the size of the
data it handled. A branch is charged for the arm that runs and a loop for the
rounds that run, so a program's runtime charge is at most its static bound.

Every row's steps include reading its local operands and its literal
operands. The leading 1 in `1 + checks(T)` is the length and padding check.

A phased fold's step cost is the cost of calling its step function, including
the call. `rounds` is the smaller of `total` and the sum of the phases'
budgets, which is the most rounds the fold can run. `rounds + 1` covers one
dispatch per round and the final `stop`.

## Typed atoms

### Declaration

A lawpack declares each typed atom with:

| Field | Meaning |
| --- | --- |
| coordinate | the atom type's name |
| layout | the coordinate of a struct declared by the lawpack |
| node types | the node types that MAY carry it |

A typed atom's layout MUST be a struct. It MAY have a tail.

### Layout digest

An atom type's layout digest is the digest of its struct, as
[Digests](#digests) defines. Field names, case names and defaults are not part
of the digested bytes.

### Atom type identifier

An atom type's 32-byte identifier is the target's type identifier function
applied to a label made of the atom's coordinate, a separator and the layout
digest in lowercase hexadecimal. For Echo, the function is its existing
label-hashing type identifier.

### Effects

A lawpack binds typed effects to the target's atom intrinsics.

| Effect | Input | Output | Failures |
| --- | --- | --- | --- |
| typed atom read | node and warp identifiers | `View<T>` | the intrinsic's failures, with a failed validation reported as storage malformed |
| typed node ensure | the node's identifiers and a value or view of `T` | the intrinsic's result | the intrinsic's failures |
| typed atom replace | the node's identifiers, the expected digest and a value or view of `T` | the intrinsic's result | the intrinsic's failures |
| closure read | the intrinsic's query, plus a row limit per expected kind | rows, edges and occurrences | the intrinsic's failures; a row of an unexpected kind or a failed validation is storage malformed; a kind over its limit is the node-bound failure |

A closure row is a record of the node's identifier and a variant with one case
per expected kind, each case's payload a `View` of that kind's struct.

A kind MAY be requested as identifiers only. Its case then has no payload, its
rows are not fetched or validated, and they are charged no atom bytes and no
checks.

Rows MUST be in breadth-first order from the start node. The children of a
node MUST follow the order of the read's edge types and, within one edge type,
the target order the target defines. A per-kind limit counts distinct nodes; a
node reached more than once is one row.

### Runtime obligations

A runtime that accepts the typed-atom capability MUST:

1. Validate every atom it hands to a program as a typed view, on every fetch.
2. Validate every atom a program writes under a typed atom type, before it is
   stored, and refuse an invalid one.
3. Refuse a closure read once any kind exceeds its row limit.
4. Keep a fetched atom alive while any view of it exists.

## Layout descriptor

A descriptor describes a set of layout types. It has two sections. The layout
section is digested; the names section is not.

All integers are big-endian. The layout section is:

```text
struct Header      { magic: Array<U8, 4>, version: U16, typeCount: U32, memberCount: U32 }
struct TypeEntry   { kind: U8, sizeBits: U32, a: U32, b: U32, firstMember: U32, memberCount: U32 }
struct MemberEntry { type: U32, offsetBits: U32, endBits: U32, value: U64 }
```

followed by `typeCount` type entries and `memberCount` member entries. `magic`
is the four ASCII bytes `AMBL` and `version` is 1.

| `kind` | Type | `a` | `b` | Members |
| --- | --- | --- | --- | --- |
| 0 | unsigned scalar or `Bits<N>` | 0 | 0 | none |
| 1 | signed scalar | 0 | 0 | none |
| 2 | `Bool` | 0 | 0 | none |
| 3 | `Count<N>` | `N` low 32 bits | `N` high 32 bits | none |
| 4 | array | element type index | element count | none |
| 5 | struct | 0 | 0 | one per field |
| 6 | struct with a tail | tail bound in bytes | 0 | one per fixed field |
| 7 | layout enumeration | 0 | 0 | one per case |
| 8 | union | tag size in bits | 0 | one per case |
| 9 | `Buffer<N>` | `N` | 0 | none |
| 10 | `Vector<T, N>` | element type index | `N` | none |

`sizeBits` is `sizeof` the type, or the fixed size for kind 6.

A member entry holds:

| Member of | `type` | `offsetBits`, `endBits` | `value` |
| --- | --- | --- | --- |
| struct field | the field's type index | the field's offset and the offset after it | 0 |
| enumeration case | `0xFFFFFFFF` | 0 and the enumeration's size | the case value |
| union case | the payload's type index, or `0xFFFFFFFF` for none | the payload's offset and the offset after it; both the tag size when there is none | the tag value |

`Buffer` and `Vector` have their own kinds because their validity differs from
that of a struct with the same fields: their unused part must be zero.

### Canonical form

Entries describe structure only. Two declarations with equal structure share
one entry: nominal identity is carried by a type's coordinate, which is part
of an atom type's identifier and not of the descriptor.

The descriptor for a set of root types is built by a depth-first walk from the
roots in a stated order, visiting a struct's fields and a union's cases in
declared order, an enumeration's cases in ascending value order, and an
array's or vector's element type. A type's entry is emitted after the entries
it refers to, the first time the walk completes it. Entries are numbered from
0 in emission order, so every reference points to a lower index. Member
entries are numbered in the order their owning types are emitted.

A type set has exactly one canonical descriptor for a given root order. A
reader MUST reject a descriptor that is not canonical.

### Digests

The layout digest of one type is the SHA-256 digest of the bytes
`ambyte.layout/v1`, a zero byte, and the layout section of the canonical
descriptor whose only root is that type. It therefore depends on that type's
structure alone, not on what else a lawpack declares.

A lawpack's descriptor uses its declared atom layouts, in ascending order of
atom coordinate, as roots.

### Names

The names section maps type indices and member indices to names and default
values. Its format is not fixed by this draft.

## Capabilities

| Identifier | Required by |
| --- | --- |
| `ambyte.core.layout/v1` | any layout type |
| `ambyte.core.view/v1` | any view type |
| `ambyte.core.bits/v1` | any operation in [Scalar operations](#scalar-operations) other than the specification's |
| `ambyte.core.arena/v1` | any arena type |
| `ambyte.core.phased-fold/v1` | any phased fold |
| `ambyte.core.cost.views/v1` | the third schedule |
| `ambyte.core.typed-atom/v1` | any typed atom effect |

A build selects the third schedule with the application setting
`"coreCostSchedule": "ambyte.core-cost/v3"`.

A target MUST refuse a module that requires a capability it does not
implement.

## Conformance cases

A conforming implementation needs at least these cases. Each is a fixture with
an oracle; none exists yet.

| Area | Cases |
| --- | --- |
| Sizes and offsets | every row of the sizes table; a field that starts and ends inside a byte; a scalar that crosses three bytes; nested structs; a bound parameter from a lawpack constant |
| Bytes | most-significant-bit-first packing; zero padding; a tailed struct at its fixed size, at its maximum and one byte over |
| Validity | each row of the validity table, accepted and rejected; a union with non-zero unused bits; a `Buffer` with a non-zero byte past `end` |
| Rejections at build time | a struct that contains itself; a tail after a fixed part that is not whole bytes; a constant index or bit range out of bounds; duplicate case values; a view in a struct field; an arena in a list |
| Linearity | use after `arenaPush`; an arena consumed in one `if` arm and used after; a linear record passed to two arguments, placed in a list or spread twice; an arena as a `select` operand; a record used whole after one field was moved out; an arm that returns early, accepted |
| Views | `range`, `byteRange`, `loadBits` and `get` at, below and above their bounds; `range` with each endpoint alone not a multiple of 8; an empty `range` at `bitLen(s)`; `range` on a slice equal to `byteRange` in bytes and static bound; a view that outlives a dropped arena |
| Phased folds | a phase at its budget and one over; `total` reached; `stop` on the first round; the over-budget step observed not to run |
| Cost | every row of the cost table at its exact minimum and refused one below, in steps and in bytes |
| Typed atoms | a valid and an invalid atom on write; an invalid stored atom on read; a closure at each kind's limit and one over; a row of an unexpected kind |
| Agreement | compiler, lowerer, verifier and runtime reach one verdict on a shared corpus |

## Open points

This draft inherits every open decision in the
[design note](./ambyte-language.md#open-decisions). It adds these, which are
about precision and not direction:

1. Function, method or operator spelling for the prelude additions. Operators
   for the bitwise and shift operations need a change to the specification's
   precedence levels and a rule for `>>` inside type arguments.
2. The format of the descriptor's names section.
3. The hash function of the layout digest. SHA-256 matches lawpack digests;
   Echo's identifiers use BLAKE3.
4. Whether `Vector<T, N>` elements below `end` are validated on every read, as
   the validity table requires, or only when read.
5. The exact shared-read charge of a variant of views, which the closure row
   uses.
6. The [executable model](./ambyte-cost-model/README.md) lists 20 findings.
   Those that changed a rule are reflected here. Three are not: a fold over a
   sequence of spans with a bound per span, a static bound for several spans
   whose total is bounded by construction, and where Echo's closure template
   charges its selector.

## Relationships

| Relationship | Targets |
| --- | --- |
| `refines` | [Ambyte language design](./ambyte-language.md) |
| `supersedes` | none |
| `depends_on` | [Language specification](../SPEC_edict-language-v1.md), [Core cost schedules](../topics/core-cost-schedules/README.md), [DOCS-REQ-007](../topics/documentation/README.md#durable-decision-discipline) |
| `related` | [Ambyte name decision](./ambyte-name.md), [Executable cost model](./ambyte-cost-model/README.md) |
