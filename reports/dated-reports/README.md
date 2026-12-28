# dated-reports — generated stretch-of-time reports

Generated reports covering stretches of time (weekly, monthly, or arbitrary
ranges) — for example a work-hours summary or a progress digest over a
date window. Distinct from the standing living reports in `../` (01 and
04, plus any main reports the project adds), which are living documents
appended to every day.

**Source of truth.** The main living reports (`../01-timeline-prompts-
and-procedure.md`, `../04-daily-work-hours-estimate.md`, and any other
main reports) are the main source of truth for everything generated
here, **unless otherwise specified at the time** of generation. Every
generated report names the sources it actually used in its metadata
block.

**Generated, not hand-maintained.** Each report is produced from its
sources at generation time and is frozen at generation — never
hand-edited afterwards; a new stretch is a new file.

**Naming.** `YYYY-MM-DD-to-YYYY-MM-DD-<slug>.md` — the stretch's start
and end dates, then a kebab-case slug naming the report (e.g.
`2026-11-14-to-2026-12-04-work-hours-summary.md`). Files here are
outside the `NN-` sequence of the main reports.

**Docx twin.** Every `.md` here ships with a same-basename `.docx`,
generated with `../../scripts/md_to_docx.py` (never hand-edited). The
main living reports are markdown-only — no docx twins.

Governing spec: `../REPORTS_GUIDE.md` §7–§9.