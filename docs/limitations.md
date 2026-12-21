# Known limitations

What is not exported, what is not shown, and what is not built, at tag `v0.1.51`. Each entry states the limit as it stands; what was run is in [verification/m4-results.md](verification/m4-results.md), and the earlier wording is in [history/known-limitations-narrative.md](history/known-limitations-narrative.md). What works is on [status.md](status.md).

## Not exported

- OLE objects, by-reference attachments, and the remaining message properties are not exported; each is counted or recorded as not extracted (the root `scope` says which properties are not preserved). Named-property normalization (decoding and resolution verified on the MSG side) feeds nothing yet.
- For a PST, embedded messages and OLE objects cannot be read: `outlook-pst` v1.2.0 fails with `AttachmentMethodNotFound` (P4c). A PST dry run counts them as `source_embedded_attachments_not_opened` and plans plain attachment files; the PST export records them as not extracted (`embedded_message_unsupported`). Because a PST plan holds no embedded messages, the root `embedded_messages_not_extracted` is 0 for a PST; these attachments are counted in `attachment_files_not_written`. Their names stay the attachment table's name, or a fallback name when the table has none.
- The diagnostic opens an embedded message one level deep (it reads the nested message class). The export reads up to eight levels and writes three as nested folders; a message at the cap gets a `metadata.json` only.
- `outlook-pst` 1.2.0 reports a folder table it cannot read as no table, so such a folder looks empty. `tsp` compares each folder's content count and has-subfolders flag with what the tables gave and warns on a shortfall (search folders excluded). The comparison cannot see an unreadable associated-contents table, so `associated_items_skipped` can be too low without notice.
- The paths that record a PST message as `failed`, or flag its recipients or a body form, have no PST fixture that triggers them; only the `.msg` side is tested. For `.msg` input, `body_form_unreadable` covers only an RTF that will not decompress.
- Neither M1, M2, nor M3 proves complete extraction fidelity.

## Decided, not built

- The naming ADR's rule L4 steps 4 and 5 (flattening over-budget folder chains; a hash-based last-resort name) are not implemented: an entry that cannot fit is reported over budget and the export refuses.
- The naming ADR's opt-in `--long-paths` and `--max-relative-path N` are not implemented: the path budget is fixed at 259 UTF-16 units, and a plan that does not fit is refused.
- The planner shortens names only down to fixed floors. When a very long `--out` path leaves too little room, entries are reported over budget (`plan_gate_over_budget`) and an export refuses the plan; the PST fixture shows this with a deliberately long output path.

## Output and determinism

- Names near the path budget depend on the output root's length: two exports of one input are byte-identical only for the same tool version and output roots of the same length, not for any two roots. The root `folder.json` records the tool version.
- Naming rule N3 replaces `~` with `_` in every name (flag `tilde_replaced`; naming ADR amendment of 2026-11-09). Why the first PST export missed two attachment files is not established: the Windows 8.3 short-name explanation was never shown by an experiment, and the two names turned out to be the PST's own 8.3 aliases, which `v0.1.46` replaces with the real names.
- `run_contained` is reentrant on one thread but not across threads (see `src/shared.rs`); no code today needs the latter.
- The earlier PST diagnostic and the dry run once gave different message and attachment counts; they agree since 2026-11-04, and the cause of the difference was not recorded.

## Export and memory

- The export replaces files one at a time, not all-or-nothing: an interrupted or failed run leaves the root `folder.json` with `export_state` `in_progress`. To recover, remove the cause and run the same export again with `--overwrite`; do not use the archive before `export_state` is `finished`. A full disk has not been tried.
- The export holds one message plus a small manifest (about 100 to 150 bytes per file) in memory, not the archive. A whole message's content is still read into memory while it is rendered; attachment bytes are not (they are copied in chunks, one at a time). The manifest is not spilled to disk. Not tried: millions of files in a manifest, tens of thousands of files in the one flat staging directory (1,201 were), thousands of attachments in one archive, and an attachment of gigabyte size (the largest streamed was 200 MB).
- A repeat export writes every unchanged file to staging before finding it identical (it deletes them again; the shortcut, option E, is not built). This matters more as attachments dominate the archive's bytes. The 300-message synthetic run took about 3.0 s per message against about 1.9 s at 20 and 50 messages; the cause was not measured (disk and antivirus load are the likely reason).
- The length check against a container's declared length should never fire with `cfb` (a stream reads to its declared length or fails); it guards other sources. A zero-byte by-value attachment is written as an empty file and shows as `bytes: 0`.
- The adversarial-name fixtures beyond duplicate and missing names have not been run.

## Bodies and `cid:` links

- The owner review of exported messages is pending, and only one invisible-padding run was removed where at least two were expected (unchecked).
- Native HTML has run on real data only through the PST (`crkb.pst`); the `.msg` corpus has none, so on `.msg` input it has only synthetic tests.
- Not confirmed on real data: a string-typed `PidTagBodyHtml` (it is not read at all); `rtf_decompression_failed` (zero in the corpus); an RTF without encapsulated HTML (it falls back to the plain text and is recorded as `rtf_not_converted`; the RTF itself is not converted); and the content-preservation check on bodies from other producers. `--verify-bodies` checks the Markdown against the HTML after the export's own preprocessing, so text the preprocessing removes is not covered.
- `cid:` images display from `message.md` only where the reference was rewritten to an extracted file; an unresolved reference stays as written. Not seen on real data: a percent-escaped, non-ASCII, or shared content ID, a `cid:` link inside an embedded message, and reference-style `cid:` links.
- The in-house RTF de-encapsulation (`rtf_deencap.rs`) has limits: a code page with no decoder (the OEM pages, EBCDIC, Johab, and the others `encoding_rs` lacks) loses its non-ASCII bytes to U+FFFD, counted; line-break placement has no independent oracle; encapsulated plain text (`\fromtext`) is not handled; the recovered HTML is UTF-8 text whose `charset=` declaration, if any, is stale; and the decompressed RTF comes from `compressed-rtf`, which returns a string, so an RTF with bytes that are not valid UTF-8 would fail to decompress and be recorded as `rtf_decompression_failed`.

## Code pages

- A code page with no decoder decodes only all-ASCII input (and only for a known ASCII-superset code page); otherwise it is reported as unsupported and no text is produced.
- The `.msg` corpus contains no `PT_STRING8` value, and neither does the tester or `crkb.pst`, so `PT_STRING8` decoding has been exercised only by synthetic fixtures (code page resolution has met real data: all 29 corpus files resolved from a real code page property).
- Not shown: that decoded text is right (there is no oracle, and no one has read an Arabic message by eye); which pages the 3 `crkb.pst` messages that declare 1252 used; any multibyte page, `PT_STRING8` value, or replaced page on real data. The multibyte decoders are the Encoding Standard's, which may differ from Microsoft's in some mappings (not measured). `body.decoding` does not record the pages of a plain-text `PT_STRING8` body yet.

## Envelope

- On the `.msg` side the subject, sender, and recipients are checked against `msg_parser` on all 34 messages; sent-representing, times, importance, sensitivity, conversation fields, and transport headers have no oracle there. Importance low = 0 and normal = 1 are not in Microsoft text seen. Where the two email properties differ, `msg_parser` chose the SMTP address, which `message.md` shows; the rule is inferred from five cases. The `EX`-address-without-SMTP, unlisted-recipient, and flagged-recipient-type paths have no real instance in the corpus and are covered by unit tests only.
- `msg_parser` exposes only To/Cc/Bcc, so an ORIG-classified recipient (sender, MS-OXOMSG value 0) cannot be detected through it; the PST side and the custom path track it. The export lists only To/Cc/Bcc recipients and counts any other row in `recipients_unlisted`.
- The PST envelope was compared with Classic Outlook's reading (a COM dump of the raw properties, joined to the export on node ID) on `tsp-tester.pst` and `crkb.pst`, which agreed on every field compared. Outlook differs from the PST in two ways that are not defects: it reports a default sensitivity (0) where the PST stores none, and it reports the email address as a recipient's SMTP address where the recipient table has no SMTP column; `tsp` writes neither. For `crkb.pst` the comparison covered all 6,508 messages, on a byte-identical copy of the exported file; the scripts are in `tools/` and are not part of the crate.
- Not shown for the PST envelope: that table order is a stable order for other PSTs (neither PST has a row-number column, and the order was checked against Outlook's on these two only); and any non-ASCII `PT_STRING8` envelope text, ANSI, or another producer.

## PST

- PST table reads assume `PidTagRecipientType`, `PidTagAttachMethod`, and `PidTagAttachSize` arrive as 32-bit integers; a different encoding falls into the "unknown" bucket rather than miscounting, but the assumption has never been falsified by contrary data.
- The structural breakdown that `--verify` prints when a gate fires has never fired on real data, because the corpus is clean; it is exercised only by a test that prints it for empty totals.
- **Password.** The refusal is policy, not protection. Not shown: a second protected PST or producer; a password with a non-ASCII character that verifies (one is refused, because the code page Outlook used is unverified); the PST header's block-encoding method (none, permute, cyclic), which `tsp` does not report; a PST marked `bCryptMethod` 0x10 (Windows Information Protection), which `outlook-pst` cannot open and no password changes. The PST export enforces the check through the same function as the diagnostic; the refusal paths were run for the diagnostic and `--dry-run` only.
- **Export.** Not shown: non-ASCII `String8` text; the five `crkb.pst` attachments Outlook blocks (`.py` files: Outlook lists none, and the other 7,011 match its Save As byte for byte); whether the one by-value attachment with a null data property is empty in Outlook; ANSI; other PST producers; `libpff`/`libpst` or any independent reader of the exported tree. The two fixes of 2026-11-09 are proved by effect (2 read-back mismatches before, 0 after, on one fixture).
- **ANSI PST.** The export and `--dry-run` refuse it (exit 2, nothing written; plan decision 23, option b). Inventory opens it through the `outlook-pst` dyn API and exits 0 on the one ANSI fixture (a harmless diagnostic). Not shown: that the inventory counts of an ANSI PST are right; a second ANSI PST or producer; non-ASCII `String8` text, which needs an ANSI read path the export does not have.
- **Attachment names.** Not shown: that a table's long name always equals the object's (the fix trusts the table's long name when it has one; equal on the tester's 12 such rows, not itemized on `crkb.pst`); ANSI; and the time a dry run of a large PST now takes, because planning reads each affected attachment once more. Real names are longer, so the path budget shortens a few more message directories.
- **Hardening.** Not shown: any run in which `outlook-pst` panics (no fixture makes it), so the counted open-error paths of the planner and the diagnostic have not run on real data; and any real body that reaches the replaced-count path of `decode_native_html`.

## Verification

- All MSG verification runs against one 29-file corpus (plus its subdirectories for the dry run and export), with `msg_parser` as the only oracle.
- No comparison against `libpff`/`libpst`, or any open-source PST implementation, has been run. Classic Outlook is the only independent PST reader compared: folder, message, and attachment counts and all envelopes on `crkb.pst` (see [`verification/m4-results.md`](verification/m4-results.md)), the envelope on the tester, and the folder tree of the protected PST against its Folder Size dialog (35 subfolders below the root in both, and Outlook's per-folder sizes added up to its root total). Attachment bytes were compared on `crkb.pst` only (7,011 of 7,016 files); message bodies were not compared.
- The `.msg` directory has been planned and exported at a short output path with no violations; the PST has been planned at short roots (longest path 253 of 259) and exported at `C:\o.tester` (longest path on disk 253).
- `--verify-archive` (`v0.1.51`) checks an archive against itself, not against its source, and does not check `message.md` against `metadata.json` (no hash of `message.md` is recorded) or the `cid:` link rewrites (`tools/verify-cid-links.ps1` does). It shares `src/vocab.rs` with the writer, so its closed-list check is not an independent one. The two counts it derives by rule, `attachment_files_not_written` and `embedded_messages_not_extracted`, cannot see the attachments inside an embedded message that could not be opened. It has been gated on synthetic archives on Linux; it has not been run on the `.msg` corpus, the tester or `crkb.pst` yet.
