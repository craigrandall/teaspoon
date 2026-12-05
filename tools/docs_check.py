#!/usr/bin/env python3
"""docs_check.py - cheap, deterministic checks that keep the documentation honest.

Usage (stdlib only, from the repo root):  uv run tools/docs_check.py [REPO_ROOT]
Exit code 1 if any FAIL is reported; WARN never fails the run.

It examines the files the repository has: what git tracks plus what it would add, with .gitignore applied
(tools/_repo_files.py), so local scratch such as `_NOTES/` is never read.

  D1 every relative Markdown link resolves to a file or folder of the repo  FAIL
  D2 the crate version in Cargo.toml is named in CHANGELOG.md or
     docs/status.md (docs ship in the same commit as the code)              FAIL
  D3 README.md stays within the one-page word budget (README_WORD_BUDGET)    FAIL
  D4 repo paths cited in `code spans` (src/, docs/, ADRs/, tests/,
     .github/, tools/) exist                                                WARN
  D5 scripts cited by name (.ps1, .py) are in the repo, so others can
     find them                                                              WARN

What this cannot do: it does not prove that prose is accurate. Links are checked as files, not as
#anchors. The word budget is a proxy for the printed page; tools/readme_page.py renders it.
"""
import pathlib
import re
import sys

sys.dont_write_bytecode = True   # leave no __pycache__ beside the tools (nothing to ignore or commit)
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from _repo_files import Repo  # noqa: E402

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")

README_WORD_BUDGET = 500   # calibrated: 606 words render on one US Letter page, 630 on two (readme_page.py)
CHECK_VERSION_IN = ("CHANGELOG.md", "docs/status.md")
SKIP_PREFIXES = ("tests/golden/",)      # exported-archive fixtures, not documentation
# (file, link) pairs that are examples inside documents, not links
IGNORE_LINKS = {("docs/examples/m4c-example-archive.md", "attachments/logo.png")}
# paths that are named on purpose before they exist (planned documents)
PLANNED_PATHS: set = {"src/vocab.rs"}     # M4g-1 adds it; remove this entry when it exists

root = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else ".")
repo = Repo(root)
results = []
script_cites = {}       # script name -> set of files that cite it


def add(level, where, msg):
    results.append((level, where, msg))


md_files = [f for f in repo.files if f.endswith(".md") and not f.startswith(SKIP_PREFIXES)]

FENCE = re.compile(r"(?ms)^(```|~~~).*?^\1[ \t]*$")
INLINE = re.compile(r"`([^`\n]+)`")
LINK = re.compile(r"\[[^\]\n]*\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)")
CITED = re.compile(r"^(?:src|docs|ADRs|tests|tools|\.github)/[\w\-./]+\.\w+$")
SCRIPT = re.compile(r"\b([\w\-]+\.(?:ps1|py))\b")

for rel in md_files:
    raw = (root / rel).read_text(encoding="utf-8", errors="replace")
    prose = FENCE.sub("", raw)
    no_code = INLINE.sub("", prose)
    for target in LINK.findall(no_code):
        if re.match(r"[a-zA-Z][a-zA-Z0-9+.\-]*:", target) or target.startswith("#"):
            continue
        path = target.split("#", 1)[0]
        if (rel, path) in IGNORE_LINKS or not path:
            continue
        if not repo.has_link(rel, path):
            add("FAIL", rel, f"D1 link does not resolve: {target}")
    for span in set(INLINE.findall(prose)):
        s = span.strip()
        if CITED.match(s) and s not in PLANNED_PATHS and not repo.has(s):
            add("WARN", rel, f"D4 cited path does not exist: {s}")
    for sc in set(SCRIPT.findall(prose)):
        if sc not in repo.names:
            script_cites.setdefault(sc, set()).add(rel)

for sc, files in sorted(script_cites.items()):
    shown = ", ".join(sorted(files)[:3]) + (", ..." if len(files) > 3 else "")
    add("WARN", sc, f"D5 script is cited in {len(files)} file(s) ({shown}) but is not in the repo (not findable)")

# D2: version gate
cargo = root / "Cargo.toml"
m = re.search(r'(?m)^version\s*=\s*"([^"]+)"', cargo.read_text(encoding="utf-8")) if cargo.exists() else None
if not m:
    add("FAIL", "Cargo.toml", "D2 no crate version found")
else:
    v = m.group(1)
    texts = [(root / f).read_text(encoding="utf-8", errors="replace") for f in CHECK_VERSION_IN if repo.has(f)]
    if not any(v in t for t in texts):
        add("FAIL", " or ".join(CHECK_VERSION_IN), f"D2 crate version {v} is not named (docs lag the code)")

# D3: README budget
if repo.has("README.md"):
    n = len((root / "README.md").read_text(encoding="utf-8").split())
    if n > README_WORD_BUDGET:
        add("FAIL", "README.md", f"D3 {n} words exceeds the one-page budget of {README_WORD_BUDGET}")
else:
    add("FAIL", "README.md", "D3 README.md is missing")

order = {"FAIL": 0, "WARN": 1}
for lv, where, msg in sorted(results, key=lambda r: (order[r[0]], r[1], r[2])):
    print(f"{lv:4} {where[:46]:46} {msg}")
counts = {k: sum(1 for r in results if r[0] == k) for k in order}
print(f"\nfiles examined: {repo.source}")
print(f"{len(md_files)} Markdown files checked: FAIL={counts['FAIL']} WARN={counts['WARN']}")
sys.exit(1 if counts["FAIL"] else 0)
