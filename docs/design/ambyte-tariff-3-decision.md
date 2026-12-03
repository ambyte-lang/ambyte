---
title: The ambyte-tariff/3 decision and effect key derivation
summary: Price every charged event at a + b times the logical bytes it touches, keep tariff/2 as published, and derive C019 key templates from the adapter's mapping of each graph intrinsic's operand paths.
type: decision
audience: implementers of the Ambyte oracle, the compiler's effect bound, Echo's effect meter and lawpack adapters
visibility: private
status: accepted
authors: [James Ross]
created: 2026-12-03T00:00:00-08:00
related: [./ambyte-w9-read-pricing-decision.md, ./ambyte-tariff-2-decision.md, ../SPEC_ambyte-core-semantics-v0.md]
---

# The `ambyte-tariff/3` decision and effect key derivation

Ruled on 2026-12-03 by the coordinator under the owner's direction, without counsel; codex re-review queued (independent counsel is unavailable until 2026-12-08). The owner may overrule it. It answers the gap reported on flyingrobots/echo#1259: `ambyte-tariff/2` prices no edge scan, list operation, projection or record literal, so the compiler could not compute the bound `U` that Echo ruling C022 asks for an effect intent such as `link`.

| Relationship | Targets |
| --- | --- |
| `refines` | none |
| `supersedes` | none |
| `depends_on` | [W9 read pricing decision](./ambyte-w9-read-pricing-decision.md) (the form `a + b*n`), Echo rulings C019 and C022 |
| `related` | [`ambyte-tariff/2` decision](./ambyte-tariff-2-decision.md), which stays as published |

## Ruling

1. **`ambyte-tariff/3` prices every charged event the same way.** Each event is charged `a + b*t`, where `t` is the logical bytes the event touches (defined below), `a = 5` and `b = 1`, the coefficients of `ambyte-tariff/2`. The events are every primitive (constant, arithmetic, comparison, failure, guard, branch selection, loop round, call), every read (slot read, absence check, typed atom read, edge scan), every list operation, every projection, every record literal and every graph write. `ensureEdge` is a graph write.
2. **Boundary charges follow the cost standard of 2026-11-29.** A read that is attempted and delivers nothing (missing, wrong type, not an atom, too large) costs `a`. An inactive event (its branch is not taken, or a prerequisite blocks it) costs 0. A fold or loop is charged for the rounds it enters, one loop-round event each.
3. **`ambyte-tariff/2` stays as published.** Its table and its bounded-read domain keep their meaning, and Echo's `echo-edict-semantic-bound` keeps checking it. A package names its tariff, so the two never mix.
4. **Key derivation.** Each graph intrinsic of the `/v3` catalog has, in the lawpack adapter, a mapping from its operand paths to C019 key templates: a read maps to read keys, a write to write keys. The compiler builds an intent's key declaration from that mapping and the operand expressions of the intent's graph steps. It holds no per-intrinsic key knowledge of its own.

## Logical bytes touched

`t` is the sum of the logical sizes of the event's value operands and of its value result. Addresses and keys that only locate a slot are not values, so a read's `t` is the size of what it delivers. That is why a missing read costs exactly `a`, and why a delivered atom read costs `5 + n` under both tariffs. The coordinator confirmed this reading on 2026-12-03 as part of the ruling: an address or key that only locates a slot is not counted, consistent with `ambyte-tariff/2`.

| Value | Logical size |
| --- | --- |
| Unit | 0 |
| Bool | 1 |
| Integer | its width in bytes (`u8`/`i8` 1, `u64` 8) |
| Bytes, text | its length |
| Fixed identifier (`Bytes<exact=32>`) | 32 |
| Record | the sum of its fields |
| List | the sum of its elements |
| Option and variants | the payload of the active case, 0 for a case without payload |

_Table 1. Logical sizes. Framing, encodings and physical storage never count._

| Event | Operands counted | Result counted |
| --- | --- | --- |
| Constant, record literal | none | the value built |
| Projection | the record | the field |
| Arithmetic, comparison | both operands | the result |
| Guard, branch selection | the condition | none |
| Failure | its payload | none |
| Loop round, call overhead | none | none |
| Slot read, typed atom read, edge scan | none (the address) | what it delivers |
| Absence check | none | the Bool |
| List length | none | the integer |
| List index | the index | the element |
| Graph write | the payload written | none |

_Table 2. What each event touches. The callee body of a call is charged as its own events._

## Static bound

The compiler's `U` counts the same events at their admitted maxima: each value at the maximum size its type admits (a list at its declared length bound times its element maximum, bytes at their declared maximum), each loop at its certified round bound, each branch at its costliest arm (plus its selection event). Checked `u64` arithmetic refuses an overflow instead of wrapping.

For `link` (Echo's `FollowLink.edict`), the scan's bound is `a + b*(L*E)` for the list bound `L` and element maximum `E` of `fx.Edges`, and `ensureEdge` is `a + b*160` for the five 32-byte identifiers of `fx.EdgeWrite`.

## Work this ruling creates

- The oracle charges `ambyte-tariff/3` (amblicit).
- The compiler computes `U` under `ambyte-tariff/3` and emits `effectBound` and `effectKeys` on effect intents (flyingrobots/echo#1259).
- The adapter carries the intrinsic-to-key-template mapping (amblicit).
- Echo's effect evaluator meters in `ambyte-tariff/3` units, with `C_Echo = C_oracle` conformance tests (Echo; blocks flyingrobots/echo#1260).

## Rejected

- Extending `ambyte-tariff/2` in place: it is published, and a table that changes meaning breaks the one-current-version rule.
- Per-primitive constants for the new events: a byte-proportional rule prices large scans and writes by their size and needs no table to grow with the catalog.
- Key knowledge hard-coded in the compiler: the catalog's operand layout belongs to the adapter, and a second copy would drift.
