# Review Process Test Plan

Status: current verification design for pull request review policy.

## Scope

In scope:

- the temporary CodeRabbit relaxation (REVIEW-REQ-005), which suspends the next four items while it lasts;
- primary CodeRabbit review requirement when CodeRabbit is actively reviewing;
- alternate bot review request when CodeRabbit is rate limited or out of
  credits;
- waiting for the alternate review response before merge readiness;
- blocking merge when no reviewer has responded unless a maintainer explicitly
  overrides the gate.

Out of scope:

- live GitHub review state;
- branch-protection administration;
- requiring a specific paid review-bot plan;
- treating policy rows as a substitute for behavior tests.

## Requirements

| ID | Status | Requirement | Source |
| --- | --- | --- | --- |
| REVIEW-REQ-001 | implemented | When CodeRabbit is actively reviewing, CodeRabbit approval is required before merge. Suspended by REVIEW-REQ-005 while it applies. | docs/topics/review-process/policy.toml |
| REVIEW-REQ-002 | implemented | When CodeRabbit is rate limited, out of credits, or reports insufficient usage credits, the reviewer requests alternate bot review with `@codex review please`. Suspended by REVIEW-REQ-005 while it applies. | docs/topics/review-process/policy.toml |
| REVIEW-REQ-003 | implemented | Alternate bot fallback requires waiting for the alternate review response before merge readiness. Suspended by REVIEW-REQ-005 while it applies. | docs/topics/review-process/policy.toml |
| REVIEW-REQ-004 | implemented | A pull request without CodeRabbit approval or fallback review response remains blocked unless a maintainer explicitly overrides the review-bot gate. Suspended by REVIEW-REQ-005 while it applies. | docs/topics/review-process/policy.toml |
| REVIEW-REQ-005 | implemented | TEMPORARY. Requests use the comment `@coderabbitai review` on a ready pull request at the merge head; a push needs a new request; a partial review binds but does not end the wait; an in-progress review gets 20 more minutes; CHANGES_REQUESTED is cleared only by a later non-blocking review at the head or a recorded maintainer dismissal; a rate-limit reply is silence but the window still runs in full; a review after the window binds; the silence record names the head, request and time. Until the owner reinstates the requirement, CodeRabbit is requested but its approval is not required. Any review it posts binds, and a CHANGES_REQUESTED review blocks merge until resolved. Silence for one 20-minute window after a request allows the merge, and the pull request records "CodeRabbit unavailable; requirement relaxed by owner ruling 2026-12-07". REVIEW-REQ-001 to REVIEW-REQ-004 keep their text for history and are suspended while this applies. | docs/topics/review-process/policy.toml |

## Fixtures

| Fixture | Purpose | Oracle |
| --- | --- | --- |
| docs/topics/review-process/policy.toml | Structured review-bot fallback policy and its temporary relaxation. | The xtask regressions check bot, fallback, response, and blocked-merge fields, and the relaxation table. |

## Test Cases

| ID | Status | Category | Requirement | Oracle | Evidence | Fixtures | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| REVIEW-TP-001 | implemented | Policy guard | REVIEW-REQ-001, REVIEW-REQ-002, REVIEW-REQ-003, REVIEW-REQ-004 | Structured review policy names CodeRabbit as primary, enumerates unavailable states, requires `@codex review please`, requires fallback response before merge, and blocks merge without review. | review_bot_fallback_policy_is_structured | docs/topics/review-process/policy.toml | Tests structured policy, not PR prose or live GitHub state. |
| REVIEW-TP-002 | implemented | Policy guard | REVIEW-REQ-005 | `[review_bots_relaxation]` is temporary, requests CodeRabbit, does not require its approval, makes a posted review binding, blocks on CHANGES_REQUESTED, allows the merge after one 20-minute silent window, lists the required gates, records the request and edge-case rules, and needs an owner decision to reinstate. | review_bot_requirement_is_temporarily_relaxed | docs/topics/review-process/policy.toml | Tests structured policy, not live GitHub state. |

## Determinism Obligations

- The implemented check reads a checked-in structured policy file.
- The check does not query live GitHub review state or bot availability.
- Human operators still verify the actual PR state at merge time.

## Open Gaps

- No local tool automates the request comment and wait cycle yet (suspended fallback cycle included).
