#!/usr/bin/env python3
"""Sample exported messages for the owner's by-eye review, and tally the verdicts.

Protocol: docs/verification/review-protocol.md.

    uv run tools/review_sample.py sample --out WORKSHEET_DIR ARCHIVE_DIR [ARCHIVE_DIR ...]
    uv run tools/review_sample.py record WORKSHEET_DIR

`sample` writes a worksheet that holds private paths and file names. `record`
prints counts and closed-list words only. Neither prints a path, a name, or
message content. The archives are only read.
"""
import argparse
import csv
import hashlib
import json
import subprocess
import sys
import unicodedata
from pathlib import Path

PER_CHECK = 3
CHECKS = {
    1: "title and invisible padding gone from message.md, kept in body.html",
    2: "no text visible in Outlook is missing from message.md",
    3: "flattened tables are still understandable",
    4: "rewritten cid: images display",
    5: "a nested embedded message is complete",
    6: "non-Latin text looks as it does in Outlook",
    7: ".msg envelope fields match Outlook (times, importance and the rest)",
}
VERDICTS = ("pass", "fail", "not_checkable", "no_instance")
BLOCKING = ("missing_content", "wrong_value", "wrong_text_decoding")
COSMETIC = ("unreadable_layout", "image_not_shown", "leftover_noise")
NON_LATIN = ("ARABIC", "ARMENIAN", "BENGALI", "CJK", "CYRILLIC", "DEVANAGARI",
             "GEORGIAN", "GREEK", "HANGUL", "HEBREW", "HIRAGANA", "KATAKANA",
             "TAMIL", "THAI")
MIN_NON_LATIN = 10


class Refused(Exception):
    """A message that is safe to print: it never holds a path or file content."""


def non_latin(folder):
    try:
        text = (folder / "message.md").read_text(encoding="utf-8")
    except FileNotFoundError:
        return False
    count = 0
    for char in text:
        if ord(char) > 0x36F and char.isalpha():
            if unicodedata.name(char, "").startswith(NON_LATIN):
                count += 1
                if count >= MIN_NON_LATIN:
                    return True
    return False


def checks_for(meta, folder):
    """The check numbers a message is eligible for."""
    body = meta.get("body") or {}
    found = []
    converted = body.get("source") in ("native_html", "rtf_html")
    if converted and {"title", "invisible_padding"} & set(body.get("preprocessing") or []):
        found.append(1)
    if converted:
        found.append(2)
    if any(loss.get("reason") == "tables_flattened" for loss in body.get("loss") or []):
        found.append(3)
    if (body.get("cid_references") or {}).get("rewritten", 0) > 0:
        found.append(4)
    if meta.get("kind") == "embedded_message":
        found.append(5)
    if non_latin(folder):
        found.append(6)
    if (meta.get("kind") == "message" and "pst_identity" not in meta
            and meta.get("envelope") is not None):
        found.append(7)
    return found


def pick(per_archive):
    """Take PER_CHECK items, one archive after another, in content_sha256 order.

    Messages with equal content are taken once.
    """
    queues = [sorted(items) for items in per_archive]
    chosen, seen = [], set()
    while len(chosen) < PER_CHECK and any(queues):
        for queue in queues:
            while queue and queue[0][0] in seen:
                queue.pop(0)
            if queue and len(chosen) < PER_CHECK:
                item = queue.pop(0)
                seen.add(item[0])
                chosen.append(item)
    return chosen


def inside(path, parent):
    return path == parent or parent in path.parents


def sample(out, archives):
    out = out.resolve()
    archives = [a.resolve() for a in archives]
    repo = Path(__file__).resolve().parent.parent
    if inside(out, repo) or any(inside(out, a) for a in archives):
        raise Refused("the worksheet folder must be outside the repository and the archives")
    if out.exists() and any(out.iterdir()):
        raise Refused("the worksheet folder is not empty")

    eligible = {check: [[] for _ in archives] for check in CHECKS}
    versions = []
    for index, archive in enumerate(archives):
        root = archive / "folder.json"
        if not root.is_file():
            raise Refused(f"archive {index + 1} has no root folder.json")
        info = json.loads(root.read_text(encoding="utf-8")).get("root") or {}
        if info.get("tool") != "teaspoon" or info.get("export_state") != "finished":
            raise Refused(f"archive {index + 1} is not a finished teaspoon export")
        versions.append(str(info.get("tool_version")))
        total = 0
        for path in archive.rglob("metadata.json"):
            meta = json.loads(path.read_text(encoding="utf-8"))
            # An attachment may itself be called metadata.json.
            if meta.get("kind") not in ("message", "embedded_message"):
                continue
            digest = meta.get("content_sha256")
            if digest is None:
                continue
            total += 1
            where = path.parent
            tie = hashlib.sha256(where.relative_to(archive).as_posix().encode()).hexdigest()
            entry = (digest, tie, str(where), str(meta.get("source_file")))
            for check in checks_for(meta, where):
                eligible[check][index].append(entry)
        print(f"archive_{index + 1}_messages_considered={total}")

    out.mkdir(parents=True, exist_ok=True)
    rows, lines, counts = [], ["PRIVATE: folder and file names. Do not share this file.", ""], {}
    for check, title in CHECKS.items():
        chosen = pick(eligible[check])
        counts[str(check)] = len(chosen)
        lines.append(f"Check {check}: {title}")
        if not chosen:
            rows.append((check, 0, "no_instance", ""))
            lines.append("  no instance")
        for number, (_, _, where, source) in enumerate(chosen, start=1):
            rows.append((check, number, "", ""))
            lines.append(f"  item {check}.{number}")
            lines.append(f"    folder: {where}")
            lines.append(f"    source: {source}")
        print(f"check_{check}_sampled={len(chosen)}")

    (out / "items.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    with (out / "results.csv").open("w", encoding="utf-8", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(("check", "item", "verdict", "defect"))
        writer.writerows(rows)
    (out / "sample.json").write_text(
        json.dumps({"tool_versions": versions, "sampled": counts}), encoding="utf-8")


def record(out):
    info = json.loads((out / "sample.json").read_text(encoding="utf-8"))
    with (out / "results.csv").open(encoding="utf-8-sig", newline="") as handle:
        rows = list(csv.DictReader(handle))

    expected = {(str(c), str(i)) for c, n in info["sampled"].items() for i in range(1, n + 1)}
    expected |= {(str(c), "0") for c, n in info["sampled"].items() if n == 0}
    if sorted((r.get("check"), r.get("item")) for r in rows) != sorted(expected):
        raise Refused("results.csv rows were added, removed or repeated")

    blank = sum(not (r.get("verdict") or "").strip() for r in rows)
    if blank:
        raise Refused(f"{blank} rows have no verdict")

    for number, row in enumerate(rows, start=2):
        verdict = (row.get("verdict") or "").strip()
        defect = (row.get("defect") or "").strip()
        ok = verdict in VERDICTS and None not in row
        ok = ok and (verdict == "no_instance") == (row["item"] == "0")
        ok = ok and (defect in BLOCKING + COSMETIC if verdict == "fail" else defect == "")
        if not ok:
            # The value is not echoed: it could be free text holding content.
            raise Refused(f"results.csv line {number}: verdict or defect is not allowed")
        row["verdict"], row["defect"] = verdict, defect

    head = subprocess.run(["git", "rev-parse", "--short", "HEAD"], capture_output=True,
                          text=True, cwd=Path(__file__).resolve().parent)
    print(f"Sampled review. Export tool_version: {', '.join(sorted(set(info['tool_versions'])))}. "
          f"Archives: {len(info['tool_versions'])}. "
          f"Protocol commit: {head.stdout.strip() or 'unknown'}.")
    print()
    print("| Check | Sampled | pass | fail | not_checkable | no_instance | Defects |")
    print("|---|---|---|---|---|---|---|")
    blocking = 0
    for check in CHECKS:
        mine = [r for r in rows if r["check"] == str(check)]
        tally = [sum(r["verdict"] == v for r in mine) for v in VERDICTS]
        defects = [r["defect"] for r in mine if r["defect"]]
        blocking += sum(d in BLOCKING for d in defects)
        text = ", ".join(f"{d} {defects.count(d)}" for d in sorted(set(defects))) or "none"
        cells = [check, info["sampled"][str(check)], *tally, text]
        print("| " + " | ".join(str(c) for c in cells) + " |")
    print()
    print(f"Blocking failures: {blocking}.")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="command", required=True)
    s = sub.add_parser("sample")
    s.add_argument("--out", type=Path, required=True)
    s.add_argument("archives", type=Path, nargs="+")
    r = sub.add_parser("record")
    r.add_argument("worksheet", type=Path)
    args = parser.parse_args()
    try:
        if args.command == "sample":
            sample(args.out, args.archives)
        else:
            record(args.worksheet)
    except Refused as refusal:
        print(f"error: {refusal}", file=sys.stderr)
        return 1
    except Exception as error:  # a traceback would print private paths
        print(f"error: {type(error).__name__}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
