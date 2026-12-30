# Daily work-hours estimate — 2026-12-28 → 2026-12-29

Project: "Song Finder" (`/workspace/Song Finder`)
Compiled: 2026-12-28 (instantiation)
Updated: 2026-12-29 (daily append — added the 2026-12-29 row)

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
   session get measured = —. For cron sessions (source `cron`), the
   `timestamp` field is a batch ingestion time shared by the whole
   session; their per-message time base is `observed_at` (host
   message timestamp) — the 2026-12-29 row measured the
   reports-daily-append cron run on that basis.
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
cover the day). The daily append begins with the first day of project
work (2026-12-28).

| Day | Est. h | Range | Span (America/New_York) | Measured | What happened (report 01 + artifacts) |
|---|---|---|---|---|---|
| 2026-12-28 | 8 | 7–10 | 00:49→23:55 | 6.71 h | Instantiation (governance: proposals, reports 01/04, daily-append cron, structural review, command classification) then the first full build in one day — research notes, Rust/libadwaita scaffold (compiles clean), on-device test plan, GitHub repo + push, SSH on-device builds, capture backend (libpulse-simple → parec subprocess), mic-gate diagnostics / gain / threshold calibration, recognition switched AcoustID → AudD (mid-song capable), now-playing notification fixes, app icon + launcher, Phosh quick-settings plugin, background service. 26 commits (all author-dated 2026-12-28 NY); project session `local-81f2b7f4c0…`: 964 messages, 04:06→23:29 EST. Est. = measured lower bound + under-measurement allowance; span = git author-date window (upper bound; the 00:49 baseline stamp is a provenance artifact — see Observations). |
| 2026-12-29 | 11 | 10–13 | 00:01→23:32 | 9.91 h | On-device iteration day, operator-driven from the phone (FuriOS FLX, SSH build/verify cycles): QS-plugin launch fixes (per-user .desktop resolution), .deb packaging (app + Phosh tile; clean apt remove), README update, FuriOS glass-theme detect-and-restart (watcher persistence, D-Bus single-instance, headless restart, no focus steal), JSON export + confirm-before-clear, on-device benchmark + code review → AudD call reduction + cleanup; late-night fingerprint-research thread opens. 14 commits (02:42→22:35 EST, incl. the 02:42 reports-append cron commit). Sessions: main `local-81f2b7f4c0…` 805 msgs 00:15→23:32 EST (measured 7.19 h) + reports-cron run `local-77438a60…` 68 msgs 00:01→02:48 EST (measured 2.72 h — the daily-append job itself, meta work); merged-stream measurement agrees (9.91 h / 873 msgs). Est. = measured lower bound + under-measurement allowance; span = first→last recorded activity (the cron run opens the day at 00:01; the main session's 00:15 burst shares an ingestion timestamp — see Method biases). |

## Subtotals

Phase rows and the Total row; must equal the daily table's sums
(REPORTS_GUIDE §5 derived-section sync — recomputed on every append).
The 2026-12-28 row covers instantiation plus the full first build;
report 01 names only Phase 0 (instantiation) for that date, so the row
is keyed to it — the phase split follows as report 01's timeline grows.
The 2026-12-29 row is keyed to Phase 1 (on-device iteration and
packaging), which report 01 names for that date.

| Phase (report 01) | Days | Est. h |
|---|---|---|
| Phase 0 — instantiation (2026-12-28) | 1 | 8.0 |
| Phase 1 — on-device iteration and packaging (2026-12-29) | 1 | 11.0 |
| **Total** | **2** | **19.0** |

## Observations

- The session-set heuristic over-matched on this first pass: the
  content LIKE query returned 4 sessions, but 3 (cardbox, Starminer,
  Aether work) touched "Song Finder" only incidentally — a workspace
  directory listing and the `gtk4-rs-phosh-app` skill text — and did
  no Song Finder work. Measured time comes from the one verified
  project session (`local-81f2b7f4c0…`, 964 messages on 2026-12-28);
  the raw 4-session set would give 13.39 h, mostly other projects'
  work. Later runs: verify candidate sessions actually did project
  work before counting them (REPORTS_GUIDE §5: work on other project
  folders never enters the reports).
- The baseline commit's author date (00:49 EST) predates the first
  recorded Song Finder session message (04:06 EST), and no DB session
  was active in between; the first three commits were re-committed
  2026-12-28 12:36:44 EST for authorship (CommitDate), preserving
  author dates. Treat 00:49 as a provenance artifact (clock skew at
  instantiation), not overnight work; the recorded work window starts
  04:06 EST.
- The second pass (2026-12-29 append) confirmed the heuristic still
  over-matches: the LIKE query returned 14 candidate sessions (the DB
  grew with sibling-project activity — cardbox, Starminer, Aether,
  qwen-squared sessions plus the evening's eight cron runs, all
  fired 12-28 23:55); 12 were excluded as other-project or
  non-project sessions with incidental name mentions (workspace
  listings, cron-job inventories, the `gtk4-rs-phosh-app` skill
  text). Verified project sessions: the main working session and the
  reports-daily-append cron run itself (meta work — the 2026-12-28
  append, committed 02:42). The run's 12-29 portion (00:01→02:48) is
  counted in the row above; its 12-28 tail (23:55→23:58, 9 messages)
  was not counted in the 2026-12-28 row.

## Sources

- Conversation DB (`/root/.hermes/lcm.db`): project-scoped session set
  and per-day active time (snapshot at this update; the DB is live and
  grows with every session). This update (2026-12-29 append): LIKE
  heuristic returned 14 candidate sessions; 2 verified as Song Finder
  working sessions — the main session (`local-81f2b7f4c0…`, 805
  messages on 2026-12-29, measured 7.19 h) and the reports-daily-append
  cron run (`local-77438a60…`, 68 messages on 2026-12-29, measured
  2.72 h on the observed_at time base); 12 excluded as other-project /
  non-project sessions with incidental name mentions (see
  Observations). The 2026-12-28 row's snapshot: 4 candidates, 1
  verified (`local-81f2b7f4c0…`, 964 messages, measured 6.71 h),
  3 excluded.
- Git history: 40 commits at this snapshot; 26 author-dated
  2026-12-28 (NY), 00:49:52 → 23:55:33 EST (first three re-committed
  2026-12-28 12:36:44 EST for authorship, author dates preserved),
  and 14 author-dated 2026-12-29 (NY), 02:42:16 → 22:35:41 EST.
- (Add the project's run-state folders, dated outputs, and logs as
  they come into existence.)