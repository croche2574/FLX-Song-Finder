# Timeline — user prompts and the development of the procedure

Project: "Song Finder" (`/workspace/Song Finder`)
Compiled: 2026-12-28
Updated: 2026-12-28 (instantiation — no entries yet)

Sources for this timeline: git history, the append-only techniques log
(once the project has one), dated proposals (`proposals/`), per-run
state folders (once the project has a run system), and the conversation
history database (LCM). Note: the conversation DB was installed
part-way through most projects — prompts before its earliest recorded
message are reconstructed from the files, the logs, and the git
commits; reconstructed entries are marked (reconstructed). Verbatim
prompt text is quoted where it survives.

## Phase 0 — instantiation (2026-12-28)

- 2026-12-28 — Project instantiated from the New Project
  Template (`/workspace/New Project Template/`, creation guide
  `/workspace/PROJECT_CREATION_GUIDE.md`). Governance system in place:
  proposals (PROPOSAL_FORMAT.md), reports (REPORTS_GUIDE.md, living
  reports 01 + 04, daily-append cron job `reports-daily-append-song-finder`), the
  structural-review command, and the command classification. The
  working system (prompts, run guide, scripts, run state, outputs) is
  not built yet.

## How this report is maintained

Living document (REPORTS_GUIDE §5): the `reports-daily-append-song-finder` cron job
appends a dated entry for each day the project has material to report
— ANY day work was done, including tooling/meta work. Append-only;
never rewrite existing entries. As the project develops, add
`## Phase N — <theme> (<date range>)` sections and file dated entries
under them; the earliest phase sections may be folded forward as the
timeline grows.