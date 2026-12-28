#!/usr/bin/env python3
"""md_to_docx.py — convert a constrained-subset markdown report to docx.

Usage:
    python3 md_to_docx.py reports/dated-reports/X.md
        -> reports/dated-reports/X.docx   (default: same basename)
    python3 md_to_docx.py X.md -o out.docx

Subset (anything else exits non-zero with file + line number):
H1/H2/H3, paragraphs, `-` bullets and `1.` ordered lists (one nesting
level), pipe tables (header + |---| separator), blockquotes (`>`),
**bold**, *italic*, `inline code`, horizontal rule `---`.

Output is a pure function of the md content (no timestamps): re-running
produces a byte-identical docx. Footer on all pages: "Generated from
<basename>.md — do not edit; regenerate with scripts/md_to_docx.py".
"""

import re
import sys
from pathlib import Path

try:
    import docx
    from docx.enum.text import WD_ALIGN_PARAGRAPH
    from docx.oxml.ns import qn
    from docx.shared import Pt, RGBColor, Inches
except ImportError:
    print("md_to_docx: python-docx is required — pip install python-docx",
          file=sys.stderr)
    sys.exit(2)

GRAY = RGBColor(0x59, 0x59, 0x59)
SHD_GRAY = "D9D9D9"      # table header shading
SHD_CODE = "F2F2F2"      # inline-code character shading


class SubsetError(Exception):
    def __init__(self, path, lineno, construct):
        super().__init__(f"{path}:{lineno}: construct outside the markdown "
                         f"subset: {construct}")


# ---------------------------------------------------------------- inline
INLINE = re.compile(r"(\*\*.+?\*\*|\*[^*]+?\*|`[^`]+?`)")


def _shade(run, fill):
    rPr = run._element.get_or_add_rPr()
    shd = rPr.makeelement(qn("w:shd"), {
        qn("w:val"): "clear", qn("w:color"): "auto", qn("w:fill"): fill})
    rPr.append(shd)


def add_inline(par, text, size=None):
    """Render **bold**, *italic*, `code` spans into par."""
    for tok in INLINE.split(text):
        if not tok:
            continue
        if tok.startswith("**") and tok.endswith("**") and len(tok) > 4:
            r = par.add_run(tok[2:-2]); r.bold = True
        elif tok.startswith("*") and tok.endswith("*") and len(tok) > 2:
            r = par.add_run(tok[1:-1]); r.italic = True
        elif tok.startswith("`") and tok.endswith("`") and len(tok) > 2:
            r = par.add_run(tok[1:-1])
            r.font.name = "Consolas"; r.font.size = Pt(10)
            _shade(r, SHD_CODE)
        else:
            r = par.add_run(tok)
        if size is not None:
            r.font.size = Pt(size)


# ---------------------------------------------------------------- blocks
def parse_blocks(lines, path):
    """Yield (kind, payload) blocks; raise SubsetError on anything else."""
    i, n = 0, len(lines)
    while i < n:
        ln = lines[i]
        s = ln.strip()
        if not s:
            i += 1
            continue
        if s.startswith("```"):
            raise SubsetError(path, i + 1, "fenced code block")
        if s == "---" or s == "***":
            yield ("hr", None); i += 1; continue
        if s.startswith("### "):
            yield ("h3", s[4:]); i += 1; continue
        if s.startswith("## "):
            yield ("h2", s[3:]); i += 1; continue
        if s.startswith("# "):
            yield ("h1", s[2:]); i += 1; continue
        if s.startswith("|"):
            rows = []
            while i < n and lines[i].strip().startswith("|"):
                rows.append(lines[i].strip()); i += 1
            if len(rows) < 2 or not re.match(r"^\|[\s:|-]+\|$", rows[1]):
                raise SubsetError(path, i, "pipe table without |---| separator")
            cells = lambda r: [c.strip() for c in r.strip("|").split("|")]
            yield ("table", (cells(rows[0]), [cells(r) for r in rows[2:]]))
            continue
        m = re.match(r"^(\s*)-\s+(.*)", ln)
        if m:
            if len(m.group(1)) > 2:
                raise SubsetError(path, i + 1, "nested list (max one level)")
            yield ("li", ("bullet", m.group(2))); i += 1; continue
        m = re.match(r"^(\s*)\d+\.\s+(.*)", ln)
        if m:
            if len(m.group(1)) > 2:
                raise SubsetError(path, i + 1, "nested list (max one level)")
            yield ("li", ("number", m.group(2))); i += 1; continue
        if re.match(r"^\s*>", ln):
            quote = []
            while i < n and re.match(r"^\s*>", lines[i]):
                quote.append(re.sub(r"^\s*>\s?", "", lines[i]))
                i += 1
            yield ("bq", " ".join(quote))
            continue
        if re.search(r"!\[", ln) or re.search(r"\[[^\]]+\]\([^)]+\)", ln):
            raise SubsetError(path, i + 1, "link/image")
        if re.match(r"^<[a-zA-Z/]", s):
            raise SubsetError(path, i + 1, "raw HTML")
        yield ("p", s); i += 1


# ---------------------------------------------------------------- render
def _style(doc, name, size, bold=False, italic=False, before=0, after=0,
           color=None):
    st = doc.styles[name]
    st.font.name = "Calibri"; st.font.size = Pt(size)
    st.font.bold = bold; st.font.italic = italic
    if color is not None:
        st.font.color.rgb = color
    pf = st.paragraph_format
    pf.space_before = Pt(before); pf.space_after = Pt(after)
    pf.line_spacing = 1.0


def render(blocks, out_path, src_name):
    doc = docx.Document()
    sec = doc.sections[0]
    sec.page_width, sec.page_height = Inches(8.5), Inches(11)
    for m in ("left_margin", "right_margin", "top_margin", "bottom_margin"):
        setattr(sec, m, Inches(1))

    _style(doc, "Normal", 11, after=8)
    _style(doc, "Heading 1", 20, bold=True, after=12)
    _style(doc, "Heading 2", 14, bold=True, before=12, after=6)
    _style(doc, "Heading 3", 12, bold=True, italic=True)
    _style(doc, "List Bullet", 11)
    _style(doc, "List Number", 11)

    meta = False          # inside metadata block (between H1 and first H2)
    for kind, payload in blocks:
        if kind == "h1":
            doc.add_heading(payload, level=1)
            meta = True
        elif kind == "h2":
            doc.add_heading(payload, level=2)
            meta = False
        elif kind == "h3":
            doc.add_heading(payload, level=3)
        elif kind == "p":
            p = doc.add_paragraph()
            if meta:
                for r in _runs(p, payload):
                    r.font.size = Pt(10); r.font.color.rgb = GRAY
            else:
                add_inline(p, payload)
        elif kind == "li":
            style = "List Bullet" if payload[0] == "bullet" else "List Number"
            add_inline(doc.add_paragraph(style=style), payload[1])
        elif kind == "table":
            header, body = payload
            t = doc.add_table(rows=1 + len(body), cols=len(header))
            t.style = "Table Grid"
            t.autofit = True
            for j, txt in enumerate(header):
                cell = t.rows[0].cells[j]
                cell.paragraphs[0].text = ""
                add_inline(cell.paragraphs[0], txt, size=10)
                for r in cell.paragraphs[0].runs:
                    r.bold = True
                shd = cell._tc.get_or_add_tcPr().makeelement(
                    qn("w:shd"), {qn("w:val"): "clear",
                                  qn("w:color"): "auto",
                                  qn("w:fill"): SHD_GRAY})
                cell._tc.get_or_add_tcPr().append(shd)
            for i, row in enumerate(body, 1):
                for j, txt in enumerate(row):
                    cell = t.rows[i].cells[j]
                    cell.paragraphs[0].text = ""
                    add_inline(cell.paragraphs[0], txt, size=10)
        elif kind == "bq":
            p = doc.add_paragraph()
            p.paragraph_format.left_indent = Inches(0.5)
            for r in _runs(p, payload):
                r.italic = True
                r.font.color.rgb = GRAY
        elif kind == "hr":
            p = doc.add_paragraph()
            pPr = p._p.get_or_add_pPr()
            borders = pPr.makeelement(qn("w:pBdr"), {})
            bottom = borders.makeelement(qn("w:bottom"), {
                qn("w:val"): "single", qn("w:sz"): "6",
                qn("w:space"): "1", qn("w:color"): "auto"})
            borders.append(bottom); pPr.append(borders)

    # footer: source filename only (no timestamp -> byte-stable output)
    footer = sec.footer.paragraphs[0]
    # Reference the converter by its own on-disk path so the footer stays
    # correct wherever the project keeps this script (generic template).
    self_path = Path(__file__).resolve()
    try:
        rel_self = self_path.relative_to(Path.cwd())
    except ValueError:
        rel_self = self_path
    footer.text = (f"Generated from {src_name} — do not edit; regenerate "
                   f"with {rel_self}")
    footer.alignment = WD_ALIGN_PARAGRAPH.CENTER
    for r in footer.runs:
        r.font.size = Pt(8); r.font.color.rgb = GRAY

    doc.save(str(out_path))


def _runs(par, text):
    add_inline(par, text)
    return par.runs


def _stabilize(path):
    """Rewrite the docx zip with fixed entry timestamps + core.xml dates so
    re-running produces a byte-identical file (pure function of content)."""
    import os
    import zipfile
    tmp = str(path) + ".tmp"
    with zipfile.ZipFile(path) as zin, \
            zipfile.ZipFile(tmp, "w", zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            if item.filename == "docProps/core.xml":
                data = re.sub(
                    rb'(<dcterms:(?:created|modified)[^>]*>)[^<]*(</dcterms:(?:created|modified)>)',
                    rb'\g<1>1980-01-01T00:00:00Z\g<2>', data)
            info = zipfile.ZipInfo(item.filename, date_time=(1980, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            zout.writestr(info, data)
    os.replace(tmp, path)


def main(argv):
    if len(argv) < 2:
        print(__doc__, file=sys.stderr)
        return 2
    src = Path(argv[1])
    out = src.with_suffix(".docx")
    if "-o" in argv:
        out = Path(argv[argv.index("-o") + 1])
    if not src.exists():
        print(f"md_to_docx: {src}: no such file", file=sys.stderr)
        return 2
    lines = src.read_text(encoding="utf-8").splitlines()
    try:
        blocks = list(parse_blocks(lines, src))
    except SubsetError as e:
        print(f"md_to_docx: {e}", file=sys.stderr)
        return 1
    render(blocks, out, src.name)
    _stabilize(out)
    print(f"md_to_docx: {src} -> {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))