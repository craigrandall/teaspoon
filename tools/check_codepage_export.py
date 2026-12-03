#!/usr/bin/env python3
"""Compare a v0.1.42 export with a v0.1.43 export of the same PST (the accepted checks).

    uv run check_codepage_export.py <baseline_export_root> <new_export_root> [--report FILE] [--fast]

Both roots are the export's own root folder (`<out>/<PST stem>`), the one that holds the root
`folder.json`. Prints counts only, never content. `--report FILE` also writes the relative paths behind each
failure to FILE (they contain subjects, so keep that file local).

`--fast` compares attachment files by size only instead of hashing them (they are copied byte for
byte and not touched by the code page change; every other file is still hashed). The default
hashes everything and took about 18 minutes on `crkb.pst` (two trees of 28,222 files).

The two exports must use output roots of the same length: names are truncated to fit the path
budget, so a longer root renames files and the comparison fails for reasons that have nothing to
do with code pages. The script prints the differing numeric fields of the root `folder.json` to
make that visible. Exit status 0 when every check holds, 1 when a
check fails, 2 on bad arguments.

The checks (decision 17 and the replacement for the "29 plus version" check):

  1. Same set of files in both trees.
  2. Content files (everything but `metadata.json` and the root `folder.json`) differ only for the
     messages that had `undecodable_bytes_replaced` loss in the baseline (the set S, 29 on
     `crkb.pst`), or a subset of S. The root `folder.json` differs only in `tool_version`.
  3. `metadata.json`: with `body.decoding` removed from the new file, it differs from the baseline
     only for messages in S, and only in `body.loss` and `body.originals` (a message whose HTML
     was recovered from its RTF keeps that HTML as `body.html`, and decoding it correctly changes
     its size and SHA-256).
  4. `body.decoding` is non-null exactly where `body.source` is `native_html` or `rtf_html`;
     `replaced_code_pages` is non-empty exactly where the loss list has
     `undecodable_bytes_replaced`; both lists are ascending without repeats.
"""

import hashlib
import json
import sys
import time
from collections import Counter
from pathlib import Path

UNDECODABLE = "undecodable_bytes_replaced"
HTML_SOURCES = {"native_html", "rtf_html"}


def tree(root):
    return {p.relative_to(root).as_posix(): p for p in root.rglob("*") if p.is_file()}


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def same_bytes(a, b):
    """Equal size first (cheap), then equal SHA-256, read in 1 MiB chunks."""
    return a.stat().st_size == b.stat().st_size and digest(a) == digest(b)


def leaf_diffs(old, new, prefix=""):
    """Paths where two JSON values differ; numeric and boolean leaves carry old and new."""
    if isinstance(old, dict) and isinstance(new, dict):
        out = []
        for key in sorted(set(old) | set(new)):
            if key not in old or key not in new:
                out.append((f"{prefix}{key}", "<missing>", "<missing>"))
            else:
                out.extend(leaf_diffs(old[key], new[key], f"{prefix}{key}."))
        return out
    if old == new:
        return []
    numeric = isinstance(old, (int, float, bool)) and isinstance(new, (int, float, bool))
    return [(prefix.rstrip("."), old if numeric else "<text>", new if numeric else "<text>")]


def load(path):
    return json.loads(path.read_text(encoding="utf-8"))


def loss_bytes(meta):
    return sum(item["count"] for item in meta["body"]["loss"] if item["reason"] == UNDECODABLE)


def without(meta, *keys):
    copy = json.loads(json.dumps(meta))
    target = copy["body"] if keys[0].startswith("body.") else copy
    for key in keys:
        target.pop(key.removeprefix("body."), None)
    return copy


def ascending(values):
    return values == sorted(set(values))


def main():
    started = time.time()
    args = sys.argv[1:]
    report_path = None
    fast = "--fast" in args
    if fast:
        args.remove("--fast")
    if "--report" in args:
        at = args.index("--report")
        if at + 1 >= len(args):
            print(__doc__)
            return 2
        report_path = Path(args[at + 1])
        del args[at:at + 2]
    if len(args) != 2:
        print(__doc__)
        return 2
    base_root, new_root = Path(args[0]), Path(args[1])
    report = []
    for root in (base_root, new_root):
        if not (root / "folder.json").is_file():
            print(f"not an export root (no folder.json): {root}")
            return 2
    base, new = tree(base_root), tree(new_root)
    failures = []

    # 1. the same files
    only_base, only_new = sorted(set(base) - set(new)), sorted(set(new) - set(base))
    if only_base or only_new:
        failures.append(f"file sets differ: {len(only_base)} only in baseline, {len(only_new)} only in new")
        report += [f"only_in_baseline\t{rel}" for rel in only_base]
        report += [f"only_in_new\t{rel}" for rel in only_new]

    meta_dirs = {rel.rsplit("/", 1)[0] if "/" in rel else "" for rel in base if rel.endswith("metadata.json")
                 and rel.rsplit("/", 1)[-1] == "metadata.json"}

    def owner(rel):
        parent = rel.rsplit("/", 1)[0] if "/" in rel else ""
        while True:
            if parent in meta_dirs:
                return parent
            if not parent:
                return None
            parent = parent.rsplit("/", 1)[0] if "/" in parent else ""

    # the set S: messages with undecodable loss in the baseline
    s_dirs = set()
    base_meta = {}
    for rel, path in base.items():
        if rel.rsplit("/", 1)[-1] == "metadata.json":
            meta = load(path)
            directory = rel.rsplit("/", 1)[0] if "/" in rel else ""
            base_meta[directory] = meta
            if "body" in meta and loss_bytes(meta) > 0:
                s_dirs.add(directory)

    content_changed = set()
    meta_changed = set()
    folder_json_other_changes = 0
    changed_kinds = Counter()

    for rel in sorted(set(base) & set(new)):
        name = rel.rsplit("/", 1)[-1]
        if name == "metadata.json":
            directory = rel.rsplit("/", 1)[0] if "/" in rel else ""
            old_meta, new_meta = base_meta[directory], load(new[rel])
            if "body" not in old_meta or "body" not in new_meta:
                if old_meta != new_meta:
                    failures.append("a metadata.json without a body object changed")
                continue
            stripped = without(new_meta, "body.decoding")
            if stripped != old_meta:
                meta_changed.add(directory)
                if directory not in s_dirs:
                    failures.append("metadata.json changed (beyond body.decoding) outside the baseline's lossy set")
                    report.append(f"metadata_changed_outside_S\t{rel}")
                elif without(stripped, "body.loss", "body.originals") != without(
                    old_meta, "body.loss", "body.originals"
                ):
                    failures.append("metadata.json of a lossy message changed beyond body.loss and body.originals")
                    report.append(f"metadata_changed_beyond_loss_and_originals\t{rel}")
        elif rel == "folder.json":
            old_root, new_root_json = load(base[rel]), load(new[rel])
            old_root.get("root", {}).pop("tool_version", None)
            new_root_json.get("root", {}).pop("tool_version", None)
            if old_root != new_root_json:
                failures.append("the root folder.json differs in more than tool_version")
                for field, old_value, new_value in leaf_diffs(old_root, new_root_json):
                    print(f"root folder.json differs at {field}: {old_value} -> {new_value}")
        else:
            known = ("message.md", "metadata.json", "folder.json", "body.html", "body.rtf", "body.txt")
            kind = (
                name
                if name in known
                else "attachment" if "/attachments/" in f"/{rel}" else "other"
            )
            if fast and kind == "attachment":
                changed = base[rel].stat().st_size != new[rel].stat().st_size
            else:
                changed = not same_bytes(base[rel], new[rel])
            if not changed:
                continue
            changed_kinds[kind] += 1
            if name == "folder.json":
                folder_json_other_changes += 1
                report.append(f"folder_json_changed\t{rel}")
                continue
            owning = owner(rel)
            content_changed.add(owning if owning is not None else rel)
            if owning not in s_dirs:
                failures.append("a content file changed outside the baseline's lossy set")
                report.append(f"content_changed_outside_S\t{rel}")

    if folder_json_other_changes:
        failures.append(f"{folder_json_other_changes} folder.json file(s) changed")

    # 4. the decoding field in the new tree
    decoding_present = decoding_null = replaced_listed = 0
    pages = Counter()
    replaced_pages = Counter()
    new_loss_total = 0
    bad_field = 0
    for rel, path in new.items():
        if rel.rsplit("/", 1)[-1] != "metadata.json":
            continue
        meta = load(path)
        body = meta.get("body")
        if body is None:
            continue
        decoding = body.get("decoding", "MISSING")
        lossy = loss_bytes(meta) > 0
        new_loss_total += loss_bytes(meta)
        if decoding == "MISSING":
            bad_field += 1
            continue
        if body["source"] in HTML_SOURCES:
            if decoding is None:
                bad_field += 1
                continue
            decoding_present += 1
            if not (ascending(decoding["code_pages"]) and ascending(decoding["replaced_code_pages"])):
                bad_field += 1
            if bool(decoding["replaced_code_pages"]) != lossy:
                bad_field += 1
            pages.update(decoding["code_pages"])
            replaced_pages.update(decoding["replaced_code_pages"])
            replaced_listed += bool(decoding["replaced_code_pages"])
        else:
            decoding_null += 1
            if decoding is not None:
                bad_field += 1
    if bad_field:
        failures.append(f"{bad_field} message(s) break the body.decoding rules")

    print(f"files: baseline {len(base)}, new {len(new)}" + (" (attachments compared by size)" if fast else ""))
    print(f"messages with a body object: baseline {len(base_meta)}")
    print(f"lossy set S (baseline undecodable loss): {len(s_dirs)} messages, "
          f"{sum(loss_bytes(base_meta[d]) for d in s_dirs)} bytes")
    print(f"S messages with changed content files: {len(content_changed & s_dirs)}; "
          f"with changed metadata.json: {len(meta_changed & s_dirs)}")
    print("changed content files by kind: "
          + (", ".join(f"{k}: {n}" for k, n in sorted(changed_kinds.items())) or "none"))
    print(f"replaced bytes now: {new_loss_total}; messages still listing replaced pages: {replaced_listed}")
    print(f"body.decoding non-null: {decoding_present}; null: {decoding_null}")
    print("code pages in effect (messages): " + ", ".join(f"{p}: {n}" for p, n in sorted(pages.items())))
    print("pages with replaced bytes (messages): "
          + (", ".join(f"{p}: {n}" for p, n in sorted(replaced_pages.items())) or "none"))
    print(f"elapsed: {time.time() - started:.1f} s")
    if report_path is not None:
        report_path.write_text("\n".join(report) + ("\n" if report else ""), encoding="utf-8")
        print(f"wrote {len(report)} path(s) to {report_path}")
    if failures:
        print(f"FAILED ({len(failures)}):")
        for failure in sorted(set(failures)):
            print("  " + failure)
        return 1
    print("all checks hold")
    return 0


if __name__ == "__main__":
    sys.exit(main())
