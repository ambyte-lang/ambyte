---
title: W9 read pricing decision
summary: Adopt bounded logical payload pricing with a lookup fee and authorize the narrow Stage A investigation and translator work.
type: decision
audience: James and the W9 implementation agent
visibility: private
status: accepted
authors: [ChatGPT GPT-6 Astra Pro]
created: 2026-11-29T12:51:00-08:00
related: [../SPEC_ambyte-core-semantics-v0.md, ./ambyte-evaluation-contract.md]
---

# W9 read pricing decision

Adopted by the owner on 2026-11-29. The complete consultation record (frozen round, counsel, findings, ledger) is archived outside this repository at `~/git/.bundles/ambyte-lang/2026-11-29/w9-read-price-decision/`. The oracle baseline for this decision is commit `6af5de94`, in which a write returns `()`.

**Choose option 2, enhanced to mean a positive lookup fee plus a charge for logical payload bytes produced by each read. Approve Stage A within the scope below.** The declared maximum remains the basis for the admission bound. This selects the pricing policy; it does not publish a complete numerical tariff, establish W9 conformance or change a compiler/Echo repository.

The user delegated the pricing choice in the current conversation and reported that writes returning Unit are now ruled and implemented in the newer oracle. Treat that issue as settled for the new work and pin the fixed oracle revision. The source files retained here are from the older reviewed proposal, so their historical write-result finding is not evidence that the newer fix is absent.

| Relationship | Targets |
| --- | --- |
| `refines` | none |
| `supersedes` | none |
| `depends_on` | none |
| `related` | [Ambyte core semantics v0](../SPEC_ambyte-core-semantics-v0.md), [Ambyte evaluation contract](./ambyte-evaluation-contract.md), [`ambyte-tariff/2` decision](./ambyte-tariff-2-decision.md) |

_Decision relationships. The [`ambyte-tariff/2` decision](./ambyte-tariff-2-decision.md) refines this record with the numbers and boundary rules; this record stays authoritative for the form of the read price._

## Contents

1. [Ruling and authority](#ruling-and-authority)
2. [Pricing rule and bound](#pricing-rule-and-bound)
3. [Why this option](#why-this-option)
4. [Stage A scope](#stage-a-scope)
5. [W9 acceptance corrections](#w9-acceptance-corrections)
6. [Records and remaining work](#records-and-remaining-work)

The sections distinguish policy, implementation work and completion evidence. The council records are included so the reasoning and contrary arguments remain inspectable.

## Ruling and authority

The chosen policy is `bounded_logical_bytes`. Session-local ADR-0001 (`council/adrs/adr-0001.md` in the archived record) records the delegated ruling, alternatives and consequences. This identifier belongs only to this standalone consultation; it must be assigned or reconciled with the actual upstream ADR sequence before integration.

Two fresh advisers reviewed the same frozen ADR JSON, whose SHA-256 is `935ee31b987c2da896a08bec7cf098349717d3313db662305087cf4952fa49bf`, plus the same contextual packet. Both recommended the bounded logical-byte option; the ruling is based on their reasons, not a vote count. All 17 substantive findings were preserved and adopted. No target tests, current compiler/Echo sources, or new runtime prices were independently examined in this consultation.

The strongest opposing argument is accepted as valid: declared-maximum pricing preserves C1 and is simpler to implement and audit. The choice here favors charging the logical payload actually delivered while retaining conservative admission. It is a policy preference, not a proof that the other option is incorrect or unsafe.

## Pricing rule and bound

For a successful typed Bytes read, let `n` be the number of payload bytes produced by that logical read event, `M` its authoritative admitted maximum, `a > 0` the fixed lookup fee and `b > 0` the price per payload byte. Coefficients are versioned integers in the selected charge unit; their exact numerical values remain Stage B work.

The rule is `C_read = a + b*n`, with `0 <= n <= M`, and the upper envelope is `U_read = a + b*M`. Because `b` is nonnegative and `n <= M`, the read charge cannot exceed that envelope. Whole-plan soundness still requires the compiler's event inventory, multiplicities and structural bound calculation; this inequality alone does not establish it.

The outcomes in Table 1 identify the intended charge boundary without inventing new runtime failure codes.

| Situation | Read charge and boundary |
| --- | --- |
| Successful typed read of n payload bytes | `a + b*n`, measured at the read's own logical result |
| Successful empty Bytes value | `a` |
| An attempted read returning the profile's missing or wrong-type failure | `a`, because no payload value was produced; preserve the specified failure and absent/present dependency |
| Read inactive because its branch or prerequisite prevents it from firing | Zero, because no logical read event occurs |
| Successful read followed by a failed comparison/require or other whole-operation failure | Retain the read's full `a + b*n`; downstream failure does not refund earlier semantic work |
| Stored value exceeds M | Never accept a successful `n > M` result under that bound; the exact language-failure versus violation classification, precedence, dependency and charge must be specified before complete tariff publication |

*Table 1. Pricing applies to logical read events. It does not prescribe an unprovided error code or claim that size validation is implemented.*

Logical payload bytes exclude physical block reads, storage compression, cache misses, buffer capacity, transport/address/type framing and speculative work. For Bytes, the size is the value's raw payload length. Any later extension to another value type needs an explicit size definition. Two active reads of the same five-byte value incur two read charges even if they share one physical fetch and contribute one deduplicated read dependency.

Every admitted read needs a finite, authoritative M and bounded validation. Checked arithmetic must reject overflow or missing prices when calculating a bound. Returning an oversized payload and noticing the violated bound afterwards does not establish safe enforcement; do not materialize or decompress an unbounded value before applying the required limit.

The successor must explicitly replace C1's static-size-only restriction and clarify the old statement that a failing primitive costs the same as a succeeding one. A suitable normative direction is: the tariff defines a pure cost function of named semantic events, declared static facts and specified logical operand/result measures; every admitted event has a statically established upper envelope over all allowed inputs; timing, scheduling and physical execution strategy cannot affect the charge. Complete numerical constants and failure boundaries must accompany the published rule.

The required relationship stays `C_oracle = C_Echo = C_specified <= U_compiler <= B`, once each equality/inequality is supported for the chosen witness. The compiler's U is a bound, not a prediction of the actual payload length. For n=5 and M=64, the read contributes `a+5*b` to actual charge and `a+64*b` to the bound. Changing to delivered-byte pricing therefore does not by itself lower the admission requirement for a plan whose M remains large.

## Why this option

All credible alternatives were considered in the frozen request. Table 2 records the deciding trade-off without presenting a preference as a correctness theorem.

| Option | Merit | Reason for this ruling |
| --- | --- | --- |
| Declared maximum | Preserves C1 and gives a known per-site event price before the lookup | Sound, but charges a small logical value as the maximum capacity; not the chosen billing policy |
| Bounded logical payload plus lookup fee | Tracks the defined logical result while retaining a static upper envelope | Selected, with the explicit validation, versioning and conformance obligations recorded here |
| Retain flat five in version 1 | Keeps existing pricing and avoids a new size-dependent proof obligation | Remains valid for that named version, but does not settle the requested successor pricing policy |
| Logical bytes with no lookup fee | Simple per-byte formula | Makes empty/missing lookup events zero-priced; the chosen policy charges attempts, without claiming zero-price lookups necessarily constitute an exploit |

*Table 2. The rejected alternatives remain understandable and traceable. No benchmark or security experiment was performed to rank them.*

The named `ambyte-oracle-tariff/1` remains unchanged. A successor `ambyte-tariff/2` must publish exact coefficients and the complete applicable event schedule; it must not inherit current Echo counters merely because they already exist. Measurements can inform the choice but do not define the standard automatically.

## Stage A scope

Stage A may proceed now as the narrow representation and evidence slice. Pin the current compiler, Echo and Unit-corrected oracle revisions, preserve the actual emitted package and its digest, and use the following boundaries.

| Permitted work | Required boundary |
| --- | --- |
| Add Bytes and typed-address support to the oracle for the witness | Specify identities and representation; reject unsupported cases and lossy coercions; do not silently extend an old semantic/encoding version |
| Build a narrow translator from the preserved compiler artifact | Preserve source occurrences, charged semantic events, bounds and version metadata instead of normalizing away discrepancies |
| Capture Echo's exact standalone meter behavior | Record actual event/counter semantics and raw outputs; do not relabel it as the new Ambyte charge without conformance evidence |
| Assemble expected observations and mutants | Calculate expectations independently from the chosen standard and test actual observed fields |
| Assess compiler bound evidence | Distinguish a declared ceiling, an independently calculated reference bound and a compiler-computed bound |

*Table 3. Stage A authorization enables useful work without attributing scheduler or complete compiler conformance to a standalone evaluator.*

Adding Bytes and typed addresses is not solely a tariff change. Plan/primitive/observation versions, byte encoding, typed-address equality and ordering, failure identity and hashing all need an explicit supported profile. A tariff bump alone does not define new encoding tags. No compiler code or scheduler/admission redesign is performed or implicitly authorized by this consultation; those remain the plan's separately identified work.

If the compiler already computes and validates U but omits it from the package, emitting it repairs an evidence/interface gap. If it only copies B, an actual bound-calculation/admission obligation is missing. Stage A should establish which case applies and label any interim `U_reference` accurately.

## W9 acceptance corrections

Keep the five-byte `node-atom-read` integration witness. Strengthen its evidence so it distinguishes the intended cost rule and actually reaches each proposed mutant.

| Check | Required discriminator |
| --- | --- |
| Delivered length versus declared maximum | Hold M=8 fixed and test n=1 and n=5; actual read charge differs by `4*b` while the read bound stays fixed |
| Declared maximum versus actual charge | Hold n=5 fixed and change M from 8 to 16; actual read charge stays fixed while the bound changes |
| Charge-only mutant | Change only actual charge, keep it below U using a slack case, preserve other primitive observation fields and recompute the derived digest consistently |
| Dependency identity | Put identical payloads at two distinct typed addresses; the wrong-address read can return the same bytes and count while failing the dependency assertion |
| Missing-atom code mutant | Execute an absent-address case; the successful five-byte case cannot reach this defect |
| Attempt and size boundaries | Cover empty success, missing, applicable type failure, exactly M and the selected oversize rule |
| Optimization and failure accounting | Compare cache/storage paths, repeated semantic reads and a successful read followed by a failed guard |

*Table 4. These vectors discriminate policies and individual observation fields. They are proposed tests, not executed results.*

A single five-byte value can accidentally make a flat charge of five equal a one-unit-per-byte charge. Likewise, if M=n=5, maximum-based and delivered-based formulas coincide. Record the first result as observed; do not promise a RED result or choose coefficients to manufacture one. Deliberate mutation calibration and reproduction of an existing runtime disagreement are distinct evidence.

Derive the whole expected charge from the actual semantic event inventory. One read, one comparison and one require may not be the entire artifact; constants, calls and structural events may also be charged. Backend instructions are not automatically semantic events. Missing-read cases need their own inventory because dependent comparison/require events may become inactive while independent strict events remain active.

The read-dependency list must come from actual logical execution. A read count, a known fixture address or a translator's predicted access cannot substitute for Echo's observed dependency set. An instrumentation layer is acceptable when it observes the actual logical accessor and states its coverage. Until this field and compiler U are supported, report partial standalone evidence precisely. Even complete standalone equality does not establish scheduler admission or tick execution.

## Records and remaining work

The decision ledger (`council/decisions-ledger.md` in the archived record) records the adopted policy and five open implementation actions. The exercise is closed only for the delegated policy choice; no action has been marked implemented. The generated record passed its integrity and completion checks. The complete frozen round, original counsel, normalized findings, dispositions and helper log are preserved in this archive.

The source copies in the archived record's `evidence/` folder identify the historical contract used for reasoning. Newer compiler/Echo behavior and the Unit fix came from the user's report. No current source identity, emitted package, numerical Echo price, runtime execution or performance claim has been invented. The local ADR number must be reconciled upstream before integration, and the old returned Git bundle has not been modified.

Stage A can start with the pricing basis settled. Stage B must pin the numerical schedule and finish the specified boundary rules before any complete `ambyte-tariff/2` conformance claim.

**Stage B is decided.** [The prices and boundary rules of `ambyte-tariff/2`](./ambyte-tariff-2-decision.md) (2026-11-29) refines this decision: it fixes `a = 5`, `b = 1`, the rest of the schedule, and the rule for a stored value longer than `M`. This record stays authoritative for the form of the read price.
