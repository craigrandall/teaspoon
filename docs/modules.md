# Module table

*Generated from the `//!` headers in `src/` by `tools/gen_module_table.py`; do not edit by hand.*

| Module | Summary (first sentence of its header) |
|---|---|
| `archive.rs` | Pure rendering of the archive files (M4c): `message.md`, `metadata.json`, and `folder.json`, and since M4e-2b the body: what is selected and converted, the original body files that are kept, and the `body` object in `metadata.json`. |
| `bakeoff.rs` | HTML-to-Markdown bake-off (M4e-0): runs each candidate converter over the HTML recovered by the in-house de-encapsulation (the `NNN.custom.html` files `--dump-deencap` writes) and over a built-in set of synthetic and adversarial cases, and prints content-free scores. |
| `body.rs` | The body pipeline (M4e-2a, wired into the export in M4e-2b): the pure part. |
| `cli.rs` | Command-line arguments and input classification. |
| `codepage.rs` | Code page numbers to decoders (plan decision 16; ADR "Decode legacy code pages with `encoding_rs`"). |
| `content_hash.rs` | The strict content hash of a message (`content_sha256`, scheme `tsp-content-1`). |
| `dry_run.rs` | `--dry-run` (M4b-3): plans an export of a PST or `.msg` input without writing anything and prints content-free counts, the "naming census" that the export ADRs are decided from. |
| `envelope_props.rs` | Envelope property identifiers and the rules both readers share (M4i, drop B). |
| `export.rs` | Export writer (M4c walking skeleton, body added in M4e-2b, streamed in M4h-0, by-value attachments added in M4f-1): `tsp <input.msg/dir> --out <dir>`. |
| `export/nested.rs` | Embedded messages as nested message directories (M4f-2a), and the staging of one message's own files, which top-level and embedded messages share. |
| `export_source.rs` | The two seams the exporter has for a source (M4i, decision D1). |
| `layout.rs` | The names the archive layout is made of, in one place: the planner measures them against the path budget, the renderers and the writer create them, and the body pipeline links to them. |
| `main.rs` | `tsp`: privacy-safe inventory and Markdown export of Outlook `.pst` and `.msg` files (the teaspoon miner). |
| `model.rs` | The normalized model (M4b-4), grown stage by stage. |
| `msg_report.rs` | MSG report: the shared report shape (`MsgTotals`, `print_msg_report`) populated by the custom MS-OXMSG extraction path. |
| `naming.rs` | Pure naming rules for the export planner (N, L, and U rules in `docs/plans/m4a-export-rules.md`): sanitizing, UTF-16 measurement, shortening, collision keys, and duplicate suffixes. |
| `oxmsg_classify.rs` | Custom MS-OXMSG parser: container naming conventions and entry classification (the structural layer). |
| `oxmsg_decode.rs` | Custom MS-OXMSG parser: property-stream and value decoding primitives, the `PT_STRING8` code page chain, and named-property decoding. |
| `oxmsg_envelope.rs` | Envelope extraction (M4d) from the custom MS-OXMSG layer: sender, sent-representing, To / Cc / Bcc recipients, submit and delivery times, importance, sensitivity, the transport headers, and the conversation fields. |
| `oxmsg_extract.rs` | Custom MS-OXMSG extraction layer: real property reads feeding the default `.msg` report and `--verify`, and (since M4e-2b) the body forms the export keeps and converts. |
| `oxmsg_structure.rs` | Custom MS-OXMSG structural accounting: aggregate counters, the two-pass walk, and the breakdown report (gated and printed by `--verify`). |
| `plan.rs` | Pure export planner (rules L1-L5 and U1-U9 in `docs/plans/m4a-export-rules.md`): given a source tree of names, times, and identifiers, produces every final directory and file name, each checked against the Windows path budget, plus content-free counters. |
| `pst.rs` | PST diagnostic (M1): walks the IPM subtree via `outlook_pst` and prints a privacy-safe inventory. |
| `pst_attachments.rs` | The concrete route from a PST message to its attachments' payloads (M4i step 0). |
| `pst_envelope.rs` | The envelope of a PST message (M4i, drop B): sender, sent-representing, To / Cc / Bcc recipients, submit and delivery times, importance, sensitivity, the transport headers, and the conversation fields, read into the model's [`Envelope`] and counted. |
| `pst_export.rs` | The PST side of the export (M4i, decisions D1 to D5). |
| `pst_names.rs` | Attachment names from the attachment objects (names fix, release 0.1.46). |
| `pst_password.rs` | PST password check (MS-PST 2.4.3.3): the CRC-32 of the password is stored in PidTagPstPassword on the message store. |
| `pst_text.rs` | Text from PST string properties (M4i, decision D4). |
| `robustness_tests.rs` | Robustness tests (review hardening): the parsers and converters that read untrusted bytes or text must neither panic nor hand back something the export then trips over, whatever they are given. |
| `rtf_deencap.rs` | MS-OXRTFEX de-encapsulation (M4e-1): recover the original HTML from the decompressed RTF of a message whose `PidTagRtfCompressed` encapsulates HTML (the `\fromhtml1` form). |
| `shared.rs` | Shared vocabulary and counters used by the PST diagnostic, the MSG report, and the custom MS-OXMSG parser: the MS-OXRTFEX encapsulated-HTML check, MAPI property constants, and the presence/availability counters. |
| `source_msg.rs` | Builds the planner's source tree from `.msg` input (M4b-3): subjects, times, attachment names, and embedded messages, read through the custom MS-OXMSG layer. |
| `source_pst.rs` | Builds the planner's source tree from a PST (M4b-3): folder identity, display names, message subjects and times, and attachment names from each message's attachment table. |
| `spike_pst_attachments.rs` | Attachment-reach spike (M4i step 0): a temporary, read-only, counts-only mode that answers one question before any PST export code is written. |
| `stage.rs` | The staging area of the streamed export (M4h-0, option C: stage, then commit). |
| `tests.rs` | Unit tests (moved unchanged from the former single-file `main.rs`). |
| `verify.rs` | MSG differential verification (`--verify`): custom extraction versus `msg_parser`, field by field, plus the structural gates. |
| `verify_attachments.rs` | Attachment payload differential (`--verify-attachments`, M4f-2c): for each top-level by-value attachment, the SHA-256 of the bytes the export would write (read through the export's own reader, [`MsgAttachments::open_data`], in chunks) against the SHA-256 of `msg_parser`'s `payload_bytes` for the same attachment. |
| `verify_bodies.rs` | Content-preservation check (`--verify-bodies`, M4e-2c): does the Markdown the export writes keep every visible word of the HTML it was converted from, in order? |
| `verify_deencap.rs` | De-encapsulation differential verification (`--verify-deencap`, M4e-1): the HTML the in-house MS-OXRTFEX de-encapsulation recovers, compared with `msg_parser`'s `html_from_rtf()` for the same `.msg` files. |
| `verify_envelope.rs` | Envelope differential verification (`--verify-envelope`, M4d): the envelope the export extracts, compared field by field with `msg_parser` for the same `.msg` files. |
| `vocab.rs` | Every closed list of the archive format, in one place. |
