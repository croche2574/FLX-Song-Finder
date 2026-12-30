# Timeline — user prompts and the development of the procedure

Project: "Song Finder" (`/workspace/Song Finder`)
Compiled: 2026-12-28
Updated: 2026-12-29 (daily append — Phase 1 added: 2026-12-29)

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

## Phase 1 — on-device iteration and packaging (2026-12-29)

- 2026-12-29 — First full on-device iteration day, operator-driven
  from the phone (FuriOS FLX) with SSH build/verify cycles against
  the device. The day's recorded activity opens at 00:01 (the
  reports-daily-append cron run, doing the 2026-12-28 append at
  02:42) and 00:15 (the main session continuing the QS-plugin /
  app-lifecycle root-cause work from the previous evening —
  long-press launch failing, app dying when windows close). The
  operator confirmed the launch symptom in the morning — "long
  press and notification tap don't do anything, drawer icon opens
  it" — and the plugin's desktop lookup was fixed to resolve the
  .desktop explicitly (user dir, then system). Packaging: "can the
  app and the plugin be packaged together for easy install?" → a
  .deb build (app + Phosh quick-settings tile), later made cleanly
  removable — "if apt remove is run will it clean up everything
  including the plugin for the menu toggle?" → apt remove now
  stops the app and removes the tile entry. README updated to the
  current design (AudD, background service, .deb). FuriOS glass
  theme support: "the version of phosh on the flx comes with a
  custom theme called glass. assess what would be needed to support
  glass" → detect-and-restart on theme change, iterated through
  GSettings watcher persistence, single-instance via D-Bus
  activation (stop duplicate pile-up), reopen without stealing
  focus, and a fully headless restart. JSON export of the
  identified list + confirm-before-clear added. Evening: an
  on-device benchmark with music playing (AudD call uniqueness +
  power use) and a full code review — "do your best to reduce the
  number of audd calls as much as possible" → AudD call reduction
  + thorough cleanup; log level defaults to info. Late night
  opened the next research thread — song-fingerprint embeddings, an
  open-source fingerprint database, chromaprint segment matching,
  position-in-song inference, and a playlist-fingerprint prototype
  ("grab all the fingerprints for this playlist and build a
  prototype using them"). 14 commits (02:42→22:35 EST, the first
  being the 02:42 reports-daily-append cron commit); project
  session `local-81f2b7f4c0…`: 805 messages 00:15→23:32 EST; the
  reports-daily-append cron run (12-28 23:55 → 12-29 02:48) did
  the day's first meta work (the 2026-12-28 append).

## How this report is maintained

Living document (REPORTS_GUIDE §5): the `reports-daily-append-song-finder` cron job
appends a dated entry for each day the project has material to report
— ANY day work was done, including tooling/meta work. Append-only;
never rewrite existing entries. As the project develops, add
`## Phase N — <theme> (<date range>)` sections and file dated entries
under them; the earliest phase sections may be folded forward as the
timeline grows.