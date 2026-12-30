# Status

The state at `Cargo.toml` 0.1.52. This page states only what holds today: a later release replaces the sentence it corrects. What is not shown, and the limits, are in [limitations.md](limitations.md); the history is in [../CHANGELOG.md](../CHANGELOG.md) and, release by release, in [history/status-by-milestone.md](history/status-by-milestone.md); the evidence is in [verification/m4-results.md](verification/m4-results.md).

## Stages

| Stage | State |
|---|---|
| M0 architecture and research baseline | established; the 16 ADRs in [ADRs](../ADRs/_README.md) are all accepted |
| M1 PST feasibility spike | complete, within the public API of `outlook-pst` v1.2.0 |
| M2 MSG ingestion spike | complete |
| M3 MSG value extraction and default-path graduation | complete; the in-house MS-OXMSG parser is the default `.msg` path |
| M4 normalized model and deterministic Markdown archive | in progress; the code is at 0.1.52; the [exit audit](verification/m4-exit-audit.md) lists what remains |
| M4g metadata stage | M4g-1 is released in `v0.1.47`: the closed lists in `src/vocab.rs` (tested against the registry in [archive-schema-1.md](schema/archive-schema-1.md)), `failed` messages, the new reasons, `export_state`, and `scope`. M4g is complete with M4g-2 in `v0.1.48`: every closed list is in `src/vocab.rs`, `content_sha256` is written with the duplicate counts in the export report, `schema_version` is `1.0`, and each file kind has a golden file (the [schema freeze ADR](../ADRs/archive-schema-freeze-closed-lists-and-content-identity.md)); see [the plan](plans/m4-plan.md) |

## What works

- **Inventory.** `tsp <input>` prints counts and structural facts for a `.pst`, a `.msg`, or a directory of `.msg` files (scanned non-recursively), never message content.
- **Dry run.** `--dry-run` plans an export: the naming, collision, and path-budget census. Nothing is written. An ANSI PST is refused, as by the export (exit 2).
- **Export.** `tsp <input> --out <dir>` writes the Markdown archive for `.msg` input and for a Unicode `.pst` through one lazy, staged, streamed exporter: a `folder.json` per folder; per message a directory with `message.md`, `metadata.json`, the original body forms, and the by-value attachments; a root `folder.json` that marks the archive as created by `tsp`. It plans names with the planner and refuses a plan that breaks a gate, refuses a target that `tsp` did not create, asks before replacing files it generated earlier (or needs `--overwrite`), reads everything back, and prints counts only. A PST export records node IDs, the provider UID, and entry IDs.
- **Archive verifier.** `tsp <archive dir> --verify-archive` reads an exported archive from the archive alone and checks the tree, every closed-list value, the status rules, each recorded file by size and SHA-256, `content_sha256`, entries missing from a `folder.json`, and the root counts against counts re-derived from the tree, printing counts only; exit status 0 for a clean archive, 4 when it found a violation. Details and classes: [cli.md](cli.md). Run clean on the `.msg` corpus, the tester and `crkb.pst` (2026-12-21; [m4-results.md](verification/m4-results.md)).
- **Bodies.** `message.md` holds the body converted to Markdown: the native HTML, else the HTML recovered from the RTF (in-house MS-OXRTFEX de-encapsulation, `src/rtf_deencap.rs`), else the plain text in a code fence. The conversion uses `htmd` 0.5.4 in default mode. Each original body form that exists is kept byte for byte as `body.html`, `body.rtf`, or `body.txt`, with its size and SHA-256 in `metadata.json`, and the `body` object records the source, the converter, the preprocessing, the `cid:` references, and the formatting loss.
- **Code pages.** `PT_STRING8` text, HTML, and RTF decode through 31 Microsoft code pages (`encoding_rs`, `src/codepage.rs`, pinned `=0.8.35`); Windows-1252, ISO-8859-1, US-ASCII, and UTF-8 are in-house. Bytes that cannot be decoded become U+FFFD and are counted in bytes. `body.decoding` records the code pages in effect and those with replaced bytes.
- **Envelope.** The sender, the "on behalf of" identity, the To, Cc, and Bcc recipients, the date, importance, sensitivity, the conversation fields, and the transport headers are shown as a header list in `message.md` and recorded in the `envelope` object of `metadata.json`: for `.msg` input since M4d, for a PST since `v0.1.44` (recipients keep the table's order; a recipient row that cannot be read is counted and the export goes on).
- **Attachments.** Each by-value attachment is copied in chunks of 256 KiB to `attachments/<planned name>` and hashed as it is written, so memory does not grow with its size. Each is recorded in the `attachments` array of `metadata.json` with its method, status, and reason (extracted, not extracted with a reason, or failed with a reason) and an `inline` marker. A `cid:` link in `message.md` is rewritten to the extracted file when exactly one extracted attachment of the message has that content ID; any other link stays as written and is counted. For `.msg` input an embedded message is written as a nested message folder under `<message>/attachments/<name>/`: three levels in full, and a message at the next level gets only a `metadata.json` that says it was not expanded (`embedded_depth_capped`).
- **Unreadable messages.** A message that cannot be read is not dropped: its directory holds a `metadata.json` with `status` `failed`, the reason `message_unreadable`, and `body`, `envelope`, and `attachments` null, and it is counted in `messages_failed` (`export_messages_failed` in the report) and warned about on standard error, as is a failed attachment (`export_attachments_failed`); the exit status is 0 unless `--fail-on-loss` is given, which makes it 3 after the archive is written and read back when a message or attachment failed, input was not exported, or a folder held less than it says. A `.msg` file is unreadable when it is not a compound file, has no root properties stream, or makes the reader panic (a single `.msg` input that cannot be read is still an error of the run). A message is `partial` with `recipients_incomplete` when a recipient row or its type could not be read, with `body_form_unreadable` when a body form exists and was not kept, and with `attachments_not_extracted` when an attachment record has another status than `extracted`; a PST embedded message is recorded as `embedded_message_unsupported`.
- **PST attachment names.** A PST attachment's name is the long name in the attachment table when it has one, else the long name stored on the attachment object (by-value attachments; `src/pst_names.rs`).
- **Password-protected PST.** A PST that carries a password is refused unless the password is in `TSP_PST_PASSWORD` and verifies (ASCII passwords only); a refusal prints nothing and exits with status 2. The check is policy, not protection: the data can be read without the password.
- **Verification.** `--verify`, `--verify-envelope`, `--verify-deencap`, `--verify-bodies`, and `--verify-attachments` compare the `.msg` side with `msg_parser` and print counts only. `msg_parser` is the oracle only: no default path calls it, there is no runtime fallback flag, and it stays a normal (non-dev) dependency because these harnesses ship in the binary. The PST envelope was compared with Classic Outlook's own reading, with scripts outside the crate (see [../tools/README.md](../tools/README.md)).
- **Containment.** Every call into `outlook-pst` that can panic on a corrupt PST is contained and counted; `outlook-pst` is pinned `=1.2.0`.

- **Review by eye.** A sampled [review of private content](verification/review-protocol.md) by the owner found no blocking failure (2026-12-29); M4j is closed.

## Not exported yet

OLE objects and by-reference attachments (recorded as not extracted, with a reason), the remaining message properties (declared once in the root `scope`, `properties_not_preserved`), and, for a PST, embedded messages and OLE objects (the crate cannot read them).

## Decided and not built

- The naming ADR's rule L4 steps 4 and 5 (flattening over-budget folder chains; a hash-based last-resort name) and its opt-in `--long-paths` and `--max-relative-path N` are not implemented and wait until after M4.
- File modification times are not set to message times, and there is no FAT32 directory-size warning.

## What the evidence is

The `.msg` side is verified against `msg_parser`, the only oracle, on one 29-file corpus (34 messages with its subdirectories); the differences found were adjudicated against Microsoft's specifications. The PST side ran on `tsp-tester.pst` (60 messages) and one protected 6.5 GB PST (6,508 messages); no comparison against an independent open-source PST implementation has been run. Two exports of one input are byte-identical only for the same tool version and output roots of the same length. [limitations.md](limitations.md) lists what each run did not show.
