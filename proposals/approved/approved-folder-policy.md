# Policy: the approved/ folder and the move convention

Status: **APPLIED** (instantiated into the New Project Template from
the source project's
`proposals/approved/approved-folder-policy-2026-12-06.md`, adopted
there 2026-12-06)

## The rule

A proposal moves into `proposals/approved/` when **all** of the
following are true:

1. Its `Status:` line reads `APPLIED <date>` (or a variant that
   unambiguously signals completion, e.g. `INVESTIGATION — parts X
   and Y APPLIED`).
2. The implementation commit(s) exist in git history.
3. The operator has not requested further amendments or follow-up
   work on the same topic.

The move is **operator-directed** (the agent proposes the move; the
operator approves it, or the operator performs it directly). The
agent does not auto-move files on its own initiative.

The close-out — correcting the Status line and performing the move —
is part of implementing the operator's ACCEPTED decision, unless the
operator explicitly withheld the move.

A proposal whose verification depends on an artifact that lands after
the implementing session ends (a cron run, a delegated session)
records in its Status line the pending artifact and where it lands;
when the artifact lands successfully, any session that finds the
pending proposal closes it under the operator's existing approval
(PROPOSAL_FORMAT §4, async-verification close-out).

## What stays in `proposals/` root

- PROPOSED / DECIDED / ACCEPTED proposals awaiting implementation.
- Research notes and reviews that are not proposals (e.g. a
  `CODE_REVIEW_*.md` until its findings become proposals).
- Investigations with undecided remainder options.

## References

- Lifecycle summary: `../README.md` and `../../USER_GUIDE.md`
  ("Reviewing and approving proposals").
- Format standard: `../../PROPOSAL_FORMAT.md`.