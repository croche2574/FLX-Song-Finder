# New Project Template

A generic project skeleton distilled from the "AI in PLM Provider
Landscape" project (`/workspace/AI in PLM Project/`). Copy it, fill in
the placeholders, and a new agent-managed project inherits the
governance system that project proved out: proposals, reports, guides,
the structural-review command, and the daily reports cron job.

**How to instantiate this template:** follow
`/workspace/PROJECT_CREATION_GUIDE.md` (the step-by-step creation
guide at the workspace root). This README is the map of what is here
and what each piece is for.

## Placeholder convention

Every file in this template uses double-brace PLACEHOLDER tokens
(e.g. the project-name token). Replace ALL
of them in the new project (the creation guide lists the full set and
the verify command):

| Placeholder | Meaning | Example |
|---|---|---|
| `Song Finder` | Human-readable project name, used in titles and the metadata blocks | `AI in PLM Provider Landscape` |
| `song-finder` | kebab-case folder-name stem | `ai-in-plm-provider-landscape` |
| `/workspace/Song Finder` | Absolute path of the new project folder | `/workspace/My New Project` |
| `the Song Finder app (Rust/libadwaita/Phosh ambient music recognition app for FuriLabs FLX phones)` | Short noun phrase for what the project maintains (the "work product") | `provider landscape workbook` |
| `America/New_York` | IANA timezone for dates and the cron job | `America/New_York` |
| `reports-daily-append-song-finder` | Name of the daily reports cron job | `reports-daily-append-song-finder` |

## What is in the template

```
New Project Template/
├── TEMPLATE_README.md               this file — delete it in the new
│                                    project once instantiated (or keep
│                                    it; it documents the template)
├── AGENT_GUIDE.md                   the agent's entry point: layout,
│                                    rules, current-state block pattern,
│                                    command classification, structural
│                                    review — generic, build on it
├── USER_GUIDE.md                    operator quick-start: structure,
│                                    command vocabulary (structural
│                                    review, proposal review/approve,
│                                    dated reports), tips
├── PROPOSAL_FORMAT.md               normative format standard for all
│                                    proposal files (profile 1 + the
│                                    common core)
├── requirements.txt                 third-party pins for the auxiliary
│                                    tools (python-docx for the report
│                                    converter)
├── .gitignore                       starter ignore rules
├── proposals/                       ALL proposals not tied to a run:
│   │                                dated files, per PROPOSAL_FORMAT
│   ├── README.md                    the proposal system: what belongs
│   │                                here, lifecycle, naming
│   └── approved/                    proposals whose Status is APPLIED —
│       └── approved-folder-policy.md   moved here by operator direction
│                                        after implementation confirmed
├── reports/                         operator-facing reports
│   ├── REPORTS_GUIDE.md             the rules: what a report is,
│   │                                naming, living documents, markdown
│   │                                subset, docx tooling
│   ├── 01-timeline-prompts-and-     living report: timeline of prompts
│   │   procedure.md                 and procedure development
│   ├── 04-daily-work-hours-         living report: daily work-hours
│   │   estimate.md                  estimate
│   └── dated-reports/               generated stretch-of-time reports
│       └── README.md                (md + docx twin, frozen at
│                                    generation)
├── scripts/
│   └── md_to_docx.py                report docx converter (constrained
│                                    markdown subset; byte-stable output)
└── cron/
    └── reports-daily-append-        the self-contained prompt for the
        prompt.txt                   daily reports append cron job
```

## What was deliberately NOT templated

The source project's `refresh/` system (run prompts, REFRESH_GUIDE,
run scripts, state folders, output workbooks) is project-specific —
it encodes one project's research/refresh pipeline. A new project
builds its own working system on top of this template; the pattern to
copy from the source project is:

- one folder for the working prompts + the run guide (`refresh/` there);
- one dated state folder per run (evidence, notes, findings, queues);
- dated outputs, one per run, never overwritten;
- per-run improvement-proposals files living in the run's state folder
  (profile 2 in PROPOSAL_FORMAT.md — the format standard covers it
  even though the template ships profile 1 only).

Reports 02 (process change) and 03 (data growth) from the source
project were NOT templated: they are project-specific report topics.
The generic ones are 01 (timeline) and 04 (work-hours); a new project
adds its own numbered reports through the normal proposal lifecycle
if it wants more (REPORTS_GUIDE §2 reserves the numbering rules).