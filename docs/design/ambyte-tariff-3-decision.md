---
title: The ambyte-tariff/3 decision and effect key derivation
summary: Price every charged event at a + b times the logical bytes it touches, keep tariff/2 as published, and derive C019 key templates from the adapter's mapping of each graph intrinsic's operand paths.
type: decision
audience: implementers of the Ambyte oracle, the compiler's effect bound, Echo's effect meter and lawpack adapters
visibility: private
status: accepted
authors: [James Ross]
created: 2026-12-03T00:00:00-08:00
updated: 2026-12-03T22:00:00-08:00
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

Charged events where the tables above are silent (flyingrobots/echo#1268, review round 3, ruled 2026-12-03 without counsel; codex re-review queued). The Ambyte oracle on `design/ambyte-language` is the reference for the specified charge `C`; where this decision is silent, the oracle's behaviour is the rule:

- **Absent `checked*` result (R3-F5).** Arithmetic that delivers nothing touches its two operands only, as the oracle charges failed arithmetic (`touched_bytes`, `Op::Arith`). A `checked*` result is an option, so an absent one has size 0 (Table 1) and its event touches `2w`; a present one touches `3w`. `U` keeps `3w`.
- **Fold rounds (R3-F6).** A fold round is one loop-round event plus the step's body. The oracle instantiates the body in each round without a call instance, so a round has no call-overhead event. `U` above still adds one per round; that over-approximates `C` by `a` per round and remains a valid bound.
- **Reason payloads and `attempt` (R3-F7).** A failed `require` is its guard event, touching its Bool (`a + b`). A failed `attempt` is the events of its call, which keeps its call overhead when the body fails; it has no guard event of its own. The terminal reason a run ends with, and its payload, is no event: the oracle admits only an empty payload and charges nothing for it. `U` above still adds a guard event per `attempt`; that over-approximates `C` by `a + b` and remains a valid bound.
- **Payload fields (flyingrobots/amblicit#446, ruled 2026-12-03 without counsel; codex re-review queued).** The reason envelope stays no event, but each payload field is an expression the failing run evaluates, in key order, and its events are charged as anywhere else; a fold inside a field charges its rounds. `U` adds, after a `require`'s predicate and guard, its reason's payload fields at their maxima, and, after an `attempt`'s call and guard, the costliest of its failure arms' payloads (at most one arm runs). The passing path evaluates no payload, so the failing path is the larger. No published package's bound changes: `link` stays 2,674 and Jim's `ReplaceRange` stays 50,516,401,070, its package byte-identical (neither has a payload field). The tariff stays `ambyte-tariff/3`. A payload field the meter cannot size or price refuses the bound (the intent fails lowering), as any other unpriced expression does. Until flyingrobots/echo#1307 lands, Echo's mirror refuses or underprices payloads, so no package with a payload field should be published. The oracle still admits only empty payloads, so it is not the reference for this rule; its case `a_failing_require_charges_its_reason_payload_at_the_compiler_bound` is an arithmetic cross-check of an equivalent program.
- **Effect arm payloads (flyingrobots/amblicit#448, ruled 2026-12-03 without counsel; codex re-review queued).** An effect's failure arm can now build a payload. `U` adds, after the effect's own event, the costliest of its arms' payload fields, exactly as for an `attempt`'s arms: at most one arm runs, and the envelope is no event. A package whose arms are bare coordinates encodes no `payload` key and adds 0, so its bytes and bound are unchanged (`link` stays 2,674). Echo's mirror (flyingrobots/echo#1307) must price the same; until it does, Echo refuses an arm with a `payload` key.
- **List literals (flyingrobots/amblicit#446).** A list literal's item maximum is the join of its elements' shapes, starting from the first element, so an item of records or lists keeps its fields and items for a later projection or index. Only bytes were kept before, which refused `core.list.at([{x: 1u8}], 0u64).x` as unsized; no bound changes.
- **Terminal-failure arms (ambyte-lang/ambyte#472).** A `fail` expression never returns a value, so its shape is the identity of the join: `if flag then q else fail Stop` keeps `q`'s record shape for a later projection such as `.nodeId`. The `fail` arm is still charged its one event, and the selection still charges the costlier arm. Before, the arm's shape was zero bytes, which flattened the record and refused the projection as unsized; no bound that lowered before changes.
- **Blocked steps.** A guard that is false, or depends on a failed event, blocks every later step of its region and the region's result; a blocked step costs 0 (rule 2). A branch whose condition or scrutinee depends on a failed event selects nothing; one whose taken arm depends on it charges its selection only.

## Work this ruling creates

- The oracle charges `ambyte-tariff/3` (flyingrobots/amblicit#426).
- The compiler computes `U` under `ambyte-tariff/3` and emits `effectBound` and `effectKeys` on effect intents (flyingrobots/amblicit#428, for flyingrobots/echo#1259).
- The adapter carries the intrinsic-to-key-template mapping (flyingrobots/amblicit#427).
- Echo's effect evaluator meters in `ambyte-tariff/3` units, with `C_Echo = C_oracle` conformance tests (flyingrobots/echo#1263; blocks flyingrobots/echo#1260). Echo charges only the events present in the Ambyte source; where lowering to Echo's instructions does not keep one instruction per source event, the package carries the map from source events to instructions.

## Rejected

- Extending `ambyte-tariff/2` in place: it is published, and a table that changes meaning breaks the one-current-version rule.
- Per-primitive constants for the new events: a byte-proportional rule prices large scans and writes by their size and needs no table to grow with the catalog.
- Key knowledge hard-coded in the compiler: the catalog's operand layout belongs to the adapter, and a second copy would drift.
