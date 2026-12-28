# proposals/ — the proposal system

The home for every proposal that is not tied to a run state folder:
dated code/toolchain reviews, prompt- and guide-level proposals, and
all future non-run proposals.

## What belongs here

- A proposal is a written request to change the project's rules,
  behavior, or configuration (prompts, guides, scripts, cron-job
  behavior, report rules) — or an audit/review whose findings need an
  operator decision (e.g. the deliverable of `Run a structural
  review`).
- Operational work (run calls, deliverable generation under
  documented conventions) is NOT a proposal — it is direct execution
  (command classification: AGENT_GUIDE §3).
- Per-run `improvement-proposals-*.md` files are run findings, not
  proposals in this folder: they stay in their own run state folder
  (PROPOSAL_FORMAT.md profile 2).

## File naming

`<topic-slug>-YYYY-MM-DD.md` — kebab-case topic slug, date-suffixed
with the proposal date (America/New_York). Dated reviews follow the same
pattern, e.g. `CODE_REVIEW_2026-11-17.md`.

## Format

Every proposal file follows `../PROPOSAL_FORMAT.md` (profile 1 for
this folder). The skeleton:

```
# Proposal: <descriptive title>
Date: YYYY-MM-DD
Status: **PROPOSED** — nothing applied
Applies to: <files touched>

## 1. Problem
## 2. Evidence (measured <date>, not estimated)
## 3. Proposal            (items **P<n> — <imperative title> (~size)**)
## Verification plan
## Risks and edge cases
## Scope and effort
```

## Lifecycle

1. **PROPOSED** — written, nothing applied. Open questions carry
   recommendations.
2. Operator reviews (`Review the proposal`) and decides
   (`Approve the proposal` — picked options or inline decisions like
   "approve — Q1(b), Q2(a)"). Decisions are recorded in the Status
   header BEFORE anything is applied.
3. **DECIDED / ACCEPTED** — decisions recorded; implementation
   follows in a separate logged pass.
4. **APPLIED <date>** — implemented and verified; the file moves to
   `approved/` (operator-directed; policy:
   `approved/approved-folder-policy.md`). The close-out — Status
   update + move — is part of implementing the accepted decision
   unless the operator withheld the move.
5. Async-verification close-out: if verification depends on an
   artifact that lands after the implementing session ends (a cron
   run, a delegated session), the Status line names the pending
   artifact and where it lands; any session that finds the pending
   proposal closes it when the artifact lands (PROPOSAL_FORMAT §4).
   A cron job never edits `proposals/` — it names close-out
   candidates in its final response instead.

## Rules of thumb

- Nothing is applied before approval. While pending, a proposal can
  be read, amended, or rejected.
- Proposal text is never rewritten after decision — outcomes are
  appended.
- Evidence is measured, not estimated; every number names its
  producing artifact and date.
- One proposal per topic; related items ride as P1, P2, … with a
  suggested sequencing line.