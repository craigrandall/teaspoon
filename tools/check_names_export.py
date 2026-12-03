# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Before/after check of the attachment-names fix (release 0.1.46 candidate).

Compares two exports of the SAME PST made at the same tool version and output-root length, one
before the fix and one after it, and prints counts only (key=value lines; no subject, name, or
path). The fix may change attachment names, and through them the attachment file names, the
`cid:` link targets in `message.md`, collision suffixes, and the longest path. It must change
nothing else. The checks:

  - the same messages, matched by PST node ID (longer attachment names can make the planner
    shorten a message directory to keep its attachments inside the path budget, so a message
    directory may be renamed; each rename is counted and described, never silently matched);
  - every `metadata.json` equal once `attachments[*].name` and `attachments[*].file` (and, for a
    renamed directory, `directory`) are removed;
  - every attachment's bytes, SHA-256, method, status, reason, content ID, and inline flag equal,
    index by index;
  - the body files and the `body` objects identical;
  - every `message.md` equal, or different only on lines that name an attachment;
  - every `folder.json` equal, apart from `root.planned_longest_relative_path_units` and the
    names of renamed message directories in `children`;
  - the names: how many changed, what the old ones looked like (8.3 alias shape, empty, other),
    whether the new ones still look like aliases, and whether a changed name is consistent with
    the old one (the old stem, without any `~N`, is a prefix of the new name once both are
    reduced to lower-case letters and digits, as an 8.3 alias drops spaces and punctuation).

Usage:

    uv run check_names_export.py --before C:\\o.crkb.45\\crkb --after C:\\p.crkb.45\\crkb
    uv run check_names_export.py --before ... --after ... --fast     (body files by size only)

Each root is the archive root: the directory that holds the root folder.json.
"""

from __future__ import annotations

import argparse
import copy
import filecmp
import json
import os
import re
import sys
from collections import Counter
from pathlib import Path

SHORT83 = re.compile(r"^[^.~\\/:]{1,6}~[0-9]{1,3}(\.[^.]{0,3})?$")
BODY_FILES = ("body.html", "body.rtf", "body.txt")
ATTACHMENT_FIELDS = ("sha256", "bytes", "method", "method_code", "status", "reason", "content_id", "inline")


def walk(root: Path) -> tuple[dict[str, dict], dict[str, dict]]:
    """(message metadata by relative dir, folder.json by relative dir), posix separators."""
    messages: dict[str, dict] = {}
    folders: dict[str, dict] = {}
    for dirpath, _dirs, files in os.walk(root):
        rel = Path(dirpath).relative_to(root).as_posix()
        rel = "" if rel == "." else rel
        if "metadata.json" in files:
            with open(Path(dirpath) / "metadata.json", encoding="utf-8") as handle:
                messages[rel] = json.load(handle)
        elif "folder.json" in files:
            with open(Path(dirpath) / "folder.json", encoding="utf-8") as handle:
                folders[rel] = json.load(handle)
    return messages, folders


def name_shape(name: str | None) -> str:
    if not name:
        return "empty"
    return "alias" if SHORT83.match(name) else "other"


def stem_without_tilde(name: str) -> str:
    stem = name.rsplit(".", 1)[0] if "." in name else name
    return stem.split("~", 1)[0]


def reduced(text: str) -> str:
    """Lower-case letters and digits only (an 8.3 alias drops spaces and punctuation)."""
    return re.sub(r"[^0-9a-z]", "", text.casefold())


def extension(name: str) -> str:
    return name.rsplit(".", 1)[1].casefold() if "." in name else ""


def stripped(meta: dict, drop_directory: bool = False) -> dict:
    out = copy.deepcopy(meta)
    if drop_directory:
        out.pop("directory", None)
    for attachment in out.get("attachments") or []:
        attachment.pop("name", None)
        attachment.pop("file", None)
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--before", required=True, help="archive root of the export made before the fix")
    ap.add_argument("--after", required=True, help="archive root of the export made after the fix")
    ap.add_argument("--fast", action="store_true", help="compare body files by size only")
    args = ap.parse_args()

    before_root, after_root = Path(args.before), Path(args.after)
    for root in (before_root, after_root):
        if not (root / "folder.json").is_file():
            print("error=root_folder_json_not_found", file=sys.stderr)
            return 1

    before_messages, before_folders = walk(before_root)
    after_messages, after_folders = walk(after_root)
    c: Counter = Counter()

    c["messages_before"] = len(before_messages)
    c["messages_after"] = len(after_messages)

    def by_node(messages: dict[str, dict]) -> dict:
        nodes: dict = {}
        for rel, meta in messages.items():
            node = (meta.get("pst_identity") or {}).get("node_id")
            if node is None or node in nodes:
                c["message_node_id_missing_or_duplicate"] += 1
            else:
                nodes[node] = rel
        return nodes

    nodes_before, nodes_after = by_node(before_messages), by_node(after_messages)
    c["messages_only_before_by_node_id"] = len(set(nodes_before) - set(nodes_after))
    c["messages_only_after_by_node_id"] = len(set(nodes_after) - set(nodes_before))
    pairs = [(nodes_before[n], nodes_after[n]) for n in sorted(set(nodes_before) & set(nodes_after))]
    c["messages_matched"] = len(pairs)
    rename_map: dict[tuple[str, str], str] = {}

    for rel_before, rel_after in pairs:
        b, a = before_messages[rel_before], after_messages[rel_after]
        renamed = rel_before != rel_after
        if renamed:
            c["message_dirs_renamed"] += 1
            parent_b, name_b = os.path.split(rel_before)
            parent_a, name_a = os.path.split(rel_after)
            if parent_b != parent_a:
                c["message_dirs_moved_to_another_folder"] += 1
            rename_map[(parent_b, name_b)] = name_a
            db, da = b.get("directory") or {}, a.get("directory") or {}
            if db.get("original") == da.get("original"):
                c["renamed_directory_original_equal"] += 1
            if "truncated" in (db.get("adjustments") or []):
                c["renamed_before_has_truncated"] += 1
            if "truncated" in (da.get("adjustments") or []):
                c["renamed_after_has_truncated"] += 1
            if len(name_a) < len(name_b):
                c["renamed_to_shorter"] += 1
            elif len(name_a) > len(name_b):
                c["renamed_to_longer"] += 1
            else:
                c["renamed_same_length"] += 1

        # metadata.json apart from the attachment names (and a renamed directory's record)
        sb, sa = stripped(b, renamed), stripped(a, renamed)
        if sb == sa:
            c["metadata_equal_apart_from_attachment_names"] += 1
        else:
            c["metadata_other_difference"] += 1
            for key in sorted(set(sb) | set(sa)):
                if sb.get(key) != sa.get(key):
                    c[f"metadata_other_difference_in_{key}"] += 1

        # attachments, index by index
        ab, aa = b.get("attachments") or [], a.get("attachments") or []
        if len(ab) != len(aa):
            c["attachment_count_differs"] += 1
            continue
        c["attachments_compared"] += len(ab)
        for old, new in zip(ab, aa):
            for field in ATTACHMENT_FIELDS:
                if old.get(field) != new.get(field):
                    c[f"attachment_{field}_differs"] += 1
            old_name = (old.get("name") or {}).get("original")
            new_name = (new.get("name") or {}).get("original")
            c[f"name_before_{name_shape(old_name)}"] += 1
            c[f"name_after_{name_shape(new_name)}"] += 1
            old_file, new_file = old.get("file"), new.get("file")
            for label, file_name in (("before", old_file), ("after", new_file)):
                if file_name and "~" in file_name:
                    c[f"attachment_files_with_tilde_{label}"] += 1
            for label, meta_name in (("before", old.get("name")), ("after", new.get("name"))):
                if meta_name and "tilde_replaced" in (meta_name.get("adjustments") or []):
                    c[f"names_tilde_replaced_{label}"] += 1
            if old_name == new_name:
                c["names_unchanged"] += 1
                continue
            c["names_changed"] += 1
            c[f"names_changed_from_{name_shape(old_name)}"] += 1
            if old_name and new_name:
                if reduced(new_name).startswith(reduced(stem_without_tilde(old_name))):
                    c["names_changed_consistent_with_old_stem"] += 1
                else:
                    c["names_changed_not_consistent_with_old_stem"] += 1
                    if not old_name.isascii():
                        c["inconsistent_old_name_non_ascii"] += 1
                    if not new_name.isascii():
                        c["inconsistent_new_name_non_ascii"] += 1
                    if not reduced(stem_without_tilde(old_name)):
                        c["inconsistent_old_stem_empty_when_reduced"] += 1
                    if extension(old_name) == extension(new_name):
                        c["inconsistent_same_extension"] += 1
                    if len(old_name) > 12:
                        c["inconsistent_old_name_longer_than_12"] += 1
                if len(new_name) < len(old_name):
                    c["names_changed_to_shorter"] += 1

        # body files and the body object
        if b.get("body") == a.get("body"):
            c["body_object_equal"] += 1
        else:
            c["body_object_differs"] += 1
        for name in BODY_FILES:
            fb, fa = before_root / rel_before / name, after_root / rel_after / name
            if fb.exists() != fa.exists():
                c["body_file_presence_differs"] += 1
            elif fb.exists():
                same = (
                    fb.stat().st_size == fa.stat().st_size
                    if args.fast
                    else filecmp.cmp(fb, fa, shallow=False)
                )
                c["body_files_identical" if same else "body_files_differ"] += 1

        # message.md: equal, or different only on lines that name an attachment
        mb = (before_root / rel_before / "message.md").read_text(encoding="utf-8")
        ma = (after_root / rel_after / "message.md").read_text(encoding="utf-8")
        if mb == ma:
            c["message_md_identical"] += 1
        else:
            lb, la = mb.split("\n"), ma.split("\n")
            if len(lb) == len(la) and all(
                x == y or ("attachments/" in x and "attachments/" in y) for x, y in zip(lb, la)
            ):
                c["message_md_differs_only_in_attachment_lines"] += 1
            else:
                c["message_md_other_difference"] += 1

    # folder.json apart from the longest planned path
    folder_keys = sorted(set(before_folders) | set(after_folders))
    for rel in folder_keys:
        fb, fa = before_folders.get(rel), after_folders.get(rel)
        if fb is None or fa is None:
            c["folder_json_only_in_one_export"] += 1
            continue
        c["folder_json_compared"] += 1
        nb, na = copy.deepcopy(fb), copy.deepcopy(fa)
        for child in nb.get("children") or []:
            if child.get("kind") == "message":
                mapped = rename_map.get((rel, child.get("directory_name")))
                if mapped is not None:
                    child["directory_name"] = mapped
                    c["folder_json_children_mapped_through_renames"] += 1
        if rel == "":
            for doc in (nb, na):
                (doc.get("root") or {}).pop("planned_longest_relative_path_units", None)
        if nb == na:
            c["folder_json_equal"] += 1
        else:
            c["folder_json_other_difference"] += 1
    root_b = before_folders.get("") or {}
    root_a = after_folders.get("") or {}
    print("check=names_export")
    for key in sorted(c):
        print(f"{key}={c[key]}")
    print(
        "root_planned_longest_relative_path_units_before="
        f"{(root_b.get('root') or {}).get('planned_longest_relative_path_units')}"
    )
    print(
        "root_planned_longest_relative_path_units_after="
        f"{(root_a.get('root') or {}).get('planned_longest_relative_path_units')}"
    )
    failures = sum(
        c[key]
        for key in (
            "messages_only_before_by_node_id",
            "messages_only_after_by_node_id",
            "message_node_id_missing_or_duplicate",
            "message_dirs_moved_to_another_folder",
            "metadata_other_difference",
            "attachment_count_differs",
            "body_object_differs",
            "body_file_presence_differs",
            "body_files_differ",
            "message_md_other_difference",
            "folder_json_only_in_one_export",
            "folder_json_other_difference",
            "attachment_sha256_differs",
            "attachment_bytes_differs",
            "attachment_method_differs",
            "attachment_method_code_differs",
            "attachment_status_differs",
            "attachment_reason_differs",
            "attachment_content_id_differs",
            "attachment_inline_differs",
        )
    )
    print(f"checks_failed={failures}")
    print("result=" + ("pass" if failures == 0 else "differences_found"))
    return 0 if failures == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
