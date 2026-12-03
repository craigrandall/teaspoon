#!/usr/bin/env python3
"""gen_module_table.py - build docs/modules.md from each module's own `//!` header.

Usage (stdlib only):  uv run tools/gen_module_table.py [REPO_ROOT]   (writes docs/modules.md)
Check mode:           uv run tools/gen_module_table.py --check [REPO_ROOT]   (exit 1 if docs/modules.md is out of date)
The first sentence of the first `//!` paragraph is the summary, so keep it a plain one-line summary.
"""
import glob, os, re, sys

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
check = "--check" in sys.argv
args = [a for a in sys.argv[1:] if not a.startswith("--")]
root = args[0] if args else "."
rows = []
sys.dont_write_bytecode = True   # leave no __pycache__ beside the tools (nothing to ignore or commit)
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _repo_files import Repo  # the files git tracks or would add; .gitignore applies
_mods = [m for m in Repo(root).files if re.fullmatch(r"src/[^/]+\.rs|src/[^/]+/[^/]+\.rs", m)]
for f in [os.path.join(root, *m.split("/")) for m in _mods]:
    lines = [l[3:].strip() for l in open(f, encoding="utf-8") if l.startswith("//!")]
    para = []
    for l in lines:
        if not l:
            break
        para.append(l)
    first = " ".join(para)
    m = re.match(r"(.+?[.!?])(\s|$)", first)
    rows.append((os.path.relpath(f, os.path.join(root, "src")).replace("\\", "/"), (m.group(1) if m else first) or "(no module header)"))
out = ["# Module table", "",
       "*Generated from the `//!` headers in `src/` by `tools/gen_module_table.py`; do not edit by hand.*", "",
       "| Module | Summary (first sentence of its header) |", "|---|---|"]
out += [f"| `{n}` | {s.replace('|', '/')} |" for n, s in rows]
text = "\n".join(out) + "\n"
dest = os.path.join(root, "docs", "modules.md")
if check:
    cur = open(dest, encoding="utf-8").read() if os.path.exists(dest) else ""
    print("docs/modules.md is current" if cur == text else "docs/modules.md is out of date")
    sys.exit(0 if cur == text else 1)
open(dest, "w", encoding="utf-8", newline="\r\n").write(text)
print(f"wrote {dest}: {len(rows)} modules, {len(text.split())} words")
