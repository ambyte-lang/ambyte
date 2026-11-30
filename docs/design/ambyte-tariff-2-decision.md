---
title: The prices and boundary rules of ambyte-tariff/2
summary: ambyte-tariff/2 charges a typed atom read 5 + n tariff units, carries the other prices of tariff 1, and makes an oversized stored value a language failure.
type: decision
status: accepted
audience: The owner; Ambyte and Echo maintainers
authors: [Claude Fable 5.2]
created: 2026-11-29
related: [../SPEC_ambyte-core-semantics-v0.md, ./ambyte-w9-read-pricing-decision.md, ./echo-one-admission-path-decisions.md]
---

# The prices and boundary rules of `ambyte-tariff/2`

This record fixes every price and boundary rule of `ambyte-tariff/2` (issue flyingrobots/amblicit#357). It is Stage B of the [W9 read pricing decision](./ambyte-w9-read-pricing-decision.md), which chose the form of the read price and left the numbers open.

**Implemented in the oracle only.** The oracle prices plans under this tariff (`Tariff::ambyte_v2`). No compiler bound and no runtime has been compared with it.

## Posture and relationships

Accepted, and implemented in the oracle. The [specification](../SPEC_ambyte-core-semantics-v0.md) owns the rules: Section 3.6 (C1 and the tariff table), Section L2 (the bound) and Appendix A.1 (the encoding). This page keeps the reasons and the rejected alternatives.

| Relationship | Targets |
| --- | --- |
| `refines` | [W9 read pricing decision](./ambyte-w9-read-pricing-decision.md) |
| `supersedes` | none |
| `depends_on` | [Echo one admission path, owner decisions](./echo-one-admission-path-decisions.md) |
| `related` | [Ambyte core semantics v0](../SPEC_ambyte-core-semantics-v0.md), [Ambyte evaluation contract](./ambyte-evaluation-contract.md) |

_Table 1. Decision relationships. The pricing decision stays authoritative for the form of the read price; this record adds the numbers and the boundary rules it left open. It depends on O7 (the scalar budget is `B`) and O10 (a violation aborts a tick's settlement). No earlier ruling is replaced: the oracle's treatment of an oversized stored value as a violation was a recorded default that waited for this decision._

## Authority

Claude ruled on 2026-11-29 under the owner's delegation of the same day. The delegation requires that two independent reviewers, agy and codex, both agree. They answered a first round without seeing each other's answer, and both approved the text below in a second round with no dissent. The owner may overrule any ruling here.

The full consultation (both frozen packets, every response verbatim, each finding and its disposition) is archived outside this repository. The second packet's SHA-256 is `ad681ca2a51bb696ea03db7c84ac2769b4b991dbfbeec9052412eb3383d0fae3`. No reviewer ran the oracle's tests for this decision; the facts were checked by reading source at `flyingrobots/amblicit` `a719599b` and `flyingrobots/echo` `d35b68a2`.

## The schedule

The unit is the **tariff unit**. It is not a byte count and not a step of any runtime.

| Event | Price | Static bound |
| --- | --- | --- |
| Const | 1 | 1 |
| Arith I8 | 2 | 2 |
| Arith U64 | 3 | 3 |
| Cmp | 2 | 2 |
| Fail | 1 | 1 |
| Require | 1 | 1 |
| Branch selection | 2 | 2 |
| Loop round | 1 | 1 |
| Call overhead | 4 | 4 |
| Read (slot) | 5 | 5 |
| Has | 4 | 4 |
| Write | 6 | 6 |
| Typed atom read that delivers `n` payload bytes, declared maximum `M` | `5 + n` | `5 + M` |
| Typed atom read that delivers nothing (missing, not an atom, wrong type, too large) | 5 | `5 + M` |
| Typed atom read that is inactive | 0 | `5 + M` |

_Table 2. `ambyte-tariff/2`. The lookup fee is `a = 5` and the price of a delivered payload byte is `b = 1`. `ambyte-oracle-tariff/1` keeps its own definition and is not changed._

### Why these numbers

- **`a = 5`** continues the price tariff 1 gives a keyed read attempt. A typed read that finds nothing then costs what a slot read costs.
- **`b = 1`** is the smallest positive integer.
- **The other twelve prices** are carried from tariff 1 unchanged. Tariff 2 exists to price the typed read, and it changes one thing.

No price comes from a runtime's internal counter, and no price was chosen to make a test pass. Both reviewers noted that 5 is a convention for continuity and not a measured cost.

### Rejected alternatives

| Alternative | Why it lost |
| --- | --- |
| `a = 7`, `b = 3`, the oracle's test values | They were chosen so that tests can tell charges apart, which is not a pricing reason |
| `a = 45`, `b = 2`, Echo's standalone step counters | A runtime's counters are not the standard, and the 2 per byte includes the comparison's work |
| `a = 4`, the price of `Has` | Tariff 1 already prices a read attempt at 5 |
| A `Cmp` price that grows with operand size | The plan format carries no static size for a comparison's operands, so the bound cannot be computed |
| Repricing every event from a cost model | No model exists |

_Table 3. Alternatives and the reason each was rejected._

### Known limit

Every operation on a variable-length operand, other than the typed atom read, has a flat price: `Cmp` and `Const` on a `Str` or `Bytes`, and the slot read and write of a `Str`. Comparing two values of one mebibyte costs 2.

`ambyte-tariff/2` is an exact-conformance schedule. It is not a calibrated bound on processor time, memory or latency. A host keeps its own operational limits, and those limits never redefine the charge.

Revisit these prices in a tariff 3 when one of these happens:

- an admitted plan other than `node-atom-read` compares two variable-length operands neither of which a read delivered, or puts such a comparison in a loop of more than one round;
- typed parameter bounds enter the plan format;
- anyone claims that tariff units bound a physical resource.

## The retained program

The retained `node-atom-read` program has three charged sites: one typed atom read with `M` = 1,048,576, one comparison and one guard. Table 4 gives its charges.

| Case | Charge |
| --- | --- |
| Bound `U` | `(5 + 1,048,576) + 2 + 1 = 1,048,584` |
| Five-byte value equal to the expected value | `(5 + 5) + 2 + 1 = 13` |
| One-byte value equal to the expected value | `(5 + 1) + 2 + 1 = 9` |
| Empty value equal to the expected value | `5 + 2 + 1 = 8` |
| Read that delivers nothing | 5 |

_Table 4. Charges of the retained program under `ambyte-tariff/2`. The comparison and the guard are inactive when the read delivers nothing._

The package declares `max_steps` = 1,048,576. That is the author's ceiling on Echo's internal step meter. It is **not** the delegated budget `B`. `B` is the scalar semantic budget of owner decision O7, and an invocation of this program needs `B ≥ 1,048,584`. No coefficient is changed to make a fixture fit.

## Reads that deliver nothing

One read checks in this order: missing, not an atom, wrong type, too large. Table 5 gives each outcome.

| Stored state at the address | Outcome | Dependency | Charge |
| --- | --- | --- | --- |
| No node or no attachment | Language failure `missing` | `atom_absent(address)` | 5 |
| An attachment that is not an atom | Language failure `wrong_type` | `atom(address)` | 5 |
| An atom of another type | Language failure `wrong_type` | `atom(address)` | 5 |
| An atom of the right type, longer than `M` | Language failure `too_large` | `atom(address)` | 5 |

_Table 5. Reads that deliver nothing. No payload is delivered or materialised, and later sites that depend on the read are inactive. An atom that has the wrong type and is also longer than `M` is `wrong_type`._

**An oversized stored value is a language failure, not a violation.** The length of stored data is a fact about the basis, as absence and type are. The retained package authors a failure coordinate for it. Under owner decision O10 a violation aborts a whole tick's settlement, so the earlier rule let one oversized atom abort every other candidate.

**An adapter that returns more than `M` bytes is still a violation.** A basis adapter that delivers a payload longer than `M` has broken its port contract. That is `AdapterExceededBound`, reported alone with no reads and a charge of 0. A test keeps this path apart from the stored-data case.

**Encoding.** `too_large` is failure code tag `06` of observation encoding 1, the typed-atom profile. Encoding 1 has not been published outside this unmerged branch, so the tag is part of its first publication. A decoder of encoding 1 rejects an unknown failure tag. The first profile (encoding 0) cannot contain `too_large`, and its vectors do not change.

**Limit.** "Not an atom" and "wrong type" share the code `wrong_type`. The retained package maps both to one authored coordinate, so W9 is unaffected. A later package that authors different coordinates for them needs a distinct code.

## Invocation unpacking and basis selection

- Unpacking the top-level invocation record into the plan's parameters is not a charged event. Selecting the application basis identity from that record is not a charged event.
- A malformed invocation record, or one that lacks a projected field, is refused at admission before any step fires.
- The selected basis identity is compared with the frozen basis at admission. A mismatch is the stale-basis refusal. The oracle's package translator does not perform this check: it only retains the expression, and it rejects any basis expression other than an input field path.
- This does not decide whether a field projection inside a plan is free. Version 0 has no structs.

## The wording of C1

Section 3.6 of the [specification](../SPEC_ambyte-core-semantics-v0.md) takes this text in place of "static sizes only":

> **C1.** The tariff is versioned. It defines the price of each charged event as a pure function of the event's primitive or entry, the declared static facts of its site, and any logical measures the tariff names for that primitive. For each measure it names, the tariff states the unit, the value on success, the value on failure, and the static bound. For a typed atom read under `ambyte-tariff/2` the measure is the number of logical payload bytes delivered, which excludes storage encoding, compression, framing and buffer capacity. For every admitted event the tariff defines a statically established upper bound on its price over all invocations and bases the plan admits. Timing, scheduling, caching and physical execution strategy cannot affect a price or a measure. `ambyte-oracle-tariff/1` names no measure, so under the first profile every price depends only on the primitive or entry and the static sizes of its operands.

The sentence about failures becomes:

> A primitive that fires is charged whether it succeeds or fails, according to the tariff's rule for that event. For a typed atom read, the delivered-payload-byte measure is zero when the read fails without delivering a payload; the lookup fee still applies.

Section L2 takes a one-line note, outside the L1 proof: for a tariff with a measure, `U(primitive)` is the tariff's static bound for that site, which is `5 + M` for a typed atom read.

The L1 proof text is not edited. This decision does not claim that the L1 proof extends to the typed-atom profile.

## What follows

| Work | Issue |
| --- | --- |
| The oracle prices plans under `ambyte-tariff/2`, with the split oversize paths, tag `06`, the C1 text and a test that every primitive has a price | flyingrobots/amblicit#358, done in the oracle |
| Echo reports this charge for a bounded read | flyingrobots/echo#1053 |
| Echo encodes the observation, including `too_large` | flyingrobots/echo#1054 |
| The contract for the bound `U` | flyingrobots/echo#1051 |

_Table 6. Work that implements this decision. Only the oracle's part is done._
