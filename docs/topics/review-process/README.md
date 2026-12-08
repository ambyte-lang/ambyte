# Review Process Topic

Status: current workflow contract.

Ambyte treats pull request review as part of claim integrity. A merge decision
must not silently convert a review-tool outage into approval. The structured
policy lives in [`policy.toml`](./policy.toml). [REVIEW-REQ-001]

## Bot Review Policy

> **Temporary relaxation (owner rulings 2026-12-07).** Until the owner
> reinstates it, a CodeRabbit approval is not required to merge. See the Pull
> Request Review Policy in `AGENTS.md` for the gate that applies now. The text
> below describes the policy before the relaxation and is kept for history.
> `policy.toml` and `test-plan.md` carry the temporary rule (REVIEW-REQ-005).

CodeRabbit is the primary review bot. When CodeRabbit is actively reviewing, its
approval is required before merge. Actionable CodeRabbit feedback is handled the
same way as other review feedback: verify the finding, fix valid issues with
RED/GREEN evidence when behavior changes, and resolve the review thread only
after the fix lands. [REVIEW-REQ-001]

When CodeRabbit cannot review because it is rate limited, out of credits, or
reports insufficient usage credits, the reviewer must request an alternate bot
review by posting:

```text
@codex review please
```

The reviewer then waits for the alternate review response before treating the
pull request as merge-ready. [REVIEW-REQ-002] [REVIEW-REQ-003]

The goal is at least one automated or human reviewer beyond the author. A credit
or rate-limit failure is not approval. If no alternate bot responds, the pull
request remains blocked until an explicit maintainer decision overrides the
review-bot gate. [REVIEW-REQ-004]

## Merge Readiness

**While the temporary relaxation lasts (REVIEW-REQ-005), merge needs, all at the
exact head:**

- every required CI check is green;
- there are zero unresolved review threads;
- a fresh-context Baker Street review is READY;
- the safety review is SAFE TO MERGE;
- the footprint is posted;
- the local release or behavior gates have passed for the change type.

CodeRabbit is still requested. The window starts when the request comment is
posted at the head being merged; a later push restarts it. If CodeRabbit posts a review at any time before merge, including after
the window, that review binds, and a CHANGES_REQUESTED review blocks the merge
until it is resolved. A partial review it posts still binds. A rate-limit or
no-credits reply is not a review and counts as silence. If CodeRabbit stays silent for one 20-minute window, the
merge may proceed and the pull request records "CodeRabbit unavailable;
requirement relaxed by owner ruling 2026-12-07".

The checklist below is the policy before the relaxation. It is suspended while
REVIEW-REQ-005 applies, and kept for history.

Before merge (suspended):

- required CI is green;
- there are zero unresolved blocking review threads;
- CodeRabbit has approved, or CodeRabbit is unavailable and the alternate bot
  review request has received a response;
- no required review is converted from unavailable to approved without a
  recorded maintainer decision;
- local release or behavior gates have passed for the change type.

The verification matrix is tracked in [test-plan.md](./test-plan.md).
