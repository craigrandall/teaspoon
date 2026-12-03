#!/usr/bin/env python3
"""readme_page.py - render README.md to US Letter and require exactly one page (the acceptance test).

Usage:  uv run --with markdown tools/readme_page.py [README.md] [OUT.pdf]
Needs wkhtmltopdf 0.12.6 and pdfinfo (poppler) on PATH. The renderer, paper, margins and type size
are pinned below; change them only together with README_WORD_BUDGET in tools/docs_check.py.
Calibration (wkhtmltopdf 0.12.6, 2026-11-30): 606 words of README-shaped text fit on one page, 630 do not.
"""
import pathlib
import re
import subprocess
import sys
import tempfile

import markdown

src = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "README.md")
out_pdf = sys.argv[2] if len(sys.argv) > 2 else str(pathlib.Path(tempfile.gettempdir()) / "readme-onepage-preview.pdf")
CSS = ("body{font-family:Helvetica,Arial,sans-serif;font-size:10.5pt;line-height:1.35} h1{font-size:18pt;margin:0 0 6pt} "
       "h2{font-size:12.5pt;margin:10pt 0 3pt} p,ul,ol{margin:3pt 0} pre{font-size:9pt;margin:3pt 0;white-space:pre-wrap} "
       "code{font-family:Consolas,monospace;font-size:9.5pt}")
html = markdown.markdown(src.read_text(encoding="utf-8"), extensions=["fenced_code", "tables"])
tmp = pathlib.Path(out_pdf).with_suffix(".html")
tmp.write_text(f"<html><head><meta charset='utf-8'><style>{CSS}</style></head><body>{html}</body></html>", encoding="utf-8")
subprocess.run(["wkhtmltopdf", "--quiet", "--enable-local-file-access", "-s", "Letter", "-T", "0.75in", "-B", "0.75in",
                "-L", "0.75in", "-R", "0.75in", str(tmp), out_pdf], check=False)
tmp.unlink(missing_ok=True)
info = subprocess.run(["pdfinfo", out_pdf], capture_output=True, text=True).stdout
pages = int(re.search(r"Pages:\s+(\d+)", info).group(1))
print(f"{src}: {pages} page(s) on US Letter -> {out_pdf}")
sys.exit(0 if pages == 1 else 1)
