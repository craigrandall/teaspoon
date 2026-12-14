# Example archive (the M4c layout, with the M4d envelope, the M4e-2b body, the M4f-1 attachment records, the M4f-2b `cid:` records, and the v0.1.43 decode record)

This is a small, hand-built illustration of what `tsp <dir> --out <out>` writes, following the accepted ADRs ([naming](../../ADRs/export-naming-collisions-and-path-budgets.md), [identity](../../ADRs/message-and-folder-identity-and-provenance.md), [output posture](../../ADRs/export-output-posture-consent-and-ownership.md), [file contract](../../ADRs/archive-file-contract-and-schema-evolution.md), [body selection and loss](../../ADRs/body-selection-original-bodies-and-formatting-loss.md)). It is synthetic: no real message content appears.

- `Hello World/message.md` and `Hello World/metadata.json` are exactly the committed golden files in `tests/golden/hello/` (the byte-for-byte output of the code for a synthetic message). `metadata.json` changed in M4e-2b: the `body` object now records the source, the converter, the preprocessing, the kept original files, and the loss, and `message.md` is unchanged for a plain-text message. In M4f-1 `metadata.json` gained an `attachments` array (empty here, because this message has no attachments). In M4f-2b the `body` object's `cid_references` gained the rewrite counts (all zero here, because this message has no `cid:` links), and every attachment record gained `inline`. In v0.1.43 the `body` object gained `decoding` (`null` here, because the body is plain text; for an HTML body it lists the code pages the HTML was decoded under, see below).
- `Hello World/body.txt` is the plain-text body as the message stored it (`Line one`, CRLF, `Line two`, CRLF: 20 bytes). The kept body files are byte copies of source content and are exempt from the file contract's UTF-8-without-BOM and LF rules, which is why `body.txt` keeps its CRLF line endings while every generated file uses LF.
- The two `folder.json` files below were assembled by hand from the schema in `src/archive.rs`. Numbers, the tool version, and the hash are **illustrative placeholders**, not output of a run.
- Everything is schema `1.0` ([archive-schema-1.md](../schema/archive-schema-1.md)); the goldens of every file kind are in `tests/golden/schema-1/`.
- A message with a full envelope is shown in `tests/golden/envelope/message.md` (sender, recipients, date, importance, sensitivity); the example here has only a delivery time, so only a `Date` line appears.
- A message whose body is HTML (native, or recovered from an RTF) has the converted Markdown after the envelope list in `message.md`, and `body.html` (the HTML, as stored or as recovered) and, if the message has them, `body.rtf` and `body.txt` beside it; its `body` object has `source` `native_html` or `rtf_html`, the converter (`htmd`, `0.5.4`), the preprocessing steps that changed something, and the loss, if any. That case has no committed golden file because the Markdown depends on the converter; the export tests assert its structure.

## Layout

The input was a directory named `mail` holding `Hello World.msg` and a subdirectory `Projects` with two messages that share the subject `Status`.

```text
<out>/
  mail/                          archive root, named from the input directory
    folder.json                  root: marks the archive as created by tsp; source provenance; counts
    Hello World/
      body.txt                   the plain-text body, byte for byte as stored (only the forms that exist are kept)
      message.md
      metadata.json
    Projects/
      folder.json
      Status/
        body.txt
        message.md
        metadata.json
      Status (02)/               second message with the same name: position suffix, no "Copy"
        body.txt
        message.md
        metadata.json
```

A message that has them also gets `body.html` and `body.rtf` in its directory. A message with by-value attachments also gets an `attachments/` directory with one file per attachment (since v0.1.34; see the attachment example below); embedded messages, OLE objects, and by-reference attachments are recorded as not extracted.

## `mail/Hello World/message.md`

````text
# Hello World

- **Date:** 2022-06-18T04:26:40Z

```text
Line one
Line two
```
````

(The heading is the subject; the list under it holds the envelope fields the message has, here only the date, taken from the delivery time because there is no sent time; the plain-text body is inside a code fence so no Markdown in it is interpreted, because the message has no HTML to convert. A message with no envelope fields and no body would be the heading alone. For an HTML body the Markdown follows the list directly, as converted.)

## `mail/Hello World/metadata.json`

```json
{
  "schema_version": "1.0",
  "kind": "message",
  "source_file": "m.msg",
  "subject": "Hello World",
  "internet_message_id": null,
  "time_filetime": 133000000000000000,
  "directory": {
    "original": "Hello World",
    "adjustments": []
  },
  "body": {
    "source": "plain_text",
    "converter": null,
    "preprocessing": [],
    "internet_codepage": null,
    "decoding": null,
    "rtf_kind": null,
    "originals": [
      {
        "file": "body.txt",
        "bytes": 20,
        "sha256": "13187ebc90c47a525637071656826b946089b1806bc3c94555c6acb529ab0bf8",
        "note": null
      }
    ],
    "cid_references": {
      "total": 0,
      "distinct": 0,
      "rewritten": 0,
      "unresolved_no_attachment": 0,
      "unresolved_not_extracted": 0,
      "unresolved_ambiguous": 0
    },
    "loss": [],
    "kept_files_exempt_from_file_rules": true
  },
  "envelope": {
    "sender": null,
    "sent_representing": null,
    "recipients": [],
    "recipients_unlisted": 0,
    "submit_time_filetime": null,
    "delivery_time_filetime": 133000000000000000,
    "date_utc": "2022-06-18T04:26:40Z",
    "importance": null,
    "sensitivity": null,
    "conversation_topic": null,
    "conversation_index_hex": null,
    "transport_headers": null
  },
  "attachments_not_extracted": 0,
  "attachments": [],
  "content_sha256": "cef8dcf37311a586a1848d2db0c50205cf9b0f2b1cb7f740443a735a407429d3",
  "status": "complete",
  "status_reasons": []
}
```

In an archive made from the directory above, `source_file` would be `Hello World.msg` (the file's path relative to the input directory); the golden file uses `m.msg` because it comes from a single-file test. `status` is `complete` because nothing in scope is missing (the properties no export keeps are declared once in the root `scope`, not on each message). A message would be `partial`, with its reasons, when a recipient row or its type could not be read (`recipients_incomplete`), when any of its attachments were not extracted (`attachments_not_extracted`), when a body form exists and was not kept (`body_form_unreadable`), or when an HTML or RTF form existed but the body used is plain text or none (`formatted_bodies_not_converted`:  an HTML or RTF form existed but the body used is plain text or none (a failed conversion, an RTF with no encapsulated HTML, or an RTF that could not be decompressed; a converted body does not carry it). A message that cannot be read at all is `failed` with the reason `message_unreadable`: its directory holds only `metadata.json`, and `body`, `envelope`, `attachments_not_extracted`, and `attachments` are null.

For an HTML message the `body` object differs like this (illustrative, not a committed file):

```json
  "body": {
    "source": "native_html",
    "converter": { "name": "htmd", "version": "0.5.4" },
    "preprocessing": ["style", "title"],
    "internet_codepage": 1252,
    "decoding": { "code_pages": [1252], "replaced_code_pages": [] },
    "rtf_kind": null,
    "originals": [
      { "file": "body.html", "bytes": 98, "sha256": "<64 hex digits>", "note": "as_stored" },
      { "file": "body.txt", "bytes": 11, "sha256": "<64 hex digits>", "note": null }
    ],
    "cid_references": { "total": 0, "distinct": 0, "rewritten": 0, "unresolved_no_attachment": 0, "unresolved_not_extracted": 0, "unresolved_ambiguous": 0 },
    "loss": [],
    "kept_files_exempt_from_file_rules": true
  },
```

`decoding` is `null` when no HTML was converted (the source is `plain_text` or `none`). For an HTML body it holds two ascending lists of Windows code page numbers: `code_pages`, the pages under which at least one byte sequence became a non-ASCII character (65001 for UTF-8, which is also what a native HTML body with no stored `internet_codepage` is read as; an ASCII-only body lists none), and `replaced_code_pages`, the pages under which at least one byte was replaced by U+FFFD (it is non-empty exactly when `undecodable_bytes_replaced` is in `loss`). In the example above the stored code page is 1252 and the body had a non-ASCII character, so `code_pages` is `[1252]`; a message whose RTF carried Arabic text under Windows-1256 would list `[1256]`.

## With attachments (illustrative, not a committed file)

A message with two by-value attachments (one with a content ID) and one OLE object would have, beside its other files:

```text
Status/
  attachments/
    report.pdf
    logo.png
  message.md
  metadata.json
```

and, in `metadata.json` after the `envelope` object (shown compactly; the real file is pretty-printed with one field per line):

```json
  "attachments_not_extracted": 1,
  "attachments": [
    { "name": { "original": "report.pdf", "adjustments": [] }, "method": "by_value", "method_code": 1, "content_id": null, "inline": false, "status": "extracted", "reason": null, "file": "report.pdf", "bytes": 48213, "sha256": "<64 hex digits>" },
    { "name": { "original": "logo.png", "adjustments": [] }, "method": "by_value", "method_code": 1, "content_id": "logo@x", "inline": true, "status": "extracted", "reason": null, "file": "logo.png", "bytes": 2210, "sha256": "<64 hex digits>" },
    { "name": { "original": "chart.bin", "adjustments": [] }, "method": "ole", "method_code": 6, "content_id": null, "inline": false, "status": "not_extracted", "reason": "ole_object", "file": null, "bytes": null, "sha256": null }
  ],
```

The `status_reasons` of that message would also list `attachments_not_extracted`, because one attachment is not extracted. The records are in the order the attachments are stored in the `.msg`; `file`, `bytes`, and `sha256` describe what was written, and are null when nothing was. Suppose the message's HTML body has an image `<img src="cid:logo@x">`. Then `logo.png` is `inline` (a link in the body names its content ID), and because exactly one extracted attachment of the message has that content ID, the converted Markdown in `message.md` links to it as `![logo](attachments/logo.png)`, while `body.html` keeps `cid:logo@x` as received. The `body` object records that one reference was found and rewritten: `"cid_references": { "total": 1, "distinct": 1, "rewritten": 1, "unresolved_no_attachment": 0, "unresolved_not_extracted": 0, "unresolved_ambiguous": 0 }`. A reference whose content ID no attachment has, or whose attachment was not extracted, would stay as `cid:...` in `message.md` and be counted under `unresolved_no_attachment` or `unresolved_not_extracted`; the `inline` flag is set for an attachment whose ID a link names even if the link could not be rewritten.

## `mail/Projects/folder.json`

```json
{
  "schema_version": "1.0",
  "kind": "folder",
  "directory": {
    "original": "Projects",
    "adjustments": []
  },
  "children": [
    {
      "kind": "message",
      "directory_name": "Status"
    },
    {
      "kind": "message",
      "directory_name": "Status (02)"
    }
  ]
}
```

## `mail/folder.json` (illustrative values)

```json
{
  "schema_version": "1.0",
  "kind": "archive_root",
  "children": [
    {
      "kind": "message",
      "directory_name": "Hello World"
    },
    {
      "kind": "folder",
      "directory_name": "Projects"
    }
  ],
  "root": {
    "tool": "teaspoon",
    "tool_version": "0.1.47",
    "export_state": "finished",
    "source": {
      "kind": "msg_directory",
      "name": "mail",
      "size_bytes": 12345,
      "sha256": "<64 lowercase hex digits>",
      "sha256_scope": "listing_of_exported_msg_files"
    },
    "max_path_units_allowed": 259,
    "planned_longest_relative_path_units": 62,
    "counts": {
      "folders": 1,
      "messages": 3,
      "messages_failed": 0,
      "attachments_extracted": 0,
      "attachment_files_not_written": 0,
      "embedded_messages_extracted": 0,
      "embedded_messages_not_extracted": 0,
      "associated_items_skipped": 0
    },
    "scope": {
      "properties_not_preserved": [
        "raw_property_bag",
        "named_properties"
      ],
      "items_not_exported": []
    }
  }
}
```

While an export is running (and if it is interrupted) the root `export_state` is `in_progress`; the `finished` version replaces it last.

## Checked by hand against the ADRs

| Invariant | Holds here? |
|---|---|
| Every name is a valid Windows component (no reserved characters, no trailing dot or space, no device name) | Yes: `Hello World`, `Projects`, `Status`, `Status (02)`, and the fixed `body.*` names. |
| Names in each directory are unique under `casefold(NFC(name))`, and `folder.json` is not used by a child | Yes. |
| The first of two same-named messages keeps the bare name and the second gets ` (02)`; no ` - Copy` | Yes. |
| Every path stays within the 259-unit budget (directories within 247) from the real output root | Depends on `<out>`; the root records `planned_longest_relative_path_units` so a reader can check. The `body.*` names are shorter than `metadata.json`, which already sets the reservation. |
| Each folder's `children` lists exactly the folder and message directories it contains | Yes. |
| Root `counts` equal what is on disk (1 folder, 3 messages) | Yes. |
| Every JSON file has `schema_version`; no absolute path; no export-time value; LF line endings and a trailing newline | Yes (the tool version is the writer's version, not a time; the envelope times are the source's). The kept `body.*` files are exempt, as `body.kept_files_exempt_from_file_rules` says. |
| Every gap is recorded (`status`, `status_reasons`, `attachments_not_extracted`, `attachments`, `body.loss`, and the root `scope`) | Yes. |
| Every kept body file's size and SHA-256 are in `body.originals` | Yes. |
| Every extracted attachment's size and SHA-256 are in its `attachments` record | Yes for an archive with attachments (this example has none). |
| Identity is in metadata, not in names | Yes: the export records `source_file`, the Internet message ID, `content_sha256`, and, for PST input, the node ID and the store's provider UID. |
