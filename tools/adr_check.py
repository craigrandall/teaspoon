#!/usr/bin/env python3
"""adr_check.py - check every ADR against ADRs/_README.md and adr-template.md.

Usage (stdlib only):  uv run tools/adr_check.py [REPO_ROOT]      (default: current directory)
Exit code 1 if any FAIL is reported; WARN and INFO never fail the run.

Rules taken from ADRs/_README.md:
  R1 filename has no date or version marking                      FAIL
  R2 links and cited repo paths resolve; no scripts cited that are
     absent from the repo (findable by others)                    FAIL / WARN
  R3 status is a template value (`superseded by` names an existing
     ADR file); ADR has a Status history just under the title when
     it was ever proposed or amended                              FAIL / WARN
  R4 outcome changes are stated in Confirmation (an extra H2 after
     Confirmation is reported)                                    WARN
  R5 template: front matter keys, required sections; the optional
     sections are required for an ADR that is not in GRANDFATHERED
     (the 16 ADRs accepted before 2026-11-30)                     FAIL / INFO
  R6 front-matter date is not older than the latest dated line in
     the status history under the title (ADRs/_README.md)         FAIL
  R8 a status history that says "partly superseded" links an ADR
     file that exists (partial supersession, ADRs/_README.md)      FAIL
  R7 the ADR lists at least 2 considered options (qualification c) FAIL
"""
import pathlib
import re
import sys

sys.dont_write_bytecode = True   # leave no __pycache__ beside the tools (nothing to ignore or commit)
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from _repo_files import Repo  # noqa: E402

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")

root = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else ".")
adrs = root / "ADRs"
repo = Repo(root)       # the files git tracks or would add; .gitignore applies (tools/_repo_files.py)
adr_files = sorted(q for q in adrs.glob("*.md") if repo.has(q.relative_to(root).as_posix()))
STATUS = {"proposed", "rejected", "accepted", "deprecated", "superseded"}
REQUIRED = ["Context and Problem Statement", "Considered Options", "Decision Outcome"]
OPTIONAL = ["Decision Drivers", "Pros and Cons of the Options", "More Information"]
OPT3 = ["Consequences", "Confirmation"]
TEMPLATE_H2 = set(REQUIRED + OPTIONAL)
# ADRs accepted before 2026-11-30 are not retrofitted with the optional sections (ADRs/_README.md).
GRANDFATHERED = {
    "archive-file-contract-and-schema-evolution.md",
    "attachment-extraction-streaming-copy-and-records.md",
    "body-selection-original-bodies-and-formatting-loss.md",
    "code-page-decoding-with-encoding-rs.md",
    "custom-MS-OXMSG-parser-grad-to-prod-msg-path.md",
    "deterministic-markdown-archive.md",
    "export-naming-collisions-and-path-budgets.md",
    "export-output-posture-consent-and-ownership.md",
    "format-independent-domain-model.md",
    "html-to-markdown-converter-and-preprocessing.md",
    "independent-differential-verification.md",
    "loss-aware-normalized-representation.md",
    "message-and-folder-identity-and-provenance.md",
    "microsoft-specifications-as-normative-authority.md",
    "pst-password-protection.md",
    "standalone-rust-execution.md",
}
results = []


def add(level, f, msg):
    results.append((level, f, msg))


for p in adr_files:
    if p.name in ("_README.md", "adr-template.md"):
        continue
    f, t = p.name, p.read_text(encoding="utf-8")
    if re.search(r"\d{4}|(?<![A-Za-z])v\d|\d\.\d", f):
        add("FAIL", f, "R1 filename carries a date or version marking")
    m = re.match(r"^---\n(.*?)\n---\n", t, re.S)
    fm = {}
    if m:
        for line in m.group(1).split("\n"):
            if ":" in line and not line.startswith("#"):
                k, v = line.split(":", 1)
                fm[k.strip()] = v.strip().strip('"')
    body = t[m.end():] if m else t
    for k in ("status", "date", "decision-makers", "consulted", "informed"):
        if k not in fm:
            add("FAIL", f, f"R5 front matter lacks `{k}`")
    if fm.get("status", "").split(" ")[0] not in STATUS:
        add("FAIL", f, f"R3 status `{fm.get('status')}` is not a template value")
    sup = re.match(r"superseded by (\S+\.md)$", fm.get("status", ""))
    if sup and not repo.has("ADRs/" + sup.group(1)):
        add("FAIL", f, f"R3 superseding ADR does not exist: {sup.group(1)}")
    h2 = re.findall(r"(?m)^## (.*)$", body)
    h3 = re.findall(r"(?m)^### (.*)$", body)
    for s in REQUIRED:
        if s not in h2:
            add("FAIL", f, f"R5 required section missing: {s}")
    miss = [s for s in OPTIONAL if s not in h2] + [s for s in OPT3 if s not in h3]
    if miss:
        add("INFO" if f in GRANDFATHERED else "FAIL", f, f"R5 {'optional' if f in GRANDFATHERED else 'required (new ADR)'} sections absent: {', '.join(miss)}")
    mo = re.search(r"(?ms)^## Considered Options\n(.*?)(?=^## )", body)
    n = len(re.findall(r"(?m)^(?:[\*\-] |\d+\. )", mo.group(1))) if mo else 0
    if n < 2:
        add("FAIL", f, f"R7 only {n} considered option(s)")
    h1 = re.search(r"(?m)^# .*$", body)
    nxt = re.search(r"(?m)^## ", body[h1.end():]) if h1 else None
    region = body[h1.end(): h1.end() + nxt.start()] if h1 and nxt else ""
    hist = re.search(r"(?i)status history", region)
    histtxt = region if hist else ""
    if not hist and re.search(r"(?i)amend|proposed 20", body):
        add("WARN", f, "R3 no Status history under the title, yet the text records an amendment or proposal")
    dates = re.findall(r"\b(20\d\d-\d\d-\d\d)\b", histtxt)
    if dates and fm.get("date") and max(dates) > fm["date"]:
        add("FAIL", f, f"R6 date {fm['date']} is older than {max(dates)} recorded in the Status history")
    if not hist and fm.get("date"):
        later = sorted(d for d in set(re.findall(r"\b(20\d\d-\d\d-\d\d)\b", body)) if d > fm["date"])
        if later:
            add("WARN", f, f"R6 no Status history, but the text carries dates after its front-matter date {fm['date']} (latest {later[-1]}): edited in place without a dated note?")
    for sup_at in re.finditer(r"(?i)partly superseded|superseded in part", region):
        nxt_link = re.match(r"[^\[]*\[[^\]]*\]\(([\w\-]+\.md)\)", region[sup_at.end():])
        if not (nxt_link and repo.has("ADRs/" + nxt_link.group(1))):
            add("FAIL", f, "R8 says partly superseded but the next link is not an existing ADR file")
    extra = [h for h in h2 if h not in TEMPLATE_H2]
    if extra:
        add("WARN", f, f"R4 non-template section(s) after acceptance: {'; '.join(e[:48] for e in extra)}")
    for link in re.findall(r"\]\(([\w\./\-]+)(?:#[^)\s]*)?\)", body):
        if not re.match(r"[a-z]+:", link) and not repo.has_link("ADRs/" + p.name, link):
            add("FAIL", f, f"R2 link does not resolve: {link}")
    for sp in set(re.findall(r"`((?:src|docs|ADRs|tests|\.github)/[\w\-\./]+\.\w+)`", body)):
        if not repo.has(sp):
            add("FAIL", f, f"R2 cited path does not exist: {sp}")
    for sc in sorted(set(re.findall(r"\b([\w\-]+\.(?:ps1|py))\b", body))):
        if sc not in repo.names:
            add("WARN", f, f"R2 cites script not in the repo (not findable): {sc}")

order = {"FAIL": 0, "WARN": 1, "INFO": 2}
for lv, f, msg in sorted(results, key=lambda r: (order[r[0]], r[1])):
    print(f"{lv:4} {f[:52]:52} {msg}")
counts = {k: sum(1 for r in results if r[0] == k) for k in order}
n_adr = len([p for p in adr_files if p.name not in ('_README.md', 'adr-template.md')])
print(f"\n{n_adr} ADRs checked: FAIL={counts['FAIL']} WARN={counts['WARN']} INFO={counts['INFO']}")
sys.exit(1 if counts["FAIL"] else 0)
