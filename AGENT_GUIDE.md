# Agent guide — "Song Finder"

Read this before touching the project. It records the structure, the
rules, and the conventions so a new session does not have to re-derive
them. Last updated: 2026-12-28.

This file was instantiated from `/workspace/New Project Template/`
(see `/workspace/PROJECT_CREATION_GUIDE.md`). It is the agent's
entry point and a living document: keep it current whenever the
project's structure or rules change, and record decisions in the
current-state blocks instead of rewriting history.

## 1. What is in the project

Everything lives in `/workspace/Song Finder/`. Layout:

```
song-finder/
├── AGENT_GUIDE.md                      this file
├── USER_GUIDE.md                       operator quick-start: plain-language
│                                       structure, the command vocabulary,
│                                       example prompts, the proposal
│                                       approval protocol. Keep current
│                                       whenever functionality is added
├── PROPOSAL_FORMAT.md                  the normative format standard for all
│                                       proposal files
├── requirements.txt                    third-party pins for the auxiliary
│                                       tools (bootstrap: uv pip install -r
│                                       requirements.txt where uv is present,
│                                       else pip install -r requirements.txt)
├── proposals/                          ALL proposals not tied to a work run:
│   │                                   dated files (YYYY-MM-DD suffix), kebab-case
│   │                                   slugs, per PROPOSAL_FORMAT.md. Per-run
│   │                                   improvement-proposals-*.md files stay in
│   │                                   their own run state folder (profile 2)
│   └── approved/                       proposals whose Status is APPLIED — moved
│                                       here by operator direction after
│                                       implementation is confirmed
│                                       (policy: approved/approved-folder-policy.md)
├── reports/                            operator-facing reports
│   ├── REPORTS_GUIDE.md                the rules: what a report is, naming,
│   │                                   structure, living documents, markdown
│   │                                   subset, docx tooling
│   ├── 01-timeline-prompts-and-procedure.md   living report — daily append
│   ├── 04-daily-work-hours-estimate.md        living report — daily append
│   │                                   (one commit per day, cron job
│   │                                    reports-daily-append-song-finder, see cron/
│   │                                    reports-daily-append-prompt.txt)
│   └── dated-reports/                  generated stretch-of-time reports
│                                       (YYYY-MM-DD-to-YYYY-MM-DD-slug.md + docx twin)
├── scripts/
│   └── md_to_docx.py                   report docx converter (REPORTS_GUIDE §8)
├── cron/
│   └── reports-daily-append-prompt.txt the self-contained prompt of the daily
│                                       reports cron job (keep in sync with the
│                                       live job via cronjob_manage)
├── research/                           the evidence base: one cited, dated
│                                       topic per file (device target, AcoustID
│                                       API, detection strategies, Phosh
│                                       integration, empirical probes); index:
│                                       research/README.md
├── songfinder/                         the app: Rust + GTK4/libadwaita cargo
│   │                                   crate (requirements→design map:
│   │                                   root README.md)
│   ├── Cargo.toml, Cargo.lock         lockfile committed (application crate)
│   ├── data/                           GSettings schema (the toggle contract)
│   │                                   + .desktop entry
│   └── src/                            main.rs, app.rs (UI), settings.rs,
│                                       store.rs, notify.rs, netwatch.rs,
│                                       acoustid/ (web service client),
│                                       engine/ (capture, gate, fingerprint)
└── packaging/
    ├── install.sh                      per-user dev install (build + schema
    │                                   + autostart)
    └── phosh-plugin/                   quick-settings toggle plugin
                                        (TEMPLATE — finalize against the
                                        device's Phosh version)
```

| File | Role |
|---|---|
| `proposals/` | The home for every proposal that is not tied to a run state folder: dated code/toolchain reviews, prompt- and guide-level proposals, and all future non-run proposals — dated filenames, e.g. `CODE_REVIEW_2026-11-17.md`. New proposals follow `PROPOSAL_FORMAT.md` (profile 1). Proposals whose Status reaches APPLIED move to `proposals/approved/` (operator-directed; policy: `proposals/approved/approved-folder-policy.md`). Per-run `improvement-proposals-*.md` files are run findings, not profile-1 proposals: they stay in their own run state folder and are consumed by the next run. |
| `proposals/approved/` | Subfolder for proposals whose Status is APPLIED — moved here by operator direction after implementation is confirmed. Dated filenames unchanged; living-document references point here. |
| `PROPOSAL_FORMAT.md` | The normative format standard for ALL proposal files. Operational guides carry condensed copies that defer to it on conflict. Existing files are not reformatted when the standard changes; it binds new files from adoption forward. |
| `reports/` | Operator-facing reports: the living reports (markdown-only, appended daily — one commit per day, performed by the `reports-daily-append-song-finder` Hermes cron job) plus `dated-reports/` (generated stretch-of-time reports, md + docx twin). Governed by `reports/REPORTS_GUIDE.md`. |
| `scripts/md_to_docx.py` | Report docx converter; owner doc REPORTS_GUIDE §8. Deps pinned in `requirements.txt`. |
| `research/` | The evidence base behind the design: cited, dated findings per topic (device target, AcoustID API constraints, detection strategies, Phosh integration, empirical probes). Design decisions trace to a named finding; index: `research/README.md` (incl. open on-device questions). |
| `songfinder/` | The app itself: Rust cargo crate (GTK4/libadwaita UI, PipeWire capture, music gate, Chromaprint fingerprints via hand-rolled FFI, AcoustID client, SQLite store, libnotify notifier). Compile gate: `cd songfinder && cargo check`. Root `README.md` maps requirements → design. |
| `packaging/` | Install + integration: `install.sh` (per-user dev install: binary, GSettings schema, autostart), `phosh-plugin/` (quick-settings toggle plugin TEMPLATE — finalize against the device's Phosh version). |
| `AGENT_GUIDE.md` | This file. Keep it current when the project or rules change. |
| `USER_GUIDE.md` | Operator quick-start at the project root. **Rule: whenever functionality is added or changed, update USER_GUIDE.md in the same change** — a new mode, queue, script, prompt section, or guide. |

**Current state (2026-12-28):** project instantiated from the
New Project Template. Same day, the app project was scaffolded:

- `research/` — five cited topic docs. Key findings: AcoustID matches ONLY
  from a track's start (server index covers a ~15 s window near the
  beginning; snippet lookups fail — chromaprint issue #146), which forces
  the onset-capture design; AcoustID user keys are REQUIRED for lookups
  from 2027-01-01 (error 21) and the service is rate-limited (~3 req/s,
  429 → backoff); the FLX line has no accessible DSP path (kernel
  4.19/Halium) → the music gate runs on application cores and must be
  cheap (staged-gate design per Google's "Now Playing" architecture).
- `songfinder/` — full crate scaffold: PipeWire capture → music gate
  (RMS/ZCR/spectral + hysteresis, onset & song-change detection) → RAM ring
  (audio never on disk) → Chromaprint fingerprint → dedup → SQLite pending
  queue → connectivity-gated AcoustID lookup worker; GSettings toggle
  contract (`org.songfinder.SongFinder.listening`); libadwaita UI; libnotify
  now-playing notification.
- `research/probe-results.md` — empirical probe (2026-12-28): hand-rolled
  libchromaprint FFI reproduces fpcalc fingerprints byte-for-byte; feed size
  = sample count; rate-sensitivity rules. `chromaprint-sys-next` rejected
  (latest release has a broken build.rs).
- `packaging/` — `install.sh` (per-user dev install) + quick-settings plugin
  TEMPLATE (Phosh's official plugin system; finalize against the device's
  Phosh version).
- Reports cron job `reports-daily-append-song-finder` (id cf9ed11a08f3) live.
- **Compile gate PASSED (2026-12-28)**: `cargo check` is clean against the
  sandbox's real stack (GTK4 4.18.6, libadwaita 1.7.6, PipeWire 1.4.2,
  libchromaprint 1.5.1, bundled SQLite; rustc 1.101). Notes: crate names
  settled the hard way — GTK4 bindings are `gtk4` (NOT `gtk`, the GTK3
  legacy) and libadwaita-rs is `libadwaita` with a `v1_6` feature gate;
  gio 0.22 APIs differ from the classic generation (trait-based Settings
  accessors via the gio prelude, `bind(...).build()`,
  `connect_changed(None, |s, key|)`, `NetworkMonitor::default()` +
  `NetworkConnectivity`, NO channel type → std mpsc + `timeout_add_local`
  drain, `connect_notify_local` for UI-thread closures). 11 benign
  warnings remain (libadwaita "Since 1.6" deprecation notices for
  PreferencesWindow::new/add — still functional; dead-code warnings for
  intentional scaffold surface).
- NOT yet verified: anything requiring a Phosh device — runtime behavior,
  gate thresholds, battery drain, quick-settings plugin build, mic
  kill-switch behavior, notification replacement semantics on Phosh.
  On-device verification items: `research/README.md`.

## 2. Environment constraints

- **Verify at session start, never trust a dated snapshot** — run
  `python3 --version` and probe any third-party imports you are about
  to rely on (`python3 -c "import docx"` etc.). This environment has
  changed repeatedly across container rebuilds; re-measure rather
  than trusting any dated claim, including this one.
- Third-party deps are pinned in `requirements.txt` at the project
  root. Bootstrap: `uv pip install -r requirements.txt` where uv is
  present, else `pip install -r requirements.txt`. A missing
  dependency is a one-line install, never a reason to hand-roll.
- Working directory: `cd /workspace/Song Finder` first — the shell cwd may
  start elsewhere. Prefer script-relative paths in any project
  scripts so they work from any cwd.
- Git is the history: every work session ends with a commit of
  everything it produced (`git add -A`, one commit,
  `git status --porcelain` empty before delivery). A bad run can be
  reverted; don't hand-edit files while a run is in progress.

## 3. Command classification (change control)

Going forward, commands sort into three kinds:

1. **Operational commands: direct execution** — work commands that
   produce work product under the documented conventions (run calls,
   research-topic additions, report/deliverable generation under
   REPORTS_GUIDE §9, and similar) are the project's normal operating
   mode; no proposal needed.
2. **In-project rule/behavior/configuration changes: proposal-first** —
   a direct command changing the project's rules, behavior, or
   configuration (prompts, guides, scripts, cron-job behavior, report
   rules) is written up as a dated PROPOSED proposal first,
   operator-approved, then applied (prospective from approval).
3. **Out-of-folder commands: outside the project's jurisdiction** —
   the change control governs the project folder and the jobs/docs
   that govern it; commands targeting things outside it (workspace
   cleanup, instance maintenance, other projects) are not limited by
   the project's rules.

Exempt: the proposal lifecycle itself (review/approve/reject/move)
and read-only verification. Boundary test: producing work under
documented conventions = operational; changing the conventions =
proposal-first.

## 4. Structural review (standing command)

`Run a structural review` (scope with "… of X", e.g. "run a structural
review of the reports system"; default scope = the whole project). A
read-only audit of the project's structural code, prompts, and guides
for stale artifacts, run-efficiency gaps, and uncodified conventions.

Procedure:

1. Read the core artifacts in full (the prompts, the guides, the
   format standard).
2. Run any consistency gates the project has.
3. Cross-check the docs against the live artifacts (script inventories,
   environment claims, data counts, queues/ledgers, git hygiene).
4. Every finding cites file+line and is verifiable in seconds; the
   proposal's Evidence section carries a method note (what was read,
   what was cross-checked).

Deliverable: a dated profile-1 proposal in `proposals/`
(PROPOSAL_FORMAT.md) — Status PROPOSED, open questions with
recommendations — and nothing is applied until the operator decides. A
review is read-only until its items are approved, so it is exempt from
proposal-first as verification; the approved items then ride the normal
proposal lifecycle, implemented in a separate logged pass. Reviews stay
operator-requested — the command creates no cadence.

## 5. Proposal approval protocol (operator-facing)

- `review the proposal` walks the latest PROPOSED proposal and presents
  its open questions as ONE pickable options list (all questions in one
  form, recommended options marked, nothing auto-defaulted).
- `approve the proposal` accepts decisions picked from that list OR
  answered inline in the approval message itself (e.g. "approve —
  Q1(b), Q2(a)"), which the agent parses, reads back to the operator,
  and prompts for only the unasked remainder.
- Decisions are recorded in the proposal's Status header BEFORE
  anything is applied; a decided proposal is marked DECIDED, and once
  implemented moves to `proposals/approved/` with its Status reading
  APPLIED (operator-directed — see the policy in that folder; the
  close-out is part of implementing the accepted decision unless the
  operator withheld it).
- Async-verification close-out (PROPOSAL_FORMAT §4): a proposal whose
  verification depends on an artifact that lands after the implementing
  session ends (a cron run, a delegated session) records in its Status
  line the pending artifact and where it lands; the session that
  obtained the approval owns the close-out.

## 6. Conventions that carry over from every project

- **Append-only history.** Techniques logs, timeline reports, and
  current-state blocks are append-only; superseded entries are marked,
  never deleted. Report history is never rewritten.
- **Evidence discipline.** Numbers are measured, not estimated; every
  number names its producing artifact and date.
- **Every run/session ends with a commit** of everything it produced.
- **Guides stay current.** Functionality changes update USER_GUIDE.md
  in the same change; structural changes update AGENT_GUIDE.md.
- **Git hygiene.** No generated noise (fetched pages, caches,
  `__pycache__`) in commits — see `.gitignore`; add project-specific
  ignore rules as they surface.
- **The queues are the memory between runs.** Anything a run can't do
  now goes into a queue file instead of being lost (the source project
  uses `pending_rechecks.json` / `pending_searches.json`; build the
  equivalent the project needs).