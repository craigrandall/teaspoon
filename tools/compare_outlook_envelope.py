# /// script
# requires-python = ">=3.10"
# ///
"""Compares teaspoon's exported PST envelopes with Classic Outlook's own reading of them.

    uv run compare_outlook_envelope.py EXPORT_ROOT DUMP.jsonl [--details DETAILS.jsonl] [--partial]

EXPORT_ROOT is the archive root of a PST export made with drop B. DUMP.jsonl comes from
`dump-outlook-envelope.ps1` run on the same PST. Messages are joined on the node ID: the last
four bytes (little-endian) of Outlook's entry ID (24 bytes or more) against
`pst_identity.node_id` in each message's metadata.json, with the 16 bytes before them checked
against the store's provider UID as well. `--partial` is for a dump made with `-MinRecipients`:
messages that are only in the export are expected then, and do not fail the run.

The run also fails (`result=triage`) when the dump holds an item the export lacks
(`outlook_only`), when a node ID appears twice in the dump or the export, when an entry ID cannot
be read, or when a joined record has no envelope (a `failed` record).

It prints counts only. `--details` writes each mismatch (node ID, field, both values) to a local
file for triage; that file holds real content, so keep it on this machine.

Compared per message: the sender and the sent-representing address (name, address type, email
address, SMTP address), importance, sensitivity, conversation topic, conversation index, the
transport headers, submit and delivery times, and the To / Cc / Bcc lists. An absent value and an
empty string are the same.

Three kinds of difference are counted separately as information (`info_*`), not as mismatches,
because they say that Outlook supplies something the PST does not store, which teaspoon does not
derive:

- importance or sensitivity absent in the PST while Outlook reports its default (importance 1,
  sensitivity 0);
- a recipient's SMTP address absent in the PST while Outlook reports one (equal to the email
  address, or another address);
- nothing else. Any other difference is a mismatch.

Times: the dump holds two readings of each time (taken as UTC, and converted from local time).
A time matches when either reading agrees with teaspoon's FILETIME to the second (one second of
slack either way); the counts say which reading did, so the dump script can be corrected.

Recipients: the order check compares each kind's list by display name, address type, and email
address, position by position, ignoring the SMTP field (Outlook derives that one, see above).
A list that has the same members in a different order is counted as such.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
from collections import Counter
from pathlib import Path

FLAGS = 0x1000_0000 | 0x8000_0000
KIND_NAMES = {1: "to", 2: "cc", 3: "bcc"}
DEFAULTS = {"importance": 1, "sensitivity": 0}


def long_path(path: Path) -> str:
    text = str(path.resolve())
    if os.name == "nt" and not text.startswith("\\\\?\\"):
        return "\\\\?\\" + text
    return text


def norm(value) -> str:
    return "" if value is None else str(value)


def exported_messages(root: Path) -> tuple[dict[int, dict], int]:
    messages: dict[int, dict] = {}
    duplicates = 0
    for current, _dirs, names in os.walk(long_path(root)):
        if "metadata.json" not in names:
            continue
        if f"{os.sep}attachments{os.sep}" in current + os.sep:
            continue
        with open(os.path.join(current, "metadata.json"), "rb") as handle:
            meta = json.loads(handle.read().decode("utf-8"))
        identity = meta.get("pst_identity")
        if meta.get("kind") == "message" and identity:
            duplicates += identity["node_id"] in messages
            messages[identity["node_id"]] = meta
    return messages, duplicates


def dump_records(path: Path) -> list[dict]:
    records = []
    with open(path, "rb") as handle:
        for line in handle.read().decode("utf-8-sig").splitlines():
            if line.strip():
                records.append(json.loads(line))
    return records


def entry_parts(entry_id: str) -> tuple[int, str] | None:
    """(node ID, provider UID hex) from the end of an entry ID of 24 bytes or more, else None."""
    try:
        raw = bytes.fromhex(entry_id.strip())
    except ValueError:
        return None
    if len(raw) < 24:
        return None
    return int.from_bytes(raw[-4:], "little"), raw[-20:-4].hex()


def address_tuple(address: dict | None) -> tuple[str, str, str, str]:
    address = address or {}
    return (
        norm(address.get("display_name")),
        norm(address.get("address_type")),
        norm(address.get("email_address")),
        norm(address.get("smtp_address")),
    )


def close(ours, theirs) -> bool:
    """FILETIME ticks equal to the second, one second of slack; absent equals absent."""
    if ours is None and theirs is None:
        return True
    if ours is None or theirs is None:
        return False
    return abs(int(ours) // 10_000_000 - int(theirs) // 10_000_000) <= 1


def recipient_kind(raw) -> int | None:
    if raw is None:
        return None
    return (int(raw) & 0xFFFF_FFFF) & ~FLAGS


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("export_root", type=Path)
    parser.add_argument("dump", type=Path)
    parser.add_argument("--details", type=Path)
    parser.add_argument("--partial", action="store_true", help="the dump holds only some messages")
    args = parser.parse_args()

    exported, export_duplicates = exported_messages(args.export_root)
    records = dump_records(args.dump)
    details = open(args.details, "w", encoding="utf-8") if args.details else None

    tally: Counter[str] = Counter()
    dump_by_node: dict[int, dict] = {}
    layout_unreadable = 0
    dump_duplicates = 0
    envelope_not_read = 0
    entry_lengths: Counter[int] = Counter()
    for record in records:
        entry_lengths[len(norm(record.get("entry_id")))] += 1
        parts = entry_parts(norm(record.get("entry_id")))
        if parts is None:
            layout_unreadable += 1
            continue
        dump_duplicates += parts[0] in dump_by_node
        dump_by_node[parts[0]] = {**record, "_provider_uid": parts[1]}

    def note(node: int, field: str, ours, theirs) -> None:
        if details:
            details.write(
                json.dumps({"node_id": node, "field": field, "ours": ours, "outlook": theirs}) + "\n"
            )

    def check(node: int, field: str, ours, theirs, equal: bool) -> None:
        tally[f"{field}_{'match' if equal else 'mismatch'}"] += 1
        if not equal:
            note(node, field, ours, theirs)

    def check_small_int(node: int, field: str, ours, theirs) -> None:
        """importance / sensitivity: a default reported for an absent value is information."""
        if ours == theirs:
            tally[f"{field}_match"] += 1
        elif ours is None and theirs == DEFAULTS[field]:
            tally[f"info_{field}_absent_in_pst_outlook_reports_default"] += 1
        else:
            tally[f"{field}_mismatch"] += 1
            tally[f"{field}_pair_ours_{ours}_outlook_{theirs}"] += 1
            note(node, field, ours, theirs)

    def check_time(node: int, field: str, ours, as_utc, from_local) -> None:
        utc_ok, local_ok = close(ours, as_utc), close(ours, from_local)
        tally[f"{field}_match_when_taken_as_utc"] += utc_ok
        tally[f"{field}_match_when_converted_from_local"] += local_ok
        tally[f"{field}_{'match' if utc_ok or local_ok else 'mismatch'}"] += 1
        if not (utc_ok or local_ok):
            note(node, field, ours, {"as_utc": as_utc, "from_local": from_local})

    joined = 0
    uid_match = 0
    for node, meta in sorted(exported.items()):
        record = dump_by_node.get(node)
        if record is None:
            continue
        joined += 1
        uid_match += record["_provider_uid"] == meta["pst_identity"]["provider_uid"]
        env = meta.get("envelope")
        if env is None:
            envelope_not_read += 1
            note(node, "envelope_not_read", None, None)
            continue

        for label, ours, prefix in (
            ("sender", env.get("sender"), "sender"),
            ("sent_representing", env.get("sent_representing"), "rep"),
        ):
            ours_t = address_tuple(ours)
            theirs_t = (
                norm(record.get(f"{prefix}_name")),
                norm(record.get(f"{prefix}_type")),
                norm(record.get(f"{prefix}_email")),
                norm(record.get(f"{prefix}_smtp")),
            )
            parts = ("name", "address_type", "email_address", "smtp_address")
            for part, a, b in zip(parts, ours_t, theirs_t):
                check(node, f"{label}_{part}", a, b, a == b)

        check_small_int(node, "importance", env.get("importance"), record.get("importance"))
        check_small_int(node, "sensitivity", env.get("sensitivity"), record.get("sensitivity"))
        check(node, "conversation_topic", env.get("conversation_topic"), record.get("topic"),
              norm(env.get("conversation_topic")) == norm(record.get("topic")))
        check(node, "conversation_index", env.get("conversation_index_hex"), record.get("index_hex"),
              norm(env.get("conversation_index_hex")).lower() == norm(record.get("index_hex")).lower())
        check(node, "transport_headers", env.get("transport_headers"), record.get("headers"),
              norm(env.get("transport_headers")) == norm(record.get("headers")))

        for name, ours_key, prefix in (
            ("submit_time", "submit_time_filetime", "submit"),
            ("delivery_time", "delivery_time_filetime", "delivery"),
        ):
            as_utc = record.get(f"{prefix}_ticks_as_utc")
            from_local = record.get(f"{prefix}_ticks_from_local", record.get(f"{prefix}_ticks"))
            check_time(node, name, env.get(ours_key), as_utc, from_local)

        theirs_rows = record.get("recipients") or []
        if isinstance(theirs_rows, dict):
            theirs_rows = [theirs_rows]
        theirs_by_kind: dict[str, list[tuple]] = {"to": [], "cc": [], "bcc": []}
        theirs_unlisted = 0
        for row in theirs_rows:
            kind = KIND_NAMES.get(recipient_kind(row.get("kind")))
            if kind is None:
                theirs_unlisted += 1
                continue
            theirs_by_kind[kind].append(
                (norm(row.get("name")), norm(row.get("type")), norm(row.get("email")), norm(row.get("smtp")))
            )
        ours_by_kind: dict[str, list[tuple]] = {"to": [], "cc": [], "bcc": []}
        for recipient in env.get("recipients", []):
            ours_by_kind[recipient["kind"]].append(address_tuple(recipient))

        for kind in ("to", "cc", "bcc"):
            ours_list, theirs_list = ours_by_kind[kind], theirs_by_kind[kind]
            check(node, f"recipients_{kind}_count", len(ours_list), len(theirs_list),
                  len(ours_list) == len(theirs_list))
            if len(ours_list) != len(theirs_list):
                continue
            ours_key = [t[:3] for t in ours_list]
            theirs_key = [t[:3] for t in theirs_list]
            check(node, f"recipients_{kind}_in_order", ours_key, theirs_key, ours_key == theirs_key)
            if ours_key != theirs_key and sorted(ours_key) == sorted(theirs_key):
                tally[f"recipients_{kind}_same_members_different_order"] += 1
            if len(ours_list) >= 2:
                tally[f"recipients_{kind}_lists_with_two_or_more"] += 1
            # The SMTP field, position by position, for recipients that are the same on the
            # other three fields.
            for ours_t, theirs_t in zip(ours_list, theirs_list):
                if ours_t[:3] != theirs_t[:3]:
                    continue
                if ours_t[3] == theirs_t[3]:
                    tally["recipient_smtp_match"] += 1
                elif ours_t[3] == "" and theirs_t[3].lower() == ours_t[2].lower():
                    tally["info_recipient_smtp_absent_in_pst_outlook_reports_the_email_address"] += 1
                elif ours_t[3] == "":
                    tally["info_recipient_smtp_absent_in_pst_outlook_reports_another_address"] += 1
                elif theirs_t[3] == "":
                    tally["recipient_smtp_mismatch"] += 1
                    tally["recipient_smtp_present_in_pst_absent_in_outlook"] += 1
                    note(node, f"recipients_{kind}_smtp", ours_t[3], theirs_t[3])
                else:
                    tally["recipient_smtp_mismatch"] += 1
                    tally["recipient_smtp_both_present_and_different"] += 1
                    note(node, f"recipients_{kind}_smtp", ours_t[3], theirs_t[3])

        tally["recipients_unlisted_equal_info"] += env.get("recipients_unlisted", 0) == theirs_unlisted
        tally["recipients_unlisted_differs_info"] += env.get("recipients_unlisted", 0) != theirs_unlisted

    if details:
        details.close()

    print(f"exported_messages={len(exported)}")
    print(f"outlook_mail_items={len(records)}")
    for length in sorted(entry_lengths):
        print(f"entry_id_hex_length_{length}={entry_lengths[length]}")
    print(f"entry_ids_unreadable={layout_unreadable}")
    print(f"joined_on_node_id={joined}")
    print(f"export_only={len(set(exported) - set(dump_by_node))}")
    outlook_only = len(set(dump_by_node) - set(exported))
    print(f"outlook_only={outlook_only}")
    print(f"export_duplicate_node_ids={export_duplicates}")
    print(f"outlook_duplicate_node_ids={dump_duplicates}")
    print(f"export_envelope_not_read={envelope_not_read}")
    print(f"provider_uid_matches={uid_match}")
    mismatches = 0
    for key in sorted(tally):
        print(f"{key}={tally[key]}")
        if key.endswith("_mismatch"):
            mismatches += tally[key]
    unmatched = 0 if args.partial else len(exported) - joined
    print(f"partial={int(args.partial)}")
    print(f"field_mismatches_total={mismatches}")
    problems = outlook_only + export_duplicates + dump_duplicates + envelope_not_read + layout_unreadable
    clean = mismatches == 0 and unmatched == 0 and problems == 0 and uid_match == joined and joined > 0
    print("result=" + ("pass" if clean else "triage"))
    return 0 if clean else 1


if __name__ == "__main__":
    sys.exit(main())
