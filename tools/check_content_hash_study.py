# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Q11 study: how well does a strict content hash link duplicate messages?

Reads an EXISTING teaspoon export (release v0.1.44 or later, so the envelope is filled for a PST)
and never writes anything. It computes, from each message's own metadata.json, the provisional
strict content hash (scheme tsp-content-1, see docs/schema/archive-schema-1.md section 9) and three
looser tiers, then compares the groups the hashes make with the groups of messages that share an
Internet message ID.

Output is counts only, in key=value lines: no subject, name, address, id, or path is printed.

Usage (from any directory):

    uv run check_content_hash_study.py --root C:\\o.crkb.44\\crkb
    uv run check_content_hash_study.py --verify --root C:\\o.crkb.44\\crkb
    uv run check_content_hash_study.py --test-vector

--root is the archive root: the directory that holds the root folder.json (for an export to
C:\\o.crkb of crkb.pst that is C:\\o.crkb\\crkb).

--verify recomputes the hash of every metadata.json in the archive and compares it with the
recorded content_sha256, which must be null where body, envelope, or attachments is null. It also
counts the top-level messages that share a recorded hash, to compare with the export report's
export_content_duplicate_groups and export_content_duplicate_messages. Exit status 1 if any
record fails.

--detail adds, for the ID groups the strict hash splits, a structural classification of HOW the
body forms and the attachments differ (presence, size, same-size digest, count, names, status,
order), as counts by signature. Signatures are made of fixed tokens only: no content.

With --detail the name differences are also classified by fixed patterns (empty, case only,
8.3-alias against another name, extension, digits only, one name inside the other, other) and
the archive-wide counts of empty, 8.3-pattern, and tilde names are printed. Counts only.

--test-vector prints the preimage and SHA-256 of one built-in synthetic message with awkward
strings (quote, backslash, U+001F, DEL, U+2028, a non-BMP character), a recovered-HTML form that
must be skipped, and a text form that must be left out because an HTML original is kept. It
touches no archive. The Rust implementation must reproduce the printed hash exactly.

Tiers (what each leaves out of the strict hash):
  strict                       nothing
  no_transport_headers         envelope.transport_headers
  no_delivery_or_headers       envelope.delivery_time_filetime, envelope.transport_headers
  core                         everything except: recipients, sent_representing, importance,
                               sensitivity, conversation fields, delivery time, transport headers,
                               internet_codepage (kept: subject, sender, submit time, body forms,
                               attachments)
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import sys
from collections import Counter, defaultdict

SCHEME = "tsp-content-1"
NOTE_RECOVERED = "recovered_from_rtf_charset_declaration_stale"

TIERS = {
    "strict": frozenset(),
    "no_transport_headers": frozenset({"transport_headers"}),
    "no_delivery_or_headers": frozenset({"delivery_time", "transport_headers"}),
    "core": frozenset(
        {
            "recipients",
            "sent_representing",
            "importance_sensitivity",
            "conversation",
            "delivery_time",
            "transport_headers",
            "internet_codepage",
        }
    ),
}

# The categories a split group is attributed to (the study's own grouping of the preimage).
CATEGORIES = [
    "subject",
    "sender",
    "sent_representing",
    "recipients",
    "submit_time",
    "delivery_time",
    "importance_sensitivity",
    "conversation",
    "transport_headers",
    "internet_codepage",
    "body_forms",
    "attachments",
]


def compact(value) -> str:
    """Compact JSON: no whitespace, UTF-8 text kept as is, minimal escaping (RFC 8259)."""
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"))


def address(a):
    if a is None:
        return None
    return {
        "display_name": a.get("display_name"),
        "address_type": a.get("address_type"),
        "email_address": a.get("email_address"),
        "smtp_address": a.get("smtp_address"),
    }


def recipient(r):
    return {
        "kind": r.get("kind"),
        "display_name": r.get("display_name"),
        "address_type": r.get("address_type"),
        "email_address": r.get("email_address"),
        "smtp_address": r.get("smtp_address"),
    }


def parts(meta: dict, child_hash) -> dict:
    """The preimage split into the study's categories (strict-order keys inside each)."""
    env = meta.get("envelope") or {}
    body = meta.get("body") or {}
    forms = [
        {"file": o.get("file"), "bytes": o.get("bytes"), "sha256": o.get("sha256")}
        for o in (body.get("originals") or [])
        if o.get("note") != NOTE_RECOVERED
    ]
    # Plain text is an alternative rendering of an HTML or RTF original: it counts only when it is
    # the sole original (approved 2026-11-21, after the first Q11 study).
    if any(f["file"] in ("body.html", "body.rtf") for f in forms):
        forms = [f for f in forms if f["file"] != "body.txt"]
    attachments = []
    for a in meta.get("attachments") or []:
        name = a.get("name") or {}
        embedded_hash = None
        if a.get("method") == "embedded_message" and a.get("status") == "extracted":
            embedded_hash = child_hash(a.get("file"))
        attachments.append(
            {
                "name": name.get("original"),
                "method_code": a.get("method_code"),
                "content_id": a.get("content_id"),
                "status": a.get("status"),
                "bytes": a.get("bytes"),
                "sha256": a.get("sha256"),
                "message_content_sha256": embedded_hash,
            }
        )
    return {
        "subject": meta.get("subject"),
        "internet_message_id": meta.get("internet_message_id"),
        "sender": address(env.get("sender")),
        "sent_representing": address(env.get("sent_representing")),
        "recipients": {
            "list": [recipient(r) for r in (env.get("recipients") or [])],
            "unlisted": env.get("recipients_unlisted"),
        },
        "submit_time": env.get("submit_time_filetime"),
        "delivery_time": env.get("delivery_time_filetime"),
        "importance_sensitivity": [env.get("importance"), env.get("sensitivity")],
        "conversation": [env.get("conversation_topic"), env.get("conversation_index_hex")],
        "transport_headers": env.get("transport_headers"),
        "internet_codepage": body.get("internet_codepage"),
        "body_forms": forms,
        "attachments": None if meta.get("attachments") is None else attachments,
    }


def preimage(meta: dict, child_hash, drop=frozenset()) -> str:
    """The compact-JSON preimage of the strict hash (with `drop` categories left out)."""
    p = parts(meta, child_hash)
    envelope = {}
    if "sender" not in drop:
        envelope["sender"] = p["sender"]
    if "sent_representing" not in drop:
        envelope["sent_representing"] = p["sent_representing"]
    if "recipients" not in drop:
        envelope["recipients"] = p["recipients"]["list"]
        envelope["recipients_unlisted"] = p["recipients"]["unlisted"]
    if "submit_time" not in drop:
        envelope["submit_time_filetime"] = p["submit_time"]
    if "delivery_time" not in drop:
        envelope["delivery_time_filetime"] = p["delivery_time"]
    if "importance_sensitivity" not in drop:
        envelope["importance"], envelope["sensitivity"] = p["importance_sensitivity"]
    if "conversation" not in drop:
        envelope["conversation_topic"], envelope["conversation_index_hex"] = p["conversation"]
    if "transport_headers" not in drop:
        envelope["transport_headers"] = p["transport_headers"]
    doc = {"scheme": SCHEME}
    if "subject" not in drop:
        doc["subject"] = p["subject"]
    if "internet_message_id" not in drop:
        doc["internet_message_id"] = p["internet_message_id"]
    doc["envelope"] = envelope
    if "internet_codepage" not in drop:
        doc["internet_codepage"] = p["internet_codepage"]
    if "body_forms" not in drop:
        doc["body_forms"] = p["body_forms"]
    if "attachments" not in drop:
        doc["attachments"] = p["attachments"]
    return compact(doc)


def sha256_hex(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def test_vector() -> None:
    meta = {
        "subject": 'Quote " backslash \\ unit\u001f del\u007f line\u2028sep \U0001F600 caf\u00e9',
        "internet_message_id": "<id@example.com>",
        "envelope": {
            "sender": {
                "display_name": "A",
                "address_type": "SMTP",
                "email_address": "a@example.com",
                "smtp_address": "a@example.com",
            },
            "sent_representing": None,
            "recipients": [
                {
                    "kind": "to",
                    "display_name": None,
                    "address_type": "EX",
                    "email_address": "/O=EX/CN=B",
                    "smtp_address": None,
                }
            ],
            "recipients_unlisted": 0,
            "submit_time_filetime": 133000000000000000,
            "delivery_time_filetime": None,
            "importance": 1,
            "sensitivity": None,
            "conversation_topic": "t",
            "conversation_index_hex": "01abcd",
            "transport_headers": "Received: x\r\nSubject: y",
        },
        "body": {
            "internet_codepage": 65001,
            "originals": [
                {"file": "body.html", "bytes": 3, "sha256": "ab" * 32, "note": "as_stored"},
                {
                    "file": "body.html",
                    "bytes": 9,
                    "sha256": "cd" * 32,
                    "note": NOTE_RECOVERED,
                },
                {"file": "body.txt", "bytes": 2, "sha256": "ef" * 32, "note": None},
            ],
        },
        "attachments": [
            {
                "name": {"original": "a.pdf", "adjustments": []},
                "method": "by_value",
                "method_code": 1,
                "content_id": None,
                "status": "extracted",
                "bytes": 5,
                "sha256": "01" * 32,
            },
            {
                "name": {"original": "", "adjustments": []},
                "method": "ole",
                "method_code": 6,
                "content_id": None,
                "status": "not_extracted",
                "bytes": None,
                "sha256": None,
            },
        ],
    }
    pre = preimage(meta, lambda _file: None)
    print("preimage=" + pre)
    print("content_sha256=" + sha256_hex(pre))


def body_forms_map(meta: dict) -> dict:
    out = {}
    for o in (meta.get("body") or {}).get("originals") or []:
        if o.get("note") == NOTE_RECOVERED:
            continue
        out[o.get("file")] = (o.get("bytes"), o.get("sha256"))
    return out


def body_signature(group_metas: list[dict]) -> str:
    """How the kept body forms differ across the members, as fixed tokens only."""
    maps = [body_forms_map(m) for m in group_metas]
    tokens = set()
    for f in sorted(set().union(*[set(m) for m in maps])):
        short = str(f).replace("body.", "")
        have = [m[f] for m in maps if f in m]
        if len(have) != len(maps):
            tokens.add(f"{short}:presence")
        if len(have) > 1:
            if len({h[0] for h in have}) > 1:
                tokens.add(f"{short}:size")
            elif len({h[1] for h in have}) > 1:
                tokens.add(f"{short}:sha_same_size")
    return "+".join(sorted(tokens)) or "none"


def attachment_rows(meta: dict):
    rows = []
    for a in meta.get("attachments") or []:
        rows.append(
            (
                (a.get("name") or {}).get("original"),
                a.get("method_code"),
                a.get("content_id"),
                a.get("status"),
                a.get("bytes"),
                a.get("sha256"),
            )
        )
    return rows


def attachment_signature(group_metas: list[dict]) -> str:
    """How the attachment records differ across the members, as fixed tokens only."""
    lists = [attachment_rows(m) for m in group_metas]
    if len({len(l) for l in lists}) > 1:
        return "count"
    if len({tuple(l) for l in lists}) == 1:
        return "none"
    if len({tuple(sorted(l, key=repr)) for l in lists}) == 1:
        return "order"
    tokens = set()
    for column in zip(*lists):
        for index, token in ((0, "name"), (1, "method"), (2, "cid"), (3, "status")):
            if len({row[index] for row in column}) > 1:
                tokens.add(token)
        if len({row[4] for row in column}) > 1:
            tokens.add("size")
        elif len({row[5] for row in column}) > 1:
            tokens.add("sha_same_size")
    return "+".join(sorted(tokens)) or "none"


SHORT83 = re.compile(r"^[^.~\\/:]{1,6}~[0-9]{1,3}(\.[^.]{0,3})?$", re.IGNORECASE)


def name_tokens(names) -> set:
    """Fixed-pattern tokens describing how a set of differing attachment names differ."""
    values = [n or "" for n in names]
    tokens = set()
    if any(v == "" for v in values) and any(v != "" for v in values):
        tokens.add("empty")
    non = [v for v in values if v != ""]
    folded = [v.casefold() for v in non]
    if len(set(folded)) == 1 and len(set(non)) > 1:
        tokens.add("case_only")
    if any(SHORT83.match(v) for v in non) and not all(SHORT83.match(v) for v in non):
        tokens.add("short83_vs_other")

    def extension(v: str) -> str:
        return v.rsplit(".", 1)[1].casefold() if "." in v else ""

    if len({extension(v) for v in non}) > 1:
        tokens.add("ext")
    if len(set(folded)) > 1 and len({re.sub(r"[0-9]", "", v) for v in folded}) == 1:
        tokens.add("digits_only")
    if any(a != b and (a in b or b in a) for a in folded for b in folded):
        tokens.add("one_inside_other")
    return tokens or {"other"}


def name_difference(group_metas: list[dict]):
    """For members with equal attachment counts: (name tokens, inline kinds) over the positions
    whose names differ; None when the counts differ or no name differs."""
    lists = [m.get("attachments") or [] for m in group_metas]
    if len({len(l) for l in lists}) > 1:
        return None
    tokens: set = set()
    inline_kinds = []
    for column in zip(*lists):
        names = {(a.get("name") or {}).get("original") for a in column}
        if len(names) > 1:
            tokens |= name_tokens(names)
            flags = {bool(a.get("inline")) for a in column}
            inline_kinds.append("all" if flags == {True} else "none" if flags == {False} else "mixed")
    if not inline_kinds:
        return None
    return tokens, inline_kinds


def load_archive(root: str):
    metas = {}
    for dirpath, _dirs, files in os.walk(root):
        if "metadata.json" in files:
            with open(os.path.join(dirpath, "metadata.json"), encoding="utf-8") as handle:
                metas[dirpath] = json.load(handle)
    return metas


def hashable(meta: dict) -> bool:
    """A record that was not read (failed, or at the nesting cap) has null sections and no hash."""
    return all(meta.get(k) is not None for k in ("body", "envelope", "attachments"))


def verify(metas: dict) -> int:
    memo: dict[str, str | None] = {}

    def recompute(path: str) -> str | None:
        if path not in memo:
            meta = metas.get(path)
            if meta is None or not hashable(meta):
                memo[path] = None
            else:

                def child(file_name):
                    if not file_name:
                        return None
                    return recompute(os.path.join(path, "attachments", file_name))

                memo[path] = sha256_hex(preimage(meta, child))
        return memo[path]

    counts = Counter()
    shared = Counter()
    for path, meta in metas.items():
        expected = recompute(path)
        if "content_sha256" not in meta:
            counts["field_absent"] += 1
            continue
        recorded = meta["content_sha256"]
        if expected is None:
            counts["null_as_required" if recorded is None else "value_where_null_required"] += 1
        elif recorded is None:
            counts["null_where_value_required"] += 1
        elif recorded == expected:
            counts["equal"] += 1
        else:
            counts["different"] += 1
        if recorded is not None and meta.get("kind") == "message":
            shared[recorded] += 1
    groups = [n for n in shared.values() if n > 1]
    failures = sum(
        counts[k]
        for k in ("field_absent", "value_where_null_required", "null_where_value_required", "different")
    )
    print("check=content_hash")
    print(f"scheme={SCHEME}")
    print(f"metadata_files={len(metas)}")
    for key in (
        "equal",
        "different",
        "null_as_required",
        "null_where_value_required",
        "value_where_null_required",
        "field_absent",
    ):
        print(f"records_{key}={counts[key]}")
    print(f"content_duplicate_groups={len(groups)}")
    print(f"content_duplicate_messages={sum(groups)}")
    print(f"checks_failed={failures}")
    return 1 if failures or not metas else 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--root", help="archive root: the directory holding the root folder.json")
    ap.add_argument("--test-vector", action="store_true", help="print a synthetic test vector and exit")
    ap.add_argument("--verify", action="store_true", help="compare every recorded content_sha256")
    ap.add_argument("--detail", action="store_true", help="classify how split ID groups differ")
    ap.add_argument(
        "--include-embedded",
        action="store_true",
        help="also treat embedded messages as members of the groups (default: top-level only)",
    )
    args = ap.parse_args()

    if args.test_vector:
        test_vector()
        return 0
    if not args.root:
        ap.error("--root is required (or use --test-vector)")
    if not os.path.isfile(os.path.join(args.root, "folder.json")):
        print("error=root_folder_json_not_found", file=sys.stderr)
        return 1

    metas = load_archive(args.root)
    if args.verify:
        return verify(metas)
    versions = Counter(str(m.get("schema_version")) for m in metas.values())
    kinds = Counter(str(m.get("kind")) for m in metas.values())
    # A record that was not read is not hashable, so it is not a member of any group.
    unread = {p for p, m in metas.items() if not hashable(m)}
    capped = {p for p in unread if metas[p].get("kind") == "embedded_message"}

    memo: dict[tuple[str, str], str | None] = {}

    def tier_hash(path: str, tier: str) -> str | None:
        key = (path, tier)
        if key in memo:
            return memo[key]
        meta = metas.get(path)
        if meta is None or path in unread:
            memo[key] = None
            return None

        def child(file_name):
            if not file_name:
                return None
            return tier_hash(os.path.join(path, "attachments", file_name), tier)

        memo[key] = sha256_hex(preimage(meta, child, TIERS[tier]))
        return memo[key]

    members = [
        p
        for p, m in metas.items()
        if p not in unread and (args.include_embedded or m.get("kind") == "message")
    ]

    print("study=content_hash")
    print(f"scheme={SCHEME}")
    print(f"metadata_files={len(metas)}")
    for kind, count in sorted(kinds.items()):
        print(f"kind_{kind}={count}")
    for version, count in sorted(versions.items()):
        print(f"schema_version_{version}={count}")
    print(f"depth_capped_not_hashed={len(capped)}")
    print(f"failed_not_hashed={len(unread - capped)}")
    print(f"members={len(members)}")

    by_id = defaultdict(list)
    no_id = 0
    for path in members:
        mid = metas[path].get("internet_message_id")
        if mid:
            by_id[mid].append(path)
        else:
            no_id += 1
    id_groups = {k: v for k, v in by_id.items() if len(v) > 1}
    print(f"members_without_internet_message_id={no_id}")
    print(f"distinct_internet_message_ids={len(by_id)}")
    print(f"id_groups_multi={len(id_groups)}")
    print(f"id_groups_multi_members={sum(len(v) for v in id_groups.values())}")

    # Tier results.
    for tier in TIERS:
        groups = defaultdict(list)
        for path in members:
            groups[tier_hash(path, tier)].append(path)
        multi = {h: v for h, v in groups.items() if len(v) > 1}
        identical = sum(1 for v in id_groups.values() if len({tier_hash(p, tier) for p in v}) == 1)
        print(f"tier_{tier}_hash_groups_multi={len(multi)}")
        print(f"tier_{tier}_hash_groups_multi_members={sum(len(v) for v in multi.values())}")
        print(f"tier_{tier}_duplicates_non_first={sum(len(v) - 1 for v in multi.values())}")
        print(f"tier_{tier}_id_groups_identical={identical}")
        print(f"tier_{tier}_id_groups_split={len(id_groups) - identical}")

    # Which categories split the ID groups that the strict hash does not unite.
    def category_value(path: str, category: str) -> str:
        def child(file_name):
            if not file_name:
                return None
            return tier_hash(os.path.join(path, "attachments", file_name), "strict")

        p = parts(metas[path], child)
        return compact(p[category] if category != "recipients" else p["recipients"])

    varies = Counter()
    only = Counter()
    for paths in id_groups.values():
        if len({tier_hash(p, "strict") for p in paths}) == 1:
            continue
        differing = [c for c in CATEGORIES if len({category_value(p, c) for p in paths}) > 1]
        for c in differing:
            varies[c] += 1
        if len(differing) == 1:
            only[differing[0]] += 1
    for c in CATEGORIES:
        print(f"split_groups_where_{c}_varies={varies[c]}")
    for c in CATEGORIES:
        print(f"split_groups_only_{c}_varies={only[c]}")

    # Dropping one category from the strict hash: how many split ID groups would unite?
    for c in CATEGORIES:
        drop = frozenset({c})
        local: dict[tuple[str, str], str | None] = {}

        def hash_without(path: str) -> str | None:
            key = (path, c)
            if key in local:
                return local[key]
            if path in capped or path not in metas:
                local[key] = None
                return None

            def child(file_name):
                if not file_name:
                    return None
                return hash_without(os.path.join(path, "attachments", file_name))

            local[key] = sha256_hex(preimage(metas[path], child, drop))
            return local[key]

        united = sum(1 for v in id_groups.values() if len({hash_without(p) for p in v}) == 1)
        print(f"id_groups_identical_if_{c}_dropped={united}")

    if args.detail:
        body_counts: Counter = Counter()
        att_counts: Counter = Counter()
        both_counts: Counter = Counter()
        sizes: Counter = Counter()
        distinct: Counter = Counter()
        source_varies = 0
        name_counts: Counter = Counter()
        inline_counts: Counter = Counter()
        with_identical_subgroup = 0
        split_total = 0
        for paths in id_groups.values():
            hashes = [tier_hash(p, "strict") for p in paths]
            if len(set(hashes)) == 1:
                continue
            split_total += 1
            group_metas = [metas[p] for p in paths]
            b = body_signature(group_metas)
            a = attachment_signature(group_metas)
            body_counts[b] += 1
            att_counts[a] += 1
            both_counts[f"body={b};attachments={a}"] += 1
            sizes[len(paths)] += 1
            distinct[len(set(hashes))] += 1
            if len(set(hashes)) < len(hashes):
                with_identical_subgroup += 1
            if len({(m.get("body") or {}).get("source") for m in group_metas}) > 1:
                source_varies += 1
            nd = name_difference(group_metas)
            if nd is not None:
                name_counts["+".join(sorted(nd[0]))] += 1
                for kind in nd[1]:
                    inline_counts[kind] += 1
        print(f"detail_split_groups={split_total}")
        print(f"detail_split_groups_with_an_identical_subgroup={with_identical_subgroup}")
        print(f"detail_split_groups_where_body_source_varies={source_varies}")
        for size, count in sorted(sizes.items()):
            print(f"detail_split_group_size_{size}={count}")
        for n, count in sorted(distinct.items()):
            print(f"detail_split_group_distinct_hashes_{n}={count}")
        for signature, count in name_counts.most_common(40):
            print(f"detail_name_signature[{signature}]={count}")
        for kind in ("all", "none", "mixed"):
            print(f"detail_name_diff_positions_inline_{kind}={inline_counts[kind]}")
        records = empty = short83 = tilde = tilde_digit = inline_total = 0
        messages_with_short83 = 0
        for path, meta in metas.items():
            if path in capped:
                continue
            found = False
            for a in meta.get("attachments") or []:
                records += 1
                n = (a.get("name") or {}).get("original") or ""
                empty += n == ""
                inline_total += bool(a.get("inline"))
                if SHORT83.match(n):
                    short83 += 1
                    found = True
                if "~" in n:
                    tilde += 1
                if re.search(r"~[0-9]", n):
                    tilde_digit += 1
            messages_with_short83 += found
        print(f"detail_all_attachment_records={records}")
        print(f"detail_all_names_empty={empty}")
        print(f"detail_all_names_short83_pattern={short83}")
        print(f"detail_all_names_with_tilde={tilde}")
        print(f"detail_all_names_with_tilde_digit={tilde_digit}")
        print(f"detail_all_attachments_inline={inline_total}")
        print(f"detail_messages_with_short83_name={messages_with_short83}")
        for name, counter in (("body", body_counts), ("attachments", att_counts), ("both", both_counts)):
            for signature, count in counter.most_common(40):
                print(f"detail_signature_{name}[{signature}]={count}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
