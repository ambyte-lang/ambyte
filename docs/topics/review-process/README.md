# Review Process Topic

Status: current workflow contract.

Ambyte treats pull request review as part of claim integrity. A merge decision
must not silently convert a review-tool outage into approval, except under the
temporary relaxation below, which records the silence instead. The structured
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

CodeRabbit is still requested: post the comment `@coderabbitai review` on
the pull request once it is ready for review (not a draft), at the head being
merged. An automatic review on push does not replace that comment. A push needs
a new request, and the 20-minute window starts when that comment is posted.

- Any review CodeRabbit posts binds at any time before merge, including after
  the window: fix or adjudicate its findings.
- A CHANGES_REQUESTED review blocks the merge until it is resolved. Resolved
  means a later full CodeRabbit review at the merge head that is neither
  partial nor CHANGES_REQUESTED, or the owner's own dismissal recorded on the
  pull request with a reason. A partial or skipped review does not resolve it,
  an agent cannot dismiss it, and adjudicating a finding alone does not
  resolve it, and a CHANGES_REQUESTED
  review on an earlier head stays binding after a push until it is resolved.
- A partial review (one whose text says it is partial, incomplete or skipped)
  binds too, so its findings are fixed or adjudicated. It is not the full
  review, so it does not end the wait: if nothing more arrives, the window
  still ends 20 minutes after the request.
- A review is in progress while CodeRabbit's check on the head is pending or
  its summary comment says it is reviewing. If one is in progress when the
  window ends, it is not silence. Wait up to
  20 more minutes for it, then treat it as silence.
- A rate-limit or no-credits reply is not a review and counts as silence, but
  the window still runs its full 20 minutes from the request.
- If CodeRabbit stays silent for one window, the merge may proceed. The pull
  request then records, in its body or a comment, "CodeRabbit unavailable;
  requirement relaxed by owner ruling 2026-12-07" with the head SHA, the request
  comment link and the request time.

"Every required CI check green" means every CI check on the head except
CodeRabbit's own check, none pending or failed; CodeRabbit's check is governed
by the rules above. "Zero unresolved threads" means every unresolved review thread,
blocking or not. The request, push, partial-review, in-progress, rate-limit, record,
CHANGES_REQUESTED-resolution and after-window rules above are clarifications of
the ruling, and the local release or
behavior gates are kept from the earlier checklist; they add no other gate.
The ruling is recorded on ambyte-lang/ambyte#519. Only the owner's
reinstatement ends this relaxation. The owner's conditions for reinstating
(recorded on #519): at least 3 days and 10 substantive reviews of eligible
pull requests, incremental reviews covering updated revisions, blocking
findings preventing approval, nothing missing, skipped or failed counted as
success, and the owner's explicit approval.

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
