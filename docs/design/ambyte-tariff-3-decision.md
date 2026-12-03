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

Ruled on 2026-12-03 (this record is authoritative; Echo's C022 text cites the same ruling under 2026-12-02) by the coordinator under the owner's direction, without counsel; codex re-review queued (independent counsel is unavailable until 2026-12-08). The owner may overrule it. It answers the gap reported on flyingrobots/echo#1259: `ambyte-tariff/2` prices no edge scan, list operation, projection or record literal, so the compiler could not compute the bound `U` that Echo ruling C022 asks for an effect intent such as `link`.

| Relationship | Targets |
| --- | --- |
| `refines` | none |
| `supersedes` | none |
| `depends_on` | [W9 read pricing decision](./ambyte-w9-read-pricing-decision.md) (the form `a + b*n`), Echo rulings C019 and C022 |
| `related` | [`ambyte-tariff/2` decision](./ambyte-tariff-2-decision.md), which stays as published |

## Ruling

1. **`ambyte-tariff/3` prices every charged event the same way.** Each event is charged `a + b*t`, where `t` is the logical bytes the event touches (defined below), `a = 5` and `b = 1`, the coefficients of `ambyte-tariff/2`. The events are every primitive (constant, arithmetic, comparison, failure, guard, branch selection, loop round, call), every read (slot read, absence check, typed atom read, edge scan), every list operation, every projection, every record literal and every graph write. `ensureEdge` is a graph write.
2. **Boundary charges follow the cost standard of 2026-11-29.** A read that is attempted and delivers nothing (missing, wrong type, not an atom, too large) costs `a`. An inactive event (its branch is not taken, or a prerequisite blocks it) costs 0. A fold or loop is charged for the rounds it enters, one loop-round event each.
3. **`ambyte-tariff/2` stays as published.** `ambyte-tariff/3` changes every other price: a `u64` constant costs 13 instead of 1, an absence check 6 instead of 4, a slot read of a `u64` 13 instead of 5. Only the typed atom read keeps its price, `5 + n`. Its table and its bounded-read domain keep their meaning, and Echo's `echo-edict-semantic-bound` keeps checking it. A package names its tariff, so the two never mix.
4. **Key derivation.** Each graph intrinsic of the `/v3` catalog has, in the lawpack adapter, a mapping from its operand paths to C019 key templates: a read maps to read keys, a write to write keys. The compiler builds an intent's key declaration from that mapping and the operand expressions of the intent's graph steps. It holds no per-intrinsic key knowledge of its own. A template path must trace, through the effect's input expression, to the invocation input; the compiler refuses one that reaches a value computed from graph data. A slot named by graph data is declared by a prefix template in the adapter instead, as the edge scan of `link` declares `node(*)` for the targets it can deliver.

## Logical bytes touched

`t` is the sum of the logical sizes of the event's value operands and of its value result. Addresses and keys that only locate a slot are not values, so a read's `t` is the size of what it delivers. That is why a missing read costs exactly `a`, and why a delivered atom read costs `5 + n` under both tariffs. The coordinator confirmed this reading on 2026-12-03 as part of the ruling: an address or key that only locates a slot is not counted, consistent with `ambyte-tariff/2`.

A graph write is the other side of that rule. It stores the value it is given, so its whole payload counts, including fields that also name the slot it writes: `ensureEdge` stores all five identifiers of `fx.EdgeWrite` in the edge record and its range. A read stores nothing; the address it is given only locates what it delivers.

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
| Graph write | the whole value written, key fields included | none |

_Table 2. What each event touches. The callee body of a call is charged as its own events._

## Static bound

The compiler's `U` counts the same events at their admitted maxima: each value at the maximum size its type admits (a list at its declared length bound times its element maximum, bytes at their declared maximum), each loop at its certified round bound, each branch at its costliest arm (plus its selection event). Checked `u64` arithmetic refuses an overflow instead of wrapping.

For `link` (Echo's `FollowLink.edict`), the scan's bound is `a + b*(L*E)` for the list bound `L` and element maximum `E` of `fx.Edges`, and `ensureEdge` is `a + b*160` for the five 32-byte identifiers of `fx.EdgeWrite`.

Applied to source helpers (flyingrobots/amblicit#439, ruled 2026-12-03 without counsel; codex re-review queued): a call to a source helper is a call-overhead event plus the helper's body, priced at its parameter types' maxima; a fold is its initial value plus, per round, a loop-round event, a call-overhead event and the step's body; a match is a selection event touching the scrutinee plus its costliest arm; a variant is a value built; any other call is one event over its operands and result. A key template's path is followed through a helper's result to the call's arguments; a key whose value the program computes (a fresh content address) is declared by a prefix template instead, as rule 4 says for graph data.

## Work this ruling creates

- The oracle charges `ambyte-tariff/3` (flyingrobots/amblicit#426).
- The compiler computes `U` under `ambyte-tariff/3` and emits `effectBound` and `effectKeys` on effect intents (flyingrobots/amblicit#428, for flyingrobots/echo#1259).
- The adapter carries the intrinsic-to-key-template mapping (flyingrobots/amblicit#427).
- Echo's effect evaluator meters in `ambyte-tariff/3` units, with `C_Echo = C_oracle` conformance tests (flyingrobots/echo#1263; blocks flyingrobots/echo#1260). Echo charges only the events present in the Ambyte source; where lowering to Echo's instructions does not keep one instruction per source event, the package carries the map from source events to instructions.

## Rejected

- Extending `ambyte-tariff/2` in place: it is published, and a table that changes meaning breaks the one-current-version rule.
- Per-primitive constants for the new events: a byte-proportional rule prices large scans and writes by their size and needs no table to grow with the catalog.
- Key knowledge hard-coded in the compiler: the catalog's operand layout belongs to the adapter, and a second copy would drift.
