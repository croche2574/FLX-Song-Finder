# PROPOSAL_FORMAT — the standard format for all proposal files

This document is the single normative source for the format of every
proposal file in this project. Operational guides carry condensed
operational copies; on any conflict, this document wins.

Instantiated from the New Project Template on 2026-12-28 (the
source standard was adopted 2026-12-03 in the "AI in PLM Provider
Landscape" project — `proposals/approved/proposal-format-standard-
2026-12-03.md` there; precedent files named below live in that
project).

## 1. Applies to

Two kinds of proposal files — one standard, two profiles:

- **Profile 1 — non-run proposals**: `proposals/<topic-slug>-YYYY-MM-DD.md`
  — changes, audits, and reviews not tied to a work run.
- **Profile 2 — per-run improvement proposals**:
  `<run-state-folder>/improvement-proposals-<run-date>.md` — written
  at the end of every work run, once the project has a run system.
  They are run findings, not profile-1 proposals: they stay in their
  own run state folder and are consumed by the next run.

## 2. The format — profile 1 (non-run proposals)

### Header — H1 plus exactly three lines

```
# Proposal: <descriptive title>
Date: YYYY-MM-DD
Status: **PROPOSED** — nothing applied
Applies to: <files touched>
```

### Required sections — numbered `##`, fixed relative order

1. `## 1. Problem` — what is wrong or missing; a concrete example where
   one exists.
2. `## 2. Evidence (measured <date>, not estimated)` — the measurements
   behind the problem; every number names its producing artifact and date.
3. `## 3. Proposal` — items `**P<n> — <imperative title> (~size)**`, each
   stating what changes and where; size/LOC estimates where estimable.
4. `## Verification plan` — numbered, executable steps.
5. `## Risks and edge cases` — one bold lead per risk.
6. `## Scope and effort` — new / modified / regenerated / assessed-
   unchanged, total effort, and the explicit sequencing line ("Suggested
   sequencing: P1 → P2 → …, one logged pass").

Sections must exist but may be short — the rule is order and status
discipline, not length.

### Optional topic sections

Root causes, Expected results, support-changes assessments, domain specs,
or any other topic section may be inserted between the required sections,
renumbering sequentially. Required section titles and their relative order
never change.

## 3. The format — profile 2 (per-run improvement proposals)

The seven-rule standard (adopted 2026-12-01 in the source project;
rules 4–5 amended 2026-12-03 for readability — paragraph blocks → bold
run-in headers + list form):

1. H1: `# Improvement proposals — <run-state-folder> (<MODE>) — <run date>`.
2. A `Status:` line directly under the H1 — the file's current state
   (PROPOSED / in review / ACCEPTED / implemented), kept current as items
   are decided; a one-line note when item IDs were renumbered or map to
   earlier labels.
3. One `## P<n> (<SEVERITY>) — <short title>` section per item, numbered
   in file order; SEVERITY ∈ HIGH | MED | LOW — HIGH: correctness risk or
   near-miss; MED: reliability or efficiency; LOW: ergonomics or
   bookkeeping.
4. Item body: part-based with bold run-in headers, every part in numbered
   or bullet list form — no paragraph blocks:
   - `**WHAT HAPPENED:**` bullets — what happened in this run, each bullet
     carrying its measured evidence (dates, counts, artifact names);
   - `**PROPOSAL:**` bullets — the change requested (numbered when it has
     multiple parts), never folded into the narrative.
5. On approval/implementation, append an `**APPLIED <date> —**` part to
   the item — bullets for what changed and where, plus a final
   `**Verified:**` bullet naming the check performed; update the `Status:`
   line; the PROPOSAL part is never rewritten afterwards.
6. Cross-cutting reviews and schema options may be added as additional
   `## …` sections, with a `STATUS (<date>)` note recording the operator
   decision.
7. Propose, don't apply: no item is implemented without operator approval
   (standing run-contract rule).

## 4. The common core (both profiles)

- **Status discipline** — one `Status:` line directly under the H1, kept
  current as items are decided; vocabulary PROPOSED → DECIDED / ACCEPTED →
  APPLIED / implemented, with the date and a one-line note. Decisions are
  recorded BEFORE anything is applied (USER_GUIDE's proposal-approval
  protocol). The proposal text is never rewritten afterwards — outcomes
  are appended.
- **Async-verification close-out** — a proposal whose verification depends
  on an artifact that lands after the implementing session ends (a cron
  run, a delegated session) records in its Status line the pending
  artifact and where it lands; the session that obtained the approval owns
  the close-out. When the artifact lands successfully, any session that
  finds the pending proposal closes it: Status → APPLIED, and the move to
  `proposals/approved/` proceeds under the operator's existing ACCEPTED
  approval (no second approval for the move itself, unless the operator
  withheld it). A cron job never edits `proposals/` — its final response
  (where not suppressed) names close-out candidates instead.
- **Evidence discipline** — measured, not estimated: every number names
  its producing artifact and date.
- **Numbered items, short imperative titles** — one section/item per
  change, `P<n>` in file order.
- **A verification story for every change** — a Verification plan section
  (profile 1) or a `Verified:` clause (profile 2).
- **Propose, don't apply** — no item is implemented without operator
  approval.

## 5. Filenames

- Non-run: `proposals/<topic-slug>-YYYY-MM-DD.md` — kebab-case topic slug,
  date-suffixed (the proposal date, America/New_York).
- Per-run: `<run-state-folder>/improvement-proposals-<run-date>.md`.

## 6. Precedence and scope of effect

This document is the single normative source; operational summaries in
guides defer to it on conflict. Existing proposal files are NOT
reformatted (versioned-artifact spirit — same rule reports get); the
standard binds new files from adoption forward.

Exemplars (source project, `/workspace/AI in PLM Project/`):
- Profile 1: `proposals/approved/reports-guide-2026-12-03.md`,
  `proposals/approved/diff-row-identity-2026-12-02.md`.
- Profile 2:
  `refresh/scripts/state-2026-12-01-1249/improvement-proposals-2026-12-01.md`.