# USER GUIDE — "Song Finder"

A short guide for people who ask the agent to work on this project.
It covers the basic structure, the command vocabulary, and simple
prompts that work. If you want the full rules, read AGENT_GUIDE.md
(the agent's entry point).

## What this project is

Song Finder is a Linux mobile app for FuriLabs FLX-series phones (Phosh on FuriOS, aarch64; the oldest FLX1 has 6 GB RAM) that recognizes songs playing nearby. A quick-settings toggle arms a low-power audio gate; when music is detected the app fingerprints a short clip in memory with Chromaprint, queries the AcoustID web service when connectivity allows, and records each identified track (title, artist, time/date) in a local list. While the toggle is on, a persistent notification shows the currently recognized song. No audio is ever written to disk.

An agent maintains the project's work product in regular runs; you
talk to it in plain language. Every claim in the work product carries
a source and a verification date where the project's conventions
require it — if a value looks wrong, ask the agent to show the
evidence for it.

## The structure (only what you need)

- `proposals/` — proposals for changing the system itself (dated
  files). Nothing here is applied until you approve it; see
  "Reviewing and approving proposals" below. All proposal files
  follow the standard format in `PROPOSAL_FORMAT.md` (project root).
  Applied proposals move to `proposals/approved/`.
- `reports/` — the reports system: two living reports (01 timeline of
  prompts and procedure, 04 daily work-hours estimate) appended daily
  by the `reports-daily-append-song-finder` cron job, plus `dated-reports/`
  (generated stretch-of-time reports, which ship with Word copies).
  Rules: `reports/REPORTS_GUIDE.md`.
- `AGENT_GUIDE.md` / `USER_GUIDE.md` — the guides (for the agent /
  for you). `PROPOSAL_FORMAT.md` — the standard format for all
  proposals.
- `research/` — the evidence base: cited, dated findings per topic
  (device target, AcoustID API, detection strategies, Phosh
  integration, empirical probes). Start at `research/README.md`;
  it also lists the open questions that need a real phone.
- `songfinder/` — the app itself (Rust + GTK4/libadwaita). The root
  `README.md` maps each requirement to where it's addressed.
- `packaging/` — `install.sh` (per-user dev install for a Phosh
  phone) and `phosh-plugin/` (the quick-settings toggle, template).
- (the project's working folders — outputs, run state, scripts — are
  documented in AGENT_GUIDE.md §1 as they are built.)

## Commands that work

- `Build the app` — `cd songfinder && cargo check` (compile gate; the
  full dependency tree — GTK4, libadwaita, PipeWire, bundled SQLite —
  makes the first check slow). `cargo build --release` for a binary.
- `Read the research` — `research/README.md` indexes the findings;
  every design decision traces to one.
- `Install on the phone (dev)` — `./packaging/install.sh` on a Phosh
  device (builds, installs binary + GSettings schema + autostart).
- `Run a structural review` — an operational command: an audit of the
  project's code, prompts, and guides for stale artifacts and gaps
  (scope it with "… of X", e.g. "… of the reports system"; default =
  the whole project). The deliverable is a dated proposal in
  `proposals/` (PROPOSED, open questions included); nothing is
  applied until you approve it (see below).
- `Generate a dated report covering X` — an operational command
  (executed directly, no proposal needed): a stretch-of-time report
  under `reports/REPORTS_GUIDE.md` §9 (e.g. a work-hours summary or a
  progress digest over a date range), shipped as md + Word copy in
  `reports/dated-reports/`.
- `What changed in the last run?` — the newest run state folder's
  findings + the git log.
- `What's pending?` — summarize the project's queues (once the
  project has run queues; see AGENT_GUIDE.md §6).

Add the project's own work commands here as its working system takes
shape (the source project's equivalents: `Run MODE A`, `Run MODE B`,
`Re-check row X`, research-topic requests).

## Reviewing and approving proposals

- **`Review the proposal`** — the agent walks you through the newest
  pending proposal: what it changes, why, and — for every open
  question in it — a pickable list of options. All the questions come
  in one list at once, with the recommended option marked; nothing is
  chosen for you. Answer the questions, then approve or send the
  proposal back.
- **`Approve the proposal`** — accepts your decisions: either the
  options you just picked, or decisions written straight into the
  message (e.g. "approve — Q1(b), Q2(a)"). The agent parses them,
  reads them back to you, asks only about anything still open,
  records them in the proposal's Status section, and only then
  implements it and reports what changed.
- **Read the whole proposal before you approve.** The review
  walkthrough is a summary, and the pickable list shows only the
  options — before you approve (or send the proposal back), read the
  full text: the Status header, the findings with their file + line
  citations, and the wording of every option you are choosing.
  Approving on the summary alone is how a change you did not want
  gets applied.
- **Nothing is applied before approval.** While a proposal is pending
  you can read it, amend it, or reject it. A decided proposal is
  marked DECIDED; once implemented it is marked APPLIED and moved to
  `proposals/approved/` (operator-directed).
- **What needs a proposal — command classification.** A direct "do
  this" command that would change the project's **rules, behavior, or
  configuration** — prompts, guides, scripts, cron-job behavior,
  report rules — is written up as a proposal first (PROPOSED → your
  approval → implementation). **Operational commands are not
  proposals**: run calls and report/deliverable generation are the
  project's normal operating mode — direct execution. **Commands
  outside the project folder are outside this project's rules**
  (workspace cleanup, instance maintenance, other projects — your
  instruction is sufficient authority). Exempt: the proposal lifecycle
  itself (review/approve/reject/move) and read-only verification.
  Boundary test: producing work under documented conventions =
  operational; changing the conventions = proposal-first.

## Tips

- **Every claim has a source.** If a value looks wrong, ask the agent
  to show the evidence for it — the run state folders hold the fetched
  content and the notes say what each source supports.
- **The queues are the memory between runs.** Anything a run can't do
  now goes into a queue instead of being lost — ask "What's pending?"
  any time (once the project has queues).
- **Dates are verified, not claimed.** Don't hand-edit notes or dates;
  the project's conventions record when claims were actually re-checked.
- **Git is the history.** Every run is committed; a bad run can be
  reverted. Don't hand-edit files while a run is in progress.
- **Rule changes go through proposals.** Tell the agent what should
  have happened; it writes a dated proposal into `proposals/`, you
  approve, it encodes it. No silent rule changes.
- **One run at a time.** Long runs commit before the next one starts.
- **This guide stays current.** The agent is required to update it in
  the same change whenever functionality is added (rule in
  AGENT_GUIDE.md).