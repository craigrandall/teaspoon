#!/usr/bin/env python3
"""shrink_check.py - prove a docs shrink lost no fact tokens, and measure duplication.

Usage (stdlib only, from the repo root):
    uv run tools/shrink_check.py BEFORE_DIR AFTER_DIR [--show N]
    uv run tools/shrink_check.py --dups DIR
    uv run tools/shrink_check.py BEFORE_DIR AFTER_DIR --new PATH_FRAGMENT [--new ...]

BEFORE_DIR / AFTER_DIR: two copies of the repo (or just README.md + docs/ + ADRs/),
for example `git worktree add ..\\tsp_before v0.1.46` (the tag before the change) and the working tree.

Checks (all *.md files under each root):
  1. words before/after, per file and total, and the % change
  2. fact tokens present in BEFORE but absent from every file in AFTER, by kind:
     code spans, hashes, versions, dates, numbers >= 3 digits, stage ids (M4g-1)
     exit code 1 if any token was lost; the lost tokens are doc text, not mail content
  2b. --new PATH_FRAGMENT: fact tokens in the AFTER files whose path contains the fragment that no BEFORE file
     has (a rewrite must not invent a number, hash, date, version, or identifier); printed, never fails the run
  3. --dups: share of each file's 12-word shingles that also occur in another file
     (cross-file duplication) or repeat inside the file itself
"""
import collections
import pathlib
import re
import sys

sys.dont_write_bytecode = True   # leave no __pycache__ beside the tools (nothing to ignore or commit)
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from _repo_files import Repo  # noqa: E402  (the files git tracks or would add; .gitignore applies)

# Windows pipes and redirected output default to a legacy code page; fact tokens may be non-ASCII.
if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")

KINDS = {
    "code": re.compile(r"`([^`\n]+)`"),
    "hash": re.compile(r"\b(?=[0-9a-f]*[a-f])(?=[0-9a-f]*\d)[0-9a-f]{8,64}\b", re.I),
    "version": re.compile(r"\bv?\d+\.\d+\.\d+(?:\.\d+)?\b"),
    "date": re.compile(r"\b\d{4}-\d{2}-\d{2}\b"),
    "number": re.compile(r"\b\d{1,3}(?:,\d{3})+\b|\b\d{3,}\b"),
    "stage": re.compile(r"\bM\d[a-z]?(?:-\d[a-z]?)?\b"),
}
SHINGLE = 12


def files(root):
    root = pathlib.Path(root)
    return {rel: (root / rel).read_text(encoding="utf-8", errors="replace")
            for rel in Repo(root).files if rel.endswith(".md")}


def words(text):
    return len(text.split())


def tokens(corpus):
    found = {k: {} for k in KINDS}
    for name, text in corpus.items():
        for kind, rx in KINDS.items():
            for m in rx.finditer(text):
                tok = (m.group(1) if kind == "code" else m.group(0)).strip().lower()
                found[kind].setdefault(tok, name)
    return found


def shingles(text):
    w = re.sub(r"[^\w\s]", " ", text.lower()).split()
    return [" ".join(w[i:i + SHINGLE]) for i in range(max(0, len(w) - SHINGLE + 1))]


def dups(corpus):
    owners = collections.defaultdict(set)
    per_file = {}
    for name, text in corpus.items():
        sh = shingles(text)
        per_file[name] = sh
        for s in set(sh):
            owners[s].add(name)
    print(f"{'file':40} {'words':>7} {'cross-dup%':>10} {'self-dup%':>10}")
    for name, sh in per_file.items():
        if not sh:
            continue
        cross = sum(1 for s in sh if len(owners[s]) > 1)
        counts = collections.Counter(sh)
        self_dup = sum(c - 1 for c in counts.values() if c > 1)
        print(f"{name[:40]:40} {words(corpus[name]):7d} "
              f"{100 * cross / len(sh):9.1f}% {100 * self_dup / len(sh):9.1f}%")


def compare(before_dir, after_dir, show, new_fragments=()):
    before, after = files(before_dir), files(after_dir)
    wb, wa = sum(map(words, before.values())), sum(map(words, after.values()))
    print(f"words before={wb} after={wa} change={100 * (wa - wb) / max(wb, 1):+.1f}% "
          f"(target -25%..-50%)")
    for name in sorted(set(before) | set(after)):
        b, a = words(before.get(name, "")), words(after.get(name, ""))
        print(f"  {name[:46]:46} {b:7d} -> {a:7d} ({100 * (a - b) / max(b, 1):+.1f}%)")
    tb, ta = tokens(before), tokens(after)
    lost_total = 0
    for kind in KINDS:
        lost = sorted(set(tb[kind]) - set(ta[kind]))
        lost_total += len(lost)
        print(f"fact tokens [{kind}] before={len(tb[kind])} lost={len(lost)}")
        for tok in lost[:show]:
            print(f"    LOST {tok!r}  (was in {tb[kind][tok]})")
    for frag in new_fragments:
        sel = {n: tx for n, tx in after.items() if frag in n.replace("\\", "/")}
        seen = tokens(sel)
        new_total = 0
        for kind in KINDS:
            fresh = sorted(set(seen[kind]) - set(tb[kind]))
            new_total += len(fresh)
            for tok in fresh[:show]:
                print(f"    NEW [{kind}] {tok!r}  (in {seen[kind][tok]})")
        print(f"new fact tokens in files matching {frag!r}: {new_total} ({len(sel)} file(s))")
    print("RESULT:", "PASS (no fact token lost)" if lost_total == 0
          else f"FAIL ({lost_total} fact tokens lost: restore or justify each)")
    return 0 if lost_total == 0 else 1


if __name__ == "__main__":
    args = sys.argv[1:]
    show = 20
    if "--show" in args:
        i = args.index("--show")
        show = int(args[i + 1])
        del args[i:i + 2]
    new_fragments = []
    while "--new" in args:
        i = args.index("--new")
        new_fragments.append(args[i + 1])
        del args[i:i + 2]
    if args and args[0] == "--dups" and len(args) == 2:
        dups(files(args[1]))
    elif len(args) == 2:
        sys.exit(compare(args[0], args[1], show, new_fragments))
    else:
        print(__doc__)
        sys.exit(2)
