# Archive schema 1.0

Status: **in force**: the owner approved the M4g proposal as recommended on 2026-11-21, and the decisions it implements are recorded in the accepted [schema freeze ADR](../../ADRs/archive-schema-freeze-closed-lists-and-content-identity.md). This document is the normative text from schema `1.0`, which `tsp` writes since `v0.1.48`. **How it was built**: release `v0.1.47` (M4g-1) writes the statuses, reasons, `failed` records, null sections, `export_state`, `scope`, the renamed and new counts, and `body.rtf_kind`, and tests those lists against `src/vocab.rs`. After that release, every closed list of section 10 is defined in `src/vocab.rs` and compared with this document by a test (M4g-2, first increment; no output change), and `content_sha256` is written, with the duplicate counts in the export report (second increment). The value `1.0`, the ownership check of section 2, and a golden file of each file kind (`tests/golden/schema-1/`) are the third increment. [`docs/export.md`](../export.md) (Output format) describes what `tsp` writes. Section 13 lists what changed from the draft, and section 14 lists what is still open. The content-hash field set (section 9) was confirmed as final for schema `1.0` on 2026-12-04, on the evidence of the Q11 re-run after the names fix.

Verified against: `src/archive.rs`, `src/export.rs`, `src/export/nested.rs`, `src/body.rs`, `src/naming.rs`, `src/rtf_deencap.rs`, `src/pst_export.rs`, `src/pst_attachments.rs`, and `src/source_pst.rs` at tag `v0.1.45` (commit `67ab8ac`; the last two on GitHub `main`), and the `outlook-pst` crate's `messaging/message.rs` (GitHub `main`, not the pinned `1.2.0` tag). Re-based on `v0.1.46` on 2026-12-04: that release changed only values that follow from PST attachment names, and the labels of the closed lists (the adjustments and the body loss and preprocessing labels) were cross-checked against the `v0.1.46` sources; field order and types were not re-read. Re-checked at `v0.1.47` (2026-12-11): the registry test in `src/vocab.rs` compares the lists of section 10 that the code owns with this document, and the exports of the `.msg` corpus, the tester, and `crkb.pst` were run (see `docs/verification/m4-results.md`).

## 1. What this document is

It is the normative text for the field-level schema of every JSON file `tsp` writes into an archive: `metadata.json` (one per message directory) and `folder.json` (one per folder directory, and the root). The rules every file follows (encoding, ordering, no machine-specific or export-time values) and the policy for changing the formats are decided by the [archive file contract ADR](../../ADRs/archive-file-contract-and-schema-evolution.md), except that its rules 5 and 6 and its evolution policy are superseded by the [schema freeze ADR](../../ADRs/archive-schema-freeze-closed-lists-and-content-identity.md), which also decides the content identity. The other identity decisions are in the [identity ADR](../../ADRs/message-and-folder-identity-and-provenance.md). Where this document and an ADR disagree, the ADR is superseded or amended under [`ADRs/_README.md`](../../ADRs/_README.md), not ignored.

A schema is a promise to readers that outlive the tool. This document promises only what the code produces and the tests check; everything else is listed in section 12.

## 2. Version

- `schema_version` is the string `"1.0"` in every JSON file, one value for the whole archive. The part before the dot is the **major** (breaking changes), the part after it the **minor** (additive changes).
- Through release `v0.1.47` the value was `"0.1-draft"`. Such archives carry no compatibility promise; `tsp` neither reads nor migrates them, and they are re-exported.
- A reader must refuse a major it does not know. `tsp`'s one reader is the ownership check of the export: a target whose root `folder.json` has an unknown major is refused with `refused_target_newer_schema`, even with `--overwrite`; `0.1-draft` and `1.x` count as owned. A root whose value is missing or is neither `<major>.<minor>` in digits nor `0.1-draft` is refused with `refused_target_not_owned`.

## 3. Layout

```text
<out>/<stem>/
  folder.json                  kind archive_root
  <folder>/
    folder.json                kind folder
    <message>/
      metadata.json            kind message
      message.md               Markdown projection (not part of the schema, section 12)
      body.html, body.rtf, body.txt     byte copies of source body forms, each only when present
      attachments/             only when something is written
        <file>                 extracted attachment (byte copy)
        <embedded>/            embedded message: a message directory (metadata.json, message.md, ...)
          metadata.json        kind embedded_message
```

Directory names derive from the naming rules and are **not data**: a reader never relies on a name, and matches entries by identity and by the fields below.

## 4. Conventions

- Every field listed is always present, in the order listed, with `null` when the value is absent or was not read. The only omitted fields are those marked "omitted" in the tables.
- Integers are JSON integers (FILETIME values need 64-bit signed). No floating-point numbers.
- Hex strings are lower-case. SHA-256 is 64 hex characters.
- A FILETIME is the number of 100 ns ticks since 1601-01-01 UTC, as the source stores it.
- A list written "from the registry" holds only values of that closed list (section 10), in the registry's order.

## 5. `folder.json`

| Field | Type | Meaning |
|---|---|---|
| `schema_version` | string | `"1.0"` |
| `kind` | string | `folder` or `archive_root` (registry) |
| `directory` | object | name record (7.1); omitted for `archive_root` |
| `pst_identity` | object | PST identity (7.6); omitted for `.msg` input and for `archive_root` |
| `children` | array | one `{kind, directory_name}` per child folder or message directory, in the planner's order; `kind` is `folder` or `message`; `directory_name` is the name on disk and is not an identity |
| `root` | object | `archive_root` only (below) |

`root`:

| Field | Type | Meaning |
|---|---|---|
| `tool` | string | `teaspoon` |
| `tool_version` | string | the `Cargo.toml` version of the writer (not the schema version) |
| `export_state` | string | `in_progress` while an export runs and after an interrupted one, `finished` after |
| `source` | object | `{kind, name, size_bytes, sha256, sha256_scope}`: `kind` is `msg_file`, `msg_directory`, or `pst_file`; `name` is the input's own name, never a path; `sha256` is null with `--no-source-hash`; `sha256_scope` is `file` or `listing_of_exported_msg_files`. In a listing, a file whose bytes cannot be read has size 0 and the word `unreadable` in place of its digest |
| `max_path_units_allowed` | integer | the path budget used (environment-dependent, section 12) |
| `planned_longest_relative_path_units` | integer | longest planned relative path (environment-dependent, section 12) |
| `counts` | object | see below |
| `scope` | object | see below |

`counts`:

| Field | Meaning |
|---|---|
| `folders` | folders planned, the root excluded |
| `messages` | top-level message directories planned, `failed` ones included |
| `messages_failed` | top-level messages whose status is `failed` |
| `attachments_extracted` | by-value attachment files written, at every nesting level |
| `attachment_files_not_written` | planned attachment files not written: not extracted by design, failed, or inside a message or embedded message that was not written |
| `embedded_messages_extracted` | embedded messages written as nested message directories |
| `embedded_messages_not_extracted` | planned embedded messages not written (past the depth cap, unreadable, or inside one of those). A PST plan holds no embedded messages (the planner cannot open those attachments and plans plain files), so the value is 0 for PST input; a PST embedded-message attachment is counted in `attachment_files_not_written` and its record carries the reason `embedded_message_unsupported` |
| `associated_items_skipped` | PST associated (hidden) items the walk did not export; 0 for `.msg` input |

`scope` declares once, for the whole archive, what the tool does not keep or export, so that no message needs a reason for it:

| Field | Meaning |
|---|---|
| `properties_not_preserved` | from the registry: `raw_property_bag`, `named_properties` |
| `items_not_exported` | from the registry: for PST input `associated_items`, `outside_ipm_subtree`; `[]` for `.msg` input |

## 6. `metadata.json`

One field set for every `metadata.json`, whether the message was read in full, could not be read, or lies at the nesting cap. A section that was not read is `null`, which is different from an empty list (read, and there was nothing).

| # | Field | Type | Meaning |
|---|---|---|---|
| 1 | `schema_version` | string | `"1.0"` |
| 2 | `kind` | string | `message` (top level) or `embedded_message` |
| 3 | `source_file` | string | the `.msg` file's name or its `/`-separated path relative to the input directory; for PST input the `.pst` file's name; for an embedded message the file of the message it sits in. Never absolute |
| 4 | `pst_identity` | object | PST identity (7.6) of a top-level PST message; omitted for `.msg` input and for embedded messages |
| 5 | `subject` | string or null | with the U+0001 prefix marker removed |
| 6 | `internet_message_id` | string or null | as stored |
| 7 | `time_filetime` | integer or null | the ordering time: delivery time, else submit time |
| 8 | `directory` | object | name record (7.1) |
| 9 | `body` | object or null | 7.2; null when not read |
| 10 | `envelope` | object or null | 7.3; null when not read |
| 11 | `attachments_not_extracted` | integer or null | how many attachment records have a status other than `extracted`; for a record at the nesting cap, the number of its direct attachments; null when the attachments were not read |
| 12 | `attachments` | array or null | 7.5, one record per attachment in storage order; null when not read |
| 13 | `content_sha256` | string or null | section 9; null when `body`, `envelope`, or `attachments` is null |
| 14 | `status` | string | `complete`, `partial`, or `failed` (section 8) |
| 15 | `status_reasons` | array | from the registry, in the registry's order (section 8) |

## 7. Shared objects

### 7.1 Name record

`{original, adjustments}`. `original` is the source name before any change (a subject, a folder name, an attachment name; it may be empty). `adjustments` lists what the naming rules did, from the registry, in the registry's order.

### 7.2 `body`

| Field | Type | Meaning |
|---|---|---|
| `source` | string | the form actually used for `message.md`, from the registry |
| `converter` | object or null | `{name, version}` when `message.md` holds converted Markdown, else null (provenance strings, not a closed list) |
| `preprocessing` | array | the preprocessing steps that changed something, from the registry |
| `internet_codepage` | integer or null | `PidTagInternetCodepage` as stored when positive |
| `decoding` | object or null | `{code_pages, replaced_code_pages}`, two ascending lists of Windows code page numbers; null unless `source` is `native_html` or `rtf_html` |
| `rtf_kind` | string or null | how the RTF was recognized (registry); null when no RTF was kept |
| `originals` | array | the kept original files, in the order `body.html`, `body.rtf`, `body.txt`: `{file, bytes, sha256, note}` |
| `cid_references` | object | `{total, distinct, rewritten, unresolved_no_attachment, unresolved_not_extracted, unresolved_ambiguous}`; `total` is `rewritten` plus the three unresolved counts |
| `loss` | array | `{reason, count}` pairs from the registry, only those above zero, in the registry's order |
| `kept_files_exempt_from_file_rules` | boolean | always true: the kept files are byte copies of source content |

### 7.3 `envelope`

`sender`, `sent_representing` (each an address, 7.4, or null); `recipients` (array of recipients, 7.4, in storage order); `recipients_unlisted` (integer: recipient rows that are not To, Cc, or Bcc); `submit_time_filetime`, `delivery_time_filetime` (integers or null); `date_utc` (string or null: the submit time, else the delivery time, as `YYYY-MM-DDTHH:MM:SSZ`, null when absent or not representable); `importance`, `sensitivity` (the stored integers or null); `conversation_topic` (string or null); `conversation_index_hex` (string or null); `transport_headers` (string or null, verbatim). Nothing is derived or repaired except `date_utc`.

### 7.4 Address and recipient

An address is `{display_name, address_type, email_address, smtp_address}`, each string or null. A recipient is `{kind, display_name, address_type, email_address, smtp_address}` with `kind` `to`, `cc`, or `bcc`.

### 7.5 Attachment record

| Field | Type | Meaning |
|---|---|---|
| `name` | object | name record (7.1) |
| `method` | string | the attachment method as a label (registry) |
| `method_code` | integer or null | `PidTagAttachMethod` as stored |
| `content_id` | string or null | `PidTagAttachContentId` |
| `inline` | boolean | a `cid:` link in the converted body names this content ID, whether or not it could be rewritten |
| `status` | string | `extracted`, `not_extracted`, or `failed` |
| `reason` | string or null | why it was not extracted or failed (registry); null when extracted |
| `file` | string or null | the file name under `attachments/` when extracted; for an extracted embedded message, its directory name |
| `bytes` | integer or null | size of what was written; null for an embedded message |
| `sha256` | string or null | SHA-256 of what was written; null for an embedded message |

### 7.6 PST identity

`{node_id, provider_uid, entry_id}`: `node_id` is the 32-bit node ID, unique within one PST; `provider_uid` is the store's provider UID as hex; `entry_id` is present for folders only (omitted for a message) and is the 24-byte entry ID as hex. Two byte-identical copies of a PST share all of it.

## 8. Status and reasons

`status` says what is **absent from the archive**, not how faithful the Markdown is.

- `complete`: everything in scope was captured in the normal output form. `status_reasons` is empty.
- `partial`: something in scope was not captured, or a normal output form fell back (plain text instead of converted HTML, an attachment not written). `status_reasons` is not empty.
- `failed`: the message could not be read. `status_reasons` is exactly `["message_unreadable"]`.

Inherent limits of a successful conversion (flattened tables, removed padding) are counts in `body.loss` and never make a message partial (body ADR, decision 4). What the tool does not keep or export at all is declared once in the root `scope` (section 5), not per message.

| Reason | A message carries it when |
|---|---|
| `message_unreadable` | the message could not be read (`failed` only) |
| `embedded_depth_capped` | it is an embedded message at the nesting cap and was not expanded |
| `recipients_incomplete` | a recipient row, or its recipient type, could not be read, so `envelope.recipients` may be shorter than the source. A recipient table that cannot be read fails the whole message |
| `attachments_not_extracted` | at least one attachment record has a status other than `extracted` |
| `body_form_unreadable` | a body form exists in the source and was not kept: an RTF that will not decompress, or a PST HTML or RTF property that is not binary |
| `formatted_bodies_not_converted` | an HTML or RTF form existed but the body in `message.md` is plain text or none |

**A `failed` record** (top-level message only): `kind` `message`; `source_file`, `pst_identity`, and `directory` as for any message; `subject` and `time_filetime` as far as the source tree knows them, else null; `internet_message_id`, `body`, `envelope`, `attachments_not_extracted`, `attachments`, and `content_sha256` null. The directory holds `metadata.json` and nothing else. The run continues, and the root counts it in `messages_failed`. A message that fails to open while the source tree is built is not dropped: the tree holds a placeholder entry for it (for a PST its node ID, for `.msg` input its file; no subject, no time, no attachments), so the planner gives it a directory named by the `(no subject)` fallback and the export writes this record. `message_unreadable` therefore covers a failure at planning time and one at export time alike. A `.msg` file cannot be read when it is not a compound file, has no root properties stream at least as long as its header, or makes the reader panic. The one exception: when the input is a single `.msg` file that cannot be read, there is nothing to export, so the run ends with an error and writes no record.

**A record at the nesting cap**: `kind` `embedded_message`; `status` `partial`; `status_reasons` `["embedded_depth_capped"]`; `subject` and `time_filetime` as far as the source tree knows them, else null; `internet_message_id`, `body`, `envelope`, `attachments`, and `content_sha256` null; `attachments_not_extracted` is the number of its direct attachments. The directory holds `metadata.json` and nothing else.

## 9. Content hash (`content_sha256`)

**Confirmed for schema `1.0` on 2026-12-04.** The first Q11 study (the v0.1.44 `crkb.pst` export: 558 Internet-message-ID groups, 412 identical under the strict hash before the plain-text rule below) found that no envelope field is worth leaving out, and led to the plain-text rule. After the names fix (`v0.1.46`) the study was re-run on a fresh export (1,254 messages in those 558 groups): 458 groups were identical before the fix and 533 after, and 100 were split before and 25 after. The fix united exactly the 75 groups that had an attachment-name difference, and the 25 that remain differ in content (recorded in [`m4-results.md`](../verification/m4-results.md)). The field set below stands; it changes only with a major version (section 11).

`content_sha256` is a strict identity of what the tool captured: two messages with equal hashes differ in nothing that is listed below. A plain-text rendering that accompanies an HTML or RTF original is not listed: whether the source cached one depends on how Outlook handled that copy, not on the message. It is not a claim of semantic equivalence, and the hash of one message read from a `.msg` and from a PST is not promised to be equal (not tested).

The hash is the SHA-256, as lower-case hex, of the UTF-8 bytes of a compact JSON document, the **preimage**, whose every value is a field of the message's own `metadata.json`, so the hash can be recomputed from the archive alone:

```text
{"scheme":"tsp-content-1",
 "subject": <subject>,
 "internet_message_id": <internet_message_id>,
 "envelope": {"sender", "sent_representing", "recipients", "recipients_unlisted",
              "submit_time_filetime", "delivery_time_filetime", "importance", "sensitivity",
              "conversation_topic", "conversation_index_hex", "transport_headers"},
 "internet_codepage": <body.internet_codepage>,
 "body_forms": [ {"file", "bytes", "sha256"}, ... ],
 "attachments": [ {"name", "method_code", "content_id", "status", "bytes", "sha256",
                   "message_content_sha256"}, ... ]}
```

(Shown with line breaks for reading; the real preimage has none.)

- `envelope` has exactly the keys shown, in that order, with the values recorded in `metadata.json`; `date_utc` is left out (derived). Addresses and recipients keep the key order of 7.4.
- `body_forms` is `body.originals` in order, each reduced to `file`, `bytes`, `sha256`, minus (1) any entry whose `note` is `recovered_from_rtf_charset_declaration_stale` (that HTML is derived by this tool, not a source form) and (2) `body.txt` whenever a `body.html` or `body.rtf` entry remains after (1): plain text is an alternative rendering of an HTML or RTF original and counts only when it is the sole original.
- `attachments` is `attachments` in order, each reduced to: `name` (the `name.original` string), `method_code`, `content_id`, `status`, `bytes`, `sha256`, and `message_content_sha256`: for an extracted embedded message, the `content_sha256` found in `attachments/<file>/metadata.json`, else null. The tool does not re-hash attachment bytes. If `attachments` is null the value is null.
- **Left out**: `kind`, `directory`, `source_file`, `pst_identity`, `time_filetime`, `date_utc`, everything in `body` except what is named above, an attachment's `file`, `inline`, `reason`, and name `adjustments`, the message's `status` and `status_reasons`, and every identifier or time the source stores about the object itself (node ID, entry ID, creation and modification times, read flags; the model holds none of the last group).
- **Encoding**: no whitespace; UTF-8; strings escape only `"`, `\`, and U+0000 to U+001F (as `\b`, `\t`, `\n`, `\f`, `\r`, or `\u00xx` with lower-case hex); `/`, U+007F, U+2028, U+2029, and all non-ASCII characters are written as they are; integers in decimal; `null` for absent. The hash covers text as captured, with no normalization: a decoder fix that changes a captured string changes the hash of the affected messages, which is correct.
- A field added to `metadata.json` later is not part of the hash until a major version says so.

Test vector: the synthetic message built into [`tools/check_content_hash_study.py`](../../tools/check_content_hash_study.py) `--test-vector` (a subject containing a double quote, a backslash, U+001F, U+007F, U+2028, U+1F600, and U+00E9; one HTML form of 3 bytes, one recovered-HTML form that must be skipped, one text form that must be left out because an HTML original is kept; an extracted PDF and a not-extracted OLE attachment) has `content_sha256` `c0cc821745850dbbfca307a22631a7d1f6504b9928b181ccd53c51071a379c31` (the script prints this value; checked 2026-12-04). The Rust implementation reproduces it exactly, or this section is wrong.

`identical_to` is not part of schema 1.0 ([schema freeze ADR](../../ADRs/archive-schema-freeze-closed-lists-and-content-identity.md), decision 5): duplicates are a group-by on `content_sha256`. A later `duplicate_of` would be an additive change.

## 10. Registry of closed lists

Every list below is closed from `1.0`: a new value is a major change (section 11). Each bullet is one value, in the order in which a list is written.

### `metadata.kind`
- `message`
- `embedded_message`

### `folder.kind`
- `folder`
- `archive_root`

### `children[].kind`
- `folder`
- `message`

### `root.export_state`
- `finished`
- `in_progress`

### `root.source.kind`
- `msg_file`
- `msg_directory`
- `pst_file`

### `root.source.sha256_scope`
- `file`
- `listing_of_exported_msg_files`

### `root.scope.properties_not_preserved`
- `raw_property_bag`
- `named_properties`

### `root.scope.items_not_exported`
- `associated_items`
- `outside_ipm_subtree`

### `status`
- `complete`
- `partial`
- `failed`

### `status_reasons[]`
- `message_unreadable`
- `embedded_depth_capped`
- `recipients_incomplete`
- `attachments_not_extracted`
- `body_form_unreadable`
- `formatted_bodies_not_converted`

### `attachments[].status`
- `extracted`
- `not_extracted`
- `failed`

### `attachments[].reason`
- `data_stream_missing`
- `data_read_failed`
- `data_length_mismatch`
- `method_none`
- `by_reference`
- `ole_object`
- `embedded_message_unreadable`
- `embedded_message_unsupported`
- `embedded_depth_capped`
- `method_unrecognized`
- `method_unreadable`

### `attachments[].method`
- `unreadable`
- `none`
- `by_value`
- `by_reference`
- `by_reference_resolve`
- `by_reference_only`
- `embedded_message`
- `ole`
- `unrecognized`

### `adjustments[]`
- `reserved_char_replaced`
- `control_removed`
- `invisible_removed`
- `trimmed`
- `device_name_mangled`
- `tilde_replaced`
- `empty_fallback`
- `truncated`
- `suffixed`
- `depth_capped`
- `special_name_protected`

### `body.source`
- `native_html`
- `rtf_html`
- `plain_text`
- `none`

### `body.preprocessing[]`
- `comments`
- `style`
- `script`
- `title`
- `downlevel_markers`
- `office_paragraph_tags`
- `invisible_padding`

### `body.originals[].file`
- `body.html`
- `body.rtf`
- `body.txt`

### `body.originals[].note`
- `as_stored`
- `recovered_from_rtf_charset_declaration_stale`

### `body.rtf_kind`
- `encapsulated_html`
- `encapsulated_text`
- `plain_rtf`
- `not_rtf`

### `body.loss[].reason`
- `tables_flattened`
- `rtf_not_converted`
- `undecodable_bytes_replaced`
- `invisible_padding_removed`
- `html_conversion_failed`
- `rtf_decompression_failed`

### `envelope.recipients[].kind`
- `to`
- `cc`
- `bcc`

Not closed lists: `tool` (always `teaspoon`), `tool_version`, `converter.name`, and `converter.version` are provenance strings. `importance` and `sensitivity` are the stored integers.

## 11. Change rules

- **Minor** (`1.0` to `1.1`): a new optional field or a new file. Readers must ignore fields they do not know.
- **Major** (`1.x` to `2.0`): removing or renaming a field; changing a type, a meaning, or the derivation of a value; and **adding a value to any closed list**, because a consumer may switch on it. Existing archives are re-exported, not rewritten in place. A major bump is decided in a new ADR and recorded in `CHANGELOG.md`.
- The content hash follows the same rule: its field set changes only with a major version.
- Cargo versions and tags are decoupled from `schema_version`; the writer's version is `root.tool_version`.

## 12. What the version does not cover

- The text of `message.md` and the converted Markdown (the converter and its version are recorded; a converter change is not a schema change).
- Directory and file names, including suffixes and shortening (not data).
- `tool_version`, and the values of `max_path_units_allowed` and `planned_longest_relative_path_units`, which depend on the writer and on the length of the output root.
- Tree hashes and byte-identity across tool versions (the root `folder.json` carries `tool_version`) and across output roots of different length. Within one tool version and one root length, two exports of one input are byte-identical.
- The kept body files and attachments: byte copies of source content.

## 13. Changes from `0.1-draft` (as written by `v0.1.46`) to schema `1.0`

Release `v0.1.47` (M4g-1) already writes: `status` derived by the rule in section 8, with `other_properties_not_preserved` gone; `failed` and the reasons `message_unreadable`, `recipients_incomplete`, `body_form_unreadable`, and `embedded_message_unsupported`; the depth-capped record in the common field set (`internet_message_id`, `time_filetime`, `body`, `envelope`, and `attachments`, null where not read); `body`, `envelope`, `attachments`, and `attachments_not_extracted` null for a message that was not read; `body.rtf_kind`; and the root's `export_state` (values `finished` and `in_progress`, in place of `status`), `scope`, and counts (`counts.attachments_not_extracted` renamed `attachment_files_not_written`; `messages_failed`, `embedded_messages_extracted`, and `associated_items_skipped` added). Every closed list of section 10 is in `src/vocab.rs`, and the test there fails for a list it does not compare. `content_sha256` (field 13, section 9), the value `"1.0"`, and the ownership check's reading of it (section 2) are written after that release too. Everything not listed here keeps its field, order, type, and meaning.

## 14. Open points

1. **Attachment names (resolved in `v0.1.46`).** For a PST, `name.original` of an attachment is the long name in the attachment table when the row has one, else the long name stored on the attachment object (`src/pst_names.rs`); on the `crkb.pst` export the alias-shaped (8.3) names fell from 1,287 to 0. The schema's shape did not change, and the hash was re-checked on a fresh export (section 9).
2. **Search folders.** `outlook-pst` 1.2.0 opens a search folder as a folder, so one listed inside the IPM subtree is walked, not skipped. A dry run and an export count them (`source_search_folders`, `export_source_search_folders`); both are 0 on the tester and on `crkb.pst`. If a real PST shows one, decide what the archive says about it; an added field is a new minor version.
3. **`recipients_incomplete` (resolved in `v0.1.47`).** The reason is set per message when a row is left out because its recipient type could not be read. `outlook-pst` fails a whole message when its recipient table cannot be read.
4. **The hash field set** is confirmed (section 9; 2026-12-04) and changes only with a major version.
5. **Cross-format equality** of `content_sha256` (a `.msg` and a PST copy of one message) is neither promised nor tested.
