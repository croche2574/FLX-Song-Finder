# REPORTS_GUIDE — the rules for /reports

Governs `reports/`: what a report is, how it is named, structured,
revised, and shared. Instantiated from the New Project Template on
2026-12-28 (the source standard was applied 2026-12-05 in the
"AI in PLM Provider Landscape" project).

## 1. What a report is

A report is a cross-run, operator-facing analysis of the project
itself (timeline, work-hours, and any project-specific topics the
project adds). Distinct from:

- run findings — stay in the project's run state folders;
- work-product outputs — stay in the project's output folders;
- proposals — stay in `proposals/`.

A report may cite all of those; it never replaces or moves them.

## 2. Naming

- Main reports: `NN-slug.md` — `NN` zero-padded sequence (no reuse, no
  gaps, no 00), slug kebab-case. Sequence at instantiation: 01 and 04
  allocated (the two generic living reports); 02/03 are free for
  project-specific reports the project adds later; next allocated
  number after that is 05.
- Generated stretch reports: `reports/dated-reports/YYYY-MM-DD-to-
  YYYY-MM-DD-<slug>.md` — the stretch's start and end dates, then a
  kebab-case slug (e.g. `2026-11-14-to-2026-12-04-work-hours-summary.md`).
  Outside the `NN-` sequence.

Adding a new main report (beyond 01/04) is an in-project rule change:
proposal-first (AGENT_GUIDE §3), and the new report's material
semantics must be written into this guide and the cron job prompt at
the same time.

## 3. Structure

H1 = descriptive title, no project prefix (the directory + filename
carry that). Immediately after the H1, a metadata block in this order:

- `Project: "Song Finder" (`/workspace/Song Finder`)`
- `Compiled: YYYY-MM-DD` — or `Updated: …` when revising an existing
  report (edition note pattern)
- optional `Audience: …` for reader-facing reports
- `Sources: …` — one line or a section, naming the exact artifacts the
  numbers were computed from

Body: `##` sections only (numbered `## 1.` when ordered, or unnumbered
topical when not); `###` allowed. Times in America/New_York, dates ISO.

## 4. Evidence rules

Numbers are measured, not estimated, with the producing artifact named.
Estimates must state method, point estimate, range, and caveats (report
04 §Method is the model).

## 5. Living documents (the main reports)

The main reports (01 and 04 at instantiation) are living documents,
not frozen artifacts: each gains a dated entry for each day it has
material to report (01 timeline entries, 04 work-hours rows). A report
with no new material on a given day is left alone; no empty entries
are fabricated.

- Appends are append-only: history is never rewritten.
- One commit per day, covering all living reports: a day's appends are
  committed as a single commit — never one commit per report. Commit
  message names the date (e.g. `Reports daily append 2026-12-04
  (01, 04)`); a day with no material produces no commit.
- The metadata block's `Updated:` date advances with each append.
- The daily append is performed by the Hermes cron job
  `reports-daily-append-song-finder` (daily 23:55 America/New_York, agent-accessible via
  `cronjob_manage`; deliver `local` — the commit is the deliverable).
- Per-report material semantics: reports 01 (timeline) and 04
  (work-hours) have material on ANY day work was done (agent +
  operator session work, INCLUDING tooling/meta work such as guides,
  proposals, and tooling). Any project-specific reports added later
  define their own semantics here (the source project's run-scoped
  reports 02/03 have material ONLY on actual runs — no runs means no
  material and no entry).
- The job's LCM DB reads are PROJECT-SCOPED: the conversation DB is
  instance-wide, so the job first builds a project session set
  (messages referencing the project path/work-product name) and
  analyzes only those sessions — work on other project folders never
  enters the reports.
- Derived-section sync: after appending, keep each report internally
  consistent — recompute any derived sections the append affects
  (report 04: the Subtotals table and the H1 date range must equal the
  daily table's sums; the Sources snapshot lines must match the new
  coverage). Dated entries are never rewritten; derived aggregates are
  recomputed on every append. Observations: add a bullet only where
  the new material makes an existing observation stale or incomplete
  (never fabricate).

## 6. Markdown subset

Reports must stay inside the converter subset (§8.2) so every dated
report can always produce its docx twin. Extending the subset is a
proposal, not a style choice.

## 7. Docx companion (dated reports only)

Generated stretch reports in `reports/dated-reports/` ship as
`<basename>.md` + `<basename>.docx` (same basename, same directory).
The md is canonical; the docx is generated, never hand-edited (§8).
The main living reports (01, 04, and any later main reports) are
markdown-only — no docx twins.

## 8. Tooling

### 8.1 Converter

`scripts/md_to_docx.py` (python-docx; bootstrap: `uv pip install -r
requirements.txt` where uv is present, else `pip install -r
requirements.txt` — pinned at the project root):

```
python3 scripts/md_to_docx.py reports/dated-reports/X.md
    → reports/dated-reports/X.docx   (default: same basename)
python3 scripts/md_to_docx.py X.md -o out.docx
```

- Fails loudly: any construct outside the subset exits non-zero with
  the file, line number, and the offending construct.
- Idempotent and stable: output is a pure function of the md content
  (no generation timestamp; the footer carries only the source
  filename), so re-running produces a byte-identical docx.
- Footer (all pages): `Generated from <basename>.md — do not edit;
  regenerate with scripts/md_to_docx.py` in 8pt gray.

### 8.2 Constrained markdown subset

H1, H2, H3; paragraphs; `-` bullet lists and `1.` ordered lists (one
nesting level); pipe tables with a header row + `|---|` separator;
blockquotes (`>`); `**bold**`, `*italic*`, `` `inline code` ``
(composable); horizontal rule `---`. Everything else — fenced code,
links, images, HTML, tables inside lists — is outside the subset.

### 8.3 Style spec

| Markdown | docx rendering |
|---|---|
| H1 | 20 pt bold Calibri, 12 pt space after; top of page 1 (no title page, no TOC) |
| metadata block (lines between H1 and first H2) | 10 pt, gray (59,59,59), single-spaced |
| H2 | 14 pt bold Calibri, 12 pt before / 6 pt after |
| H3 | 12 pt bold italic |
| paragraph | Calibri 11 pt, 8 pt after |
| pipe table | `Table Grid` (all borders), autofit; header row bold + light-gray shading (D9D9D9); body cells 10 pt; inline formatting honored |
| inline code | Consolas 10 pt, light-gray character shading (F2F2F2) via `w:shd` run property |
| bullet / ordered list | `List Bullet` / `List Number` styles, 11 pt |
| horizontal rule | thin paragraph bottom border |
| page | Letter, 1 in margins, single line spacing |

## 9. Generated stretch reports (dated-reports/)

`reports/dated-reports/` holds generated reports covering stretches of
time (weekly/monthly summaries, arbitrary ranges) — distinct from the
standing living reports.

- Source of truth: the main living reports are the main source of
  truth for everything generated there, unless otherwise specified at
  the time of generation. Every generated report names the sources it
  actually used in its metadata block.
- Generated, not hand-maintained: produced from its sources at
  generation time; frozen at generation (later appends to the main
  reports do not retro-edit it); a new stretch is a new file.
- A bad generated report is superseded by a new stretch file, never
  deleted or retro-edited.

## 10. Versioning

A report revision is a new commit plus an `Updated:` line; history is
never rewritten. The main reports are updated in place by their daily
appends (§5); generated stretch reports are frozen at generation (§9).

## 11. Gate (optional)

The source project enforces this guide with a `doc_check.py` check
(guide sentinel, metadata lines on every `NN-*.md`, docx twins for
every dated report). A new project may build an equivalent consistency
gate into its own tooling; until it does, the rules here are
enforced by review at proposal-implementation time. If a gate script
is added, document it here and in AGENT_GUIDE.md.