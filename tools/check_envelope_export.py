# /// script
# requires-python = ">=3.10"
# ///
"""Compares two teaspoon PST exports, the one made before drop B and the one made after it.

    uv run check_envelope_export.py BEFORE_ROOT AFTER_ROOT [--report AFTER_STDOUT.txt] [--fast]

BEFORE_ROOT and AFTER_ROOT are the archive roots (the folders that hold the root folder.json),
exported to output paths of the same length. Pass means:

- the same files exist in both;
- every file other than `message.md` and `metadata.json` of a message is byte-identical (the root
  folder.json may differ in `root.tool_version` only);
- `metadata.json` differs only inside the `envelope` object, and the before side's envelope is the
  empty one;
- `message.md` differs only by the header lines under the title (From, On behalf of, To, Cc, Bcc,
  Date, Importance, Sensitivity): the lines the `metadata.json` envelope calls for are there, in
  order, directly under the title, and removing them gives the before file exactly.

It prints counts only: no subject, name, address, or path. With `--report` it also compares the
presence counts it derived from the written `metadata.json` files with the `export_pst_envelope_*`
counters that the export printed (save that run's standard output to a file for this). `--fast`
compares sizes, not hashes, for files under `attachments/` folders (they are untouched by drop B).
The exit status is 0 only if every check passed.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import sys
from collections import Counter
from pathlib import Path

EMPTY_ENVELOPE = {
    "sender": None,
    "sent_representing": None,
    "recipients": [],
    "recipients_unlisted": 0,
    "submit_time_filetime": None,
    "delivery_time_filetime": None,
    "date_utc": None,
    "importance": None,
    "sensitivity": None,
    "conversation_topic": None,
    "conversation_index_hex": None,
    "transport_headers": None,
}

HEADER_PREFIXES = {
    "from": "- **From:** ",
    "on_behalf_of": "- **On behalf of:** ",
    "to": "- **To:** ",
    "cc": "- **Cc:** ",
    "bcc": "- **Bcc:** ",
    "date": "- **Date:** ",
    "importance": "- **Importance:** ",
    "sensitivity": "- **Sensitivity:** ",
}


def long_path(path: Path) -> str:
    """A path the Windows API accepts past 259 characters."""
    text = str(path.resolve())
    if os.name == "nt" and not text.startswith("\\\\?\\"):
        return "\\\\?\\" + text
    return text


def list_files(root: Path) -> dict[str, Path]:
    files: dict[str, Path] = {}
    for current, _dirs, names in os.walk(long_path(root)):
        for name in names:
            full = Path(current) / name
            rel = os.path.relpath(full, long_path(root)).replace("\\", "/")
            files[rel] = full
    return files


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def load_json(path: Path) -> dict:
    with open(path, "rb") as handle:
        return json.loads(handle.read().decode("utf-8"))


def read_text(path: Path) -> str:
    with open(path, "rb") as handle:
        return handle.read().decode("utf-8").replace("\r\n", "\n")


HEADER_ORDER = ["from", "on_behalf_of", "to", "cc", "bcc", "date", "importance", "sensitivity"]


def expected_headers(envelope: dict) -> list[str]:
    """The header lines `message.md` shows for this envelope, in the order it shows them."""
    wanted: set[str] = set()
    if envelope["sender"] is not None:
        wanted.add("from")
    if envelope["sent_representing"] is not None:
        wanted.add("on_behalf_of")
    kinds = {r["kind"] for r in envelope["recipients"]}
    for kind in ("to", "cc", "bcc"):
        if kind in kinds:
            wanted.add(kind)
    if envelope["date_utc"] is not None:
        wanted.add("date")
    if envelope["importance"] not in (None, 1):
        wanted.add("importance")
    if envelope["sensitivity"] not in (None, 0):
        wanted.add("sensitivity")
    return [name for name in HEADER_ORDER if name in wanted]


def strip_expected_headers(
    text: str, expected: list[str], date_utc: str | None
) -> tuple[bool, list[str]]:
    """Removes the header lines the envelope calls for from message.md.

    Returns (the lines were there, in order, directly under the title and one blank line; the
    remaining lines). Guided by the metadata, so a body bullet that looks like a header line is
    never taken for one.
    """
    lines = text.split("\n")
    if not expected:
        return True, lines
    count = len(expected)
    block = lines[2 : 2 + count]
    ok = (
        len(lines) >= 2 + count
        and lines[1] == ""
        and len(block) == count
        and all(line.startswith(HEADER_PREFIXES[name]) for line, name in zip(block, expected))
        and all(
            line == HEADER_PREFIXES["date"] + str(date_utc)
            for line, name in zip(block, expected)
            if name == "date"
        )
    )
    if not ok:
        return False, lines
    return True, lines[:1] + lines[2 + count :]


def is_exchange_without_smtp(address: dict | None) -> bool:
    if not address:
        return False
    kind = address.get("address_type") or ""
    return kind.lower() == "ex" and address.get("smtp_address") is None


def derive_counts(envelopes: list[dict]) -> dict[str, int]:
    counts: Counter[str] = Counter()
    for env in envelopes:
        counts["messages"] += 1
        counts["sender_present"] += env["sender"] is not None
        counts["sent_representing_present"] += env["sent_representing"] is not None
        counts["submit_time_present"] += env["submit_time_filetime"] is not None
        counts["delivery_time_present"] += env["delivery_time_filetime"] is not None
        counts["importance_present"] += env["importance"] is not None
        counts["sensitivity_present"] += env["sensitivity"] is not None
        counts["conversation_topic_present"] += env["conversation_topic"] is not None
        counts["conversation_index_present"] += env["conversation_index_hex"] is not None
        counts["transport_headers_present"] += env["transport_headers"] is not None
        for recipient in env["recipients"]:
            counts["recipients_" + recipient["kind"]] += 1
        counts["recipients_unlisted"] += env["recipients_unlisted"]
        addresses = [r for r in env["recipients"]] + ([env["sender"]] if env["sender"] else [])
        counts["exchange_without_smtp"] += sum(is_exchange_without_smtp(a) for a in addresses)
    return dict(counts)


def parse_report(path: Path) -> dict[str, int]:
    prefix = "export_pst_envelope_"
    values: dict[str, int] = {}
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        if line.startswith(prefix) and "=" in line:
            key, _, value = line[len(prefix):].partition("=")
            if value.strip().isdigit():
                values[key] = int(value.strip())
    return values


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--report", type=Path, help="saved standard output of the after export")
    parser.add_argument("--fast", action="store_true", help="sizes only under attachments/")
    args = parser.parse_args()

    failures: Counter[str] = Counter()
    before = list_files(args.before)
    after = list_files(args.after)
    print(f"files_before={len(before)}")
    print(f"files_after={len(after)}")
    only_before = sorted(set(before) - set(after))
    only_after = sorted(set(after) - set(before))
    print(f"files_only_before={len(only_before)}")
    print(f"files_only_after={len(only_after)}")
    failures["file_lists_differ"] += len(only_before) + len(only_after)

    common = sorted(set(before) & set(after))
    identical = 0
    differing_other = 0
    root_folder_json_version_only = 0
    message_md_changed = 0
    metadata_changed = 0
    envelopes: list[dict] = []
    header_files_checked = 0

    for rel in common:
        leaf = rel.rsplit("/", 1)[-1]
        in_attachments = "/attachments/" in rel
        b_path, a_path = before[rel], after[rel]

        if leaf == "metadata.json" and not in_attachments:
            b_meta, a_meta = load_json(b_path), load_json(a_path)
            if b_meta.get("kind") != "message":
                if b_meta == a_meta:
                    identical += 1
                else:
                    differing_other += 1
                continue
            b_env = b_meta.pop("envelope", None)
            a_env = a_meta.pop("envelope", None)
            if b_env != EMPTY_ENVELOPE:
                failures["before_envelope_not_empty"] += 1
            if a_env is None or set(a_env) != set(EMPTY_ENVELOPE):
                failures["after_envelope_shape"] += 1
                continue
            if b_meta != a_meta:
                failures["metadata_differs_outside_envelope"] += 1
            if a_env != b_env:
                metadata_changed += 1
            envelopes.append(a_env)
            continue

        if leaf == "message.md" and not in_attachments:
            header_files_checked += 1
            meta_rel = rel[: -len("message.md")] + "metadata.json"
            env = load_json(after[meta_rel]).get("envelope") if meta_rel in after else None
            if env is None or set(env) != set(EMPTY_ENVELOPE):
                failures["message_md_without_readable_envelope"] += 1
                continue
            expected = expected_headers(env)
            found, a_rest = strip_expected_headers(read_text(a_path), expected, env["date_utc"])
            if not found:
                failures["message_md_headers_disagree_with_metadata"] += 1
                continue
            if expected:
                message_md_changed += 1
            if a_rest != read_text(b_path).split("\n"):
                failures["message_md_differs_outside_header_lines"] += 1
            continue

        if rel == "folder.json":
            # The archive root: only the tool version may differ.
            b_json, a_json = load_json(b_path), load_json(a_path)
            for doc in (b_json, a_json):
                doc.get("root", {}).pop("tool_version", None)
            if b_json != a_json:
                differing_other += 1
            else:
                identical += 1
                if sha256(b_path) != sha256(a_path):
                    root_folder_json_version_only += 1
            continue

        same = os.path.getsize(b_path) == os.path.getsize(a_path)
        if same and not (args.fast and in_attachments):
            same = sha256(b_path) == sha256(a_path)
        if same:
            identical += 1
        else:
            differing_other += 1

    failures["other_files_differ"] += differing_other
    print(f"files_identical={identical}")
    print(f"files_differing_other={differing_other}")
    print(f"root_folder_json_differs_in_tool_version_only={root_folder_json_version_only}")
    print(f"message_md_checked={header_files_checked}")
    print(f"message_md_with_envelope_header_lines={message_md_changed}")
    print(f"metadata_json_with_envelope_filled={metadata_changed}")

    derived = derive_counts(envelopes)
    for key in sorted(derived):
        print(f"derived_{key}={derived[key]}")
    importance = Counter(str(e["importance"]) for e in envelopes)
    sensitivity = Counter(str(e["sensitivity"]) for e in envelopes)
    for value, count in sorted(importance.items()):
        print(f"derived_importance_value_{value}={count}")
    for value, count in sorted(sensitivity.items()):
        print(f"derived_sensitivity_value_{value}={count}")

    if args.report:
        reported = parse_report(args.report)
        compared = 0
        for key, value in derived.items():
            if key in reported:
                compared += 1
                if reported[key] != value:
                    failures["report_disagrees_with_files:" + key] += 1
        unaccounted = reported.get("recipient_rows_unaccounted")
        if unaccounted is None:
            failures["report_has_no_envelope_counters"] += 1
        elif unaccounted != 0:
            failures["recipient_rows_unaccounted_not_zero"] += 1
        print(f"report_counters_compared={compared}")

    total = sum(failures.values())
    for name, count in sorted(failures.items()):
        if count:
            print(f"FAILED {name}={count}")
    print(f"checks_failed={total}")
    print("result=" + ("pass" if total == 0 else "fail"))
    return 0 if total == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
