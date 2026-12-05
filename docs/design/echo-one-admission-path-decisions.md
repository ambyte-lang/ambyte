---
title: Echo one admission path — owner decisions
summary: The owner adopted the editor's recommendation on all fourteen open decisions of the Echo one-admission-path design on 2026-11-29.
type: decision
status: accepted
audience: The owner; Echo and Ambyte maintainers
authors: [James Ross, Claude Opus 5.5]
created: 2026-11-29
related: [../SPEC_ambyte-core-semantics-v0.md, ./ambyte-evaluation-contract.md, ./ambyte-w9-read-pricing-decision.md]
---

# Echo one admission path — owner decisions

On 2026-11-29 the owner adopted the editor's recommendation on every decision in Table 17 of the editor's edition of the Echo one-admission-path design (not yet in a repository; filing it in Echo is proposed), including O10 and O11, where the recommendation changes rules the Ambyte oracle implemented. The owner's words: "we should take the editor's position on all of those decisions."

Table 1 records each decision in one line. The edition holds the alternatives, the reasons and the evidence each one needs.

**Supersession.** O10 supersedes Ambyte host ruling 5 of 2026-11-29 ("a violation is its own host outcome", which refused only the violating candidate). The specification's Table 8 states the O10 rule and its dispositions.

| Relationship | Targets |
| --- | --- |
| `refines` | none |
| `supersedes` | [Ambyte host ruling 5 of 2026-11-29 (specification Section 6.2)](../SPEC_ambyte-core-semantics-v0.md#62-the-hosts-contract-first-profile) |
| `depends_on` | none |
| `related` | [Ambyte core semantics v0](../SPEC_ambyte-core-semantics-v0.md), [Ambyte evaluation contract](./ambyte-evaluation-contract.md), [W9 read pricing decision](./ambyte-w9-read-pricing-decision.md) |

_Decision relationships._

| ID | Decision |
| --- | --- |
| O1 | Native rules: adapt only the operations that still have a production need and can meet section B7; retire the rest. No permanent bypass |
| O2 | Validation outcomes: a per-code matrix classifying each check as language semantics, host obstruction or invariant failure; coverage is validated on failed observations too |
| O3 | Key conflicts: deferral (D3) for the Ambyte profile; old records keep their terminal semantics under their own profile |
| O4 | Dependency-scoped validity stays only for the legacy profiles that have it; the Ambyte profile checks exact basis |
| O5 | Capacity is counted in semantic effect occurrences; patch limits stay separate resource controls |
| O6 | A first-class bounded-read program variant, with real addressing, unless a wrapper is shown to preserve events and identities |
| O7 | Keep the legacy vector budgets, and add an explicit scalar semantic budget for the Ambyte profile; operational guards never redefine the charge |
| O8 | Keep tagged legacy results for fixed kinds; adopt Ambyte observations only with defined events, failures, prices and bounds |
| O9 | Enforce one commit authority first; keep the delegating host façades unless removing one has a concrete benefit |
| O10 | An unexplained invariant violation aborts the affected atomic settlement unit. Replaces Ambyte ruling 5's per-candidate refusal |
| O11 | Every commit is receipt-bearing and advances the named parent, including a commit with no effects |
| O12 | Keys: start with the smallest representation that covers node, attachment, edge, absence and range conflicts; never force a range into an unsound path spelling |
| O13 | Claim and test the actual transaction boundary; per-head settlement unless cross-head atomicity is required and implemented |
| O14 | Capacity scan: skip a candidate that does not fit and consider later ones; state the liveness policy for permanently oversized proposals |

_Table 1. The fourteen decisions._

## What changed in the Ambyte oracle

O10 and O11 change two rules that the oracle and the Ambyte specification already had. Commit `3ea0f74d` implements both, with tests that failed first, and `21a8750e` pins O10's dispositions for every position of a candidate and fixes the parent identity so it never wraps:

- **O10:** if a selected candidate reports a violation, the tick settles nothing. The violating intent is refused terminally (`RefusedViolation`). Every other evaluated candidate is `Aborted`: it stays pending and keeps its observation. Test: `a_violation_aborts_the_whole_settlement`.
- **O11:** a commit with no effects advances the parent and leaves the state unchanged, so an intent naming the old parent is then stale. Test: `commit_without_effects_advances_the_parent`.

O5 and O14 confirm behaviour the oracle already had. The other decisions concern Echo only.

The oracle defines "the affected settlement unit" as the whole tick, because the oracle has one head. O13 still has to say what that unit is in Echo. Under O10, a peer's language failure in an aborted settlement is not terminal: no outcome was recorded, so it is decided again in a later tick.

## Not done

No Echo code has changed. The decision identifiers belong to this design and must be reconciled with Echo's existing ADRs and with any owner decisions on echo#1027 before integration. Implementation follows the edition's gated migration, G0 onwards.
