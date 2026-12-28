# Daily work-hours estimate — 2026-12-28 → 2026-12-28

Project: "Song Finder" (`/workspace/Song Finder`)
Compiled: 2026-12-28 (instantiation)
Updated: 2026-12-28 (instantiation — no daily rows yet)

Companion to `01-timeline-prompts-and-procedure.md` (the narrative
timeline, used here as the starting point for *what* was done each
day). This report estimates *how many hours of work* were done on each
calendar day (America/New_York — the operator's timezone; file timestamps
in the container are UTC and were converted).

## Method

Three independent signals were combined; no single one is sufficient.
(The source project's report 04 §Method is the worked model — adapt it
as the project's artifacts take shape.)

1. **Conversation DB (primary).** The LCM history database holds the
   project sessions (user prompts, assistant turns, tool calls).
   *Active time* per day is the sum of gaps between consecutive
   messages, each gap capped at 10 minutes. The DB is instance-wide,
   so reads are PROJECT-SCOPED: build the project session set first
   (messages referencing `/workspace/Song Finder` or the project's
   work-product name) and analyze ONLY those sessions — activity
   figures come from project sessions only; days with no project
   session get measured = —.
2. **Run spans (upper bound).** Each run's state folder and dated
   output carry first/last timestamps; a run's span bounds its work
   from above (once the project has a run system).
3. **File-mtime bursts (pre-LCM days only).** For days before the DB
   covers the project, the state folders' / outputs' file write bursts
   anchor what actually ran when.

Known biases, stated up front:

- Message bursts share timestamps, so *measured* active time is a
  lower bound on agent busy time.
- One long network fetch inside a tool call appears as a single capped
  gap, so fetch-heavy days are under-measured.
- "Hours of work" here = agent + operator session work; the operator's
  own time is a small fraction of it.
- Several runs cross local midnight; work is attributed to the day on
  which each hour actually elapsed.

## Daily estimates

Point estimate ± range. "Span" is the first→last recorded activity
window for the day (upper bound on the day's work). "Measured" is the
gap-capped active time from the conversation DB (— where it does not
cover the day). No rows yet — the daily append begins with the first
day of project work.

| Day | Est. h | Range | Span (America/New_York) | Measured | What happened (report 01 + artifacts) |
|---|---|---|---|---|---|

## Subtotals

No rows yet. When the daily table grows, this section carries the
phase rows and the Total row, and must equal the daily table's sums
(REPORTS_GUIDE §5 derived-section sync — recompute on every append).

| Phase (report 01) | Days | Est. h |
|---|---|---|

## Observations

No observations yet — add a bullet only where measured material makes
one worth stating (never fabricate).

## Sources

- Conversation DB (`/root/.hermes/lcm.db`): project-scoped session set
  and per-day active time (snapshot at this update; the DB is live and
  grows with every session).
- Git history: commit count and date range (snapshot at this update).
- (Add the project's run-state folders, dated outputs, and logs as
  they come into existence.)