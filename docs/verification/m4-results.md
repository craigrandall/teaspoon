# M4 verification results

Evidence for the M4 stages, recorded as it arrives. Only what was actually run and reported is stated as fact; open questions are listed as such. All outputs are content-free counts. Counts come from the owner's runs on Windows.

## M4b-1: module split (v0.1.20)

Build clean, 66 tests passing. Output byte-identical to the previous build.

## M4b-3: `--dry-run` and the naming census (v0.1.22, 2026-10-02)

### Build and regression

- Built clean; **117 tests pass**; committed and tagged `v0.1.22`.
- `verify-split.ps1` (the previous release, v0.1.19, against the new build, on `tsp-tester.pst` and the `.msg` fixtures):

| Output | Result | Size |
|---|---|---|
| default | IDENTICAL | 850 bytes, 33 lines |
| `--verify` | IDENTICAL | 2705 bytes, 82 lines |
| PST diagnostic | IDENTICAL | 1092 bytes, 44 lines |

  Standard error was empty in all three.
- The new `--verify` run over the 29 `.msg` fixtures (`verify3.txt`) reports the same key values as before: `files_scanned=29`, `rtf_decompressed_bytes_mismatch=1` (delta −1, the documented dictionary divergence), `embedded_message_class_readable_total=1`, `structural_gate_violations=0`, `total_entries=2647`, `opaque_payload_entries_total=6`, every other comparable field matching.
- The owner also fixed `root_stem` in `dry_run.rs` to work on Windows paths.

### The census

Run with a deliberately very long `--out` (an absolute output path of 141 units, so the roots were 146 and 152) so that the budget gates are exercised.

| Key | `.msg` directory (recursive) | `tsp-tester.pst` |
|---|---|---|
| `plan_root_units` | 146 | 152 |
| `plan_entries_total` | 74 | 154 |
| `plan_folders` | 3 | 10 |
| `plan_messages` | 34 | 60 |
| `plan_attachment_files` | 34 | 84 |
| `plan_embedded_messages` | 3 | 0 |
| `plan_names_sanitized` | 7 | 16 |
| `plan_names_truncated` | 7 | 34 |
| `plan_names_fallback` | 0 | 3 |
| `plan_reserved_name_hits` | 0 | 0 |
| `plan_collision_groups` (largest) | 0 (0) | 3 (16) |
| `plan_budget_exceeded` | 0 | 4 |
| `plan_max_path_units` (allowed 259) | 253 | 266 |
| `plan_max_relative_path_units` | 107 | 114 |
| `plan_max_component_units` | 92 | 69 |
| `plan_max_depth` | 6 | 6 |
| `plan_max_entries_in_directory` | 33 | 22 |
| `plan_gate_violations` | 0 | 4 |
| `source_subdirectories_mirrored` | 3 | 0 |
| `source_subject_markers_stripped` | 0 | 60 |
| `source_attachments_without_name` | 0 | 3 |
| `source_internet_message_id_duplicate` | 4 | 20 |
| `source_embedded_attachments_not_opened` | 0 | 3 |
| `source_attachment_tables_with_long_name_column` | 0 | 9 |
| `folder_identity_nid_available` / `_entry_id_available` / `_unavailable` | 0 / 0 / 0 | 11 / 11 / 0 |

All other keys (`source_open_errors`, `source_non_mail_items`, `source_associated_items_skipped`, read-error counters, the other gate counters) were 0 in both runs.

### What the numbers show

- **Internal consistency.** For both inputs, root units plus the longest relative path equals the longest path (146 + 107 = 253; 152 + 114 = 266). The root differs by 6 units because `tsp-tester` is six characters longer than `msgs`.
- **PST over-budget entries are the expected effect of the long output path.** At a root of 152 units, four entries cannot fit in 259 even at the planner's name floors, and the gate reports exactly those four (`plan_budget_exceeded=4`, `plan_gate_over_budget=4`, `plan_gate_violations=4`). The `.msg` run, with a root of 146 and a longest relative path of 107, fits (253 ≤ 259). The planner therefore reports a problem rather than hiding it; M4c's export refuses to run on such a plan. **Not yet run:** a PST dry run with a short `--out`, which should show 0 violations. (For the `.msg` directory, the M4c export below ran at a short `--out` with 0 violations.)
- **Nameless attachments match the embedded messages the PST side cannot open.** `source_attachments_without_name`, `source_embedded_attachments_not_opened`, and `plan_names_fallback` are all 3 on the PST, and the planner names those entries by fallback.
- **Collision handling works on real names.** The PST has 3 collision groups (largest 16) and `plan_gate_collisions=0`.
- **Folder identity is available on the PST.** Both a node ID and an entry ID were readable for all 11 folders walked, none unavailable. The planned folder count is 10 and 11 were examined, which is consistent with one folder (the root) being identified but not exported; this has not been confirmed separately.
- **Duplicate Internet message IDs are common in the fixtures** (4 of 34 messages in the `.msg` directory, 20 of 60 in the PST), so an Internet message ID cannot be used as a unique key.

### Open: counts that differ from what was predicted

The M4b-3 plan predicted, from earlier diagnostics, 9 planned folders, 57 messages, and 79 attachments for the PST, and 29 messages, 1 embedded message, and 29 attachments for the `.msg` directory. The census reports 10 / 60 / 84 and 34 / 3 / 34.

- For the `.msg` directory the likely explanation is scope: the earlier counts covered the 29 top-level files, while the dry run plans recursively and mirrors 3 subdirectories. The split of the extra 5 messages and 2 embedded messages across those subdirectories has not been checked.
- For the PST there is **no confirmed explanation**: +1 folder, +3 messages, +5 attachment files. Either the fixture changed after the earlier diagnostic, or the planner walks something the diagnostic does not. The current PST diagnostic output (`tsp tsp-tester.pst`) is needed to settle it, and the PST export stage (M4i) is gated on the archive reconciling with the diagnostic.

## M4c: walking skeleton (complete 2026-10-03; tag `v0.1.23.1`, `Cargo.toml` version `0.1.23`)

### Build and regression

- Built clean; **155 tests pass** (117 existing plus 38 new); committed and tagged `v0.1.23.1`. Added dependencies: `serde`, `serde_json`, `sha2`.
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings` reported no errors, and the CI workflow (Linux and Windows) succeeded on the pushed commit.
- `verify-split.ps1` again against v0.1.19: default, `--verify`, and PST outputs **IDENTICAL**, with the same sizes as before (850 / 2705 / 1092 bytes; 33 / 82 / 44 lines; stderr 0).
- The `--verify` run over the 29 `.msg` fixtures (`verify4.txt`) has the same key values as `verify3.txt`.
- Both `--dry-run` censuses, run again with the same very long `--out`, are **identical to the v0.1.22 census** in every key (the PST still reports 4 over-budget entries at that path). Adding the export path therefore changed neither the planner's results nor the diagnostics.

### What the new tests cover

Synthetic `.msg` files built at test time, no personal data. The two golden files (`tests/golden/hello/message.md`, `metadata.json`) are compared byte for byte, both against the pure renderer and against the files an export writes. Other tests cover: the exact output layout; two exports to different directories being byte-identical; a second identical export writing nothing and needing no consent; a directory input mirroring subdirectories and numbering duplicate subjects; a trailing separator on the input not renaming the archive; unusable characters in a subject being replaced and recorded; attachments being counted and flagged, with no `attachments/` directory written; a message with no plain-text body; the consent matrix (changed files refused without consent, declined at the prompt, accepted at the prompt, replaced with `--overwrite`); unrelated files being left alone; a directory `tsp` did not create being refused even with `--overwrite`; an empty existing target being accepted; an archive of a different source being refused; an over-budget plan writing nothing; an over-long `--out` being an error; a leftover staged file from an interrupted run being cleaned up; a `.pst` export being refused as not implemented; and the command-line flag rules. One test (over-budget) failed on the first run because of an arithmetic error in the test's own setup, was corrected, and all others passed on the first run.

### First export of the real `.msg` corpus (2026-10-03)

`tsp "<fixtures>\msgs" --out C:\o` (the directory of 29 top-level `.msg` files plus 3 subdirectories), then the same command again, then the same input to `C:\o2`. Output directories were created beforehand and empty.

| Key | Run 1 (`C:\o`) | Run 2 (`C:\o`, repeat) | Run 3 (`C:\o2`) |
|---|---|---|---|
| `export_root_units` | 9 | 9 | 10 |
| `plan_entries_total` / folders / messages | 74 / 3 / 34 | same | same |
| `plan_attachment_files` / `plan_embedded_messages` | 34 / 3 | same | same |
| `plan_budget_exceeded` / `plan_gate_violations` | 0 / 0 | 0 / 0 | 0 / 0 |
| `plan_max_relative_path_units` | 181 | 181 | 181 |
| `export_target_state` | absent | owned | absent |
| `export_preflight_to_create` / identical / to_replace / blocked / unrelated | 72 / 0 / 0 / 0 / 0 | 0 / 72 / 0 / 0 / 0 | 72 / 0 / 0 / 0 / 0 |
| `export_consent` | not_needed | not_needed | not_needed |
| `export_result` | completed | completed | completed |
| `export_files_written` / unchanged | 72 / 0 | 0 / 72 | 72 / 0 |
| `export_folder_files` / `export_message_directories` | 4 / 34 | 4 / 34 | 4 / 34 |
| `export_attachments_not_extracted` / `export_embedded_messages_not_extracted` | 34 / 3 | 34 / 3 | 34 / 3 |
| `export_bodies_plain_present` / empty / absent | 34 / 0 / 0 | 34 / 0 / 0 | 34 / 0 / 0 |
| `export_readback_mismatches` | 0 | 0 | 0 |
| `export_tree_sha256` | `96da290e…793ad` | identical | identical |

What this shows:
- **The counts reconcile with the dry run.** 72 files = 4 `folder.json` (the root and 3 mirrored subdirectories) + 34 messages × 2; 74 planned entries = 3 + 34 + 34 + 3. Every one of the 34 messages has a plain-text body.
- **The budget gate passes at a short `--out`.** At a root of 9 units there are 0 violations and the longest planned relative path is 181 units (it was 107 at the long root, because names were shortened more there). This closes the "short `--out`" item for the `.msg` directory; the PST has not been run at a short `--out`.
- **A repeat export is a no-op.** The second run finds the target `owned`, all 72 files identical, writes nothing, and needs no consent.
- **The result does not depend on where it is written.** The tree hash is the same for `C:\o` and `C:\o2` (roots of 9 and 10 units). The hash covers relative paths and file contents as rendered in memory; the read-back count (0 mismatches) shows the files on disk match what was rendered.

### Manual checks on the exported tree (2026-10-03)

- **Tree shape.** `C:\o` held 72 files, no `.tsp-tmp` directory remained, and the longest file path was 131 units (the plan's worst case was 190, because the plan reserves room for attachment files that M4c does not write yet).
- **Content review.** The owner opened one exported `message.md` and its `metadata.json` and found the contents as expected. One message of 34 was reviewed; the rest were not.
- **Interactive overwrite on real output.** After a line was appended to one exported `message.md`, re-running in an interactive terminal showed the prompt (1 file to replace, 71 identical, 0 unrelated), the owner answered yes, and the run completed: `export_consent=prompted_accepted`, `export_files_written=2` (the restored file and the root `folder.json`, which is rewritten whenever anything changes), `export_files_unchanged=70`, exit code 0, and the same tree hash as before the edit, so the edited file was restored byte for byte. The next two runs (one with `--overwrite`, one plain) found all 72 files identical and wrote nothing (`export_consent=not_needed`, since there was nothing left to replace).
- **Non-interactive refusal and `--overwrite` on real output.** After appending a line to one exported `message.md` again, running with standard input redirected (`$null | tsp.exe ...`) printed "1 existing file(s) would be replaced; run interactively or add --overwrite; nothing was written", reported `export_preflight_to_replace=1`, `export_consent=non_interactive_declined`, `export_result=refused_needs_consent`, `export_files_written=0`, and exited with code 2. Re-running with `--overwrite` reported `export_consent=overwrite_flag`, `export_result=completed`, `export_files_written=2`, `export_files_unchanged=70`, and the same tree hash as every earlier run, so the file was restored. Because the replaced file already existed, this also shows that renaming over an existing file works on the owner's Windows setup.

### Not yet run

- A PST dry run with a short `--out`, and the current PST diagnostic output (both still open from M4b-3).
- The remaining 33 exported messages have not been individually reviewed, and the corpus is a single producer.

### Status

**M4c is complete.** It is built, formatted, lint-clean, and CI-green; its 155 tests pass; it exported the real `.msg` corpus with counts that reconcile and a stable tree hash; the owner reviewed an exported message; and the interactive prompt, the non-interactive refusal (exit code 2), and `--overwrite` all behaved as designed on real output. The M4a-2 decision records and the full M4b-4 model are not done, so the `0.1-draft` schemas are not frozen. The housekeeping items remain: `#![allow(dead_code)]` in `naming.rs` and `plan.rs`, and the `0.1.23` Cargo version against the `v0.1.23.1` tag.

## M4a-2: the four ADRs (accepted 2026-10-04; tag `v0.1.24`, documentation only)

No code changed and nothing was run. The owner read and accepted the four ADRs (naming, collisions, and path budgets; identity and provenance; output posture, consent, and ownership; archive file contract and schema evolution). The body and formatting-loss ADR is not drafted because it depends on the HTML-to-Markdown comparison (M4e).

## M4d: envelope (code at `v0.1.25`; tag `v0.1.25.1`, 2026-10-06)

What was built: the envelope (sender, sent-representing, To/Cc/Bcc recipients, submit and delivery times, importance, sensitivity, conversation topic and index, transport headers) is read by the custom MS-OXMSG path (`oxmsg_envelope.rs`), held in the model (`Envelope`, `Address`, `Recipient`), shown as a header list in `message.md`, and recorded in an `envelope` object in `metadata.json` (draft schema). The status reason `envelope_not_extracted` became `other_properties_not_preserved`. A new `--verify-envelope` mode compares the subject, sender, and recipients with `msg_parser`. Property identifiers and how well each is confirmed: [`../plans/m4d-envelope-properties.md`](../plans/m4d-envelope-properties.md).

### Build and regression (2026-10-06)

- The owner reports that everything built and **165 tests pass** (155 existing plus 10 new); the work is committed on GitHub and tagged `v0.1.25.1`. The `v0.1.25` commit says the code was written uncompiled; `v0.1.25.1` adds the committed golden file `tests/golden/envelope/message.md` (an envelope-rich synthetic message, rendered by the pure renderer and compared byte for byte). The `hello` golden files changed with the new header list and status reason.
- **Not reported for this round:** `cargo fmt --check`, `cargo clippy -D warnings`, and CI results, and a real-corpus export (so there is no `export_tree_sha256` for the new format; it changes with every envelope field, so the earlier `96da290e…793ad` no longer applies).
- `verify-split.ps1` (`verify-split5.txt`), the pre-split baseline against the new build, on `tsp-tester.pst` and the 29-file `msgs` directory:

| Output | Result | Size |
|---|---|---|
| default | IDENTICAL | 850 bytes, 33 lines |
| `--verify` | IDENTICAL | 2705 bytes, 82 lines |
| PST diagnostic | IDENTICAL | 1092 bytes, 44 lines |

  Standard error was empty in all three. The key lines of the new `--verify` output are unchanged: `files_scanned=29`, `rtf_decompressed_bytes_mismatch=1`, `embedded_message_class_readable_total=1`, `structural_gate_violations=0`. Adding the envelope therefore changed none of the existing diagnostics. (The script's cleanup line names its baseline worktree `teaspoon_v0.1.19.1`; earlier results call the baseline v0.1.19.)

### `--verify-envelope` over the 29 top-level `.msg` files (`verify-envelope1.txt`)

`tsp --verify-envelope <fixtures>\msgs`. The report keys are counts only. `subdirectories_skipped=3`: the scan is non-recursive, so the 5 further messages in the 3 subdirectories (which the export includes) were not compared.

| Field compared with `msg_parser` | Matched | Mismatched |
|---|---|---|
| subject | 29 | 0 |
| sender name | 29 | 0 |
| To list (length) / Cc list / Bcc list | 29 / 29 / 29 | 0 / 0 / 0 |
| recipient name (36 recipients across the three lists) | 36 | 0 |
| sender email | 29 (see below) | 0 |
| recipient email | 36 (see below) | 0 |

`open_errors_msg_parser=0` and `open_errors_custom=0`.

Which of the custom path's two email properties equalled `msg_parser`'s single email string (an absent property is compared as an empty string, and "both" includes the case where both are empty):

| | both | `PidTagEmailAddress` only | SMTP property only | neither |
|---|---|---|---|---|
| sender (29) | 1 | 26 | 2 | 0 |
| recipients (36) | 0 | 33 | 3 | 0 |

Presence counts, with nothing in `msg_parser` to compare against: sender 29 (`sender_missing_total=0`), sent-representing 29, submit time 29, delivery time 29, importance 29, sensitivity 11, transport headers 24, conversation topic 29, conversation index 29. `recipients_unlisted_total=0` and `exchange_without_smtp_total=0`.

What this shows:
- **No disagreement with the oracle on any compared field**, over 29 messages and 36 recipients. The differential gate for the comparable fields is met on this corpus.
- **The email property question is partly answered.** `msg_parser`'s email string is not always `PidTagEmailAddress`: in 5 of 65 comparisons (2 senders, 3 recipients) it equals the SMTP property and not `PidTagEmailAddress`; in the other 60 it equals `PidTagEmailAddress`. That fits the reading that `msg_parser` prefers an SMTP value when one exists, but the counts cannot show it: `email_address_only` does not separate "the SMTP property is absent" from "present and different". Separating the two would settle whether `message.md`, which shows the SMTP address first, ever disagrees with `msg_parser`.
- **The SMTP identifiers gained real-data evidence.** The SMTP-only matches (2 senders, 3 recipients) show that the properties read as the sender and recipient SMTP addresses (0x5D01, 0x39FE) carry the values `msg_parser` reports. The same holds for the sender name (0x0C1A), sender address (0x0C1F), recipient name (0x3001), and recipient address (0x3003) on every message and recipient.
- **Some paths still have no real instance.** No message has an `EX` address without an SMTP address, no recipient row falls outside To/Cc/Bcc, and none is unlisted. Those paths are covered by unit tests only.
- **Fields without an oracle** (sent-representing, times, importance, sensitivity, conversation fields, transport headers) are shown to be present in the corpus (above), but their values were not checked against anything independent. Sent-representing is present on all 29 messages.

### Manual check

The owner examined a couple of exported `message.md` and `metadata.json` pairs and found them as expected. Which messages, and how many, were not recorded.

### Status

**M4d is built and its differential gate is met for the fields `msg_parser` exposes** (0 mismatches), existing outputs are unchanged, and 165 tests pass. It is **not closed against the plan's own requirement** that every property identifier be confirmed against Microsoft's specifications: tier B and C identifiers remain, and the fields without an oracle rest on the specification and the unit tests. Open items:

- Confirm the remaining identifiers (0x0064, 0x0065, 0x3002, the importance and sensitivity meanings, and the others listed as tier B or C) against MS-OXPROPS.
- Separate "SMTP property absent" from "present and different" in the email tally.
- Compare the 5 messages in the subdirectories (the scan is non-recursive).
- ~~Run an export of the corpus to record the new `export_tree_sha256`~~ (done 2026-10-07, below). `cargo fmt --check`, `clippy`, and CI for the tags were later reported successful (below).
- Review more exported messages, and a second producer, before treating the envelope as proven beyond one corpus.

### M4d loose ends (2026-10-07; tags `v0.1.25.1` and `v0.1.25.2`)

- **New corpus baseline.** The owner reports that the export of the `.msg` corpus at `v0.1.25.1` (the same at `v0.1.25.2`, the documentation-only tag after the M4d documents were applied) reports `export_tree_sha256=72d8553417441719c7c1e2b1d3ec253141fb5c2697c311d4210a92cd5d71c2e5`. This replaces `96da290e…793ad` (v0.1.23.1), which no longer applies because the output format changed. The other `export_*` counts for this run were not reported.
- **PST short-`--out` dry run (2026-10-07), closed.** `tsp.exe tsp-tester.pst --dry-run --out $o` with `plan_root_units=15`: `plan_entries_total=154`, folders 10, messages 60, attachment files 84, embedded 0, names sanitized 16, truncated 2, fallback 3, collision groups 2 (largest 16), `plan_budget_exceeded=0`, `plan_max_path_units=253` (allowed 259), `plan_max_relative_path_units=238` (15 + 238 = 253), `plan_max_component_units=115`, depth 6, `plan_gate_violations=0` (all four gates 0). So the 4 over-budget entries seen at a root of 152 units fit at a root of 15; the PST plan is clean at a short output path. The other keys equal the long-path census (subject markers 60, nameless attachments 3, duplicate Internet message IDs 20, embedded not opened 3, long-name columns 9, folder identity 11/11/0). The PST count difference from the earlier diagnostic (60/84 against 57/79) is still **unreconciled**: the current `tsp tsp-tester.pst` diagnostic output has not been supplied.
- **Earlier, without `--dry-run`:** Running `tsp.exe tsp-tester.pst --out $o` without `--dry-run` stops with "exporting a .pst file is not implemented yet (planned for M4i); add --dry-run to plan one". That is the designed refusal and not a failure; the open item needs `--dry-run` with a short `--out`.
- **Identifiers.** Every tier B and C property identifier was checked on 2026-10-07 against Microsoft's pages (the MAPI canonical property pages; MS-OXPROPS for 0x0C1A) and is now tier A: 0x0064, 0x0065, 0x0C1A, 0x0C15, 0x0E06, 0x3001, 0x3002, 0x3003, 0x39FE, and the identifiers for importance (0x0017) and sensitivity (0x0036). Sensitivity values 0 to 3 and importance high = 2 were also seen in Microsoft text; importance low = 0 and normal = 1 were not. **A finding:** Microsoft's PidTagRecipientType page says the value is one type plus an optional flag (MAPI_P1, MAPI_SUBMITTED), while the export lists only values 1, 2, 3, so a flagged recipient would be dropped from `message.md` (counted in `recipients_unlisted`); the corpus has none (`recipients_unlisted_total=0`), so the differential run could not catch it. See [`../plans/m4d-envelope-properties.md`](../plans/m4d-envelope-properties.md).
- **Built, not yet run (v0.1.26 candidate):** the email tally now separates "SMTP absent" from "SMTP present and different", and `--recursive` lets `--verify-envelope` cover the 5 messages in the subdirectories. Both need one run to produce numbers.
- **`cargo fmt --check`, `clippy -D warnings`, and CI** were all successful for the tags 0.1.25, 0.1.25.1, and 0.1.25.2 (owner's report; the third tag was typed `0.1.25.22` and is read as `0.1.25.2`).

## M4e-1 and the M4d follow-ups: built and tagged `v0.1.26` (2026-10-08)

### Build and regression

- The owner reports that everything built, tested, and passed CI after he addressed several build issues and upgraded the crate to **Rust edition 2024** (with all dependencies updated, in the same tag); **all 201 tests pass** (165 plus 36 new); the repository is tagged `v0.1.26`.
- Not reported for this tag: `verify-split.ps1` (the default, `--verify`, and PST outputs against the baseline), and the corpus export tree hash (the output format did not change, so `72d85534…c2e5` should still hold).

### What was written and how it was revised

`src/rtf_deencap.rs` (the recognition rule, an RTF tokenizer, and the MS-OXRTFEX extraction rules, with diagnostics and bounds), `src/verify_deencap.rs` (`--verify-deencap`), edits to `cli.rs`, `main.rs`, and `verify_envelope.rs`. Review of the owner's revisions to four files:

| File | Revision | Assessment |
|---|---|---|
| `rtf_deencap.rs` | A `TrailingBackslash` token replaces the drafted `Symbol(b'\\')` for a backslash at the very end of input; the interpreter ignores it. A second test (`a_trailing_backslash_is_dropped_but_a_escaped_one_is_not`) was added. Let-chains in two places; edition-2024 import order and `rustfmt` layout. | The first is a real fix: the drafted code wrote a literal backslash for a lone trailing backslash, which its own test (`a_trailing_backslash_is_harmless`) would have caught. Semantics otherwise identical. The older test is now partly redundant with the new one. |
| `verify_deencap.rs` | New `recognition_mismatch_by_kind` map and `recognition_mismatch_kind_<kind>_files` lines (which kind the 10-token rule concluded when it disagreed with the marker search); edition-2024 imports and layout. | A useful addition: it says what the disagreeing files are. **Slip:** the `recognition_vs_marker_search` tally is now printed twice (once before and once after `html_presence`), so every `recognition_vs_marker_search_*` line appears twice in the output. Harmless to the numbers, but the second call should be deleted. |
| `verify_envelope.rs` | Edition-2024 import order only. | Identical to the drafted version in behavior. |
| `export.rs` | Import order; one nested `if` and `if let` collapsed into a let-chain in `relative_source_name`; `bail!` and `assert!` arguments re-wrapped. | No behavior change: when the path is not under the input the function still falls through to the file name. |

### A defect found in the review (not in the four files): `source_pst.rs`

At `v0.1.26` the loop over a folder's sub-folders in `PstBuilder::folder` appears **twice** in `source_pst.rs` (two identical `if depth < MAX_FOLDER_DEPTH && let Some(hierarchy) = folder.hierarchy_table() { ... }` blocks, apparently from the edition migration). Each sub-folder is opened and pushed twice, and each of those copies repeats the doubling for its own sub-folders, so a folder at depth `d` is planned `2^d` times; the folder identity counts double as well. The 201 tests do not cover it (no PST fixture is in the repository), and no PST dry run was reported at `v0.1.26`; the one reported on 2026-10-07 was at `v0.1.25.x`, before the migration. The default PST diagnostic (`pst.rs`) and `--verify` are unaffected. Fix: delete the second block. Check: the PST dry run with a short `--out` should again report `plan_folders=10`, `plan_messages=60`, `plan_attachment_files=84`, `plan_entries_total=154`, and `folder_identity_nid_available=11`. **Fixed in `v0.1.26.2` and confirmed** (below).

### Gate for M4e-1 (state at `v0.1.26.2`; the corpus run is below)

| Gate item | State |
|---|---|
| Spec-derived unit tests, and the property tests (arbitrary input never panics, output bounded) | **met**: part of the 203 passing tests |
| Recognition rule against `check_compressed_rtf_bytes` | **met on this corpus**: 0 disagreements in 29 files |
| Weak-oracle differential against `msg_parser`'s `html_from_rtf()` on the 27 encapsulated-HTML messages, counts only, every disagreement triaged | **not met**: the presence agrees on all 29 files, but the recovered HTML differs from `msg_parser`'s in all 27 pairs at the coarsest grade, and no disagreement has been triaged yet |
| Hand comparison of a sample against a reference implementation | not done |

### Identifiers and recipient types (2026-10-07)

Every property identifier in the M4d envelope was checked against Microsoft's pages (the MAPI canonical property pages, and MS-OXPROPS for 0x0C1A) and is tier A. Sensitivity values 0 to 3 and importance high = 2 were seen in Microsoft text; importance low = 0 and normal = 1 were not. **A likely defect:** Microsoft's PidTagRecipientType page says the value is one type plus an optional flag (MAPI_P1, MAPI_SUBMITTED), but the envelope lists only values 1, 2, 3, so a flagged recipient would be dropped from `message.md` (counted in `recipients_unlisted`). The corpus has none (`recipients_unlisted_total=0`), so the differential run could not catch it. Details: [`../plans/m4d-envelope-properties.md`](../plans/m4d-envelope-properties.md).

## `v0.1.26.2`: corrections applied, and the first corpus runs of the new modes (2026-10-08)

### Build and corrections

The owner applied three corrected files (the duplicated sub-folder loop removed from `source_pst.rs`; the duplicated recognition tally print removed from `verify_deencap.rs`, checked: each `recognition_vs_marker_search_*` line now appears once; the recipient-type flags MAPI_P1 and MAPI_SUBMITTED ignored when classifying in `oxmsg_envelope.rs`, with two tests). Everything built, **203 tests pass** (201 plus 2), committed, and tagged `v0.1.26.2`.

### PST dry run with a short `--out` at `v0.1.26.2` (`plan_root_units=20`)

`plan_entries_total=154`, folders 10, messages 60, attachment files 84, embedded 0, names sanitized 16, truncated 2, fallback 3, collision groups 2 (largest 16), `plan_budget_exceeded=0`, `plan_max_path_units=253`, `plan_max_relative_path_units=233` (20 + 233 = 253), `plan_max_component_units=115`, depth 6, `plan_gate_violations=0`; folder identity 11 / 11 / 0; the `source_*` keys unchanged. These equal the counts before the migration (root 15 on 2026-10-07), so **the duplicate-folder defect is fixed** and the migration changed no PST plan count. The relative path is 5 units shorter than at root 15 only because the root is 5 units longer (budget arithmetic). The PST count difference from the earlier diagnostic (60/84 against 57/79) is still unreconciled.

### `--verify-envelope --recursive` over the corpus (34 files, `verify-envelope-recursive1.txt`)

0 open errors; the scan now includes the 5 messages in the 3 subdirectories (`subdirectories_skipped=0`).

| Field compared with `msg_parser` | Matched | Mismatched |
|---|---|---|
| subject, sender name | 34, 34 | 0, 0 |
| To / Cc / Bcc list length | 34 / 34 / 34 | 0 / 0 / 0 |
| recipient name (41 recipients) | 41 | 0 |
| sender email (34) | 34 | 0 |
| recipient email (41) | 41 | 0 |

| Email property that equalled `msg_parser` | both | `PidTagEmailAddress` only | SMTP only |
|---|---|---|---|
| sender (34) | 1 (0 of them both empty) | 31, all with the SMTP property absent, 0 with it present and different | 2, both with `PidTagEmailAddress` present and different |
| recipients (41) | 0 | 38, all with the SMTP property absent, 0 with it present and different | 3, all with `PidTagEmailAddress` present and different |

Presence counts (of 34): sender 34, sent-representing 34, submit time 34, delivery time 34, importance 34, sensitivity 11, transport headers 29, conversation topic 34, conversation index 34; `recipients_unlisted_total=0`, `exchange_without_smtp_total=0`.

What this shows:
- **The M4d differential gate is met on all 34 messages** (the 5 subdirectory messages added 5 recipients and 0 mismatches).
- **The email question is answered for this corpus.** In every one of the 5 cases where both of the custom path's email properties are present and differ (2 senders, 3 recipients), `msg_parser` returned the SMTP address; in every other case the SMTP property was absent and `msg_parser` returned `PidTagEmailAddress`. That is exactly the rule `message.md` uses (the SMTP address, else the address when its type is SMTP or absent). There is no case where the SMTP property is present, differs, and `msg_parser` chose the other one, so on this corpus `message.md` never disagrees with `msg_parser`.
- Still no real instance of an `EX` address without an SMTP address, an unlisted recipient, or a flagged recipient type.

### `--verify-deencap` over the 29 top-level files (`verify-deencap1.txt`)

0 open errors; `subdirectories_skipped=3` (this run was not recursive).

| Measure | Result |
|---|---|
| RTF kind by the 10-token rule | encapsulated HTML 27; encapsulated text 1; plain RTF 1; not RTF 0; RTF absent 0; decompression failed 0 |
| Recognition rule against the whole-document `\fromhtml1` search | both true 27, both false 2, **mismatch 0** |
| HTML recovered, custom against `msg_parser` | both true 27, both false 2, **mismatch 0** |
| Agreement of the 27 recovered HTML pairs | exact 0; equal ignoring whitespace 0; ignoring whitespace and non-ASCII 0; same visible text 0; same visible text ASCII only 0; **different 27** |
| Size, custom minus `msg_parser`, per pair | from −1571 to +1586 bytes (three pairs at +15); totals 1,069,793 against 1,067,224 bytes (custom 0.24% larger) |

Diagnostics: 15,024 `htmltag` groups; 491 ignorable and 27 standard destinations skipped; 13,446 `\htmlrtf` regions; 677 hex escapes and 429 `\uN` escapes (0 bad hex escapes, 0 unpaired surrogates); 8,561 paragraph breaks and 977 tabs; 122 fonts defined; 0 control symbols ignored, 0 binary bytes, 0 object placeholders, 0 stray group ends; 0 files with unclosed groups, with the depth limit hit, with the output limit hit, or with a `charset=` declaration in the recovered HTML; default code page 1252 declared in 27 files; **1 undecodable byte in 1 file, with code page 1255 unsupported**.

What this shows, and what it does not:
- **Recognition is settled for this corpus:** the MS-OXRTFEX 10-token rule and the existing whole-document search give the same answer on all 29 files, so the M4e-1 item "confirm the recognition rule" is met. The two non-HTML files are one `\fromtext` message and one plain-RTF message.
- **Two hypotheses in the earlier draft were wrong and are withdrawn:** there is no presence disagreement for the RTF-authored message (`msg_parser` returns no HTML for it here; the dependencies were updated in `v0.1.26`, which may explain the change from M2, but that was not checked), and the 1252-only decoder is not a problem for nearly the whole corpus.
- **The content of the 27 recovered HTML bodies differs from `msg_parser`'s in every file, at every grade, including the visible text outside tags with whitespace and non-ASCII characters removed.** The totals are within 0.24%, the deltas run both ways, and three pairs differ by exactly 15 bytes, so there is no single large systematic cause, but counts alone cannot say which side is right or why. Possible causes, none of them checked: treatment of text inside `\htmlrtf` regions, of `\uN` fallbacks, of `\par` and `\tab`, of ignorable destinations, of entities, or of the `\htmltag` content boundary. This is the open item; the differential gate stays unmet until the differences are triaged against the specification.
- **Code pages:** the only unsupported one is 1255 (Hebrew), for 1 byte in 1 of 27 files. That does not justify a code page crate on its own; the corpus is one producer.
- **No file declares a `charset=`** in its recovered HTML, so the stale-declaration concern did not arise here.

## `--dump-deencap` and the triage of the 27 HTML differences (2026-10-09)

### The run

`--verify-deencap --dump-deencap C:\dump1` over the 29 top-level files: the report is identical to the earlier run plus `dump_files_written=83` (27 messages × 3 files, plus the decompressed RTF alone for the 2 messages that are not encapsulated HTML). Everything built and all **209 tests** passed (203 plus 6 for the dump). The owner also re-ran `--verify-envelope --recursive` (identical to the first run, 0 mismatches) and a PST dry run with a short `--out` at a root of 18 units (identical counts: 154 entries, 10 folders, 60 messages, 84 attachment files, 0 gate violations; relative path 235, 18 + 235 = 253).

### What the pairs show

The dumped HTML and RTF were compared directly (the content was read on the assistant's side, from files the owner supplied). `msg_parser`'s output differs from the RTF's own content in six ways, and the in-house output differs from `msg_parser`'s only because of them, with one exception:

| # | Difference | Which side is right |
|---|---|---|
| 1 | `msg_parser` prepends the font table's text (for example `Arial;Courier New;Symbol;...;*`), 40 to 74 bytes per file | in-house; the font table is not HTML |
| 2 | `msg_parser` inserts a `*` after each encapsulated tag group (5 to about 3,900 per file) | in-house |
| 3 | `msg_parser` drops every line break; the in-house output keeps the `\par` and line breaks the encapsulation recorded (as CRLF) | not settled: no oracle keeps them; the in-house rule follows MS-OXRTFEX, and the breaks match the original HTML's line structure in the pairs inspected |
| 4 | `msg_parser` reads `\'hh` bytes as Latin-1, so a Windows-1252 byte such as 0x93 becomes a C1 control character; the in-house output decodes it in the font's code page (a curly quote) | in-house |
| 5 | Where `\uN` has a fallback character, `msg_parser` emits the fallback (`?`, or the Latin-1 byte), not the Unicode character: bullets from the Symbol font become `?`, an emoji becomes `???`, a narrow no-break space becomes a no-break space | in-house (the fallback is for readers without Unicode) |
| 6 | In one file `msg_parser` corrupts a word (`about` becomes `obout`); the RTF contains `about`. Only this file's letters-and-digits stream differs between the two outputs, and the cause is consistent with the dictionary divergence recorded in M3 (a wrong preset dictionary gives wrong bytes) | in-house (via `compressed-rtf`, which matches MS-OXRTFCP) |
| 7 | **In-house limitation:** one byte (`\'fe` in a font of code page 1255, Hebrew) became U+FFFD because Windows-1255 is not implemented; the correct character is U+200F (right-to-left mark), and `msg_parser` shows `þ` (Latin-1), also wrong | neither; known and counted (`deencap_undecodable_bytes_total=1`) |

After removing 1 (the prefix), 2 (the stars), and whitespace, and mapping the in-house characters to `msg_parser`'s Latin-1 and `?` style, **24 of 27 pairs are identical**; the three that remain are explained by 5 (two files) and 6 (one file), and by 7 for the one unrepresentable byte. No difference was found that points to an in-house defect other than 7.

### Status of the M4e-1 gate

| Gate item | State |
|---|---|
| Spec-derived unit tests and the property tests | met (209 tests) |
| Recognition rule against `check_compressed_rtf_bytes` | met on this corpus (0 disagreements in 29 files) |
| Weak-oracle differential against `msg_parser`, every disagreement triaged | **met**: all 27 differing pairs are explained (above) |
| Hand comparison of a sample against a reference implementation | not done; the line-break rule (3) in particular has no independent oracle |

Residual, not blocking: Windows-1255 and the other multi-byte or unimplemented code pages (1 byte in 1 of 27 files here, one producer); line-break placement unverified against a second implementation; `\fromtext` encapsulated plain text not handled (1 file; the plain-text body exists anyway); the decompressed RTF still passes through `compressed-rtf`'s string result.

### Which of the files supplied were useful

`dump1.zip` was the decisive one. The two re-run reports (`verify-envelope-recursive2.txt`, `pst-dry-run1.txt`) repeated earlier results exactly, and `verify-deencap2.txt` added only the `dump_files_written=83` line. Still outstanding from the earlier requests: the current `tsp tsp-tester.pst` diagnostic output, `verify-split.ps1` at the current tag, and a corpus export tree hash at the current tag.

## M4e-0: HTML-to-Markdown bake-off (first run 2026-10-10)

### Build and cost

Everything built and **225 tests pass** (209 plus 16 for the harness; `Cargo.toml` is at `0.1.28`). `cargo tree --features bakeoff --depth 1` shows the three candidates (`htmd` 0.5.4, `html-to-markdown-rs` 3.11.0, `html2markdown` 0.2.0) added to the direct dependencies. Release build time: 47.60 s without the feature, 54.11 s with it (+6.5 s, about 14%). Transitive weight, duplicate versions, and licenses were not reported.

### The run

`--bakeoff-md --bakeoff-dump C:\md1 C:\dump1`: 27 recovered bodies and 16 synthetic cases, four candidates (`htmd` pure, `htmd` faithful, `html2markdown`, `html_to_markdown_rs`), each on the raw HTML and on the lightly preprocessed copy; 360 files dumped. **0 panics, 0 errors, and 0 nondeterministic outputs for every candidate and variant, over all 43 inputs.** Time is not a differentiator (27 bodies in 21 to 79 ms in total for every candidate).

Corpus totals as printed (preprocessed variant; HTML side: 361 links, 140 images, 32 headings, 38 list items, 237 table rows):

| Candidate | output bytes | links | images | headings | list items | table rows | Office noise | raw HTML tags left |
|---|---|---|---|---|---|---|---|---|
| `htmd` | 388,068 | 361 | 140 | 31 | 46 | 0 | 0 | 1 |
| `htmd` faithful | 787,424 | 0 | 0 | 0 | 0 | 0 | 2,246 | 8,052 |
| `html2markdown` | 525,124 | 282 | 73 | 1 | 4 | 34 | 0 | 14 |
| `html-to-markdown-rs` | 254,996 | 345 | 46 | 1 | 322 | 44 | 0 | 15 |

### A flaw in the harness's own word metric (found in review)

The report's `words_missing` (8,577 / 7,851 / 7,631 / 8,759 of 26,952 for the best variants) **is wrong and should be disregarded.** It looked for each HTML word in the next 200 Markdown words after the last match; a common word matched early skipped the position past text that followed, and the very long tracking URLs in the newsletters pushed words out of the window. Recomputed from the dumped pairs of the three largest messages (001, 023: two newsletters; 014: a forwarded web article; 19,344 visible words in all) as a multiset difference with link destinations removed:

| Candidate (preprocessed) | HTML words missing | Markdown words not in the HTML ("extra") |
|---|---|---|
| `htmd` | 2 (0.01%) | 6,384 |
| `htmd` faithful | 2 | 43,015 |
| `html2markdown` | 34 (0.18%) | 53 |
| `html-to-markdown-rs` | 55 (0.28%) | 85 |

So every candidate keeps almost all of the text. The corpus-wide figures need the corrected metric and a re-run; the corrections are described for the next change to `bakeoff.rs` in the plan.

### What the outputs show (the dumped Markdown for messages 001, 014, and 023, read side by side)

- **`htmd` (default mode)** gives the best Markdown by a wide margin: paragraphs separated by blank lines; all 5 and 11 headings of the two newsletters and the 1 of the article kept as `#` headings; all 26, 16, and 11 images and all links kept (including `cid:` images and link titles); simple tables converted, layout tables flattened into readable paragraphs. **Its one serious defect:** it writes the text of `<style>` blocks that sit in the body (the newsletters carry them) into the output, which is the source of its extra words (about 240 braces per newsletter). Removing `<style>` and `<script>` elements before conversion should fix that and is cheap. The single U+FFFD is the Windows-1255 byte from the de-encapsulation step.
- **`htmd` faithful mode** keeps raw HTML in place of Markdown (8,052 raw tags left, no headings or links as Markdown, 1 MB of output; message 014 collapses to 9 lines). Unusable as a body format; rejected.
- **`html2markdown`** runs paragraphs together without a blank line (13 and 32 sentence joins per newsletter against none for `htmd`), leaves numeric entities such as `&#xA;` in the text, puts headings inline after other text instead of on their own lines, keeps 9 of 26 images in message 001, loses 4 of 38 list items' structure, and on the unpreprocessed article loses a large part of the text (12,540 of 13,897 words by the flawed metric, 0 after preprocessing). Rejected.
- **`html-to-markdown-rs`** is nearly identical to `htmd` on the plain article (message 014) and the closest to the HTML's own text, but on the layout-table newsletters it renders layout tables as Markdown tables (about 30 pipe lines with long dash rules per newsletter), loses every heading (0 of 16 in messages 001 and 023), keeps 4 of 26 images in message 001, and drops the hidden preheader sentence that `htmd` and `html2markdown` keep (55 words missing in total). It is also the slowest on the raw variant (79 ms against about 30 ms).
- **Preprocessing matters:** removing Word comments, downlevel markers, and `o:p` tags cut `htmd`'s Office noise from 508 to 0 and `html2markdown`'s from 497 to 0 (and rescued `html2markdown` on message 014). It did not change `html-to-markdown-rs`.

### Preliminary result and what it does not yet show

`htmd` 0.5.4 in its default mode, behind in-house preprocessing that also removes `<style>` and `<script>` elements, is the leading candidate. This is not yet a decision: the three messages examined are the three largest of 27 and come from two sources (a newsletter service and a forwarded web page); the corpus is one producer; the corrected metric has not been re-run over all 27 and the 16 synthetic cases; tables (data tables against layout tables) and hidden text are policy questions the body-policy ADR must settle; and transitive dependency weight and licenses have not been checked. The gate (a recorded choice with the version pinned, in the body-policy ADR) is not met.

## M4e-0: bake-off re-run after the metric fix (2026-10-11)

### Build and cost

The owner reports that everything built and **233 tests pass** (225 plus 8 for the new metric and the style and script removal; the ordered-window test was replaced). `Cargo.toml` is at `0.1.28`; nothing is committed yet, and the owner plans to commit with updated documents and tag `v0.1.29`. Release build time: **45.66 s** without the `bakeoff` feature (47.60 s in the first run, so unchanged within noise) and **1 min 25 s** with it (54.11 s in the first run). The feature therefore adds about 40 s, not the 6.5 s recorded earlier; the earlier figure may have come from an incremental build, which was not checked. `cargo tree --features bakeoff --depth 1` lists the three candidates (`htmd` 0.5.4, `html-to-markdown-rs` 3.11.0, `html2markdown` 0.2.0) beside the direct dependencies (`anyhow` 1.0.104, `cfb` 0.15.0, `clap` 4.6.7, `compressed-rtf` 1.0.1, `msg_parser` 0.3.6, `outlook-pst` 1.2.0, `serde` 1.0.229, `serde_json` 1.0.152, `sha2` 0.11.0, `unicode-normalization` 0.1.25; dev: `proptest` 1.12.0). A depth-1 listing shows no transitive dependency, duplicate version, or license, so **weight and licenses are still not known.**

### What changed in the harness

- **Word metric:** a multiset difference between the HTML's visible words and the Markdown's words (`words_missing`, and the new `words_extra`), after link and image destinations are removed from the Markdown. Order is not compared.
- **Preprocessing ("pre" variant):** now also removes `<style>` and `<script>` elements with their text. Comments and those elements are removed in one left-to-right pass (a `<!--` inside a script is script text; a `<style>` inside a Word conditional comment is comment text); then Word's downlevel markers and `o:p` tags, as before.

### The run

`--bakeoff-md --bakeoff-dump C:\md1 C:\dump1 > bakeoff2.txt` (the first attempt failed with "failed to read the bake-off input directory" because `C:\dump1` did not exist at that path; it was re-run with the directory that holds the `NNN.custom.html` files). 27 recovered bodies and 16 synthetic cases, four candidates, raw and preprocessed variants, 360 files dumped. **0 panics, 0 errors, and 0 nondeterministic outputs for every candidate and variant over all 43 inputs.** Every candidate shows `replacement_chars=1` on the corpus: that is the Windows-1255 byte from the de-encapsulation step, so it comes from the input, not from a converter.

Corpus totals, preprocessed variant (HTML side: 26,952 visible words, 361 links, 140 images, 32 headings, 38 list items, 237 table rows):

| Candidate | words missing | words extra | links | images | headings | list items | table rows | raw tags | noise | bytes |
|---|---|---|---|---|---|---|---|---|---|---|
| `htmd` | 2 | 262 | 361 | 140 | 31 | 46 | 0 | 1 | 0 | 264,071 |
| `htmd` faithful | 0 | 73,542 | 0 | 0 | 0 | 0 | 0 | 8,012 | 2,246 | 653,609 |
| `html2markdown` | 53 | 514 | 282 | 73 | 1 | 4 | 34 | 14 | 0 | 525,124 |
| `html-to-markdown-rs` | 122 | 1,440 | 345 | 46 | 1 | 322 | 44 | 15 | 0 | 254,996 |

Raw variant, for comparison: `htmd` 2 missing, 21,664 extra, 508 noise markers, 414,326 bytes; `htmd` faithful 0 missing, 126,083 extra, 11,748 raw tags, 3,761 noise markers; `html2markdown` 53 missing, 29,510 extra, 2,694 raw tags, 497 noise markers; `html-to-markdown-rs` 111 missing, 1,452 extra, 2 noise markers. Time over the 27 bodies (first run of each, milliseconds): `htmd` 32 raw and 20 preprocessed, `htmd` faithful 38 and 25, `html2markdown` 27 and 21, `html-to-markdown-rs` 76 and 35; not a differentiator.

Synthetic set, preprocessed: `htmd` 1 missing and 3 extra words; `htmd` faithful 1 and 10,684; `html2markdown` 2 and 3; `html-to-markdown-rs` 2 and 3. Every candidate reports `links_md=3` against 2 links in the HTML.

### What the numbers show

- **The `htmd` style-text defect is confirmed and removed by the preprocessing.** On the raw variant `htmd` has 21,664 extra words and 508 noise markers; after preprocessing, 262 and 0, and the output falls from 414,326 to 264,071 bytes. The structure counts (links, images, headings, list items) are the same on both variants. Style and script removal is therefore a requirement of the body pipeline (M4e-2), not an option.
- **The first run's figures are superseded.** The preprocessed `htmd` size recorded in the first run (388,068 bytes) still contained body style text that Word's comment removal had not caught; the figure is now 264,071. The first run's `words_missing` column stays withdrawn.
- **`htmd` default mode keeps almost every word and all the links and images.** 2 of 26,952 words are missing (0.007%), 361 of 361 links and 140 of 140 images are kept, 31 of 32 headings, no Office noise, 1 raw HTML tag. In the first run's hand comparison of the three largest messages (001, 014, 023) `htmd` was also missing 2 words, so these 2 are probably the same ones; the per-input list added to the harness will say which file.
- **The 262 extra words** are plausibly the alt text of the 140 images (the metric counts alt text as extra); this was not checked.
- **Table rows: 0 of 237.** `htmd` flattens every table in the corpus. On the synthetic set it kept 3 of 4 rows of a simple data table, so it does convert tables it takes for data. Whether the corpus holds a real data table that was flattened is **not known**; the three messages read by eye are newsletters and a forwarded article. The header-cell count added to the harness is the first check.
- **List items: 46 against 38** for `htmd`, and 322 for `html-to-markdown-rs`: the list-item count is a line-shape heuristic and counts lines the converter wrote that look like list items; neither figure was investigated.
- **The other three candidates stay rejected, now on corpus-wide numbers.** `htmd` faithful keeps raw HTML in place of Markdown (8,012 raw tags, 0 links, 0 headings, 73,542 extra words). `html2markdown` loses structure (282 of 361 links, 73 of 140 images, 1 of 32 headings, 4 of 38 list items) and has 514 extra words, which the first run's reading attributed to numeric entities left in the text. `html-to-markdown-rs` keeps 46 of 140 images and 1 of 32 headings, drops hidden preheader text, and has the most missing words (122, or 0.45%); its missing words rose from 111 to 122 when the HTML was preprocessed, which was not investigated.
- **A metric limit is visible in the synthetic set.** The case with Markdown-looking text (`[brackets](paren)`) is counted as a link by the Markdown counter (`links_md=3` against 2 in the HTML, for every candidate), and the destination remover therefore removes "paren": that is probably the 1 missing word every candidate shows there. It is inherent to the metric, not a converter fault. `html2markdown` and `html-to-markdown-rs` show a second missing word on the synthetic set that this does not explain.

### What this does not show

- The metric does not check order, so a converter that reorders text (for example while flattening a layout table) is not caught by it; only the by-eye review does, and only the three largest messages have been read.
- Corpus-wide counts do not say which words are missing, which messages have tables or hidden text, or what share of the output is link destinations. The per-input lists, the destination-byte count, the header-cell count, and the hidden-marker count were written for the next build, **not yet built or run**.
- Dependency weight and licenses (above); the corpus is one producer; no data-table, hidden-text, or tracking-URL policy is decided.

### Status

**Not closed.** The leading candidate is `htmd` 0.5.4 in default mode, behind the preprocessing described above; the choice is not recorded in the body-policy ADR, so the gate is not met. What remains is listed in the plan's "Decisions still needed" (item 1).

## M4e-0: bake-off re-run after the metric fix, and the per-input run (2026-10-11)

### Build, quality gate, and cost

At the metric-fix build the owner reported that everything built and **233 tests pass**. The per-input counts were then added, and the owner reports for the `v0.1.29` candidate: `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test` (**236 passed**, 0 failed), and `cargo build --release` all succeeded; the CI result for the push is not yet reported. `cargo update` moved `syn` 3.0.8 to 3.0.9 and `unicode-ident` 1.0.26 to 1.0.27 (`Cargo.lock`); it reports `htmd` 0.5.5 and `html-to-markdown-rs` 3.17.2 as available, and the bake-off measured 0.5.4 and 3.11.0. `Cargo.toml` is at `0.1.28`; nothing is committed yet, and the owner plans to commit with updated documents and tag `v0.1.29`.

Release build times: **49.81 s** without the `bakeoff` feature and **54.95 s** with it (+5 s), against 47.60 s and 54.11 s in the first run. An earlier measurement the same day, 45.66 s and **1 min 25 s**, was an outlier (probably a rebuild after dependency updates; not checked), and the first draft's statement that the feature adds about 40 s is withdrawn. The cost of a clean build, and of `htmd` alone once it is a normal dependency, was not measured.

### Dependency weight and licenses

`cargo tree` below the first level (`htmd`'s subtree, taken from the full tree because `cargo tree -p htmd --features bakeoff` is refused for a package outside the workspace): 34 entries, 33 distinct crates (`syn` appears as 2.0.119 and 3.0.9): `htmd` 0.5.4 over `html5ever` 0.38, `markup5ever_rcdom` 0.38.0+unofficial, and `phf` 0.13, with, beneath them, `markup5ever`, `xml5ever`, `web_atoms`, `string_cache`, `tendril`, `parking_lot`, `lock_api`, `parking_lot_core`, `scopeguard`, `smallvec`, `log`, `siphasher`, `precomputed-hash`, `new_debug_unreachable`, `cfg-if`, `windows-link`, `fastrand`, `serde` (with `serde_core` and `serde_derive`), and the proc-macro stack (`proc-macro2`, `quote`, `syn`, `unicode-ident`). The `phf` generators (`phf_macros`, `phf_codegen`, `phf_generator`) and `string_cache_codegen` are build-time. Compared with the tree without the feature (which includes dev dependencies), **22 crates beyond `htmd` itself are new**; the other 11 entries are already in the tree. All three candidates together add 69 entries, among them second versions of `html5ever` (0.39) and `phf` (0.14) that exist only because of the feature.

`cargo license --features bakeoff`: `htmd` is Apache-2.0. Every crate in its subtree is MIT, Apache-2.0, or Apache-2.0 OR MIT. The tree has no copyleft licenses: the one LGPL mention (`r-efi`: Apache-2.0 OR LGPL-2.1-or-later OR MIT) is a choice that includes MIT and Apache-2.0, and `r-efi` is not in `htmd`'s subtree. Other licenses in the tree, all from the candidates the project is not keeping: Unicode-3.0 (the `icu_*` crates), CC0-1.0 (`tiny-keccak`), Apache-2.0 OR MIT OR Zlib (`tinyvec`). Not verified: the maintenance status of `markup5ever_rcdom`, whose version carries the suffix `+unofficial`.

### What changed in the harness

- **Word metric:** a multiset difference between the HTML's visible words and the Markdown's words (`words_missing`, and the new `words_extra`), after link and image destinations are removed from the Markdown. Order is not compared.
- **Preprocessing ("pre" variant):** now also removes `<style>` and `<script>` elements with their text, in one left-to-right pass with comments (a `<!--` inside a script is script text; a `<style>` inside a Word conditional comment is comment text); then Word's downlevel markers and `o:p` tags, as before.
- **Per-input counts:** the labels of the inputs that have missing or extra words, with how many (file numbers only); the bytes taken by link destinations; the HTML's header cells; and the HTML's tags hidden by `display:none` or `mso-hide:all`.

### The runs

`--bakeoff-md --bakeoff-dump C:\md1 C:\dump1 > bakeoff2.txt` (the first attempt failed with "failed to read the bake-off input directory" because `C:\dump1` did not exist at that path; it was re-run with the directory that holds the `NNN.custom.html` files), then `--bakeoff-md C:\dump1 > bakeoff3.txt` with the per-input counts. 27 recovered bodies and 16 synthetic cases, four candidates, raw and preprocessed variants. **0 panics, 0 errors, and 0 nondeterministic outputs for every candidate and variant over all 43 inputs.** All 361 keys that the two runs share are identical (timings excluded), so the additions changed no earlier figure. Every candidate shows `replacement_chars=1` on the corpus: that is the Windows-1255 byte from the de-encapsulation step, so it comes from the input, not from a converter.

Corpus totals, preprocessed variant (HTML side: 26,952 visible words, 361 links, 140 images, 32 headings, 38 list items, 237 table rows, 0 header cells, 16 hidden-style tags):

| Candidate | words missing | words extra | links | images | headings | list items | table rows | raw tags | noise | bytes | destination bytes |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `htmd` | 2 | 262 | 361 | 140 | 31 | 46 | 0 | 1 | 0 | 264,071 | 86,187 (32.6%) |
| `htmd` faithful | 0 | 73,542 | 0 | 0 | 0 | 0 | 0 | 8,012 | 2,246 | 653,609 | 0 |
| `html2markdown` | 53 | 514 | 282 | 73 | 1 | 4 | 34 | 14 | 0 | 525,124 | 48,184 (9.2%) |
| `html-to-markdown-rs` | 122 | 1,440 | 345 | 46 | 1 | 322 | 44 | 15 | 0 | 254,996 | 66,387 (26.0%) |

Raw variant, for comparison: `htmd` 2 missing, 21,664 extra, 508 noise markers, 414,326 bytes; `htmd` faithful 0 missing, 126,083 extra, 11,748 raw tags, 3,761 noise markers; `html2markdown` 53 missing, 29,510 extra, 2,694 raw tags, 497 noise markers; `html-to-markdown-rs` 111 missing, 1,452 extra, 2 noise markers. Time over the 27 bodies (first run of each, milliseconds): `htmd` 32 raw and 20 preprocessed, `htmd` faithful 38 and 25, `html2markdown` 27 and 21, `html-to-markdown-rs` 76 and 35; not a differentiator.

Per input, `htmd` preprocessed: **missing words only in message 001 (2)**, the same 2 as in the raw variant; extra words in 13 of 27 messages: 001:19, 005:8, 007:26, 008:20, 009:9, 010:8, 014:18, 015:94, 020:8, 023:23, 024:21, 027:7, 029:1 (262 in all). The other candidates miss words in more messages: `html2markdown` in 001, 007, 009, 016, 023, 024; `html-to-markdown-rs` in 001, 007, 008, 009, 016, 023, 024, 027; `htmd` faithful in none.

Synthetic set, preprocessed: `htmd` 1 missing (case s16) and 3 extra (s04: 2, s07: 1); `htmd` faithful 1 and 10,684; `html2markdown` 2 missing (s12, s16) and 3 extra; `html-to-markdown-rs` 2 missing (s12, s16) and 3 extra. Every candidate reports `links_md=3` against 2 links in the HTML. Case s12 is the 300-deep nesting: `html2markdown` and `html-to-markdown-rs` lose one word there; `htmd` does not.

### What the numbers show

- **The `htmd` style-text defect is confirmed and removed by the preprocessing.** On the raw variant `htmd` has 21,664 extra words and 508 noise markers; after preprocessing, 262 and 0, and the output falls from 414,326 to 264,071 bytes. The structure counts (links, images, headings, list items) are the same on both variants. Style and script removal is therefore a requirement of the body pipeline (M4e-2), not an option.
- **The first run's figures are superseded.** The preprocessed `htmd` size recorded in the first run (388,068 bytes) still contained body style text that Word's comment removal had not caught; the figure is now 264,071. The first run's `words_missing` column stays withdrawn.
- **`htmd` default mode keeps almost every word and all the links and images.** 2 of 26,952 words are missing (0.007%), 361 of 361 links and 140 of 140 images are kept, 31 of 32 headings, no Office noise, 1 raw HTML tag. The 2 missing words are both in message 001 and are `month` and `¹`: the HTML has `$20/month</span><span class="footnote-anchor-email" ...>&#185;</span>` and `htmd` writes `month¹`. The harness splits words at every tag, including inline ones, while Markdown has no delimiter there, so one glued word counts as 2 missing words and 1 extra: **a metric artifact, not a lost word** (confirmed by reading both files). On this corpus the word metric therefore shows no word lost by `htmd`; message 001 is also where `html2markdown` and `html-to-markdown-rs` miss words (14 each), and `htmd` faithful, whose output keeps the HTML, misses none.
- **The extra words are mostly explained by the metric on the synthetic set**: ordered-list numerals (s04, 2 words) and image alt text (s07, 1 word). Whether the same holds for the corpus (015 with 94 extra words, 007 with 26) was **not checked**.
- **Table rows: 0 of 237, and 0 header cells.** `htmd` flattens every table in the corpus, and none of them has `<th>` cells. On the synthetic set it kept 3 of 4 rows of a table with header cells, so it does convert tables it takes for data. Whether the corpus holds a real data table without header cells that was flattened is **not known**.
- **Hidden text:** 16 tags in the corpus are hidden by `display:none` or `mso-hide:all`; which messages, and what the hidden text says, is **not known** (`htmd` keeps hidden text; `html-to-markdown-rs` drops hidden preheader text).
- **Link destinations are a third of `htmd`'s output:** 86,187 of 264,071 bytes (32.6%) over 361 links and 140 images, about 172 bytes each.
- **List items: 46 against 38** for `htmd`, and 322 for `html-to-markdown-rs`: the list-item count is a line-shape heuristic and was not investigated.
- **The other three candidates stay rejected, now on corpus-wide numbers.** `htmd` faithful keeps raw HTML in place of Markdown (8,012 raw tags, 0 links, 0 headings, 73,542 extra words). `html2markdown` loses structure (282 of 361 links, 73 of 140 images, 1 of 32 headings, 4 of 38 list items), has 514 extra words, and loses a word at 300-deep nesting. `html-to-markdown-rs` keeps 46 of 140 images and 1 of 32 headings, drops hidden preheader text, has the most missing words (122, or 0.45%, in 8 messages), and loses a word at 300-deep nesting; its missing words rose from 111 to 122 when the HTML was preprocessed, which was not investigated.
- **A metric limit is visible in the synthetic set.** The case with Markdown-looking text (`[brackets](paren)`, s16) is counted as a link by the Markdown counter (`links_md=3` against 2 in the HTML, for every candidate), and the destination remover therefore removes "paren": that is the one missing word every candidate shows there. It is inherent to the metric, not a converter fault. The inline-tag splitting above is the second known limit, and it probably also accounts for part of the corpus's extra words (not checked).

### What this does not show

- The metric does not check order; order was checked on four messages (the by-eye review below), not on the whole corpus.
- Which messages have data-like tables or hidden text, and whether the corpus extras are alt text, list numerals, or glued words.
- The corpus is one producer; nesting deeper than 300 and inputs larger than the corpus are untested; no data-table, hidden-text, or tracking-URL policy is decided; the maintenance status of `markup5ever_rcdom` and whether `htmd` 0.5.5 changes any figure.

### Further checks (2026-10-12)

- **CI:** both pushes of the `v0.1.29` work succeeded on `main` (about 1 min 29 s and 2 min 20 s); `v0.1.29` is tagged.
- **The 2 missing `htmd` words are a metric artifact.** Message 001's HTML has `$20/month</span><span class="footnote-anchor-email" ...>&#185;</span>`, and `htmd` writes `month¹`; the harness counts a word break at every tag, so it counts `month` and `¹` as missing and `month¹` as extra.
- **Re-score with inline tags glued** (a PowerShell check outside the harness: tags `span`, `font`, `sup`, `sub`, `small`, `u`, `mark`, `abbr`, `time`, `data`, `bdi`, `bdo`, `dfn`, `kbd`, `q`, `samp`, `var`, `big`, and `label` removed without a break; other tags become spaces; the same link-destination removal) over all 27 messages: **0 words missing in every message**; 243 extra words (the harness's 262 less 19 glue effects): 37 numerals (ordered-list numbering: 007 21, 015 8, 024 5, 008 3), 169 image alt text (015 86, 008 14, 024 14, 005 8, 010 8, 020 8, 001 7, 023 7, 027 7, 007 5, 009 5), and 37 first listed as unexplained (001 11, 023 16, 009 4, 008 3, 024 2, 029 1). The owner's listing for 001 and 023 and then a title check on six messages explained 36 of them: 28 are the document `<title>`, which `htmd` writes as the first line of the Markdown (001: 11 words; 023: 8; 009: 4; 008: 3; 024: 2 net of a repeated word), 8 are Cyrillic image alt text in 023 that is entity-encoded in the HTML (the listing script did not decode it), and 1 in 029 is not explained. 029 has no title; 007, 015, 022, and 027 have none or an empty one.
- **Hidden text:** a script matching elements with an inline `display:none` or `mso-hide:all` (outside comments, `head`, `style`, and `script`) found 15 elements in 7 messages with 82 words inside: 001 (2 elements, 4 words), 007 (2, 14), 008 (3, 8), 009 (2, 17), 023 (2, 24), 024 (2, 8), 027 (2, 7). The harness counts 16 tags; the difference was not chased. The text itself was not read for this record.
- **Template and table counts from the owner:** five messages (001, 009, 023, 024, 027) show 14 `display:none` occurrences each in a plain string count, which includes style sheets and comments, so they share a template. Tables: 024 (51 `<tr>`, 71 `<td>`), 001 (39, 73), 007 (33, 55), 023 (32, 52), 009 (30, 46), 008 (26, 33), 015 (16, 24), and 027 (2, 6); the other messages have at most 2 rows or none. No header cells anywhere.
- **`htmd` writes the `<title>` as the first line of the Markdown.** Confirmed on the six messages checked: in 001, 008, 009, 023, and 024 the first line of the Markdown equals the non-empty `<title>` text. This was not in the measured preprocessing, so the converter ADR is amended to remove `<title>` elements with their text in the same pass as comments, `style`, and `script`; the bake-off was re-run with it (see "M4e-2a: the pure body module" below): `htmd`'s corpus extra words fell from 262 to 233, nothing else changed.
- **Policies accepted by the owner:** see the plan's "Decisions in force". The converter ADR is drafted (`ADRs/html-to-markdown-converter-and-preprocessing.md`, proposed).

### By-eye review (2026-10-12): 007, 015, 022 (the smallest), 027

The owner supplied the four HTML and Markdown pairs. Method: the visible word sequence of each HTML file (comments, head, style, and script removed; inline tags with no Markdown delimiter glued) against each Markdown file (image alt text, link destinations, and list numerals removed), compared in order with `difflib`; plus counts of links, images, headings, lists, and tables, and a read of the hidden elements and of the Markdown.

| Pair | HTML to Markdown (bytes) | Words | In-order match | Links | Images |
|---|---|---|---|---|---|
| 022 | 40 to 17 | 3 | 3 of 3 | 0 of 0 | 0 of 0 |
| 015 | 40,737 to 3,911 | 223 | 223 of 223 | n/a | n/a |
| 007 | 65,159 to 31,769 | 2,181 | 2,181 of 2,181 | 49 of 49 | 20 of 20 |
| 027 | 43,497 to 9,087 | 253 | 253 of 253 | 7 of 7 | 6 of 6 |

**No difference of any kind in the word sequence in any of the four** (zero non-equal operations). No data table was flattened (007: 27 tables, 33 rows, all layout; 027: one table of 2 rows and 6 cells, layout; 015: a stack of embedded posts in layout tables), nothing was reordered, no link or image was lost, and no CSS, raw tag, or entity was left behind. Findings that change no decision:

- **022** is a one-line message (`<div dir="ltr">` around one sentence); the Markdown is that sentence.
- **015:** the avatar images' alt text equals their image URLs, which is the source of most of its 86 alt-text extra words. The corpus's only U+FFFD is here, present in the HTML before conversion: the known Windows-1255 limit of the de-encapsulation, not a converter defect. `cid:` images stay as `cid:` references (M4e-2 and M4f). A literal `<...>` in the text is escaped, and one link has empty text.
- **007:** 11 headings (h1, h3, h4), all present. One is nested in a list item and indented four spaces; the harness's heading count ignores lines indented that far, which is the corpus's "31 of 32". Ordered lists show doubled numerals (`1.  1.`) because the HTML carries a literal number in each item, and a "brought to you by" list renders as `*   \*` items inside a blockquote because the HTML carries a literal asterisk glyph; both are faithful to the source and look noisy.
- **007 and 027:** a hidden preheader sentence is kept as a plain paragraph, followed by a hidden padding element that survives as 200 combining grapheme joiners (U+034F), 200 soft hyphens (U+00AD), and about 200 no-break spaces, roughly 1.5 KB of invisible characters per message. This is the template shared by 001, 009, 023, 024, and 027, and it is a candidate for a normalization rule in the second ADR.

### Status

**M4e-0 complete (2026-10-12).** The choice (`htmd` 0.5.4, default mode, behind the preprocessing described above) is recorded in `ADRs/html-to-markdown-converter-and-preprocessing.md`, accepted by the owner, and the by-eye review found no defect. M4e (M4e-0 and M4e-1) is complete; M4e-2 (the body pipeline) is next and starts with the second body-policy ADR (the plan's "Decisions still needed", item 1).

## M4e-2a: the pure body module (2026-10-13)

`src/body.rs` (selection, native-HTML decoding, the preprocessing moved out of the bake-off with `<title>` removal and a record of the steps that applied, the invisible-padding collapse, `htmd` conversion on a large-stack worker thread, and the loss record) is built and tested on Windows. It is not called by the export yet (M4e-2b), so exported archives are unchanged. Changes beside the new file: `htmd` is a normal dependency pinned `=0.5.4` and no longer part of the `bakeoff` feature; `bakeoff.rs` calls `body::preprocess_html`; `main.rs` declares `mod body;`.

### Gate

The owner reports that `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`, and both release builds succeeded. **272 tests passed, 0 failed** (the 236 before and 36 new, as expected). CI for the push is not yet reported.

| Build | Time |
|---|---|
| `dev` (clippy) | 35.33 s |
| `test` | 37.09 s |
| `release`, no `bakeoff` feature | 56.25 s (49.81 s before `htmd` joined the default build) |
| `release --features bakeoff` | 53.84 s |

The default release build is about 6 s slower, from a single measurement; the feature build runs after the plain one and reuses its compiled `htmd`, so the two figures are not independent.

### Bake-off re-run with the shared preprocessing

`--bakeoff-md C:\dump1 > bakeoff4.txt`, compared with `bakeoff3.txt` key by key (timings excluded). Only `_pre_` keys changed; the raw variants and every structure count (links, images, headings, list items, table rows, noise markers, replacement characters) are identical.

| Key | Before | After |
|---|---|---|
| `htmd` pre, words_extra | 262 | 233 |
| `htmd` pre, output bytes | 264,071 | 263,890 |
| `htmd` pre, words_missing | 2 | 2 (unchanged) |
| `htmd` faithful pre, words_extra | 73,542 | 73,499 |
| `htmd` faithful pre, raw HTML tags | 8,012 | 7,998 |
| `html-to-markdown-rs` pre, words_extra | 1,440 | 1,408 |
| `html-to-markdown-rs` pre, words_missing | 122 | 124 |

`htmd` extras by message: 001 19 to 8, 008 20 to 17, 009 9 to 5, 023 23 to 15, 024 21 to 18; the other eight messages are unchanged. That is 29 fewer, the title words of the five messages (11, 3, 4, 8, and 3), as predicted before the run (about 234). `html2markdown` did not change.

### What this shows

- **The title removal does what the ADRs said and nothing else.** `htmd`'s extras drop by exactly the title words, its missing words and structure counts do not move, and no other message changes.
- **The title words were not hiding a lost word for `htmd`.** Removing them left `words_missing` at 2, the `month¹` artifact.
- **The same removal exposed two words `html-to-markdown-rs` drops in message 023** (122 to 124 missing, 37 to 39 in 023). The likeliest reason is that the title's words had been covering two body words it loses (a multiset effect); this was not checked, and it does not affect the choice, since the candidate is rejected.
- **The remaining `htmd` extras** (233) are image alt text and list numerals, plus the 8 entity-encoded Cyrillic alt words in 023 and 1 unexplained word in 029.

### Not yet confirmed

The `body.rs` selection and loss paths are covered by unit tests with stand-in converters and by three real `htmd` conversions; they have not run on the corpus (M4e-2b and M4e-2c). The native-HTML decoding has no real data. The `html_conversion_failed` fallback has only been exercised through a stand-in that fails.

## M4e-2b - the body in the export (release v0.1.31): verified on the corpus (owner review pending)

Status as of 2026-10-14. The automated gate was run on the corpus and passed; the owner review of exported messages is pending, and the items under "Not done, or raised by the run" are open.

**Build finding (first build of the drop).** The build failed under `-D warnings` with `field selection is never read` for `BodyOutcome` in `src/archive.rs` (`-D dead-code` implied by `-D warnings`). Resolution: the field was removed. The source used is in `Rendered`, the kept files are decided before `BodyOutcome` is built, and nothing else needs the selection; a test that reads the field only to satisfy the lint was rejected because it would keep a field alive that has no user. `cargo update --verbose` on the same machine moved `equivalent` 1.0.2 to 1.0.3 and `teaspoon` 0.1.30 to 0.1.31; `htmd` 0.5.4 (0.5.5 available) and `html-to-markdown-rs` 3.11.0 (3.17.2 available) were unchanged because both are pinned with `=`. Advice recorded in `docs/plans/m4-plan.md` (Decisions still needed, item 9): update neither in this change; update `htmd` as its own change after the corpus run and `--verify-bodies` exist.

**What to run and report (the M4e-2b gate, in order):**

1. `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`: clean; the number of tests passing (it was 272 at `v0.1.30`; expect more).
2. `verify-split.ps1` against the pre-change baseline: the default, `--verify`, and PST outputs byte-identical (no diagnostic code changed).
3. Export the corpus to a short `--out` and report the `export_*` lines. Expected: `export_readback_mismatches=0`; `export_body_loss_html_conversion_failed=0`; `export_body_loss_rtf_decompression_failed=0`; `export_body_source_native_html=0`; `export_body_source_rtf_html` equal to the count of exported messages with encapsulated HTML (27 of the 29 top-level files, plus any in the subdirectories); `export_body_files_kept_html` equal to that count; `export_body_files_kept_rtf` equal to the number of messages with an RTF; `export_body_files_kept_txt` equal to the number with a non-empty plain body. Record the new `export_tree_sha256` as the baseline (the `v0.1.25.1` value, `72d85534...c2e5`, no longer applies).
4. A second export into a different directory: the same `export_tree_sha256`; a repeat into the same directory writes nothing.
5. Reconciliation, counts only: every `metadata.json` has a `body` object; each kept file's size and SHA-256 equal its `originals` entry; the kept-file counts equal the report's.
6. Owner review of two or three exported messages (suggested: a newsletter-template message, to confirm the document title and the invisible padding are gone from `message.md` and present in `body.html`, and a smaller message).

**Results (run 2026-10-14 on Windows, corpus of 34 `.msg` messages: 29 top-level and 5 in subdirectories).**

1. **Build and tests: pass.** `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test` (293 passed, 0 failed; 272 at `v0.1.30`; includes `fixture_corpus_verify_is_clean`, which passed), `cargo build --release`, and `cargo build --release --features bakeoff` are clean. A second `cargo update --verbose` after the fix locked 0 packages.
2. **Diagnostic outputs unchanged: pass.** `verify-split.ps1`: the default output (850 bytes, 33 lines) and the `--verify` output (2705 bytes, 82 lines) are IDENTICAL to the baseline. `--verify` over the 29 top-level files: parity on every comparable field, `structural_gate_violations=0`, `rtf_decompressed_bytes_mismatch=1` with delta -1 (the known `msg_parser` dictionary divergence). The `verify-split.ps1` PST check printed `EMPTY (invalid check)` with 140 bytes on stderr; the cause has not been seen (no PST code changed in this release), so it is open.
3. **PST dry run at a short `--out` (an open item since v0.1.22): recorded.** At `C:\o.31` (root 18 units): 154 entries, 10 folders, 60 messages, 84 attachment files, longest path 253 of 259 units, `plan_gate_violations=0`, `plan_budget_exceeded=0`. At `C:\o.31.run2` (root 23 units) the totals are identical and the longest relative path falls from 235 to 230 units because names are shortened further. The PST counts are the same as at `v0.1.22`.
4. **Export of the `.msg` corpus: pass.** Counts reported by the first run (the second run into a different directory, and the repeat run into the first, printed the same body counts):

| Key | Value |
|---|---|
| `plan_entries_total` / `plan_messages` / `plan_folders` | 74 / 34 / 3 |
| `plan_gate_violations` / `plan_budget_exceeded` / `plan_max_relative_path_units` | 0 / 0 / 181 |
| `export_files_written` (first run) | 171 (4 `folder.json`, 68 `message.md` and `metadata.json`, 99 kept body files) |
| `export_readback_mismatches` | 0 |
| `export_bodies_plain_present` / `_empty` / `_absent` | 34 / 0 / 0 |
| `export_body_source_native_html` / `_rtf_html` / `_plain_text` / `_none` | 0 / 31 / 3 / 0 |
| `export_body_files_kept_html` / `_rtf` / `_txt` | 31 / 34 / 34 |
| `export_body_loss_tables_flattened` | 237 |
| `export_body_loss_rtf_not_converted` | 3 |
| `export_body_loss_undecodable_bytes_replaced` | 1 |
| `export_body_loss_invisible_padding_removed` | 1 |
| `export_body_loss_html_conversion_failed` / `_rtf_decompression_failed` | 0 / 0 |
| `export_body_cid_references_total` | 26 |
| `export_tree_sha256` | `dafb32909fa95df2be2c15b46add0bed03d1de9e2c8a784635d6ec52d34893c8` |

   The new baseline tree hash is the one above (the `v0.1.25.1` value `72d85534...c2e5` no longer applies). Reading the counts: 31 of the 34 messages carry encapsulated HTML (27 of the 29 top-level files, so 4 of the 5 in subdirectories) and use the HTML recovered from the RTF; the other 3 have an RTF with no encapsulated HTML, fall back to the plain text, and are recorded as `rtf_not_converted`, which is the same 3. No message has native HTML, none failed conversion, and none failed RTF decompression, as expected. The 1 undecodable byte is the known single Windows-1255 byte.
5. **Determinism and re-run: pass.** The export into `C:\o.31` and the one into `C:\o.31.b` (a different directory, root 12 and 14 units) have the same `export_tree_sha256`. Repeating the export into `C:\o.31` wrote nothing (`export_target_state=owned`, `export_preflight_identical=171`, `export_files_written=0`, `export_files_unchanged=171`, `export_consent=not_needed`).
6. **Reconciliation: pass (counts only).** 34 `metadata.json` files; every one has a `body` object (0 without); 31 `body.html`, 34 `body.rtf`, and 34 `body.txt` files, equal to the `export_body_files_kept_*` counts; of 99 kept files (31 + 34 + 34), the size and SHA-256 of every file equal its `originals` entry (0 mismatches, 0 missing).

**Not done, or raised by the run (carried forward):**

- **Owner review of exported messages (gate item 6) has not been reported.** It is the check that the document title and the invisible padding are gone from `message.md` and present in `body.html`, and that the Markdown reads well.
- **Padding: one run was removed in the whole corpus.** The body ADR evidence expected padding in at least two messages of the same newsletter template. Possible reasons are that `htmd` already drops or rewrites some of the characters, or that only one exported message carries a run of 8 or more; neither has been checked. A counts-only check (padding characters remaining in `message.md`, and in `body.html`) is in the release notes of this change; the originals are kept, so nothing is lost either way.
- **`tables_flattened` is 237 rows over the 31 HTML messages.** It is recorded loss, not a failure, and is consistent with layout-table newsletters. The ADR question remains open: whether the count should be of rows or of tables, and how large a count should become a status concern at M4g.
- **The `verify-split.ps1` PST check is EMPTY** (cause unseen).
- **Not covered by this gate:** the content-preservation check over the corpus (`--verify-bodies`, M4e-2c).

**Premises this change could not check** (the author had no Rust toolchain): that `compressed-rtf` accepts an MS-OXRTFCP uncompressed (`MELA`) container (two export tests begin with a check that fails with a clear message if it does not); the exact Markdown `htmd` produces for the small HTML in the export tests (assertions use `contains`); and `rustfmt` output (run `cargo fmt`).

**Open items carried forward:** `--verify-bodies` (M4e-2c); the native-HTML path on real data (the corpus has none); a string-typed `PidTagBodyHtml` is not read; `rtf_decompression_failed` was 0 on the corpus; the streaming export (M4h-0) for multi-gigabyte inputs; the `htmd` update after the evidence exists; the items listed under "Not done, or raised by the run".

## M4e-2c: `--verify-bodies` (v0.1.32, 2026-10-15)

Built clean, 312 tests pass (293 plus 19 new in `src/verify_bodies.rs`). `cargo fmt --check` and `clippy -D warnings` output and the corpus export tree hash were not reported for this tag.

Command: `tsp --verify-bodies --recursive <corpus>` (34 files, 0 subdirectories skipped):

```text
open_errors=0
messages_read=34
body_selected_native_html=0
body_selected_rtf_html=31
body_selected_plain_text=3
body_selected_none=0
html_bodies_checked=31
html_conversions_failed=0
words_html_total=26145
words_markdown_total=26385
words_matched_in_order=26145
words_missing_from_markdown=0
words_extra_in_markdown=0
markdown_syntax_words_excused=240
missing_runs=0
extra_runs=0
unresynced_words=0
html_unresolved_entities_total=0
messages_identical=31
messages_with_difference=0
body_check_gate_violations=0
```

Reading: every HTML word of the 31 checked bodies appears in the Markdown in the same order, and every Markdown word is either matched or one of 240 syntax words (26,145 + 240 = 26,385). The totals are not comparable with the M4e-0 bake-off's 26,952 words over 27 bodies (different tokenization: the bake-off split at every tag and counted title, head, and padding text; this check joins inline tags and removes them), and the two were not reconciled.

Limits: the check starts from the HTML after the production preprocessing, so text removed by the preprocessing is not covered; emphasis and padding characters are stripped on both sides by design; the 240 excused words were not listed; one producer; the comparison is greedy (zero is exact, a non-zero count would be approximate). Differences from the wording of ADR decision 6 are listed in the plan (v4.21, "What changed from v4.20", item 5).

`verify-split.ps1 -Pst tsp-tester.pst` (baseline v0.1.19.1 against the new build): default 850 bytes / 33 lines, `--verify` 2705 / 82, PST diagnostic 1092 / 44, all IDENTICAL with empty stderr; `structural_gate_violations=0`, `rtf_decompressed_bytes_mismatch=1`, `embedded_message_class_readable_total=1`. The EMPTY PST check recorded at v0.1.31 did not recur.

## M4h-0: the streamed export (v0.1.33, 2026-10-17)

Quality gate: `cargo fmt --check` and `clippy -D warnings` clean; 321 tests pass, 1 ignored (the generator of the large corpus); release builds with and without the `bakeoff` feature clean. `Cargo.toml` was 0.1.32 for these runs (bumped to 0.1.33 in the tagged commit; see the addendum at the end of this section). `--verify-bodies` unchanged (26,145 matched, 0 missing, 0 extra); `verify-split.ps1`: default, `--verify`, and PST outputs IDENTICAL.

Corpus export (34 messages, short `--out`): 171 files written, `export_readback_mismatches=0`, `export_tree_sha256=1daa76fc2bb7ff8e4077e8b54888e44362ef137c815d241ca11e81faf277d53f`; the same hash for an export into a second directory and for a repeat run (171 identical, 0 written); no `.tsp-tmp` left. Worktrees of exactly `v0.1.31` and `v0.1.32` (fresh `git worktree add`; `v0.1.32` is commit `083630e`) print the same hash. An earlier attempt used a folder named `teaspoon_v0.1.32` that was not a git worktree (no `.git`, no `stage.rs`); it printed the same hash too, but is not counted as evidence because its commit is unknown.

The `dafb32909fa95df2be2c15b46add0bed03d1de9e2c8a784635d6ec52d34893c8` recorded above for `v0.1.31` (2026-10-14) was not reproduced: both old tags now print `1daa76fc...`. `Cargo.toml` says 0.1.32 at both tags. The cause is not identified (candidates: the tool version recorded in the root `folder.json`, the input folder name, or the fixture files); `1daa76fc...` is the baseline for `Cargo.toml` 0.1.32 and the current fixtures (see the addendum at the end of this section for the tag).

Consent paths by hand on real output (an edited `message.md` and two files of the owner's own added to the archive; counts and exit codes only):

| Case | exit code | consent | result | files written | `.tsp-tmp` after | message.md original | added files |
|---|---|---|---|---|---|---|---|
| non-interactive, no `--overwrite` | 2 | `non_interactive_declined` | `refused_needs_consent` | 0 | absent | no (edit kept) | kept |
| interactive, `n` | 2 | `prompted_declined` | `refused_declined` | 0 | absent | no (edit kept) | kept |
| interactive, `y` | 0 | `prompted_accepted` | `completed` | 2 | absent | yes | kept |
| `--overwrite` | 0 | `overwrite_flag` | `completed` | 2 | absent | yes | kept |
| directory `tsp` did not create, `--overwrite` | 2 | not applicable | `refused_target_not_owned` | 0 | absent | not applicable | its file untouched |

In the first four cases the preflight reported 1 file to replace and 2 unrelated entries.

Memory (synthetic corpus: 300 messages, each with a 25 MB HTML body and a plain-text body, about 45 MB per message, 15.7 GB, generated in 107.64 s; `measure-peak.ps1`, which polls the process):

| Build | Messages | Peak working set | Peak paged memory | Elapsed | Files written | Read-back mismatches | `export_tree_sha256` |
|---|---|---|---|---|---|---|---|
| old (`v0.1.32`) | 20 | 1,668 MB | 2,089 MB | 41.1 s | 81 | 0 | `12477df68c45ee8994257db9bf219d477eda6d5c36f5fa0acd35710d6c12ca36` |
| new (streamed) | 20 | 521 MB | 535 MB | 37.9 s | 81 | 0 | `12477df68c45ee8994257db9bf219d477eda6d5c36f5fa0acd35710d6c12ca36` |
| new | 50 | 522 MB | 541 MB | 92.2 s | 201 | 0 | `c84acd8f71d651ac2ae86e13d6cf288d90edabebe555b2cca76baa8a38252103` |
| new | 300 | 523 MB | 546 MB | 888.5 s | 1,201 | 0 | `26f7218e0991dcdc1530ff59d507f24d2ba901ea410d6b95afc47a794beb034e` |

Reading: the streamed writer's peak is flat (15 times more messages, about 0.4% more memory) and the old and new writers produce the same hash at 20 messages. The old writer's growth works out to about 58 MB per message; the old build was not run above 20 messages, so any figure for 300 would be an extrapolation (on the order of 18 GB). The 520 MB that remains is the cost of converting one 25 MB message.

Limits: time per message rose from about 1.9 s (20 and 50 messages) to about 3.0 s (300) with flat memory (cause not measured; disk and antivirus load are the likely reason); only 1,201 files were staged in the flat staging directory and no manifest at millions of files was tried; the messages are synthetic and uniform; a whole message is still held while it is rendered.

Addendum, the tagged `v0.1.33` (2026-10-17): `Cargo.toml` was bumped to 0.1.33 in the tagged commit. Two exports of the 34-message corpus from the tagged build are identical: `export_tree_sha256=4ab06cc0de4dc2ec55a583d1ae5bc04926b0941ad0b18ac5b9c664ab860ede56`. The difference from `1daa76fc...` is expected, because the root `folder.json` records the tool version; it was not confirmed by comparing the two trees. The baseline for `Cargo.toml` 0.1.33 is `4ab06cc0...`.

## M4f-1: by-value attachments, copied to staging in chunks (v0.1.34, 2026-10-18)

What was built: the export writes each top-level message's by-value attachments to `attachments/<planned name>`. `Stager::add_stream` (`src/stage.rs`) copies a source stream to the staging directory in 256 KiB chunks, hashing as it writes, so memory does not depend on the attachment's size; a read error or a length other than the container declares removes the partial file, adds nothing to the manifest, and uses no staged number. The model carries `AttachmentInfo` descriptors (method, content ID, declared data length), never bytes; `open_message` (`src/source_msg.rs`) returns the content together with `MsgAttachments`, a handle that opens one attachment's data stream at a time. Within a message the attachments are staged first, then `metadata.json` (which needs each size and SHA-256), then `message.md` and the kept body files. `metadata.json` gains an `attachments` array (one record per attachment, in storage order: name and naming adjustments, method, content ID, status `extracted`, `not_extracted`, or `failed`, a reason, and for an extracted one the file name, size, and SHA-256); the root `folder.json` counts gain `attachments_extracted`; the report gains `export_attachments_extracted`, `export_attachment_bytes_extracted`, and `export_attachments_failed`. Reasons recorded: `embedded_message` (until M4f-2), `ole_object`, `by_reference`, `method_none`, `method_unrecognized`, `method_unreadable`, `embedded_message_unreadable` (not extracted); `data_stream_missing`, `data_read_failed`, `data_length_mismatch` (failed). A refinement of the plan's recommendation: the zero-byte check in the diagnostics held every by-value stream whole just to test for emptiness; it now reads the stream through in chunks (`drain_stream_len`), which gives the same answers, including for an unreadable stream, where the directory entry's length alone would not.

### Build and tests

The owner reports that everything built and **332 tests pass**, 0 failed, 1 ignored (`generate_a_large_synthetic_corpus`, which generates the large corpus by hand): 321 at `v0.1.33` plus 11 new (4 for the stager's chunked copy, 2 in `source_msg.rs`, 2 in `archive.rs`, 3 in `export.rs`). `cargo fmt --check`, `clippy -D warnings`, CI, `verify-split.ps1`, and an export of the real corpus were **not reported** for this tag. `Cargo.toml` was still 0.1.33 when these runs were made; it is bumped to 0.1.34 in the tagged commit.

What the new tests cover (synthetic `.msg` files built at test time, no personal data): the stager's chunked copy gives the same file, size, hash, and tree hash as a whole-file add for a payload that crosses chunk boundaries; short reads, an interrupted read, an empty source, a source that fails part-way, and a wrong declared length (a failing source leaves no staged file and uses no number); a stream's length from its directory entry and by draining it (a stream, an empty stream, a storage, a missing path); attachment descriptors and data streams read in storage order, with out-of-range and dataless attachments returning nothing; the archive record for extracted attachments (no status reason, size and SHA-256 recorded) and the method labels; and, through a real export, three by-value attachments of more than two chunks, a few bytes, and zero bytes written with the recorded size and SHA-256, duplicate and missing names each landing under their own planned name (and a second export writing nothing), and a message mixing OLE, by-reference, a by-value attachment with no data stream, and one that extracts. The existing test of an attachment with no data stream now records it as `failed` with `data_stream_missing`.

### Memory gate (2026-10-18)

The ignored generator with `TSP_BIG_ATTACH_MB` = 1, 50, and 200, three messages each (the body size was not reported), exported with `measure-peak.ps1`:

| Attachment per message | Peak working set | Peak paged memory | Elapsed | Files written | Read-back mismatches | `export_tree_sha256` |
|---|---|---|---|---|---|---|
| 1 MB | 28 MB | 25 MB | 0.4 s | 16 | 0 | `15ef05b872181010b41364b299056f4da122e14f7e38e47bd2c901c5c9ea88a3` |
| 50 MB | 28 MB | 25 MB | 1.1 s | 16 | 0 | `a05e901eedfa6301e97099418f394ee7d8009b50a211030cf943fdee0bd83436` |
| 200 MB | 28 MB | 25 MB | 2.8 s | 16 | 0 | `b61b1d8f75e3920e428c12cf45f1667e2e8faf50f6279c903c33db9e970678af` |

Each run: exit code 0, `plan_messages=3`, `export_result=completed`, `export_files_unchanged=0`.

Reading:
- **Memory does not grow with the attachment.** The peak is the same at 28 MB and 25 MB across a 200-fold range of attachment size (3 MB, 150 MB, and 600 MB of attachment data in all). The comparison that would show the alternative, an export that holds the attachment whole, was not run; the plan's estimate (an attachment's size times 1.5 to 2 for a whole-stream read with doubling growth) is an estimate.
- **The file count reconciles:** 16 is the root `folder.json` plus, for each of the 3 messages, `message.md`, `metadata.json`, `body.html`, `body.txt`, and the attachment.
- **The three tree hashes differ, as expected:** the attachment content differs.
- **The 28 MB is not comparable with M4h-0's 520 MB.** That figure was the cost of converting one 25 MB body; the body size of this corpus was not reported.
- **Elapsed time grows with the attachment size** (0.4, 1.1, and 2.8 s for 3, 150, and 600 MB of attachments); no phase was timed.

### Manual check (2026-10-18)

The SHA-256 recorded in `metadata.json` for the 200 MB attachment equals `Get-FileHash` of the exported file. That ties the chunked copy's hash to an independent computation on one large file.

### What this shows, and what it does not

Shows: the chunked copy writes a large attachment byte for byte (one file, one hash comparison), and the writer's peak memory does not depend on the attachment's size at 1, 50, and 200 MB.

Does not show:
- No export of the real corpus with attachments has been run: there is no count of corpus attachments extracted or failed, no tree hash for `v0.1.34` (a new baseline: the metadata, the attachment files, and the tool version all change it), and no check that the 34 planned attachment files and 3 embedded messages of the corpus reconcile with the archive.
- `verify-split.ps1` has not been run. The diagnostics' answers should be unchanged (the zero-byte check was rewritten), and the script would confirm it.
- The M4f gate's byte-level differential (the SHA-256 of each extracted by-value attachment against `msg_parser`'s payload hash) is not built. It is M4f-2, together with the adversarial fixtures that remain (reserved names, 255-character names, case-only differences, control characters).
- The largest attachment streamed was 200 MB, with 3 messages; an attachment of gigabyte size and thousands of attachments in one archive (the flat staging directory and the manifest) are untried. A repeat export still copies every attachment into staging before finding it identical, which matters more now that attachments dominate the archive's bytes.
- The length check against the container's declared length has been exercised only by a stand-in reader; with `cfb` a stream reads to its declared length or fails, so it should never fire.

### Status

**M4f-1 is built and its synthetic gates are met; M4f is not complete.** Open: the real-corpus export with attachments and its tree hash; `verify-split.ps1`; `cargo fmt --check`, `clippy`, and CI for the tag; M4f-2 (embedded messages as nested folders at the depth cap, `cid:` rewriting in `message.md`, the `msg_parser` payload comparison, the remaining adversarial fixtures); the owner review of exported messages carried over from M4e-2.

## M4f-2c: `--verify-attachments`, the byte-level differential (release v0.1.35, 2026-10-20)

What was built: `tsp --verify-attachments [--recursive] <msg input>` (new `src/verify_attachments.rs`; `cli.rs` and `main.rs`; the export and `Cargo.toml` are unchanged by it). For each top-level by-value attachment it hashes, in chunks, the stream the export would write (through `MsgAttachments::open_data`, the export's own reader) and compares the SHA-256 and the length with `msg_parser`'s `payload_bytes` for the attachment at the same position in storage order; counts only. A comparison with the order ignored is printed beside it (`attachment_payload_multiset_*`). It is a separate flag so that the `--verify` output, and with it the `verify-split.ps1` baseline, does not change. `msg_parser` reports an empty payload both for a zero-byte attachment and for a missing data stream, so a missing stream is compared as empty: `missing_agreed` when `msg_parser`'s payload is empty too, `missing_custom_only` when it is not. Gate: `attachment_payload_gate_violations`, the sum of open errors on either side, attachment lists of different length, hash mismatches, a missing stream where `msg_parser` found bytes, failed reads, and positions where only one side says by value; it must be 0. Premise resolved: `msg_parser` 0.3.x has `Attachment::payload_bytes` (the raw bytes) beside the hex string `payload` (docs.rs); the version in `Cargo.lock` was not checked, and the module built, so the field exists in it.

### Build and regression

The owner reports that everything built and all tests passed (the count was not reported; the module has about 20 tests). `verify-split.ps1 -Pst tsp-tester.pst` (baseline v0.1.19.1 against the new build): default 850 bytes, 33 lines; `--verify` 2705, 82; PST diagnostic 1092, 44; all IDENTICAL with empty stderr; `files_scanned=29`, `rtf_decompressed_bytes_mismatch=1`, `embedded_message_class_readable_total=1`, `structural_gate_violations=0`.

### Corpus run

`tsp.exe <fixtures>\msgs --verify-attachments --recursive` (release build, 34 files):

```text
attachment_payload_open_errors_msg_parser=0
attachment_payload_open_errors_custom=0
attachment_payload_messages=34
attachment_payload_attachments_custom=35
attachment_payload_attachments_msg_parser=35
attachment_payload_count_mismatch_messages=0
attachment_payload_sha256_match=30
attachment_payload_sha256_mismatch=0
attachment_payload_missing_agreed=0
attachment_payload_missing_custom_only=0
attachment_payload_custom_failed=0
attachment_payload_method_disagreement=0
attachment_payload_bytes_matched=6282892
attachment_payload_largest_matched=2605476
attachment_payload_multiset_match=34
attachment_payload_multiset_mismatch=0
attachment_payload_gate_violations=0
```

What this shows:
- **The export's reader returns the bytes `msg_parser` returns.** All 30 by-value attachments of the 34 top-level messages match on SHA-256 and length (6,282,892 bytes, the largest 2,605,476), with no mismatch, no missing or failed stream, and no disagreement on the method; the order-free comparison agrees on all 34 messages, so the positional pairing is sound on this corpus.
- **The other 5 of the 35 attachments are not by value**, and both sides agree on that (`method_disagreement=0`). Their methods are not printed by this mode.
- **The corpus's zero-byte attachment** is either among the 30 matches as a zero-length read or is not by value; `missing_agreed=0` shows it was not a missing stream. The output cannot tell which.

What it does not show: only top-level messages are compared (`msg_parser` does not open embedded messages); one corpus and one oracle; the comparison is of what the reader returns, so the files written are covered by the export's own read-back against its manifest and by the `Get-FileHash` check recorded for M4f-1; names, content IDs, and the status records are not compared.

## M4f-2a: embedded messages as nested message folders (release v0.1.35, 2026-10-20)

What was built: an attachment that is an embedded message is written as a message directory at the planner's path, `<message>/attachments/<name>/`, with `message.md`, `metadata.json`, the kept body files, and its own `attachments/` (which may hold further embedded messages), by the same function as a top-level message, one level in memory at a time. The planner's depth cap holds (three levels in full); a message at the next level gets a directory and a `metadata.json` only (kind `embedded_message`, its subject and name record, its direct attachment count, status `partial`, reason `embedded_depth_capped`), and its parent's record says `not_extracted` with that reason. An embedded message's `metadata.json` has the message schema with kind `embedded_message` and `source_file` the outer `.msg`; the parent's record for a written one has method `embedded_message`, status `extracted`, and `file` the directory name, with no size or hash. An embedded-method attachment with no readable message storage stays a file attachment recorded `embedded_message_unreadable`. New or changed code: `src/export/nested.rs`, `src/source_msg.rs`, `src/oxmsg_extract.rs`, `src/oxmsg_envelope.rs`, `src/export.rs` (the list is in the plan, "What changed from v4.23", item 1). `Cargo.toml` was 0.1.34 for every measurement below.

### Build and tests

The first build stopped with `file not found for module nested` (the new file had not been copied in); the next, with clippy's `explicit_auto_deref` on one line of `export.rs` (`entry: *entry`, where `entry` suffices), fixed in one word. The owner then reports that everything built and all tests passed; the count was not reported. `cargo fmt --check` and CI were not reported. The module's synthetic tests (built at test time, no personal data) cover: one level (an embedded message with a by-value attachment larger than two chunks, a plain body, and a recipient, with the outer message's recipients unaffected, the exact `message.md`, the parent's record, the root counts, and a repeat export that changes nothing); two embedded messages with the same subject getting their own directories; the depth cap (levels 1 to 3 written in full, level 4 a `metadata.json` only with its fields, level 5 not written, and the parent's record and root counts); an embedded-method attachment with no message storage; and the reader directly (a by-value attachment is not a message, an out-of-range index, the embedded delivery time read through the 24-byte header, the nested attachment's data, and the outer handle still reading afterwards).

### Corpus export (34 messages, output to a short `--out`; then the same command again)

| Key | First run | Repeat run |
|---|---|---|
| `plan_entries_total` / `plan_messages` / `plan_folders` | 74 / 34 / 3 | same |
| `plan_attachment_files` / `plan_embedded_messages` | 34 / 3 | same |
| `plan_budget_exceeded` / `plan_gate_violations` / `plan_max_relative_path_units` | 0 / 0 / 181 | same |
| `export_target_state` | absent | owned |
| `export_preflight_to_create` / `_identical` | 217 / 0 | 0 / 217 |
| `export_files_written` / `export_files_unchanged` | 217 / 0 | 0 / 217 |
| `export_message_directories` / `export_folder_files` | 34 / 4 | same |
| `export_attachments_extracted` / `_not_extracted` / `_failed` | 32 / 2 / 0 | same |
| `export_attachment_bytes_extracted` | 6282892 | same |
| `export_embedded_messages_extracted` / `_not_extracted` | 3 / 0 | same |
| `export_embedded_body_loss_total` | 1 | same |
| `export_body_source_rtf_html` / `_plain_text` | 31 / 3 | same |
| `export_body_files_kept_html` / `_rtf` / `_txt` | 31 / 34 / 34 | same |
| `export_body_loss_tables_flattened` / `_rtf_not_converted` / `_undecodable_bytes_replaced` / `_invisible_padding_removed` | 237 / 3 / 1 / 1 | same |
| `export_body_cid_references_total` | 26 | same |
| `export_readback_mismatches` | 0 | 0 |
| `export_tree_sha256` | `845b21aeaec075099c7064d5f4da1372ed7084e452774f2b0214d86c742831e4` | identical |

What this shows:
- **Every planned embedded message was written:** 3 planned, 3 extracted, 0 not extracted (the invariant planned = extracted + not extracted holds); the planned attachment files reconcile (34 = 32 extracted + 2 not extracted).
- **The top-level counters did not move:** the body source, kept-file, loss, and `cid:` counts equal their values at `v0.1.33` (31 HTML from the RTF, 3 plain text; 237, 3, 1, 1; 26), and `export_message_directories` is still 34, as designed.
- **The archive is deterministic with the new directories:** the repeat run found 217 identical files and wrote none; 0 read-back mismatches.
- **The file count rose from 171 to 217:** 46 more files, of which 32 are extracted attachments; the other 14 are consistent with the `message.md`, `metadata.json`, and kept body files of the 3 embedded messages, but the split was not itemized.
- **The extracted-attachment bytes (6,282,892) equal the total `--verify-attachments` matched for the top-level attachments.** The export extracted 32 files where that run compared 30, so the 2 further files are consistent with by-value attachments inside embedded messages that are empty; this was not itemized.
- **The tree hash is the baseline for `Cargo.toml` 0.1.34 plus this change.** The root `folder.json` records the tool version, so at the tag (0.1.35) the hash differs; the corpus export tree hash at the tag is `e27f0d87bf1619a31d091916f4dd2a17bcb778c9c14d780e09bac2a1246e38cd`.

What it does not show: the depth cap and the unreadable-storage case have run only on synthetic input (all 3 embedded messages of the corpus are written in full); no nested directory has been reviewed by eye; the attachments inside embedded messages have no byte-level oracle; a regression check against `v0.1.34` on a corpus subset without embedded messages (the tree hash should be unchanged for it, with the version unchanged) and a re-run of `--verify-attachments` with this build were part of the gate, and their output was not supplied; the memory behavior of nested messages is by design (one level held at a time), not measured.

### Status

**M4f-2c and M4f-2a are built, and their corpus gates are met as far as the output shows; M4f is not complete.** Open: `cid:` rewriting and inline marking (M4f-2b); the remaining adversarial fixtures (reserved names, 255-character names, case-only differences, control characters); the owner review of exported messages, including a nested one; the tree hash at the tag; `cargo fmt --check` and CI for the tag; a counts-only reconciliation of the attachments inside embedded messages.

## M4f-2b: `cid:` rewriting and the `inline` marker (release v0.1.36, 2026-10-21)

What was built: a `cid:` link in the converted Markdown of `message.md` is rewritten to a relative link to the extracted attachment, `attachments/<name>` with the name percent-encoded, when exactly one extracted attachment of the same message has that content ID; every other `cid:` link stays as written and is counted under one reason (no attachment has the ID; the attachments that have it were not extracted; more than one extracted attachment has it). Content IDs are compared without white space and one pair of angle brackets, with `%XX` escapes decoded and ASCII letters lower-cased, on both sides. Every attachment record gains `inline`, true when a `cid:` link in the body names its content ID, whether or not the link could be rewritten. `body.cid_references` keeps `total` and `distinct` and gains `rewritten` and `unresolved_no_attachment`, `unresolved_not_extracted`, and `unresolved_ambiguous`. Only `message.md` changes; `body.html`, `body.rtf`, and `body.txt` are kept as received. The same function runs for embedded messages, against their own attachments. New or changed code: `src/body.rs`, `src/archive.rs`, `src/export/nested.rs`, `src/export.rs`, and `tests/golden/hello/metadata.json` (the list is in the plan, "What changed from v4.24", item 1). The change was applied to the `v0.1.35` sources by a patch script that checks every edit and writes nothing unless all match; it is commit `4dc3161`, with `Cargo.toml` bumped to 0.1.36 in that commit. The counts below were measured with `Cargo.toml` at 0.1.35, before the bump.

### Build and tests

The owner reports that everything built and **365 tests pass**. No build failure was reported for this drop. `cargo fmt --check`, `clippy -D warnings`, and CI were **not reported**, nor were `verify-split.ps1`, `--verify-bodies`, and `--verify-attachments` with this build (none of the three should change: the diagnostics were not touched, and `--verify-bodies` starts from the converted Markdown before any link is rewritten). The new tests (synthetic, no personal data) cover: the scanner (angle brackets, case of `cid:`, a title after the destination, an empty ID, and that locating and counting agree); the content-ID comparison (brackets, case, `%XX` escapes, an invalid escape, a trailing `%`, bytes that are not UTF-8 after decoding, empty); the percent-encoding of attachment names (a space, parentheses, a non-ASCII letter, the unreserved characters); the replacement of ranges; the linking rule against two attachments with one ID, a failed attachment, an unknown ID, a plain attachment, a body with no references, no body, a repeated reference in three spellings, and an empty content ID; that the linked Markdown replaces the converted body in `message.md` and the rewrite counts reach the `body` object; and, through a real export, a message with HTML and three attachments (one with a space in its name and a content ID, one plain, one failed with a content ID), checking the rewritten link, the link left as written, the unchanged `body.html`, the counts, the `inline` flags, and an identical repeat export. The `hello` metadata golden file was edited by hand for the four new fields.

### Corpus export (34 messages, short `--out`; then the same command again)

| Key | First run | Repeat run |
|---|---|---|
| `plan_entries_total` / `plan_messages` / `plan_folders` | 74 / 34 / 3 | same |
| `plan_attachment_files` / `plan_embedded_messages` | 34 / 3 | same |
| `plan_budget_exceeded` / `plan_gate_violations` / `plan_max_relative_path_units` | 0 / 0 / 181 | same |
| `export_target_state` | absent | owned |
| `export_preflight_to_create` / `_identical` | 217 / 0 | 0 / 217 |
| `export_files_written` / `export_files_unchanged` | 217 / 0 | 0 / 217 |
| `export_attachments_extracted` / `_not_extracted` / `_failed` | 32 / 2 / 0 | same |
| `export_attachment_bytes_extracted` | 6282892 | same |
| `export_embedded_messages_extracted` / `_not_extracted` | 3 / 0 | same |
| `export_body_source_rtf_html` / `_plain_text` | 31 / 3 | same |
| `export_body_loss_tables_flattened` / `_rtf_not_converted` / `_undecodable_bytes_replaced` / `_invisible_padding_removed` | 237 / 3 / 1 / 1 | same |
| `export_embedded_body_loss_total` | 1 | same |
| `export_body_cid_references_total` | 26 | same |
| `export_cid_rewritten` | 26 | same |
| `export_cid_unresolved_no_attachment` / `_not_extracted` / `_ambiguous` | 0 / 0 / 0 | same |
| `export_attachments_inline` | 26 | same |
| `export_embedded_cid_rewritten` / `_unresolved` / `export_embedded_attachments_inline` | 0 / 0 / 0 | same |
| `export_readback_mismatches` | 0 | 0 |
| `export_tree_sha256` | `89184411b1f380fe1d12070dee5363d40730e241b975a14cb918446f3ddd97fe` | identical |

### The link check (`verify-cid-links.ps1`, counts only, over the exported tree)

```text
cid_check_message_md_files=37
cid_check_metadata_missing=0
cid_check_metadata_unreadable=0
cid_check_links_to_attachments=26
cid_check_links_resolving=26
cid_check_links_missing_file=0
cid_check_links_target_not_recorded_extracted=0
cid_check_cid_links_remaining=0
cid_check_metadata_rewritten_total=26
cid_check_links_equal_metadata_rewritten=yes
cid_check_attachments_inline=26
cid_check_inline_without_content_id=0
cid_check_gate_violations=0
```

The script walks every `message.md` under the archive at any depth (so it includes the 3 embedded messages: 34 and 3 make 37), finds the links to `attachments/`, decodes the file name, and checks that the file exists beside that `message.md` and that the `metadata.json` beside it lists that file as an extracted attachment. It prints counts only and no names. It is kept outside the crate.

What this shows:
- **Every `cid:` reference on the corpus resolved.** 26 references, 26 rewritten, 0 unresolved for any of the three reasons, so `export_body_cid_references_total` equals the rewritten plus the unresolved. The ID in each link matched an attachment's content ID after the comparison rule, and each such attachment had been extracted (a failed or unextracted one would have shown under `unresolved_not_extracted`).
- **No attachment is named by two links:** 26 attachments are inline for 26 rewritten links.
- **The links point at files the archive holds.** All 26 rewritten links resolve to a file on disk and to an extracted attachment recorded by the same message, no `cid:` link is left in any `message.md`, and the number of such links equals the sum of `rewritten` in the metadata, so the Markdown and the records agree.
- **Nothing else moved.** The body, attachment, and embedded-message counters equal their values at `v0.1.35`; the file count is still 217; a repeat export wrote nothing; read-back mismatches are 0. The kept body files are unchanged, which the read-back (every file against its manifest hash) and the unchanged file counts support; a test shows `body.html` is not rewritten.
- **The tree hash changed, as expected,** because every attachment record has a new field and the body object has four. It was measured before the version bump. The tree hash at the tag, with `Cargo.toml` at 0.1.36, is not recorded here.

What it does not show:
- **Embedded messages:** none of the 3 has a `cid:` link or an inline attachment, so the code path for them has run on the corpus only as far as writing records with the new fields; its linking behavior is covered by the same function and by no test of its own.
- **Real-data variety:** all 26 IDs matched on the first rule tried. A percent-escaped, non-ASCII, very long, or shared content ID, a link whose attachment failed, and the reference-style or autolink forms of `cid:` have not been seen on real data; the first four are covered by synthetic tests, the last is not recognized by design.
- **Right file, not only an existing one:** the check shows a link points at a recorded extracted attachment, not that it is the one the sender meant; the match is by content ID, and the corpus gives no second oracle.
- **Display:** no rewritten `message.md` has been opened in a Markdown viewer to see the image appear, and no exported message has been reviewed by eye for this change.
- **References that the preprocessing removed** from the Markdown (inside an element it drops) are not counted, so they are neither rewritten nor unresolved.
- **Quality gate:** `cargo fmt --check`, `clippy`, CI, `verify-split.ps1`, `--verify-bodies`, and `--verify-attachments` with this build, as above.

### Status

**M4f-2b is built and its corpus gate is met as far as the output shows; M4f is not complete.** Open: the remaining adversarial fixtures (reserved names, 255-character names, case-only differences, control characters, and for this change a percent-escaped, non-ASCII, or shared content ID); the owner review of exported messages, including one with a rewritten image and a nested one; a `cid:` link inside an embedded message on real data; a counts-only reconciliation of the attachments inside embedded messages; the quality-gate output for the tag.

## Review patches, steps 1 and 2 (v0.1.37, 2026-10-29)

A review of the whole code base through the GitHub connection led to two patches, both committed.

**Step 1 (counting and bounds, hygiene).**
- The PST diagnostic walk (`pst.rs`) had no depth limit and now stops at `MAX_FOLDER_DEPTH` (128), the limit `source_pst.rs` already had; both count the folders they do not open (`folder_open_errors` in the diagnostic, `source_open_errors` in a dry run).
- The `--recursive` scan stops at `MAX_DIRECTORY_DEPTH` (64) and counts the directories it does not enter in `subdirectories_skipped`.
- A directory export counts unreadable directory entries (`export_source_open_errors`) and directories below the cap (`export_source_directories_beyond_depth_cap`; the dry run prints `source_directories_beyond_depth_cap`), and warns on standard error when either is above zero. Before, only a dry run showed that a `.msg` file could not be opened, and the export left it out without a trace.
- The blanket `#![allow(dead_code)]` was removed from `naming.rs` and `plan.rs`; `.gitignore` gained `tsp-out/` and `.tsp-tmp/`; `Cargo.toml` declares `rust-version`; CI builds with `--locked`; `CONTRIBUTING.md`, `LICENSE-MIT`, and `LICENSE-APACHE` were added.

**Step 2 (one definition per fact).**
- New `src/layout.rs`: the archive's fixed names. `plan.rs` derives its path-budget tails from their lengths instead of hand-counted numbers.
- The path budget (259) is defined once (`plan::MAX_PATH_UNITS`); the attach-method numbers are the `shared.rs` constants; `is_msg_file` is defined once.
- The `adjustments` labels in the archive come from `NameFlag::label`, not from the variants' debug names; a test ties `archive::CONVERTER_VERSION` to the `htmd` pin in `Cargo.toml`.
- Stale comments and `docs/ARCHITECTURE.md` were corrected.

**Results reported by the owner.** Everything builds and 372 tests pass. The archive format is unchanged: no file name or content differs, so the corpus export differs only through the tool version recorded in the root `folder.json`.

**Not reported or not yet run.** The corpus export tree hash with this build (`93fa4e7928079d32f810825b9ab919f38531114e09bd0f569514c33f3a09103b` (with `Cargo.toml` at 0.1.37; no archive file changed in content, but the root `folder.json` records the tool version, so the hash differs from the v0.1.36 hash `9e459ddc...`)); `verify-split.ps1` default, `--verify`, and PST outputs; CI on Linux and Windows for the tag; the depth limits on real data (no corpus input reaches them, and the PST limit needs a very deep or cyclic folder hierarchy to test).

**Found by the review and not changed here.**
- `tsp <dir> --recursive --verify-*` fails when every `.msg` file is in a subdirectory, because the input is classified by a non-recursive scan first.
- The scans of the diagnostic modes in `cli.rs` still drop unreadable directory entries silently.
- Hostile-input bounds: the length guard before `compressed_rtf::decompress_rtf` exists in three places with no panic containment and no output limit; stream reads have no size limit; the HTML conversion is isolated against a panic but not against stack exhaustion, and has no time limit.
- The exported `message.md` heading (the subject) is not escaped, remote image links are kept, and extracted attachments carry no Mark-of-the-Web.
- The planner holds every planned entry in memory (about messages times depth), which will matter for multi-gigabyte PST files (M4i).
- `PT_STRING8` text outside four code pages is not decoded (the `encoding_rs` decision is open), and `is_invisible` omits U+200E, U+200F, U+061C, and U+2060 to U+2064 although its comment says bidi controls.
- Duplicated hash and hex helpers (`stage`, `archive`, `export`) and a duplicated RTF length guard (`oxmsg_extract`, `shared`, `verify_deencap`).

## Hardening: bounds on untrusted input (v0.1.38, 2026-10-30)

A patch that acts on the review's findings about hostile or corrupt input, committed after the review patches.

**Changes.**
- `shared::decompress_rtf_bounded` is the one caller of `compressed_rtf::decompress_rtf`: it refuses input shorter than the 16-byte header and a header that declares more than `MAX_DECOMPRESSED_RTF_BYTES` (256 MiB) of output, and contains a panic inside the crate, reporting each as a decompression failure. `oxmsg_extract.rs` and `shared.rs` use it; `verify_deencap.rs` lost its private copy of the RTF reader and uses `oxmsg_extract::read_decompressed_rtf`.
- `shared::run_contained` is the one place that silences the panic hook around code that may panic; `body.rs` uses it instead of its own hook swap.
- HTML nested deeper than `MAX_HTML_NESTING` (1,000) is refused before `htmd` runs and recorded as `html_conversion_failed`. The scan (`body::nests_deeper_than`) follows the parser's rules: void elements never nest, `<div/>` opens a div, a new `<p>`, `<li>`, `<dt>`, `<dd>`, cell, row, or `<option>` ends the open one, an end tag closes the nearest open element of that name, a stray end tag is ignored. A test converts a document nested exactly at the limit, to show the stack holds it.
- `stage.rs` retries a rename that Windows refuses for a moment (access denied, sharing violation, lock violation) up to five times, 50 to 200 ms apart; other errors and other systems are not retried.
- `--recursive` decides the classification of a directory (`classify_input_with`), so a directory whose `.msg` files are all in subdirectories works with `--verify-*`.
- `src/robustness_tests.rs`: 14 property and boundary tests (no panic on arbitrary or header-shaped RTF, properties-stream, and string bytes; HTML preprocessing only removes; padding collapse never grows the text; `cid:` extents lie on character boundaries inside the text; the nesting scan is monotonic in its limit; attachment links hold only unreserved characters, percent escapes, and the slash).

**Results reported by the owner.** Everything builds and 393 tests pass (372 before: +14 robustness, +3 body, +3 stage, +1 cli). The corpus export tree hash is unchanged, `verify-split.ps1` default, `--verify`, and PST outputs are identical, and CI passed.

**Not reported or not yet run.** `measure-peak.ps1` on the 45 MB synthetic corpus after the nesting scan (one more transient copy of each HTML body is expected, not growth with the message count); the limits on real data (no corpus message is nested past 1,000 levels or declares a very large RTF).

**Still open from the review.**
- Hostile-input: no time limit on the HTML conversion (a pathological slow input remains possible; Rust cannot kill a thread); no fuzz targets (they need the crate split into a library and a binary); a crafted compound file can make stream reads slow (cross-linked sectors; the `cfb` crate's handling is not verified); no lock on `.tsp-tmp` for two runs into one `--out`.
- Output: the exported `message.md` heading (the subject) is not escaped, remote image links are kept, and extracted attachments carry no Mark-of-the-Web. Each changes the archive, so each needs a decision.
- The diagnostic scans in `cli.rs` still drop unreadable directory entries silently (counting them needs a report key).
- M4i groundwork: `PT_STRING8` text outside four code pages is not decoded (the `encoding_rs` decision), the planner holds every planned entry in memory, two PST traversals count differently, and the export is tied to the MSG source types.
- Duplicated hash and hex helpers (`stage`, `archive`, `export`); `is_invisible` omits U+200E, U+200F, U+061C, and U+2060 to U+2064 although its comment says bidi controls.

## M4i groundwork: the PST password check (v0.1.39, 2026-10-31 to 2026-11-01)

The check is described in `ADRs/pst-password-protection.md` (accepted) and `docs/ARCHITECTURE.md`. This section records what was run and what it showed. Everything below is a count, a size, or a status; no password, no hash of a password, and no name or subject appears.

### Before the check existed (a v0.1.38 build, 2026-10-31)

The owner's PST of about 6 GB, protected with a password the owner knows (6,476,809,216 bytes), was run with no password supplied. The diagnostic and `--dry-run` both exited 0 with empty standard error, in 7.3 s and 2.5 s.

| Report | Figures |
|---|---|
| Diagnostic | 36 folders (the root included), 6,473 messages (all `IPM.Note`), 7,016 attachments (all by value; none embedded, OLE, or by reference), 536,160 property values, 6,468 HTML bodies (6,277 native, 191 recovered from the RTF), 1,458 plain-text bodies, 193 RTF bodies, `rtf_decompression_errors=0`, every error counter 0 |
| Dry run | 35 folders, 6,473 messages, 7,016 attachment files, 13,524 entries, 0 gate violations, longest path 253 (root 16, relative 237), 791 collision groups (largest 33), 21 associated items skipped |

The file was therefore read completely, with every counter clean, without its password. The specification says an implementation must enforce the check; that is what this change adds.

Read volume, from a counter of the process's read bytes polled every 20 ms (a lower bound, with noise of some megabytes): the dry run read 328,617,508 bytes and the diagnostic 285,816,740, under 5% of the file. Both modes open every message with `open_message(..., None)`, which, as far as the crate's signature shows, loads all of a message's properties, bodies included; neither opens an attachment payload.

### The file used from here on

That PST was then repaired with Outlook's Inbox Repair tool (no log and no backup were kept), and the repaired copy is the golden fixture: 6,504,743,936 bytes, SHA-256 `30FC776B7DFB731765AA6E2D4DF0B4B1A074D4AC34DD2F838E26AFFD2CA217AA`. Same commands:

| Report | Figures |
|---|---|
| Diagnostic | 36 folders, 6,508 messages, 7,016 attachments, 537,875 property values, 6,503 HTML bodies (6,312 native, 191 via RTF), every error counter 0; two runs gave byte-identical output |
| Dry run | 35 folders, 6,508 messages, 7,016 attachment files, 13,559 entries, 0 gate violations |

Both reports equal the first run's except for 35 more messages and the figures that depend on the output root's length (root 14 units instead of 16: 33 names truncated instead of 35, longest relative path 239 instead of 237, longest component 193 instead of 191). The 35 extra messages share one shape (a native HTML body, one To recipient, no attachment, 49 property values each; property values grew by exactly 35 x 49 = 1,715), and no folder was added. The owner knows of at least one message that arrived after the first copy, so they look like new mail and not repair artifacts, but this was not confirmed. Read volume: 329,143,668 bytes for the dry run (5.1% of the file) and 307,568,116 for the diagnostic (4.7%).

### The scheme

A read-only probe printed the store property 0x67FF (a 32-bit integer) of the golden fixture. A local script outside the repository, which prompts for the password without echo, computed 16 candidates (four text encodings times four seed and final-XOR combinations) and compared them with it. Exactly one matched: a reflected CRC-32 (polynomial 0xEDB88320) with initial value 0 and no final XOR, over the password's ANSI bytes with no terminator. The standard CRC-32 (initial value and final XOR 0xFFFFFFFF) did not match. An independent PowerShell implementation of the same scheme gave the same value. The property survived the Inbox Repair run. Neither the password nor its hash is recorded here.

### Quality gate and acceptance runs (2026-11-01)

The gate passed with 396 tests (393 at v0.1.38 plus 3: the CRC vectors, the decision table, and the report keys), and CI passed for the push (1 min 55 s).

| Run | Exit | Standard output | Standard error |
|---|---|---|---|
| Protected PST, no `TSP_PST_PASSWORD`, diagnostic and dry run | 1 | 0 bytes | "the PST is password protected; set TSP_PST_PASSWORD to its password" |
| Protected PST, wrong password, diagnostic and dry run | 1 | 0 bytes | "the password in TSP_PST_PASSWORD does not match this PST" |
| Protected PST, right password, diagnostic | 0 | 1,149 bytes | empty |
| Protected PST, right password, dry run | 0 | 1,298 bytes | empty |
| `tsp-tester.pst` (unprotected), diagnostic | 0 | 1,110 bytes | empty |
| `tsp-tester.pst`, dry run | 0 | 1,273 bytes | empty |
| `tsp-tester.pst`, a wrong password set, diagnostic | 0 | 1,110 bytes, identical (SHA-256) to the run without it | empty |

- With the right password the outputs are the earlier ones plus the 22-byte line `pst_password=verified` (1,149 = 1,127 + 22 and 1,298 = 1,276 + 22); with that line removed they are identical to the earlier outputs line for line.
- For `tsp-tester.pst`, with the new line removed, both outputs are identical to those of a build of tag v0.1.38.
- A search of the wrong-password runs' outputs for the password found nothing.
- `verify-split.ps1` (baseline tag v0.1.19.1): default IDENTICAL (850 bytes, 33 lines), `--verify` IDENTICAL (2705, 82; 29 files, `rtf_decompressed_bytes_mismatch=1`, `embedded_message_class_readable_total=1`, 0 structural gate violations), PST IDENTICAL once the line `pst_password=` is ignored (1,110 bytes and 45 lines, 1 line ignored; the script now ignores it).
- Corpus export tree hash at the tag (`Cargo.toml` at 0.1.39): `6023f1d1435ffc1bb9a9fc15fe280d207b3ca9eca7439b5b2742458b46773f71`.

### A manual look at the folder tree (2026-10-31)

Outlook's Folder Size dialog for the data file (the original, loaded in Outlook; the first copy was made from it) listed 35 subfolders below the root, the same as the plan's 35. Its per-folder sizes add up exactly to the root's total of 6,172,640 KB, which is 97.6% of the file's 6,476,809,216 bytes if the dialog's KB is 1,024 bytes (95.3% if 1,000). Message and attachment counts from Outlook were not obtained: Outlook's call that adds a data file (`AddStoreEx`) failed on copies of the file ("The Outlook data file (.pst) failed to load for this session", after 11 ms, before any password prompt could be answered), and the cause was not determined; opening the original by hand worked.

### What this shows, and what it does not

It shows that the check works on one real protected PST in both modes: the right password is accepted, a missing or wrong one is refused with no output, nothing derived from the password was found in any output, and an unprotected PST changes by exactly one line. It does not show: a second protected PST or producer; a password with a non-ASCII character (refused); each block-encoding method (the method of the tested file was not reported); a PST marked `bCryptMethod` 0x10 (`outlook-pst` cannot open it); Outlook's item and attachment counts; or an export from a PST (not implemented).

### A difference from the plan

The plan (v4.26, decisions still needed, item 10) recommended exit code 2 for a refusal, the status of a consent refusal. `v0.1.39` used exit code 1, the status of any other error; the table above records those runs. The owner ruled for 2 on 2026-11-02 and it is built in `v0.1.40` (next section).

## PST password refusal: exit code 2 (v0.1.40, 2026-11-02)

The owner ruled for exit code 2 on 2026-11-02, the recommendation of the plan (v4.26, decisions still needed, item 10), and the change is built and was run on the real files the same day.

What was built: a refused protected PST (the password missing, wrong, or containing a non-ASCII character) exits with status 2, the status of any refusal, where `v0.1.39` exited 1 (the table above). Every other failure still exits 1: a PST that does not open, a store property of an unexpected type, and a `TSP_PST_PASSWORD` that is not valid Unicode. `pst_password.rs` returns a typed error, `PasswordRefusal`, with the message text unchanged, and `main.rs` maps it to the status. Standard output (empty on a refusal), standard error, the report keys, and the archive do not change.

### Quality gate and acceptance runs (2026-11-02)

Run by the owner on the uncommitted `v0.1.40` working tree, release build, Windows. `cargo fmt --check` clean; `cargo clippy --all-targets --all-features -- -D warnings` clean; 403 tests pass (396 plus 7 new: 4 in `pst_password.rs`, 3 in `main.rs`). `Cargo.toml` at 0.1.40. Exit codes were read right after each run, with standard output and standard error captured to files.

| Run | Mode | Exit | Standard output | Standard error (first line) |
|---|---|---|---|---|
| protected PST, no password | diagnostic | 2 | 0 bytes | `Error: the PST is password protected; set TSP_PST_PASSWORD to its password` |
| protected PST, no password | `--dry-run` | 2 | 0 bytes | the same |
| protected PST, a wrong password (a made-up string) | diagnostic | 2 | 0 bytes | `Error: the password in TSP_PST_PASSWORD does not match this PST` |
| protected PST, a wrong password | `--dry-run` | 2 | 0 bytes | the same |
| protected PST, a password with a non-ASCII character | diagnostic | 2 | 0 bytes | `Error: the password in TSP_PST_PASSWORD contains non-ASCII characters; verifying those is not supported yet` |
| protected PST, a password with a non-ASCII character | `--dry-run` | 2 | 0 bytes | the same |
| protected PST, the right password | diagnostic | 0 | 1,149 bytes | (none) |
| protected PST, the right password | `--dry-run` | 0 | 1,298 bytes | (none) |
| `tsp-tester.pst` (unprotected) | diagnostic | 0 | 1,110 bytes | (none) |
| `tsp-tester.pst` | `--dry-run` | 0 | 1,273 bytes | (none) |
| `tsp-tester.pst`, a wrong password set | diagnostic | 0 | 1,110 bytes | (none) |
| a path that does not exist | diagnostic | 1 | 0 bytes | `Error: failed to open PST`, then the cause (the system cannot find the file specified, os error 2) |

A first attempt with a mistyped path to the protected PST (the file did not exist) gave the same result as the last row for both the diagnostic and `--dry-run`: exit 1, nothing on standard output, 102 bytes on standard error.

`verify-split.ps1` against the baseline: default IDENTICAL (850 bytes, 33 lines), `--verify` IDENTICAL (2,705 bytes, 82 lines, `structural_gate_violations=0`), PST IDENTICAL once the `pst_password=` line is ignored (1,110 bytes, 45 lines, 1 ignored line); standard error 0 bytes in all three.

Corpus export (34 messages), run twice into the same directory: 217 files written, then 217 unchanged and none written; 0 read-back mismatches; 32 attachment files extracted (6,282,892 bytes), 3 embedded messages, 26 `cid:` links rewritten, 0 unresolved, and the other counters as recorded for `v0.1.36`. `export_tree_sha256=6ea3c22c8ae49ae9dd9c34dacd7443121c7252cf8db3662b58bfeccd7bc3de35` in both runs, the baseline for `Cargo.toml` 0.1.40 (it differs from `6023f1d1...` because the root `folder.json` records the tool version); measured on the working tree before the commit.

**What this shows.** A password refusal reaches `main` as a typed error from both entry points and exits 2 with nothing on standard output; the three refusal cases carry the earlier message text behind the same `Error: ` prefix; a plain error exits 1 and prints its chain in the same format as before; the right password and the unprotected PST give the same sizes as at `v0.1.39`; and nothing an export writes changed apart from the tool version.

**What it does not show.** Equality of the whole standard error with `v0.1.39` (the first line was compared); a second protected PST or producer; a non-ASCII password that verifies (not supported by design); `measure-peak.ps1` (the writer is untouched); and whether `measure-peak.ps1` reads the exit code (not checked).

## M4i step 0: the PST attachment-reach spike (2026-11-05 and 2026-11-06)

**What was run.** A temporary, read-only, counts-only mode, `--spike-attachments` (`src/spike_pst_attachments.rs`, reading through `src/pst_attachments.rs`), with an optional `--spike-hash-file` (ordinals, method, kind, size, SHA-256; no names; refused for a PST over 256 MiB). Route: `UnicodeStore::read`, `UnicodeMessage::read(store, entry ID, None)`, `UnicodeAttachment::read(message, node, None)`, then `data()`. Each attachment is hashed in memory and dropped; nothing is written.

**`tsp-tester.pst` (the owner's runs, working tree, 2026-11-05 and the revised labels on 2026-11-06).**

- 84 attachment rows; 78 read as by-value binary (25,293,058 bytes, largest 4,283,012, smallest non-empty 174); 6 read errors.
- The 6 errors: 1 by-value attachment with `InvalidMessageObjectData(Null)` (folder 8, message 3, attachment 0, walk-order ordinals) and 3 embedded-message and 2 OLE rows, all `AttachmentMethodNotFound` (folders 8 and 10).
- 0 disagreements between the table row and the object on method, and 0 on size. `PidTagAttachSize` differs from the data length for all 78, so it is not a check.
- Outlook's Save As (2026-11-04), compared with the payloads read: the PNG (7 identical copies, folders 2 to 7 and 9; 432,466 bytes, SHA-256 `1F12354A76EC59A9C758E1B98E1F93AF4064446912C94F3DE952E6E0FEA40137`) and the JPG (4,283,012 bytes, SHA-256 `EB29AB07A105A4E6CDA32A4A5DBDDFCC5A3FF275AA8B05DE7CAD07E7A0718894`) match on size and SHA-256. The PNG was saved as the "smallest non-empty attachment", but the smallest non-empty by-value payload is 174 bytes, so it is not the smallest. An embedded message saved by Outlook as `.msg` (14,848 bytes, SHA-256 `5DBB7E21A679B469980986C51929CFC7F5F3CC4AC0F146224283A087AD1FA5B1`) has no counterpart: the export does not extract embedded messages from a PST.

**`crkb.pst` (6.5 GB, protected; counts only, under `measure-peak.ps1`, 2026-11-06).** Exit 0, 116.0 s, peak working set 91 MB, peak paged 87 MB; 36 folders, 6,508 messages, 7,016 attachment rows, all read as by-value binary, 0 errors, 0 zero-length, 5,991,077,209 payload bytes (largest 22,361,660, smallest non-empty 174), 0 row-versus-object mismatches, `pst_password=verified`.

**What it shows and does not.** By-value bytes are reachable and equal Outlook's for two tester attachments, at bounded memory on the large file. Embedded-message and OLE attachments are unreadable through the crate, and so are attachments inside embedded messages. Not shown: ANSI PSTs (no fixture), other producers, and by-reference attachments (none exist in either file). Decision of 2026-11-06 (accepted recommendation A): a PST attachment the crate cannot read is recorded as not extracted.

## M4i drop A: the PST export on `tsp-tester.pst` (2026-11-06 to 2026-11-09, release v0.1.41)

**Gate at delivery (2026-11-06, the owner's run).** Everything built and 425 tests passed; `verify-split.ps1` default, `--verify`, and the PST diagnostic IDENTICAL; the tester dry run at `C:\o.tester` reproduced the baseline (154 entries, 10 folders, 60 messages, 84 attachment files, root 22 units, longest path 253, 0 gate violations) with `source_string8_values=0` and `source_non_mail_items=0`.

**First export: a deadlock (2026-11-06 to 2026-11-09).** The tester export hung for about 90 minutes and was killed after 10 files had appeared. Cause, confirmed in the source on 2026-11-09: `PstSource::open_message` runs `read_message` inside `run_contained`, `read_message` decompresses RTF through `decompress_rtf_bounded`, which calls `run_contained` again, and `run_contained` held a plain mutex, so the nested call waited for a lock its own thread held. Fix (written outside this project, with Grok): a thread-local depth counter, so only the outermost call on a thread takes the mutex and replaces the panic hook (`src/shared.rs`), and three nesting tests (`src/robustness_tests.rs`: nested calls succeed, an inner panic is contained and does not poison the outer call, nested `decompress_rtf_bounded` under an outer `run_contained`). Test count 425 to 428. The drop A tests had no PST message with an RTF body; the run did.

**Second export: two files missing at read-back (2026-11-09).** With the deadlock fixed, `C:\o.tester` finished: 269 files planned and written, but `export_readback_mismatches=2`, `export_tree_sha256=45ecc8f7cda079c3f4f15ce443208bdd3e4871da6d9cc175beb8db38f93e163c`, and a second export into the same directory created the 2 missing files. They were `Screen~1 (02).jpg` and `202301~1 (02).jpg`, each next to a bare `~1` sibling. The same fixture exported to `C:\o.tester2` printed `5f1a671dc49b53eead80c91c5839401814040bcdedeaa963b5d86851493339f1`. Fix: `~` is replaced by `_` in every name (see the naming ADR amendment of 2026-11-09); test count 428 to 429. The mechanism offered at the time (Windows 8.3 short-name aliasing: the rename of the bare name resolves to the short name `SCREEN~1.JPG` that Windows gave the (02) file) fits the observations (which file was lost and the effect of the fix; the order in which the two were renamed into place was not checked) but was not tested with `dir /x` or `fsutil`.

**Final runs at v0.1.41 (the owner's output, `2026-11-09_tests A+B+C_OUTPUT.txt`).**

- **Test A, `.msg` corpus to `C:\o.41.pre1` (root 17 units).** 217 files written, 34 messages in 4 folder files, 34 message directories; attachments extracted 32 (6,282,892 bytes), not extracted 2, failed 0; embedded messages extracted 3, not extracted 0; `cid:` references 26, rewritten 26, unresolved 0, attachments inline 26; bodies plain 34 (sources: HTML from RTF 31, plain text 3); formatting loss: tables flattened 237, RTF not converted 3, undecodable bytes 1, invisible padding 1; 0 read-back mismatches; plan: 74 entries, longest relative path 181, 0 gate violations; `export_tree_sha256=b2902cb87c4628fa49fdf6f9fcf9b9999dfb5c0b6f67dbc3e6d2eaba986a9df6`.
- **Test B, tester `--dry-run` to `C:\o.tester-testB` (root 28 units).** `pst_password=none`; 154 entries, 10 folders, 60 messages, 84 attachment files; names sanitized 34, truncated 2, fallback 3; collision groups 2 (largest 16); longest path 253 of 259, longest relative path 225; 0 gate violations; `source_internet_message_id_duplicate=20`; `source_embedded_attachments_not_opened=3`; folder identity: node ID and entry ID available for all 11 folders.
- **Test C, tester export.** `C:\o.tester` after `Remove-Item` (root 22 units): 269 written, 0 unchanged; attachments extracted 78 (25,293,058 bytes), not extracted 6, failed 1 (`export_pst_attachment_read_error reason=data_stream_missing error=InvalidMessageObjectData(Null) count=1`); `cid:` references 47, rewritten 47, unresolved 0; bodies: native HTML 57, plain text 1, none 2 (files kept: HTML 57, RTF 2, text 1); loss: tables flattened 741, RTF not converted 2, invisible padding 2; `PT_STRING8` values 0; 0 read-back mismatches; `export_tree_sha256=53ab025c52dd5a9383ae0f08fe4494e1eee8baba73c7e0cd214beca3a4f386e5`. The repeat into `C:\o.tester`: target state `owned`, 269 identical, 0 written, the same hash. A run into `C:\o.tester2` (root 23 units, longest relative path 230 against 231): target state `owned`, 269 identical, 0 written, hash `3dc5eb45e6fee9aa52c11a86d8a429f194e31a9eee002da063d7483bf39e9995`. The script deletes only `C:\o.tester`, so `C:\o.tester2` already held an earlier export of the same plan and this third run is not a fresh export: it shows the preflight and idempotence for that directory, and, with the arithmetic, why the hash differs (names near the budget depend on the root length), but not cross-directory determinism. That test should delete both directories first and use a root of equal length (`C:\p.tester`).

**Follow-up checks the owner ran afterwards (counts only, 2026-11-09).**

- Longest full path on disk under `C:\o.tester`: 253 units (`FullName.Length`), equal to the plan's longest path. A figure of 261 units during the diagnosis is not reproduced (the string behind it had been retyped by hand; rebuilt from the folder names it is 253).
- Files containing `tilde_replaced`: 0 under `C:\o.41.pre1` and 2 under `C:\o.tester`. So the `.msg` corpus export does not use the rule, and its tree hash differs from v0.1.40's (`6ea3c22c8ae49ae9dd9c34dacd7443121c7252cf8db3662b58bfeccd7bc3de35`) by the version string as far as these counts show (not demonstrated by a build of the v0.1.40 sources at version 0.1.41).
- `reason` entries across the metadata files of both exports: `data_stream_missing` 1, `embedded_message_unreadable` 3, `ole_object` 4, `rtf_not_converted` 6, `invisible_padding_removed` 3, `tables_flattened` 40 (messages, not rows), `undecodable_bytes_replaced` 1. These agree with the reported counters: the tester's 6 not extracted are 3 embedded, 2 OLE, and the 1 failed attachment; the corpus's 2 not extracted are OLE objects (`ole_object` 4 = 2 + 2; inferred from the counts). `rtf_not_converted` is 6 against 3 (corpus) + 2 (tester); the sixth is probably an embedded message's body, not checked.
- The totals reconcile: tester 78 extracted + 6 not extracted = 84 attachment rows (the failed one is counted among the 6); corpus 32 + 2 = 34 attachment files.

**Review of the independent changes (Claude, against the repository at the commit `7aba5b0`, with Grok's chat and ChatGPT's assessment as leads and not as evidence).**

- Deadlock: confirmed from `pst_export.rs`, `shared.rs`, and `body.rs`. Correct for same-thread nesting. A depth counter is per thread, so containment does not extend across threads; today's only spawn (`body::convert_html_isolated`) calls only `htmd::convert`. The nesting tests would hang, not fail, on a regression, and a deadlocked thread holds the panic-hook mutex, so they now run under a watchdog that ends the test process. End-to-end evidence: the tester's 2 RTF bodies were decompressed through the nested path (`rtf_decompression_failed=0`) and the export completed.
- Tilde rule: confirmed in `naming.rs` and `plan.rs`; the effect (2 mismatches to 0 on one fixture and build apart from this change) is measured and the mechanism is inferred. Side effect found: the planner sanitizes before the special-name test, so the `~$` case of rule N6 no longer matches (`~$x` exports as `_$x`).
- Not verified: the 8.3 mechanism; the rule on other volumes; the large PST.

**What the tester export shows and does not.** Shown: a complete, read-back-clean, idempotent export of a 60-message PST at one root, with by-value attachments streamed and the unreadable ones recorded; the longest path on disk equals the plan's; the two defects fixed by effect. Not shown: `crkb.pst` (6,508 messages, 7,016 attachments, peak memory; many names like `image~1.png` expected); the PST envelope (drop B); non-ASCII `String8` text (none in the tester); cross-directory determinism at equal root lengths (a fresh run is still to be made); whether the null by-value attachment is empty in Outlook; any independent reader of the exported tree. (Update 2026-11-11: the `crkb.pst` export and the cross-directory determinism check at equal root lengths have since been run; see the next two sections.)

## M4i drop A on `crkb.pst` (2026-11-11, code of release v0.1.41)

**What was run.** The owner's run on the tagged commit `15773f3` (0 dirty files, `Cargo.toml` 0.1.41, release build, Windows) against the golden `crkb.pst` (6,504,743,936 bytes, protected; the password in `TSP_PST_PASSWORD`), into `C:\o.crkb` and `C:\p.crkb` (both 14 units). A PowerShell helper polled the process every 0.5 s for peak working set and peak paged memory (a spike shorter than that could be missed); standard output went to files. Everything below is a count, a size, or a status: no password, name, or subject appears.

| Run | Exit | Elapsed | Peak working set / paged | Written / unchanged | `export_tree_sha256` |
|---|---|---|---|---|---|
| `--dry-run` (`--out C:\o.crkb`) | 0 | 6.3 s | 36 MB / 32 MB | not applicable | not applicable |
| export 1, fresh `C:\o.crkb` | 0 | 337.5 s | 106 MB / 102 MB | 28,222 / 0 | `a34f1d6cb2e7703df16fa6f929fbb09e39f48ae6a85004763afa06e517c4ac93` |
| export 2, repeat into `C:\o.crkb` | 0 | 919.2 s | 107 MB / 103 MB | 0 / 28,222 | identical |
| export 3, fresh `C:\p.crkb` (equal-length root) | 0 | 225.2 s | 107 MB / 103 MB | 28,222 / 0 | identical |

**The refreshed dry-run census (0.1.41).** 13,559 entries, 35 folders, 6,508 messages, 7,016 attachment files, 0 embedded messages; names sanitized 6,523, truncated 33, fallback 16; 791 collision groups (largest 33); 0 gate violations; longest path 253 of 259, longest relative path 239, longest component 193, depth 8, at most 1,606 entries in one directory. Source side: 0 open errors; subject markers stripped 6,508; attachments without a name 16; Internet message ID missing 3 and duplicated 696; associated items skipped 21; attachment tables with a long-name column 464; folder identity (node ID, entry ID, unavailable) 36 / 36 / 0; `source_string8_values=0`. The planned counts equal the export's, and the baseline's 13,559 entries and 791 collision groups were unchanged by the `~` rule.

**The export's counts** (the same in all three exports except the target state, the preflight, and written/unchanged; `export_target_state` was `absent`, `owned`, `absent`):

| Key | Value |
|---|---|
| `export_attachments_extracted` / `_not_extracted` / `_failed` | 7,016 / 0 / 0 (5,991,077,209 bytes, equal to the spike's total) |
| `export_embedded_messages_extracted` / `_not_extracted` | 0 / 0 |
| `export_body_source_native_html` / `_rtf_html` / `_plain_text` / `_none` | 6,312 / 191 / 5 / 0 |
| `export_bodies_plain_present` / `_empty` / `_absent` | 1,458 / 0 / 5,050 |
| `export_body_files_kept_html` / `_rtf` / `_txt` | 6,503 / 193 / 1,458 |
| `export_body_loss_tables_flattened` | 36,318 |
| `export_body_loss_rtf_not_converted` | 2 |
| `export_body_loss_undecodable_bytes_replaced` | 562 |
| `export_body_loss_invisible_padding_removed` | 157 |
| `export_body_loss_html_conversion_failed` / `_rtf_decompression_failed` | 0 / 0 |
| `export_body_cid_references_total` / `export_cid_rewritten` / unresolved (three reasons) | 2,973 / 2,973 / 0 / 0 / 0 |
| `export_attachments_inline` | 2,630 |
| `export_pst_string8_values` / `_non_ascii` / `_replaced_bytes` / `_unsupported` | 0 / 0 / 0 / 0 |
| `export_pst_html_not_binary` / `_rtf_not_binary` | 0 / 0 |
| `export_readback_mismatches` | 0 |

**Reconciliation.** 28,222 files = 36 folder files + 2 x 6,508 message files + 7,016 attachments + 8,154 body files (6,503 + 193 + 1,458). The 13,559 planned entries = 35 folders + 6,508 messages + 7,016 attachment files. Body sources 6,312 + 191 + 5 = 6,508, and the 193 kept RTF files equal 191 + the 2 `rtf_not_converted`. On disk, after the fresh export: 28,222 files (equal to the files written), longest full path 253 units (equal to the plan's longest path; the limit is 259), 0 names containing `~`, 0 `.tsp-tmp` entries; the same method at `C:\o.tester` gave 269 files and 253. The password was searched for in the logs and in every `folder.json` and `metadata.json`: 0 hits.

**Determinism.** The tree hash is the same for the first export, the repeat, and the sibling root of equal length, across 791 collision groups (the tester has 2). That is the cross-directory determinism check that the tester run could not make.

### Follow-up checks (counts only, 2026-11-11)

- **The `~` rule on this PST.** 663 of the 6,508 `metadata.json` files contain `tilde_replaced` (a count of files, not occurrences), so the rule applied to about a tenth of the messages. There are 0 names containing `~` on disk and 0 read-back mismatches in three exports. The code before the rule was not run on this PST, so this does not show the failure it prevents, and the 8.3 short-name mechanism remains an inference.
- **`verify-cid-links.ps1 -Root C:\o.crkb`.** 6,508 `message.md` files; 0 `metadata.json` missing or unreadable; 2,973 links to `attachments/`, all resolving to a file that exists and is recorded as extracted (0 missing, 0 not recorded as extracted); 0 `cid:` links remaining; the metadata's rewritten total, 2,973, equals the links; 2,630 inline attachments, 0 inline without a content ID; 0 gate violations. It shows each link points at an existing recorded attachment, not that it is the attachment the sender meant.
- **The 29 messages with `undecodable_bytes_replaced`.** The key's 562 counts replaced bytes, not messages: only 29 messages carry the reason (0.45% of 6,508). All 29 have a `body.rtf`. Across their 29 RTF files the control words were `\ansicpg1256` 26 and `\ansicpg1252` 3 (one declaration per file, so 26 files declare Windows-1256 and 3 declare 1252), `\fcharset178` 66, `\fcharset2` 34, `\fcharset0` 6, `\fcharset177` 2, and `\fcharset238` 1. The only decoders are for 1252, 28591, 20127, and 65001, so the de-encapsulation replaces and counts the non-ASCII bytes of any other code page, which is the documented limit (README, "Known limitations"). That fits 26 of the 29; it was not confirmed by decoding with 1256 (no such decoder exists yet), and the 3 files that declare 1252 are not explained. The one `message.md` examined shows a single `U+FFFD` where an apostrophe belongs, consistent with an apostrophe byte under Windows-1256. The original is kept: `body.rtf` is the received RTF. By `archive.rs`, the `body.html` of a message with no native HTML is the HTML recovered from the RTF, written as UTF-8 with the note `recovered_from_rtf_charset_declaration_stale`, so a `charset=` declaration inside it is stale by design: the declarations seen in the first 8 KB of the 29 files were `utf-8` in 26 and absent in 3.
- **`U+FFFD` censuses.** Over the 6,508 `message.md` files: 0 are not valid UTF-8, 29 contain `U+FFFD` (the same 29), and 0 contain it without the loss flag. Over the 6,503 `body.html` files: 88 are not valid UTF-8, 29 contain `U+FFFD` (the same 29, 562 in all, equal to the export's count), and 0 contain it without the flag. So no message shows `U+FFFD` without a recorded loss. By `archive.rs`, a native `body.html` is the stored bytes (note `as_stored`) and a recovered one is UTF-8 text, so the 29 are HTML recovered from the RTF and the 88 non-UTF-8 files are native bodies stored in another code page (the 88 files themselves were not examined). `internet_codepage` is already recorded in the `body` object for native HTML; nothing records the code pages of an RTF-derived body.
- **The repeat export took 919.2 s, against 337.5 s and 225.2 s for the fresh exports,** although it wrote nothing and found all 28,222 files identical in the preflight. The README documents that a repeat export stages every unchanged file before finding it identical (the skip-if-unchanged shortcut, option E, is not built), which is the likely reason; the time was not decomposed and the bytes the repeat wrote were not measured. Fresh exports also differ by 1.5 times between runs.

### What the run shows, and what it does not

Shows: a complete, read-back-clean, idempotent, deterministic export of a 6.5 GB, 6,508-message PST with 28,222 files and a flat peak memory of 107 MB (the spike read the same file at 91 MB); the first real-data run of native HTML (6,312 bodies), of HTML recovered from RTF (191), and of `cid:` rewriting at scale (2,973 links); the tilde rule applied to 663 messages with no read-back loss; the password flow end to end.

Does not show:
- An independent count of the messages or attachments: the census and the export share the crate, and the Outlook count failed (`AddStoreEx`).
- Non-ASCII `PT_STRING8` text (0 values), embedded messages or OLE objects (none in this file: all 7,016 attachments are by value), an ANSI PST, the envelope (drop B), or another producer.
- Any by-eye review of the exported messages (one `message.md` was opened, for the `U+FFFD` check).
- The 8.3 mechanism, what a repeat export spends its time on, and why 3 of the 29 RTF files declare 1252.

## v0.1.42: hardening after the `crkb.pst` run (2026-11-12)

Four commits on `v0.1.41`, then the version bump. No archive file changes content on a good PST: the tree hashes differ only through the tool version in the root `folder.json`.

1. **`decode_native_html` counts the bytes an implemented code page leaves undefined** (`src/body.rs`). `String8Decoded::Decoded { text, replaced }` carries the count, and the function returned 0, so native HTML decoded under Windows-1252 (five undefined bytes) or US-ASCII (every non-ASCII byte) could carry `U+FFFD` into `message.md` with no `undecodable_bytes_replaced` record. The count is now passed through; one test (Windows-1252, US-ASCII, ISO-8859-1). On `crkb.pst` the defect was latent: no message has `U+FFFD` without a recorded loss (above).
2. **Every call into `outlook-pst` that can panic on a corrupt PST is contained** (review finding of 2026-11-09, closed). New `shared::contained(f, what)`, the form of `run_contained` for a single call whose caller can only fail as a whole: a panic becomes an error naming the step, with fixed text and never the input path or any content. It wraps the open (`UnicodePstFile::open` and the ANSI probe), the store read, the password check, opening the IPM subtree, and the root walk, in `pst.rs`, `source_pst.rs`, `pst_attachments.rs`, and `pst_export.rs`. Inside the planner and the diagnostic walk, each message and each subfolder is read under `run_contained`, and a panic is counted as an open error (`open_errors`; `message_open_errors` and `folder_open_errors` in the diagnostic) and the walk continues. The per-message and per-attachment reads of the export were already contained. Two tests (`contained_*`). `spike_pst_attachments.rs` was left as it is (temporary).
3. **`outlook-pst` is pinned `=1.2.0`** (decision 11), as `CONTRIBUTING.md` requires for a dependency whose output becomes archive content. `Cargo.lock` is unchanged. `compressed-rtf` (its output is written as `body.rtf`) and `cfb` (attachment bytes) are not pinned and arguably fall under the same rule; not decided.
4. **Test-count wording** in the README, `test-strategy.md`, and the plan.

**Gate.** The owner reports that everything built with each commit, that 433 tests pass (430 at `v0.1.41`, +1 for the count fix, +2 for `contained`), and that CI passed each time. The version bump to 0.1.42 and its gate also passed, 433 tests.

**Behavior checks at `c38aa26` (`Cargo.toml` still 0.1.41), counts only:**

| Check | Result |
|---|---|
| tester export (`C:\o.tester`) | exit 0, 2.0 s, peak 24 MB; 269 files, 0 mismatches; `export_tree_sha256` `53ab025c52dd5a9383ae0f08fe4494e1eee8baba73c7e0cd214beca3a4f386e5`, unchanged; a repeat writes nothing with the same hash |
| `verify-split.ps1` | default (850 bytes, 33 lines), `--verify` (2705, 82), PST (1110, 45, filtered): all IDENTICAL, standard error empty |
| `crkb.pst` `--dry-run` | exit 0, 9 s, peak 36 MB; output identical to the saved earlier output |
| `crkb.pst` fresh export (`C:\p.crkb`) | exit 0, standard error empty, 157.8 s, peak 107 MB; 28,222 written, 0 mismatches; `a34f1d6c…` unchanged; output file byte-identical to the earlier fresh export's |
| password matrix on `crkb.pst` | no password, a wrong password, and a non-ASCII password: exit 2 with 0 bytes on standard output (standard error 75, 64, and 108 bytes) for the diagnostic and for `--dry-run`; the right password: exit 0 (diagnostic 1,149 bytes, `pst_password=verified`; dry-run identical to the saved output); the tester with a bogus password: exit 0, `pst_password=none` (1,110 bytes); a missing path: exit 1; no password string in any log |
| `.msg` corpus export at 0.1.41 with the post-tag code | `export_tree_sha256` `b2902cb87c4628fa49fdf6f9fcf9b9999dfb5c0b6f67dbc3e6d2eaba986a9df6`, the tag's value |

**Tree hashes at `Cargo.toml` 0.1.42** (each differs from its 0.1.41 value through the version string in the root `folder.json`; the trees were not compared file by file):

| Input | Output root | `export_tree_sha256` |
|---|---|---|
| `tsp-tester.pst` | `C:\o.tester` (22 units) | `db73dfa9eac7f3fec1ad166ba2423eacefbd762b8a48a9e22b0cc161d5a6bba7` |
| `crkb.pst` | `C:\o.crkb` (14 units) | `a79a42c0d0b2d3d1f091ac3efaa7b1cf5381f2a3a15239356930cd40846acf96` |
| `.msg` corpus (34 messages) | a root of 17 units, as for `C:\o.41.pre1` | `f778439773a2f08f1f4ec3add62d9bc0398c9bc350ea79d58fe6583f014b1ae1` |

**Not exercised on real data.** The "contained and counted" paths in the planner and the diagnostic (no fixture makes `outlook-pst` panic; the unit tests cover `contained` only), and the replaced-count path of `decode_native_html` (no real body reaches it). Both were checked only by the unchanged outputs above.

**Open after this release.** Windows-1256 and the other code pages the de-encapsulation and the native HTML path do not decode (29 messages on `crkb.pst`; `encoding_rs`, ADR accepted 2026-10-31, not yet a dependency); recording the decode code page in `metadata.json` (owner's decision of 2026-11-11, not built); the accuracy of the lossy UTF-8 count (it counts `U+FFFD` characters in the result, which includes any already in the source); decisions 13 and 14; the independent counts, the ANSI refusal fixture, and non-ASCII `PT_STRING8` data; drop B; the repeat-export time; the temporary spike module.

## v0.1.43: code pages through `encoding_rs`, and `body.decoding` (2026-11-15)

Plan decisions 16 and 17. Code commit `245fdc8` on `main` (11 files, 848 insertions and 64 deletions; `src/codepage.rs` is new): `encoding_rs` pinned `=0.8.35`, `src/codepage.rs`, the wiring into `oxmsg_decode.rs`, `rtf_deencap.rs`, `body.rs`, and `archive.rs`, the `body.decoding` object in `metadata.json`, and an exact byte count for UTF-8. CI succeeded on the push (2m10s). The design is in the code-page ADR ("Implementation and results") and body ADR decision 10. `Cargo.toml` is 0.1.43; the root `folder.json` records it.

### Quality gate and regression (owner's runs, 2026-11-14 and 2026-11-15)

| Check | Result |
|---|---|
| Build and tests | everything built; 459 tests pass (433 at v0.1.42 plus 26 new) |
| `verify-split.ps1 -Pst` on `tsp-tester.pst` (baseline `v0.1.19.1`) | default IDENTICAL (850 bytes, 33 lines); `--verify` IDENTICAL (2705 bytes, 82 lines; `files_scanned=29`, `rtf_decompressed_bytes_mismatch=1`, `embedded_message_class_readable_total=1`, `structural_gate_violations=0`); PST IDENTICAL after ignoring the `pst_password=` line (1110 bytes, 45 lines, 1 line ignored); standard error 0 bytes in all three |
| `.msg` corpus export (`C:\o.43.pre1`, a root of 17 units, `Cargo.toml` at 0.1.43, before the tag) | exit 0; 217 files written, `export_readback_mismatches=0`; plan 74 entries (3 folders, 34 messages, 34 attachment files, 3 embedded messages), 0 gate violations; 32 attachments extracted (6,282,892 bytes), 2 not extracted, 0 failed; 3 of 3 embedded messages written; body sources 31 `rtf_html` and 3 `plain_text`; kept body files 31 `html`, 34 `rtf`, 34 `txt`; loss: 237 tables flattened, 3 `rtf_not_converted`, **0** `undecodable_bytes_replaced` (it was 1, in code page 1255), 1 invisible padding run, 0 conversion or decompression failures; 26 `cid:` references, all rewritten, 26 attachments inline; every other counter as recorded for v0.1.36 and later |

`export_tree_sha256` of that corpus export: `c719940059b2e2024bc189d2a4752a21b8ed1b08fd0290b0ddbefae6eb004b44` (v0.1.42, same root length: `f778439773a2f08f1f4ec3add62d9bc0398c9bc350ea79d58fe6583f014b1ae1`). The hash differs because every HTML-bodied message gains `body.decoding`, the one Windows-1255 byte decodes, and the version string changed; the two trees were not compared file by file.

### `crkb.pst`: two builds, equal-length output roots

The owner exported `crkb.pst` (the golden, protected copy, with `TSP_PST_PASSWORD` set for the run) with a `v0.1.42` build to `C:\o.crkb.42` and with the `v0.1.43` build to `C:\o.crkb.43`, in two windows at the same time (so the times are not comparable). Both roots are 17 units with the `crkb` directory, and an earlier solo export with the new build took 185.6 s at a 106 MB peak.

| | v0.1.42 | v0.1.43 |
|---|---|---|
| exit, standard error | 0, 0 bytes | 0, 0 bytes |
| `export_result`, read-back mismatches | completed, 0 | completed, 0 |
| `tool_version` in the root `folder.json` | 0.1.42 | 0.1.43 |
| `export_body_loss_undecodable_bytes_replaced` | 562 | 0 |
| time, peak working set | 566.1 s, 110 MB | 657.2 s, 109 MB |
| `export_tree_sha256` | `2d5ac43742871311c7f42c5bf81f5c73f832eeb15ea3130dc62cbeea0d24088e` | `844ba460f48401204446999949cf7e1899160934f48eca5ca9381b7bb5412894` |

### The comparison (`check_codepage_export.py`, counts only, outside the crate)

The script (run with `uv run`) compares two exports and checks: the same files; content files changed only for the messages that had `undecodable_bytes_replaced` loss in the baseline (the set S); `metadata.json` unchanged apart from `body.decoding`, and from `body.loss` and `body.originals` in S; the root `folder.json` different only in `tool_version`; and `body.decoding` present exactly where the body source is HTML, with replaced pages exactly where there is loss. Clean run (`--fast`: attachments compared by size, everything else by SHA-256), 523.8 s:

| Result | Value |
|---|---|
| files in both trees | 28,222 and 28,222, none in only one |
| messages with a body object | 6,508 |
| set S (baseline loss) | 29 messages, 562 bytes; all 29 changed (`body.html` 29, `message.md` 29, `metadata.json` 29); no other file changed, no `folder.json` changed |
| replaced bytes now; messages listing a replaced page | 0; 0 |
| `body.decoding` | non-null 6,503 (6,312 native HTML, 191 recovered from the RTF); null 5 |
| code pages in effect (messages) | 65001: 4,538; 1252: 130; 1256: 26; 28591: 3; 1255: 2; 1250: 1 |
| verdict | all checks hold |

**The first comparison, and a lesson.** The first run compared the new export with an older baseline (`C:\o.crkb.42`, taken, as far as the record shows, from the 14-unit root `C:\o.crkb` of the v0.1.42 table above and renamed afterwards; not confirmed). It failed, and the failures were all explained. 103 files existed in only one tree (19 message directories, 62 files, and 41 attachment files); 10 `folder.json` and 5 `metadata.json` files differed because they name those entries; and `planned_longest_relative_path_units` was 239 against 236. The names in the older export were 1 to 4 units longer (mostly 3), which is a root 3 units shorter: the path budget is taken from the real root (naming ADR, rule L2a). At matching paths the only changes were the `body.html` and `message.md` of the 29 messages (that run hashed every file: 1,100.9 s). The script had two defects of its own, both fixed: it did not allow `body.originals` to change (a message whose HTML is recovered from its RTF keeps that HTML as `body.html`, so its size and SHA-256 change) and it counted every `folder.json` change twice. The clean run above used a fresh `v0.1.42` export at the same root length.

### What this shows, and what it does not

- **Shown:** the 29 messages decode (562 replaced bytes become 0); the 26 Windows-1256 messages record page 1256 as in effect; nothing else in a 28,222-file archive changes apart from the added `body.decoding`, the tool version, and, in those 29 messages, the loss and original-body records; the field is present exactly where an HTML body was converted; the root-length rule holds again on a second, much larger PST.
- **Not shown:** that the decoded text is right (no oracle, and no one has read an Arabic message by eye); which pages the 3 messages that declare 1252 used (the counts for 1255 and 1250 fit, but they cover the whole export); any multibyte page, any `PT_STRING8` value, or any replaced page on real data; the contained decoding failure on real data (a unit test covers the fallback); attachments in the clean run (compared by size only; the earlier full-hash run found none changed at matching paths, but did not hash the 41 renamed ones); the tester export, and the password matrix with a refusal, at 0.1.43 (the exports ran with the right password only); build time and binary size with the new dependency; the `cargo tree` and licence lines of the ADR's Confirmation.

**Tree hashes at `Cargo.toml` 0.1.43** (each from the owner's run):

| Input | Output root | `export_tree_sha256` |
|---|---|---|
| `.msg` corpus (34 messages) | `C:\o.43.pre1` (17 units) | `c719940059b2e2024bc189d2a4752a21b8ed1b08fd0290b0ddbefae6eb004b44` |
| `crkb.pst` | `C:\o.crkb.43` (17 units with `crkb`) | `844ba460f48401204446999949cf7e1899160934f48eca5ca9381b7bb5412894` |
| `crkb.pst`, v0.1.42, for comparison | `C:\o.crkb.42` (same length) | `2d5ac43742871311c7f42c5bf81f5c73f832eeb15ea3130dc62cbeea0d24088e` |

The v0.1.42 value recorded earlier for `crkb.pst` (`a79a42c0…cf96`) is for a root of 14 units and is not comparable with these.

**Open after this release.** Drop B (the envelope) and a second `crkb.pst` run as its gate, which can now be compared with the `844ba460…` baseline at an equal-length root; M4g and Q11; pinning `compressed-rtf` and `cfb` (decision 18); the checks of decision 19 (an independent count of `crkb.pst`, an ANSI refusal fixture, non-ASCII `PT_STRING8` data); decisions 12, 13, 14, and 15; an owner review of a decoded Arabic message; the pages of a plain-text `PT_STRING8` body (with the ANSI work); the BSD-3-Clause notice for a distributed binary; the temporary spike module.

## v0.1.44: the PST envelope, drop B (2026-11-16 to 2026-11-18)

Plan decision 20. Code commit `2c1edc6` on `main`: new `src/envelope_props.rs` (the envelope's property identifiers, the three four-property address sets, the To/Cc/Bcc rule, `is_originator_row`, `is_exchange_without_smtp`) and `src/pst_envelope.rs` (the PST reader and its counts); changed `oxmsg_envelope.rs` (imports the shared definitions), `verify_envelope.rs`, `pst_export.rs`, `export.rs`, and `main.rs`. CI succeeded on the push. `Cargo.toml` is 0.1.44; the root `folder.json` records it. The archive format does not change. The design is in the plan ("What changed from v4.32") and `ARCHITECTURE.md` (M4i-4).

### Quality gate and regression (owner's runs, 2026-11-16 to 2026-11-18)

| Check | Result |
|---|---|
| Build and tests | everything built; 470 tests pass (459 at v0.1.43 plus 11: 5 in `envelope_props.rs`, 7 in `pst_envelope.rs`, less the one test moved out of `oxmsg_envelope.rs`) |
| `verify-split.ps1 -Pst` on `tsp-tester.pst` (baseline `v0.1.19.1`), before the bump and at 0.1.44 | default IDENTICAL (850 bytes, 33 lines); `--verify` IDENTICAL (2705 bytes, 82 lines; `files_scanned=29`, `rtf_decompressed_bytes_mismatch=1`, `embedded_message_class_readable_total=1`, `structural_gate_violations=0`); PST IDENTICAL after ignoring the `pst_password=` line (1110 bytes, 45 lines, 1 line ignored); standard error 0 bytes in all three |
| `.msg` corpus export with `Cargo.toml` held at 0.1.43 (`C:\o.44.pre1`, a root of 17 units) | 217 files written, `export_readback_mismatches=0`; plan 74 entries (3 folders, 34 messages, 34 attachment files, 3 embedded messages), 0 gate violations; 32 attachments extracted (6,282,892 bytes), 2 not extracted, 0 failed; 3 of 3 embedded messages; 26 `cid:` references, all rewritten; every other counter as at v0.1.43; `export_tree_sha256` `c719940059b2e2024bc189d2a4752a21b8ed1b08fd0290b0ddbefae6eb004b44`, **equal to the v0.1.43 hash** |
| `.msg` corpus export at `Cargo.toml` 0.1.44 (a root of 12 units) | the same counters; `export_tree_sha256` `da4949fb414075a7483c14d07ddf892c9aa14d677e5335e361ee6f12d8fbbd72`. The root is 5 units shorter than the 17 of the 0.1.43 run (the path budget is taken from the real root), so this hash is not compared with the 0.1.43 one; the proof that `.msg` output did not move is the pre-bump row above |

### The two PSTs: exports before and after, and the envelope counts

Before: the `v0.1.43` exports (`C:\o.tester.43`, `C:\o.crkb.43`). After: the drop B build with `Cargo.toml` still 0.1.43 (`C:\q.tester.43`, `C:\q.crkb.43`), at output roots of the same length. Then the release build at 0.1.44.

| | tester | `crkb.pst` |
|---|---|---|
| exit, standard error, `export_result`, read-back mismatches | 0, 0 bytes, completed, 0 | 0, 0 bytes, completed, 0 |
| drop B at 0.1.43: time, peak working set, `export_tree_sha256` | 1.1 s, 23 MB, `289e8ffb7ac475d31544ebaa82c136ff7ee85d0a5c0e018995bfa142b823a186` | 725.7 s, 107 MB, `c034c0a4625789ffa038fa35dfac25be35b4729fa282c29f9d9a18dab21bd1a4` |
| release at 0.1.44: time, peak working set | 1.1 s, 24 MB | 200.3 s, 107 MB (an earlier solo 0.1.43 export took 185.6 s at 106 MB) |
| release at 0.1.44: `export_tree_sha256` | `7f0ab0eca7514610c4a9a7d16e96df72fb9130c4a10bf216e9b0b105744e6bd0` | `99cd2e584ebad15c7c2fe8b2303cf6c7ae4e6f06052a9b0f61f284c4a11f7ef2` |
| baseline before drop B at 0.1.43 | not recorded (the figures sent for `C:\o.tester.43` were the `crkb.pst` ones) | `844ba460f48401204446999949cf7e1899160934f48eca5ca9381b7bb5412894` |

The `export_pst_envelope_*` counts (the same at 0.1.43 with drop B and at 0.1.44):

| Count | tester | `crkb.pst` |
|---|---|---|
| messages; sender present; sent-representing present | 60; 60; 60 | 6,508; 6,508; 6,508 |
| submit time; delivery time; importance present | 60; 60; 60 | 6,508; 6,508; 6,508 |
| sensitivity present (all value 0) | 24 | 2,244 |
| importance values | 0: 7, 1: 53 | 1: 6,496, 2: 12 |
| conversation topic; conversation index; transport headers present | 60; 60; 50 | 6,508; 6,507; 6,296 |
| addresses of type `EX` with no SMTP address | 0 | 44 |
| messages with no recipient table | 0 | 2 |
| tables lacking the type, display-name, address-type, or email-address column | 0 | 0 |
| tables lacking the SMTP-address column; lacking a `PidTagRowid` column | 52; 60 | 4,567; 6,506 |
| recipient rows; unreadable | 72; 0 | 6,619; 0 |
| To; Cc; Bcc recipients | 60; 11; 1 | 6,588; 25; 6 |
| unlisted (originator, other type, unreadable type) | 0 (0, 0, 0) | 0 (0, 0, 0) |
| table order in row-number order; differs; unverifiable | 0; 0; 4 | 0; 0; 45 |
| `recipient_rows_unaccounted` (must be 0) | 0 | 0 |

### The before/after check (`check_envelope_export.py`, counts only, outside the crate)

| Result | tester | `crkb.pst` (`--fast`) |
|---|---|---|
| files in both trees; in only one | 269 and 269; 0 | 28,222 and 28,222; 0 |
| files identical; files differing other than `message.md` and `metadata.json` | 149; 0 | 15,206; 0 |
| root `folder.json` differing in `tool_version` only | 0 (both at 0.1.43) | 0 (both at 0.1.43) |
| `message.md` with envelope header lines; `metadata.json` with the envelope filled | 60; 60 | 6,508; 6,508 |
| the export's counts against the counts derived from the written files (`--report`) | 15 compared, all equal | 15 compared, all equal |
| checks failed | 0 | 0 |

### The Outlook comparison (2026-11-17, counts only; the dump and the details stay in local files)

Classic Outlook's own reading, as a COM dump of the raw MAPI properties of each mail item, joined to the export on node ID (the last four bytes of Outlook's 24-byte entry ID; 48 hex characters on every item), with the store identifier checked. The stores were already mounted in the owner's profile (`tsp-tester-outlook.pst`, and `crkb.pst` under `Documents\PSTs`), so the dump read the mounted files, not the exported ones.

| | tester (all 60 messages) | `crkb.pst` (`-MinRecipients 2`) |
|---|---|---|
| mail items Outlook visited; dumped | 60; 60 | 7,041; 44 |
| joined on node ID; store identifier matches; only in the export; only in Outlook | 60; 60; 0; 0 | 44; 44; 6,464 (expected: a partial dump); 0 |
| sender, sent-representing (name, address type, email address, SMTP address) | all equal | all equal |
| importance; conversation topic; conversation index; transport headers | all equal | all equal |
| submit and delivery times (taken as UTC; converted from local time) | 60 and 60 equal (0 equal when converted) | 44 and 44 equal (0 when converted) |
| sensitivity | 24 equal; 36 absent in the PST, Outlook reports 0 | 33 equal; 11 absent in the PST, Outlook reports 0 |
| recipient lists: counts of To, Cc, Bcc | all equal | all equal |
| recipient lists in the same order (name, address type, email address) | To 60, Cc 60, Bcc 60 of 60 | To 44, Cc 44, Bcc 44 of 44 |
| lists of two or more recipients | Cc: 2 (no To list) | To: 26, Cc: 3 |
| recipient SMTP address | 24 equal; 48 absent in the PST, Outlook reports the email address | 124 equal; 24 absent in the PST, Outlook reports the email address; none another address |
| `field_mismatches_total`; result | 0; pass | 0; pass |

**The first run, and what it showed about the comparison itself.** The first tester run (a strict four-field comparison, and a time conversion from local time) reported `field_mismatches_total=196`: 60 submit and 60 delivery time mismatches, 36 sensitivity mismatches, and 40 recipient-list mismatches (To 36, Cc 3, Bcc 1), none a reordering. The times were the dump script's own error (the raw value Outlook returns is UTC and was converted again); the sensitivity and recipient lists were Outlook supplying a default and an SMTP address that the PST does not store, which the comparer now counts as information. Before that: `AddStoreEx` on a copy of an already-mounted PST failed ("failed to load for this session", a copy carries the same store identifier), and a dump file could not be created in the root of `C:\` by a standard account. Each was an error of the method, not of the reader.

### What this shows, and what it does not

- **Shown:** the PST envelope is read for all 60 and 6,508 messages with no recipient row unreadable or unaccounted for; the export's counts equal the counts re-derived from the written files; only the header lines of `message.md` and the `envelope` object of `metadata.json` changed in two archives of 269 and 28,222 files; `.msg` output did not move (the corpus hash with `Cargo.toml` at 0.1.43 equals the v0.1.43 hash); and an independent implementation, Classic Outlook, agrees on every field compared for 104 messages, including the recipient order on 31 lists of two or more. Peak working set stayed at 107 MB (106 MB for the earlier solo 0.1.43 export) and `crkb.pst` took 200.3 s (185.6 s for that export; the two were not measured under identical conditions).
- **Not shown:** Outlook's reading of all 6,508 `crkb.pst` messages (the mounted store holds 7,041 mail items, and Outlook found 44 messages with two or more recipients where the export counts 45; the mounted file is probably not the exported one, but the cause is not established; plan decision 21); Outlook's reading of the 44 `EX`-type addresses unless they were among the 44 messages (the tester has none); that table order is a stable order for other PSTs (no table has a `PidTagRowid` column, and the order was checked on 31 lists); non-ASCII `PT_STRING8` envelope text (neither PST has a `PT_STRING8` value), ANSI, and another producer; a message with more than one recipient table; the exported files themselves in Outlook; a `v0.1.43` tester baseline hash; tests of the Outlook scripts and of the export check (they are outside the crate).

**Tree hashes at `Cargo.toml` 0.1.44** (each from the owner's run):

| Input | Output root | `export_tree_sha256` |
|---|---|---|
| `.msg` corpus (34 messages) | a root of 12 units | `da4949fb414075a7483c14d07ddf892c9aa14d677e5335e361ee6f12d8fbbd72` |
| `tsp-tester.pst` | a root of 25 units with `tsp-tester` | `7f0ab0eca7514610c4a9a7d16e96df72fb9130c4a10bf216e9b0b105744e6bd0` |
| `crkb.pst` | a root of 17 units with `crkb` | `99cd2e584ebad15c7c2fe8b2303cf6c7ae4e6f06052a9b0f61f284c4a11f7ef2` |

**Open after this release.** Pinning `compressed-rtf` and `cfb` (decision 18), which is next; M4g and Q11; decision 19 and decision 21 (an independent count of `crkb.pst` and Outlook's reading of all of it, by mounting the exact exported file); an ANSI refusal fixture; non-ASCII `PT_STRING8` data; decisions 12, 13, 14, and 15; an owner review of a decoded Arabic message; the pages of a plain-text `PT_STRING8` body (with the ANSI work); the BSD-3-Clause notice for a distributed binary; the temporary spike module.

## v0.1.45: dependency pins (plan decision 18, 2026-11-20)

Plan decision 18, widened from `compressed-rtf` and `cfb` to the four crates whose output becomes archive content. Code commit `chore(deps): pin cfb, compressed-rtf, serde_json, unicode-normalization with `=`; bump to 0.1.45` on `main`; CI succeeded on the push (3m22s). Changed: `Cargo.toml` (four requirements and the package version) and `Cargo.lock` (the package's own version). No source file changed; the archive format, the report keys, and the output are unchanged apart from the tool version in the root `folder.json`.

| Crate | Requirement before | Requirement now (= the version in `Cargo.lock` at `v0.1.44`) | What it produces |
|---|---|---|---|
| `cfb` | `"0.15"` | `"=0.15.0"` | the container reading of `.msg` input, attachment bytes included |
| `compressed-rtf` | `"1.0"` | `"=1.0.1"` | the RTF written as `body.rtf` |
| `serde_json` | `"1.0.151"` | `"=1.0.154"` | the bytes of every `metadata.json` and `folder.json` |
| `unicode-normalization` | `"0.1.25"` | `"=0.1.26"` | the Unicode normalization of every exported name |

### Quality gate and regression (owner's runs, 2026-11-20)

| Check | Result |
|---|---|
| Locked resolution | `cargo check --locked` passed with the pins (the lock needed no change); `cargo tree --locked --depth 1` before and after the pins: identical (`Compare-Object` printed nothing) |
| Working-tree diff after the bump to 0.1.45 | `git diff --stat`: `Cargo.toml` 5 insertions and 5 deletions (the four pins and the version), `Cargo.lock` 1 and 1 (the package's own version); Git warned that LF would be replaced by CRLF in both files, which concerns the working copy's line endings (the patch script and Cargo write LF), not content: the stat shows only the changed lines |
| Quality gate | passed (`cargo fmt --check`, `cargo check --locked`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`, `cargo build --release --locked`); 470 tests pass, the same as at v0.1.44 |
| `.msg` corpus export with the pins and `Cargo.toml` held at 0.1.44 (a root of 12 units) | exit 0; 217 files written, `export_readback_mismatches=0`; `export_tree_sha256` `da4949fb414075a7483c14d07ddf892c9aa14d677e5335e361ee6f12d8fbbd72`, **equal to the v0.1.44 hash** |
| `tsp-tester.pst` export with the pins and `Cargo.toml` held at 0.1.44 (a root of 25 units) | exit 0; 269 files written, `export_readback_mismatches=0`; `export_tree_sha256` `7f0ab0eca7514610c4a9a7d16e96df72fb9130c4a10bf216e9b0b105744e6bd0`, **equal to the v0.1.44 hash** |
| `.msg` corpus export at `Cargo.toml` 0.1.45 (a root of 12 units) | exit 0; 217 files, 0 mismatches; `export_tree_sha256` `00b1b2f51c8781c6693a2d133e1216d8cbcc536dd5d1e05a9321fabe403f7ae8` |
| `tsp-tester.pst` export at `Cargo.toml` 0.1.45 (a root of 25 units) | exit 0; 269 files, 0 mismatches; `export_tree_sha256` `d740b9ba467d55aeefba8a24c20dad246eb1525a8d410a5657bf1e6a40c9e7f5` |
| `verify-split.ps1 -Pst` on `tsp-tester.pst` (baseline `v0.1.19.1`) | default IDENTICAL (850 bytes, 33 lines); `--verify` IDENTICAL (2705 bytes, 82 lines; `files_scanned=29`, `rtf_decompressed_bytes_mismatch=1`, `embedded_message_class_readable_total=1`, `structural_gate_violations=0`); PST IDENTICAL after ignoring the `pst_password=` line (1110 bytes, 45 lines, 1 line ignored; `pst_password=none`); standard error 0 bytes in all three |
| CI | succeeded on the push (3m22s) |

### What this shows, and what it does not

- **Shown:** the four requirements equal what `Cargo.lock` already held, so no resolved version changed (the lock was accepted under `--locked`, and the dependency tree was identical before and after); and the pinned build, with `Cargo.toml` held at 0.1.44, reproduced the `v0.1.44` tree hashes of the `.msg` corpus and the tester exports, which is the evidence that the pins moved no archive byte. The hashes at 0.1.45 differ from those only by the tool version in the root `folder.json`, as far as these runs show.
- **Not shown:** the `crkb.pst` export at 0.1.45 (not run; `99cd2e584ebad15c7c2fe8b2303cf6c7ae4e6f06052a9b0f61f284c4a11f7ef2` stands as its 0.1.44 baseline, and the pins change no resolved code); that the `=` requirements hold against a `cargo update` (not run); that `serde_json` and `unicode-normalization` have the roles given above (taken from the README's description of the dependencies, not traced through the writer and the naming code in this review); a test that fails when a pin is removed (none exists).

**Tree hashes at `Cargo.toml` 0.1.45** (each from the owner's run):

| Input | Output root | `export_tree_sha256` |
|---|---|---|
| `.msg` corpus (34 messages) | a root of 12 units | `00b1b2f51c8781c6693a2d133e1216d8cbcc536dd5d1e05a9321fabe403f7ae8` |
| `tsp-tester.pst` | a root of 25 units with `tsp-tester` | `d740b9ba467d55aeefba8a24c20dad246eb1525a8d410a5657bf1e6a40c9e7f5` |
| `crkb.pst` | not run | (the 0.1.44 hash is `99cd2e584ebad15c7c2fe8b2303cf6c7ae4e6f06052a9b0f61f284c4a11f7ef2`) |

**Open after this release.** M4g and Q11, which is next; decision 19 and decision 21 (an independent count of `crkb.pst` and Outlook's reading of all of it, by mounting the exact exported file); an ANSI refusal fixture; non-ASCII `PT_STRING8` data; decisions 12, 13, 14, and 15; an owner review of a decoded Arabic message; the pages of a plain-text `PT_STRING8` body (with the ANSI work); the BSD-3-Clause notice for a distributed binary; the temporary spike module.

## v0.1.46: PST attachment names from the attachment object

Plan decision 22 (the owner, 2026-11-22, as recommended). All figures are counts the owner ran and reported; nothing here carries a name, a path, or a subject from the real mailbox. Commits: `b051c55` (the spike), `c31aa64` (the fix), `43cf74f` (the bump to 0.1.46), after tag `v0.1.45` (`3a05a8b`).

### The name spike (2026-11-22, `--spike-attachments`, counts only)

The spike reads every attachment object, as the P4c spike did, and compares the name the planner takes from the attachment table with the long, short, and display names stored on the object. The planner's name is the table's long-name column when the row has a value, else the short-name column's, blank being no name.

| Count | `tsp-tester.pst` | `crkb.pst` |
|---|---|---|
| attachment rows | 84 | 7,016 |
| attachment tables (with a long-name column) | 28 (9) | 2,854 (464) |
| rows in tables with a long-name column | 13 | 1,294 |
| table long name present / short name present | 12 / 81 | 1,294 / 6,982 |
| planner's name: alias shape / other / none | 18 / 63 / 3 | 1,287 / 5,713 / 16 |
| attachment objects read | 78 | 7,016 |
| object long name present (alias-shaped) | 78 (0) | 7,016 (0) |
| object short name present | 78 | 6,982 |
| object display name present, equal to the long name | 69, 69 | 3,477, 3,477 |
| alias equals the object's short name | 18 of 18 | 1,287 of 1,287 |
| alias extension equals the long name's / differs | 18 / 0 | 1,268 / 19 |
| alias, object long name differs | 18 | 1,287 |
| planner none, object long name present | 0 (3 embedded: object unreadable) | 16 |
| other, object long name differs | 1 | 2,907 |
| other, object long name same | 59 | 2,806 |
| other, object unreadable (by-value 1, OLE 2) | 3 | 0 |
| opening alias rows: rows, ms, payload bytes | 18, 65, 10,145,078 | 1,287, 4,083, 1,696,978,773 |
| opening other rows: rows, ms, payload bytes | 66, 39, 15,147,980 | 5,729, 9,847, 4,294,098,436 |

Elapsed 23.6 s and a peak working set of 90 MB for the whole `crkb.pst` spike on a warm cache (the run of 2026-11-06 took 116.0 s with hashing and a cold cache). The tester's one "other, differs" row is the PNG whose table name is `2019-03-.png` (an eight-character truncation without a tilde) against the object's long name `2019-03-12 original colored text and highlighting within an email msg.png`. The tester's JPG was exported as `Screen_1 (02).jpg` where Outlook saved it as `Screenshot_20230114-190529_Twitter.jpg`.

What it shows. The attachment objects hold the real name for every attachment read; the table holds it only for the 1,294 of 7,016 rows in tables with a long-name column. For 4,210 of 7,016 rows (60%) the planned name was not the attachment's name: 1,287 8.3 aliases, 2,907 other truncated short forms, and 16 missing. What it does not show: that a table's long name equals the object's (the cross-tab does not separate those rows; the tester's 12 are equal, `crkb.pst`'s 1,294 are not itemized).

### Before and after the fix (2026-11-23, `Cargo.toml` 0.1.45, equal-length roots)

Exports of the same PST made with the build before the fix and with the fix applied, at roots of the same length, compared by a counts-only script outside the crate that matches messages by PST node ID.

| | `tsp-tester.pst` | `crkb.pst` |
|---|---|---|
| names from objects / object without long name / object unreadable | 66 / 0 / 1 | 5,722 / 0 / 0 |
| `plan_max_relative_path_units` before, after | 228, 228 | 236, 241 |
| `plan_gate_violations` | 0 | 0 |
| files written, read-back mismatches | 269, 0 | 28,222, 0 |
| messages matched / renamed message directories | 60 / 0 | 6,508 / 12 |
| names changed / unchanged | 19 / 65 | 4,210 / 2,806 |
| changed from alias shape / other / empty | 18 / 1 / 0 | 1,287 / 2,907 / 16 |
| changed names consistent with the old stem (non-empty old) | 19 of 19 | 4,194 of 4,194 |
| alias-shaped names after | 0 | 0 |
| names with a tilde after | 0 | 1 |
| attachment size, SHA-256, method, status, reason, content ID, inline flag equal | all | all (7,016) |
| `metadata.json` equal apart from attachment names (and a renamed directory) | 60 | 6,508 |
| `body` objects and body files identical | all | all |
| `message.md` identical / differing only on attachment lines / other | 60 / 0 / 0 | 5,790 / 718 / 0 |
| `folder.json` equal after mapping the renames | 11 of 11 | 36 of 36 |
| `export_tree_sha256` after the fix, at 0.1.45 | `8821fd47…3355` | `13d36bc9…f56d` |

The 12 renamed message directories on `crkb.pst` all keep their subject, are now marked `truncated`, and are shorter (9 were already truncated before): real names are longer than aliases, and the worst-case reservation of the naming ADR (item 3) shrinks the attachment stems first and then the message name. The consistency check reduces both names to lower-case letters and digits and asks whether the old stem, without any `~N`, is a prefix of the new name; a first version of the check that did not reduce them reported 63 exceptions, all of them spaces and punctuation that an 8.3 alias drops. One changed name is shorter than the old one (still consistent with its stem); it was not examined.

The tester's JPG now carries the name Outlook saved it under, and its seven identical PNG copies carry the full name in five and path-budget-shortened forms in two.

### The duplicate-message study (outside the crate, counts only)

Run on the exports above (558 groups of messages sharing an Internet message ID, 1,254 messages; the strict hash of the M4g proposal with `body.txt` left out whenever an HTML or RTF original is kept): 458 groups identical before the fix and 533 after, 100 split before and 25 after. The fix united exactly the 75 groups that had an attachment-name difference (55 with nothing else different, 20 that also differed in the presence of a plain-text body). The 25 that remain differ in content: HTML in 19 groups (12 by size, 6 only by digest, 1 by which forms are present; within them 2 also differ in the attachment count, 1 in a content ID, and 1 in attachment order), and the other 6 in headers or importance only (4) or in the attachment count only (2). This is evidence for the M4g decision, not part of this release.

### The 0.1.46 build (2026-11-24)

| | value |
|---|---|
| tests | 480 pass (474 plus 6 for the name choice); fmt, check, clippy, and the release build clean; CI passed for each commit |
| `.msg` corpus (a root of 12 units) | `export_tree_sha256=7ee4552901a3243dfcf51bcebd0897109bd59e9ea748580b5738c566e2241633`, 217 files, 0 read-back mismatches |
| tester, two roots of 25 units | `1e8f5dae6dc2b57cb3e1bd552cce7d6568ebd4c3336b87340cda0af981541a5e` at both; a repeat export writes 0 files (269 unchanged) with the same hash |
| `crkb.pst`, two roots of 17 units | `2df882e884af1c2d3d2539273c4022018f82a257419e5e8c0cc3f859bea536cd` at both; 28,222 files; names from objects 5,722, 0, 0; `plan_max_relative_path_units` 241; `plan_gate_violations` 0; 0 read-back mismatches |
| `crkb.pst` dry run | `plan_entries_total` 13,559, longest relative path 241, 0 gate violations, `source_attachment_names_*` 5,722, 0, 0: equal to the export's counters |
| password leak check on the `crkb.pst` log | 0 |

The tester's dry run, run at 0.1.45 on the same build, also equals its export (154 entries, 60 messages, 84 attachment files, longest relative path 228, 0 gate violations, names 66, 0, 1).

### What this does and does not show

It shows that a PST attachment's name is now the attachment's own name wherever the object reads, on the two PSTs available, with nothing else in the archive changed apart from what a longer name must change. It does not show: that a table's long name always equals the object's; the time a dry run of a large PST now takes (planning reads each affected attachment once more); names of embedded-message, OLE, and by-reference attachments (their objects do not read, and the tester's three embedded rows keep a fallback name); an ANSI PST (table names only); a file-by-file comparison of the `.msg` corpus with the 0.1.45 export (the `.msg` path is untouched and the hash differs by the version string as far as these runs show); `verify-split.ps1` with this build; or Outlook's own names for the `crkb.pst` attachments beyond the tester's JPG and PNG.

**Open after this release.** M4g (next); decisions 19 and 21; an ANSI refusal fixture; the BSD-3-Clause notice for a distributed binary; the temporary spike module, now also carrying the name study.

## v0.1.47: M4g-1, failed records and the closed lists (2026-12-09 to 2026-12-11)

Plan decisions: the M4g proposal of 2026-11-21 and the owner's "Go" on the increment 1b recommendations (2026-12-10). All figures are counts the owner ran and reported; nothing here carries a name, a path, or a subject from the real mailbox. Commits: `f631982` (increment 1a), `62b000c` (increment 1b, pull request 16), `2697618` (the bump to 0.1.47), and `2f30053` (the changelog line), after tag `v0.1.46`.

### The 1b build before the merge

| | value |
|---|---|
| tests | 489 pass; fmt, check, clippy, and the release build clean; CI passed |
| dry run, tester | `source_open_errors`, `source_messages_unreadable`, `source_search_folders`, and `source_folder_count_shortfalls` all 0 |
| dry run, `crkb.pst` | `pst_password=verified`, and the same four counts all 0 |

### The 0.1.47 build (2026-12-11)

Exports at roots of the same length as the 0.1.46 runs: 12 units for the `.msg` corpus, 25 for the tester, and 17 for `crkb.pst`. The hashes differ from 0.1.46 because the version string and the 1a and 1b output changes are part of the tree.

| | `.msg` corpus | tester | `crkb.pst` |
|---|---|---|---|
| `export_tree_sha256` | `3ecf7716cfc7b68a02f63d4d3b7f62e0b6303d52cc8aff8f233c1816da60c84a` | `38b4b25cedf738d5a890e52b553353f1da9804ec1d58aba69be6081a3641baad` at both roots | `88515e924e61b6835b702353fca9337b4cb0d632981747e307a0158d2f25f892` at both roots |
| files written | 217 | 269 (a repeat writes 0, 269 unchanged) | 28,222 |
| read-back mismatches, gate violations | 0, 0 | 0, 0 | 0, 0 |
| messages, failed | 34, 0 | 60, 0 | 6,508, 0 |
| attachments extracted, files not written, failed | 32, 2, 0 | 78, 6, 1 | 7,016, 0, 0 |
| `status` complete, partial | 33, 4 | 54, 6 | 6,506, 2 |
| `status_reasons` | `attachments_not_extracted` 2, `formatted_bodies_not_converted` 4 | `attachments_not_extracted` 6, `formatted_bodies_not_converted` 2 | `formatted_bodies_not_converted` 2 |
| attachment reasons | `ole_object` 2 | `embedded_message_unsupported` 3, `ole_object` 2, `data_stream_missing` 1 | none |
| embedded messages extracted | 3 | 0 | 0 |
| search folders, folder shortfalls, open errors | 0, 0, 0 | 0, 0, 0 | 0, 0, 0 |
| associated items skipped | 0 | 0 | 21 |

The `.msg` corpus counts are of its 37 `metadata.json` records (34 messages and 3 embedded messages). `recipients_incomplete` and `body_form_unreadable` occur in none of the three. The 21 associated items of `crkb.pst` equal the count recorded in the 0.1.41 dry run, and the 28,222 files equal the 0.1.46 export's.

Other checks: `verify-cid-links.ps1` on the `crkb.pst` export found 6,508 `message.md` files, 2,973 links all resolving, 0 `cid:` links left, links equal to the rewritten count, 2,630 inline attachments, and 0 gate violations. `verify-split.ps1` against `v0.1.19.1`: the default output (850 bytes, 33 lines), `--verify` (2,705 bytes, 82 lines), and the PST output (1,110 bytes, 45 lines, one `pst_password=` line ignored) are identical. `--verify-envelope`, `--verify-bodies`, and `--verify-attachments` over the 29 top-level `.msg` files: every mismatch counter 0, `recipients_unlisted_total` 0; 27 HTML bodies checked with 26,089 words matched in order and 0 missing; 29 attachment payloads with 27 digests compared, 0 mismatches, and 6,039,115 bytes matched.

### What this does and does not show

It shows that the exporter writes the new fields and values on the three inputs available, that nothing unreadable was met on them, that the three trees are stable across two roots, and that the `.msg` outputs the old baseline compares did not move. It does not show: a `failed` record, `recipients_incomplete`, or `body_form_unreadable` on real data (the unit tests that exercise them use synthetic `.msg` files; no PST fixture triggers the PST paths); a PST search folder or a folder whose tables the crate could not read (the counts are 0, so the comparison itself has found nothing to compare); a file-by-file comparison of the 0.1.47 and 0.1.46 exports; peak memory or run time at this build; Outlook's reading of any of it; or an ANSI PST.

**Open after this release.** M4g-2; decisions 19 and 21; an ANSI refusal fixture; the BSD-3-Clause notice for a distributed binary; the temporary spike module.

## v0.1.48: M4g-2, content hash and schema 1.0 (2026-12-13)

Plan decisions: the M4g proposal of 2026-11-21 and the owner's "Go" on the M4g-2 recommendations (2026-12-12). The build is commit `49ad93e`, `Cargo.toml` 0.1.48. All figures are counts from `tools/check_content_hash_study.py` and the export reports; nothing here carries a name, a path, or a subject from the real mailbox.

| | `.msg` corpus | tester | `crkb.pst` |
|---|---|---|---|
| output root, units | 12 | 25 | 17 |
| `export_tree_sha256`, first and repeat export | `79e486f33f10a2893887df3155313a23e27baf25d2b0e13102be6c11773840d1` | `36fd4682088c72f1df5433d0676d4f484f1f9c12bbe39033df4d190b7a1d4255` | `9b8e0fbca063aed8b3933a16cee6730f042c6f707c774cddd03935b06c8f1728` |
| files written; repeat | 217; 0 | 269; 0 | 28222; 0 |
| read-back mismatches | 0 | 0 | 0 |
| messages failed | 0 | 0 | 0 |
| attachments extracted | 32 | 78 | 7016 |
| attachments failed | 0 | 1 | 0 |
| embedded messages extracted | 3 | 0 | 0 |
| content duplicate groups | 4 | 15 | 541 |
| content duplicate messages | 8 | 35 | 1212 |
| `--verify`: records equal | 37 | 60 | 6508 |
| `--verify`: null as required | 0 | 0 | 0 |
| `--verify`: failures | 0 | 0 | 0 |
| against the M4g-2b export (`0.1.47`) | only the version strings differ | only the version strings differ | only the version strings differ |

Other checks: `--verify`, `--verify-envelope`, `--verify-bodies`, `--verify-attachments` over the `.msg` corpus, every mismatch counter 0 except `rtf_decompressed_bytes_mismatch=1` (delta -1, the known `msg_parser` dictionary divergence). `verify-cid-links.ps1` on the `crkb.pst` export: 6,508 `message.md` files, 2,973 links, 2,973 resolving, 0 `cid:` links left, 0 gate violations. `verify-split.ps1` against `v0.1.19.1`: identical on all three outputs.

### What this does and does not show

It shows that each export is stable on a repeat, that every recorded `content_sha256` equals the one recomputed from its own `metadata.json` by a second implementation, and that the report's duplicate counts match the archive. It does not show: that the recorded metadata matches the source message; a `failed` or depth-capped record on real data; equality of hashes across a `.msg` and a PST copy of one message; peak memory or run time at this build; or an ANSI PST.

**Open after this release.** Decisions 19 and 21; an ANSI refusal fixture; the BSD-3-Clause notice for a distributed binary; the temporary spike module.

## Decision 21: independent count and full Outlook comparison of `crkb.pst` (2026-12-14 and 2026-12-15)

The owner's run on Windows. Outlook's object model read a byte-identical copy of the exported file, opened by hand.

**Inputs.** Source `crkb.pst`, SHA-256 `30fc776b7dfb731765aa6e2d4df0b4b1a074d4ac34dd2f838e26affd2ca217aa`, hashed on the copy before Outlook opened it and equal to `root.source.sha256` of the export. The export is the `0.1.48` export (output root 17 units). The scripts are `tools/dump-outlook-envelope.ps1` and `tools/compare_outlook_envelope.py` as at commit `1e3f91d`. The Outlook version was not recorded.

A dry run on the copy reported `source_messages_unreadable=0`, `source_non_mail_items=0`, and `source_associated_items_skipped=21`.

| Count | Outlook | Export |
|---|---|---|
| folders below the root | 35 | 35 |
| items | 6508 | 6508 messages (0 failed) |
| attachments | 7011 | 7016 |

**Comparison.** 6,508 mail items dumped, 6,508 joined on node ID, `export_only=0`, `outlook_only=0`, `provider_uid_matches=6508`, `field_mismatches_total=0`, `result=pass`. Submit and delivery times matched read as UTC. Recipients matched in order in To, Cc, and Bcc on every message. Counted apart, as before: a default sensitivity reported where the PST stores none (4,264), and a recipient SMTP address reported where the PST has no SMTP column (4,343).

**The five attachments.** Five messages, all of class `IPM.Note`, each have one more attachment in the export than in Outlook's `Attachments` collection. In all five the extra one is a by-value `.py` file; the other attachments match by extension. `.py` is on [Microsoft's list of file types Outlook blocks](https://support.microsoft.com/en-US/Outlook/blocked-attachments-in-outlook), and 7,011 + 5 = 7,016. That Outlook omits them because it blocks them is an inference: the messages were not inspected in Outlook's window.

**Attachment bytes (2026-12-15).** `tools/compare-outlook-attachments.ps1` had Outlook save each by-value attachment it lists to a temporary file, hashed it, deleted it, and matched it by SHA-256, per message (joined on node ID), to the exported file on disk. The walk covered 35 folders and 6,508 items, as Outlook's own counts say (`walk_complete=1`, no item unread, no save error). All 7,016 exported files exist and each hashes to the `sha256` in its `metadata.json`. Outlook's 7,011 saved attachments all matched a file of the export byte for byte (`matched=7011`, `outlook_unmatched=0`). The five unmatched export files (`export_unmatched=5`) are `.py` files of 5,892 (two), 8,881, 14,020, and 26,216 bytes, the same five as above. No embedded message or OLE object was involved (`outlook_not_by_value=0`).

A first run of the script (before its walk was checked against Outlook's counts) stopped after 1,199 of 6,508 items, with 572 of them returning no attachment list; on those 627 messages 823 of 824 files matched and one `.jpg` was unmatched. The cause was not established, and that `.jpg` did not recur in the complete run. The second run used the hardened script, with Outlook restarted and the copy opened again; the hash of that copy was not reported.

**Not shown.** The content of the five blocked files (Outlook lists none of them, so their bytes have no Outlook counterpart); bodies; non-mail items (this file has none); embedded messages and OLE objects (this file has none extracted); the tester's exported attachments against Outlook; ANSI; another producer. The comparer passed when Outlook held an item the export lacked, so `outlook_only=0` in the run above was read from its output; since 2026-12-15 the comparer fails on that, on a duplicate node ID, on an unreadable entry ID, and on a record without an envelope (tested on synthetic data only). The 7,041 mail items read on 2026-11-17 from an earlier mounted store did not recur; what that store held is not established.

## Damaged PST input: truncated, mid-file and header-corrupted copies of the tester (2026-12-15 and 2026-12-16)

The owner's runs on Windows with `tools/damaged-pst-run.ps1` (commit `9896675`). The harness copies the source, damages the copies, and runs `tsp` on each in three modes (inventory, `--dry-run`, export), with a 120-second timeout per run. It prints exit statuses, line counts and booleans only; it checks that no output mentions a path or file name, that no run panics, that a dry run writes no file, that a failed export leaves no directory or `.tsp-tmp`, and that the source file's SHA-256 is unchanged. Source: `tsp-tester.pst`, 24,396,800 bytes. The first two runs used the code of `9896675` (`Cargo.toml` 0.1.48); the third used `db68156` (also 0.1.48).

| Variant | Damage | Bytes | SHA-256 |
|---|---|---|---|
| `v0-control` | none | 24396800 | `611623674e3083781dd3bd012ecfbe3793141fd234304c944d01e3bab1f23324` |
| `v1-trunc50` | first 50% kept | 12198400 | `6fc1284b4c500e055e195d1874195ab63254cf75f82213212420e363301644f3` |
| `v2-trunc99` | first 99% kept | 24152832 | `a514799ac9d0bf37726e726012eaa9717fbb81522c4ea35b4ec514d7e8cd229d` |
| `v3-midcorrupt` | three 4,096-byte ranges overwritten (seed 42) at 25%, 50%, 75% | 24396800 | `1c61bb2e7ce7e9a855462dc058147759b7ad3176cc076eb298cae7477a260d8b` |
| `v4-hdrcorrupt` | first 16 bytes zeroed | 24396800 | `8fe71ac776be1b762d2eeec3eddb2a27bbd05a363141e7adb9497926abbfac1d` |

**Results at `9896675`** (exit status; standard output lines; standard error lines):

| Variant | Inventory | Dry run | Export | Files written |
|---|---|---|---|---|
| `v0-control` | 0; 45; 0 | 0; 55; 0 | 0; 108; 0 | 269 |
| `v1-trunc50` | 1; 0; 4 | 1; 0; 4 | 1; 0; 4 | 0 |
| `v2-trunc99` | 0; 45; 0 | 0; 55; 0 | 0; 108; 0 | 269 |
| `v3-midcorrupt` | 0; 45; 0 | 0; 55; 0 | 0; 111; 1 | 258 |
| `v4-hdrcorrupt` | 1; 0; 4 | 1; 0; 4 | 1; 0; 4 | 0 |

In all 15 runs: no panic, crash or timeout (each run took about one second or less), no path or file name in any output, no output directory from a dry run, and no output directory or `.tsp-tmp` left by a failed export. The source SHA-256 was unchanged, and the harness found 0 problems.

**`v2-trunc99`.** The 243,968 bytes removed from the end of the source were all zero. The export has the same report counters as the control. Comparing the two exports file by file (with the output folder's name, which is the source's name, replaced): 269 files each, none present in only one, 61 differing, namely the root `folder.json` and the 60 `metadata.json` files. The only differing fields were `source_file` (60 files) and `root.source.name`, `root.source.sha256`, `root.source.size_bytes` (the root). `source_file` holds the file name only (no path separator). No `message.md`, original body file or attachment differs.

**`v3-midcorrupt`.** Inventory and dry run are identical to the control's; the damage shows only in the export. Against the control: messages failed 0 to 1 (envelope messages 60 to 59), planned attachment files 84 to 78, attachments extracted 78 to 69, attachments failed 1 to 4, attachments not extracted 6 to 9, inline `cid:` links 47 to 41, files written 269 to 258. The three added failures are `export_pst_attachment_read_error` lines with `reason=data_read_failed`: one `InvalidBlockCrc`, two `InvalidBlockSize`. The export exited 0 and printed one warning, for the failed message.

**`v1-trunc50` and `v4-hdrcorrupt`** are refused with exit 1 and four lines on standard error, and nothing on standard output. The header error names the field (`Invalid HEADER dwMagic`); the truncation error was only `failed to fill whole buffer`.

**Three findings, and the change for each (plan decision 23, `db68156`, 504 tests, CI green).** The control already has one failed attachment, and it exited 0 with no warning (only failed messages warned). A mid-file export exits 0 although data is lost. The truncation message did not say what was wrong. The changes: a failed attachment now warns; `--fail-on-loss` exits 3 after the archive is written when something is missing; an unexpected end of file adds the line "the input file ends before the structure it declares; it may be truncated".

**Rerun after `db68156`** (same five inputs, same SHA-256 values): exit statuses, classes and file counts unchanged, harness problems 0. Standard error lines: the control, `v2-trunc99` and `v3-midcorrupt` exports each gain the attachment warning (control 0 to 1, `v2-trunc99` 0 to 1, `v3-midcorrupt` 1 to 2); `v1-trunc50` goes from 4 to 5 lines in all three modes (the added truncation line, with the original messages kept below it as numbered causes); `v4-hdrcorrupt` stays at 4.

**`0.1.49` (`e86e506`, 2026-12-16)** widens `--fail-on-loss` to input that was not exported and folders that hold less than they say, and documents the source name in the tree hash. The harness was not rerun for that release, and no run in this section used `--fail-on-loss`.

**A sweep and `--fail-on-loss` on the tester (2026-12-16, `-Count 50`).** The owner ran the harness as committed in `222cf54` (it does not print the binary's version). The five inputs had the SHA-256 values in the table above. With `--fail-on-loss` the export exited 3 for `v0-control`, `v2-trunc99` and `v3-midcorrupt`, and 1 for the two refused inputs; this is the expected result, since the control itself holds one failed attachment. The sweep repeated the mid-file damage with seeds 43 to 92 (150 runs: inventory, dry run, export). The seed changes only the random bytes written; every seed overwrites the same three ranges (25%, 50% and 75% of the file), so this is one damage location set with 50 fills, not 50 damage patterns. Results: every run exited 0, the longest took 2.3 s, no seed was kept for investigation, the source SHA-256 was unchanged, and the harness found 0 problems. In `sweep.csv` all 50 exports wrote 2 lines to standard error, one more than the control, so each reported something beyond the control's failed attachment (consistent with seed 42's failed message; the line count does not say what). The sweep ran no export with `--fail-on-loss` and its summary counts no failed messages or attachments.

**The sweep with varied offsets (2026-12-17, `-Count 50`).** The owner ran the harness as committed in `f2ce782` (binary version not recorded). The five inputs had the SHA-256 values in the table above, and `v3-midcorrupt` gave what it gave before (1 failed message, 4 failed attachments, 258 files written). Seeds 43 to 92 each overwrote three 4,096-byte ranges at seed-chosen offsets: 50 distinct offset sets. All 150 runs exited 0, the longest took 1.6 s, no seed was kept for investigation, the source SHA-256 was unchanged, and the harness found 0 problems. All 50 exports reached the export summary; none was refused. The control had 0 failed messages and 1 failed attachment. 49 of the 50 exports had more failed messages or attachments than the control, and the 50th equalled it. Pairs of (failed messages, failed attachments) with the number of exports: (0, 1) 1; (0, 2) 1; (0, 3) 3; (0, 4) 9; (0, 5) 6; (0, 6) 3; (0, 10) 1; (0, 11) 1; (1, 2) 1; (1, 3) 8; (1, 4) 7; (1, 10) 1; (2, 1) 1; (2, 2) 2; (2, 3) 3; (3, 3) 1; (6, 4) 1. So 25 exports lost at least one message (up to 6) and failed attachments ranged from 1 to 11. These exports ran without `--fail-on-loss`, which is why all 50 exited 0 although 49 lost something; the flag's exit 3 was checked on the five fixed inputs only, not in the sweep.

### What this does and does not show

It shows that on this fixture a truncated, a partly overwritten and a header-corrupted copy are each refused or exported without a panic, a hang or a leak; that loss from block damage is counted and itemized, so that every counter change reconciles with the control; and that the removed tail of `v2-trunc99` cost nothing. It does not show: which structure each sweep range hit (not recorded; 12,288 bytes of 24,396,800 per seed, so mostly data blocks); that a failed count equals what a perfect reader would lose; a per-seed reconciliation of the other counters against the control; damage in ranges longer than 4,096 bytes; an ANSI, an encrypted or a non-Latin file; a file larger than 24 MB.

**Open after this section.** Nothing from the harness; the plan lists what remains of M4h.

## ANSI PST refusal (2026-12-18)

The owner's run on Windows with `tools/ansi-refusal-run.ps1` (commit `8f47795`; the harness does not print the binary's version, and the run was made on the build with the patch applied, before the commit). The input is one ANSI PST (Outlook 97-2002 format, header version 14) from the bslater/bodu samples (`sample2.pst`, copied as `pstsdk-sample2-ansi-wVer-14.pst`; Apache-2.0; provenance in that repository's `NOTICE.md`): 271,360 bytes, SHA-256 `1c029b3375a0b6c3cd0e7944885858cca3b0789d63c5d9abfca1b5ca4df6d25a`. The file is outside the repo (`_NOTES/`). The harness copies it, runs `tsp` on the copy in three modes with a 120-second timeout, and prints exit statuses, line counts and booleans only.

| Mode | Exit | Class | Seconds | Stdout lines | Stderr lines | Leak | Panic | Left on disk |
|---|---|---|---|---|---|---|---|---|
| inventory | 0 | ok | 1.00 | 45 | 0 | no | no | n/a |
| `--dry-run` | 0 | ok | 0.10 | 55 | 0 | no | no | 0 |
| export | 2 | refused | 0.10 | 0 | 1 | no | no | 0 |

Findings 0; the source's SHA-256 was unchanged. The fixture test `an_ansi_pst_fixture_is_refused`, run with `TSP_ANSI_PST` set to the file (debug build), passed.

### What this does and does not show

It shows that on this one ANSI PST the export is refused with exit status 2 (`AnsiPstRefusal`), with nothing on standard output, a one-line message on standard error that names no file, and no output directory or `.tsp-tmp` left; that inventory and `--dry-run` do not crash, panic, hang or leak on it; and that a dry run writes nothing. It also shows that they exit 0, so a dry run plans an export that is then refused (plan decision 23). It does not show: that the inventory or plan counts are right (nothing was compared with another reader); another ANSI PST, header version or producer; non-Latin text in an ANSI PST; or an ANSI read path in the export, which does not exist.

**Open after this section.** None from this run; decision 23 was decided as (b) and run, see "ANSI PST dry-run refusal" below.

## ANSI PST dry-run refusal (2026-12-18)

The owner's run on Windows of the same harness, `tools/ansi-refusal-run.ps1`, on the build with decision 23 (b) applied: `--dry-run` calls the export's own `open_unicode_pst` first, so it refuses an ANSI PST as the export does (plan v4.46). The harness now expects the dry run, like the export, to exit 2 with nothing on standard output and nothing left on disk. The input is the file of the previous section: 271,360 bytes, SHA-256 `1c029b3375a0b6c3cd0e7944885858cca3b0789d63c5d9abfca1b5ca4df6d25a`. The harness does not print the binary's version or record the commit; the run was made before the change was committed.

| Mode | Exit | Class | Seconds | Stdout lines | Stderr lines | Leak | Panic | Left on disk |
|---|---|---|---|---|---|---|---|---|
| inventory | 0 | ok | 0.60 | 45 | 0 | no | no | n/a |
| `--dry-run` | 2 | refused | 0.10 | 0 | 35 | no | no | 0 |
| export | 2 | refused | 0.10 | 0 | 35 | no | no | 0 |

Findings 0; the source's SHA-256 was unchanged. The refusal text check (`ANSI-format PST`) passed for both refusing modes. The fixture test `an_ansi_pst_fixture_is_refused_by_the_dry_run` (new) and `an_ansi_pst_fixture_is_refused` pass with `TSP_ANSI_PST` set; the first fails when the change is reverted (Linux run, a different copy of an ANSI PST of the same size, so not this file's result).

### What this does and does not show

It shows that on this one ANSI PST the dry run and the export are refused alike (exit 2, nothing on standard output, nothing left on disk, no leak, no panic), and that inventory still exits 0 with 45 lines, unchanged from the previous run. The stderr line count is 35 for both refusals against 1 for the export in the previous run; the harness does not record the environment, and standard error carries a backtrace when `RUST_BACKTRACE` is set (a Linux run with it set to `short` printed 15 lines for each), so the count is not a change in the message; the leak check found no file or directory name in it. It does not show: another ANSI PST, header version or producer; that a Unicode PST's dry run is unchanged on real data (the unit tests cover it; the `crkb.pst` and tester dry runs wait for M4j); or the right inventory counts of an ANSI PST.

**Open after this section.** None from this run.

## M4j and M4h final-build runs on v0.1.50 (2026-12-19)

Plan decisions: the M4h and M4j gates (plan v4.49) and the owner's decision of 2026-12-19 that M4j closes on this build for the runs (decision 24). The owner's runs on Windows, run order R0 to R6, with the binary built from commit `4cc6f3b6817e4d5795dcb57c9ec2b16665e222b5` (tag `v0.1.50`, `Cargo.toml` 0.1.50). All figures are counts, sizes, times and hashes from the export reports and the scripts named; nothing here carries a name, a path, or a subject from the real mailbox.

**Inputs.**

- Binary SHA-256 `7f09e07115259148146f1bf2602aaca5c9dc4257f3ce309ace381245a613a87b`; `rustc 1.99.1`; 502 tests pass and 1 is ignored; about 354 GB free on `C:`; PowerShell 7.7.1 on Windows NT 10.0.26300.0.
- `RUST_BACKTRACE=short` in the owner's console, unset for R5 and R6 (it changes only the length of standard error; see the ANSI rows).
- The scripts are those of commit `917e595113a09e3daae2160bbfb4c855987258db` (`main`, a tools-only commit after the tag; the tag stays on `4cc6f3b`; CI green). That commit fixes one line of `tools/reconcile-attachments.ps1`: it read `counts.attachments_not_extracted`, which `v0.1.47` renamed `attachment_files_not_written`, so the script was stale from `v0.1.47` until then (plan v4.49, item 5).
- Fixtures: the `.msg` corpus `msgs`, 39 files (34 `.msg`, 3 `.png`, 2 `.txt`), manifest SHA-256 `aeaa11bf0f80fd7e0ffcd6fa324794cfa0cd0353ed897903ba6deb929c91a10d`; `tsp-tester.pst`, 24,396,800 bytes, SHA-256 `611623674e3083781dd3bd012ecfbe3793141fd234304c944d01e3bab1f23324`; `crkb.pst`, SHA-256 `30fc776b7dfb731765aa6e2d4df0b4b1a074d4ac34dd2f838e26affd2ca217aa` (the file of the decision 21 section).

### The three exports

Each input was exported fresh, exported fresh again to a second directory of the same root length, and exported a third time over the first (the repeat, with `--overwrite`). The tree hash is the `export_tree_sha256` of the report and depends on the source's name, size and SHA-256 and on the root length as well as on the tool version, so none of these hashes is compared with a hash of another version or root length.

| | `.msg` corpus | `tsp-tester.pst` | `crkb.pst` |
|---|---|---|---|
| source name | `msgs` | `tsp-tester.pst` | `crkb.pst` |
| output root, units | 12 | 25 | 17 |
| `export_tree_sha256`, fresh, second fresh and repeat | `726df996854c03809f2db72ee6737e2dbcd6761f8b88c06684471336df0707dc` | `5ecd3193ce1f7d8f544b4e51c9edabbba4c68ee7d3e8bd4cc7c96a17cdaeddba` | `fc91df33fb8bd82e5a566ab2b920e49166e408a8aed8e43243443b162d942b04` |
| files written: fresh; second fresh; repeat | 217; 217; 0 | 269; 269; 0 | 28,222 in the tree; 0 written on the repeat |
| plan: messages; attachment files; embedded messages | 34; 34; 3 | 60; 84; 0 | 6,508; 7,016; 0 |
| plan: longest relative path, units; gate violations | 181; 0 | 228; 0 | 241; 0 |
| exported: attachments extracted; embedded messages | 32; 3 | 78; 0 | 7,016 files reconciled; 0 |
| failed: messages; attachments | not recorded | 0; 1 | 0; 0 |
| content duplicate groups; messages | 4; 8 | 15; 35 | 541; 1,212 |
| `content_sha256` recomputed (`check_content_hash_study.py --verify`) | not run | 60 equal | 6,508 equal |
| `cid:` links (`verify-cid-links.ps1`) | not recorded | 47, all resolving | 2,973 resolving; 2,630 inline |
| attachment records against files (`reconcile-attachments.ps1`) | not run | 84 records: 78 `extracted`, 3 `embedded_message_unsupported`, 2 `ole_object`, 1 `data_stream_missing`; 0 violations | 7,016 files, 5,991,077,209 bytes; 0 violations |
| against the `0.1.48` export of the same input | equal except the root `tool_version` | equal except the root `tool_version` | see below |

On `crkb.pst`: read-back mismatches 0 and messages failed 0 in all three exports; 5,722 attachment names came from the attachment object (decision 22); the dry run before the exports took 21.4 s and planned 6,508 messages and 7,016 attachment files, 0 embedded messages, longest path 241, 0 gate violations.

| `crkb.pst`, root 17 units | Seconds | Files written |
|---|---|---|
| dry run | 21.4 | 0 |
| export, fresh | 222.6 | 28,222 |
| export, second fresh | 252.6 | 28,222 |
| repeat over the first | 852.5 | 0 |

The first export's peak working set was 111 MB and its peak paged memory 107 MB (`measure-peak.ps1`). The times are one machine on one day; earlier recorded runs of the same file were 225.2 to 337.5 s fresh and 919.2 s for a repeat (plan decision 19, where the repeat time was dropped as a gate), at other builds.

**Against `0.1.48` on `crkb.pst`.** The owner's `Compare-Tree` console function (its second version; `tools/compare-trees.ps1` is made from it) compared this export with the `0.1.48` export of the same file at the same root length, rerun with `-LiteralPath`: `files_old=28222`, `files_new=28222`, `only_old=0`, `only_new=0`, `differing_other_than_root=0`, `unhashed=0`, `root_differs_only_in_tool_version=True`. In the first run, with the function's first version, `Get-FileHash` raised six errors on file names that contain brackets and such a file counted as equal; its result is not used. The `0.1.48` export is the one Classic Outlook was compared with in the decision 21 section, so that comparison covers this export through byte equality and was not repeated.

**Repeated with the script (2026-12-20).** `tools/compare-trees.ps1` (PowerShell 7.7.1 on Windows) compared the `0.1.50` export of each input with its `0.1.48` export, each pair at the same root length, passing the archive directory inside `--out`. All three print `only_old=0`, `only_new=0`, `differing_other_than_root=0`, `unhashed=0`, `root_state=tool_version_only` and `result=pass`:

| Input | `files_old` = `files_new` |
|---|---|
| `.msg` corpus | 217 |
| `tsp-tester.pst` | 269 |
| `crkb.pst` | 28,222 |

The comparisons of the `.msg` corpus and the tester with `0.1.48` that the table above reports are therefore backed by the script, and the `crkb.pst` one is repeated. A first attempt that passed the `--out` directories instead of the archive directories reported `root_state=missing` and 1 file differing; the script now stops with exit status 2 in that case.

### The `.msg` corpus: the five verify modes (R1 and R2)

The corpus test and both ANSI fixture tests passed. `--verify`, `--verify-envelope`, `--verify-deencap`, `--verify-bodies` and `--verify-attachments` all printed 0 for every mismatch counter except `rtf_decompressed_bytes_mismatch=1` (delta -1, the known `msg_parser` dictionary divergence). `--verify` scanned 29 files (it is not recursive and skipped the 3 subdirectories); the other four modes scanned 34; every mode had 0 open errors. The 39 files exported as 34 messages and 3 embedded messages.

### Consent matrix on the `.msg` export (M4h)

Run on the `.msg` export with tree hash `726df996…07dc`.

| Case | Exit | Class |
|---|---|---|
| `n` at the prompt | 2 | `prompted_declined` |
| `y` at the prompt | 0 | `prompted_accepted` |
| standard input redirected | 2 | `non_interactive_declined` |
| `--overwrite` | 0 | `overwrite_flag` |
| a target `tsp` did not create | 2 | `refused_target_not_owned` |

After the refusal only the stray file was left, and no `.tsp-tmp` remained after any refusal. The tree hash was `726df996…07dc` again after each run that wrote.

### ANSI refusal, damaged input and the split check (R5)

With `RUST_BACKTRACE` unset, on the ANSI fixture of the two earlier sections (`1c029b33…d25a`): inventory exit 0 with 45 lines; `--dry-run` and export exit 2 with 1 line each on standard error (35 with `short`); Findings 0. `tools/damaged-pst-run.ps1` on `tsp-tester.pst`: the fixed-offset results as on 2026-12-15 to 2026-12-17, and a sweep of 50 seeds (43 to 92), 150 runs, all `ok`, the longest 2.5 s, 49 of 50 above the control, Findings 0. `tools/verify-split.ps1` printed IDENTICAL on the default, verify and PST outputs (1 ignored line).

### PST embedded messages in the root counts

On `tsp-tester.pst` the root `counts.embedded_messages_not_extracted` is 0 while 3 attachment records say `embedded_message_unsupported`. This is how the counter is defined: it is the planned embedded messages minus those written, and a PST plan holds none (the planner cannot open the attachment, so it plans a plain file; the dry run counts it as `source_embedded_attachments_not_opened`). The 3 are in `counts.attachment_files_not_written`, which is 6: 3 embedded, 2 `ole_object` and 1 failed (`data_stream_missing`). The owner chose documentation only (plan decision 25); no code or archive byte changed.

### What this does and does not show

It shows that on the final `0.1.50` build each of the three inputs exports to one tree hash on a fresh export, a second fresh export and a repeat; that the repeat writes nothing; that the `.msg` corpus and the tester equal their `0.1.48` exports except for the version, and `crkb.pst` does file by file; that every recorded attachment and `content_sha256` of the two PSTs matches its file; that the five consent outcomes behave as designed on a real export; and that the dry run of the 6.5 GB PST takes 21.4 s, which closes the dry-run-time item of decision 22. It also shows that the 35-line standard error of the ANSI refusal came from `RUST_BACKTRACE`.

It does not show: a full disk (never tried); the refusal of a target that holds an export of a different source (`refused_target_source_mismatch`) run by hand on this build; a new Outlook comparison (the Outlook result for `crkb.pst` carries over only through byte equality with the `0.1.48` export, and the tester and the `.msg` corpus were not compared with Outlook at this build); equality across output roots of different length, other machines or other volumes; peak memory of a second export or of the repeat; read-back mismatch and `cid:` counts for the `.msg` corpus, which were not recorded; a baseline tag for `verify-split.ps1`; and anything that an archive read-back verifier would check (messages, attachments by status and entries missing from a `folder.json` read from the archive), which does not exist yet. The corpus and both PSTs come from one producer; the ANSI result is still one file.

**Open after this section.** The archive read-back verifier and the review protocol for private content (M4j; to be built as `0.1.51`, with a short subset of these runs repeated); a full-disk run; the source-mismatch refusal by hand; the BSD-3-Clause notice, needed only if a binary is attached to a release.

## The archive read-back verifier on Windows (v0.1.51, 2026-12-21)

**Build and inputs.** `main` at `37220a3` (CI green on Ubuntu and Windows), `cargo build --release`, run by the owner on Windows. `--verify-archive` was run on three archives: fresh `0.1.51` exports of the `.msg` corpus (root 12 units, 217 files written, 0 read-back mismatches) and of `tsp-tester.pst` (root 25 units, 269 files written, 0 read-back mismatches), and the existing `0.1.48` export of `crkb.pst`, which also tests a `0.1.51` verifier on an older archive. Fresh exports were needed because the verifier reads archives, not sources. Counts only.

| Archive | Written by | Folders | Messages | Embedded | Records extracted / not / failed | `content_sha256` checked | Plan count differences | Violations | Exit |
|---|---|---|---|---|---|---|---|---|---|
| `.msg` corpus | 0.1.51 | 3 | 34 | 3 | 35 / 2 / 0 | 37 | 0 | 0 | 0 |
| `tsp-tester.pst` | 0.1.51 | 10 | 60 | 0 | 78 / 5 / 1 | 60 | 0 | 0 | 0 |
| `crkb.pst` | 0.1.48 | 35 | 6,508 | 0 | 7,016 / 0 / 0 | 6,508 | 0 | 0 | 0 |

For every archive 0 messages failed, 0 foreign files, 0 `content_sha256` mismatches. The tester's 5 records not extracted are 3 `embedded_message_unsupported` and 2 `ole_object`, and its failed record is 1 `data_stream_missing`; the `.msg` corpus's 2 are `ole_object`. The re-derived root counts equal the recorded ones on all three, including the tester's `attachment_files_not_written` 6 and `embedded_messages_not_extracted` 0 (plan decision 25).

**Tree hash.** The verifier's `verify_archive_tree_sha256` equals the export's own `export_tree_sha256` for the `.msg` corpus (`961738517aa5162cf09c0b894ead71f16f4993f8ffff4df7f98cfdde7dacbb8a`) and for the tester (`925ecef9fb53b4a6e0d0eb7702f27d4db5fe24746de0a1507c6ab63a85334f3f`). These differ from the `0.1.50` hashes only because the root `folder.json` records `tool_version`. For the `0.1.48` export of `crkb.pst` the verifier printed `9b8e0fbca063aed8b3933a16cee6730f042c6f707c774cddd03935b06c8f1728`; no earlier hash of that export was recorded.

**Cost on `crkb.pst` (6.5 GB, 28,222 files).** `measure-peak.ps1` on the verifier: exit 0, 181.2 s, peak working set 23 MB, peak paged memory 19 MB (the `0.1.50` export took 222.6 s with 111 MB and 107 MB). One machine, one run.

**Repeat and mutation.** Two runs on the tester archive printed identical output (0 differing lines). On a copy of the tester archive, deleting one extracted attachment file gave exit 4, `verify_archive_violation class=file_missing count=1` at position `1.1.a0`, and `verify_archive_violations=1`; nothing else changed. The corpus-gated test `fixture_corpus_export_verifies_clean` passed on the `.msg` corpus; the test exported it at root 63 units and got the same tree hash (`961738…bb8a`) as the 12-unit export, which is one corpus and does not change the caveat on output roots of different length.

**Unchanged export.** `compare-trees.ps1` of the `0.1.50` archives against the `0.1.51` ones: `.msg` corpus 217 files each, tester 269 files each, 0 on one side only, 0 differing except the root `folder.json`, 0 unhashed, root state `tool_version_only`, result `pass`, exit 0. The `0.1.51` code writes the same archive as `0.1.50`.

**Cross-checks with the independent scripts** (all on the same archives):
- `check_content_hash_study.py --verify`: tester 60 records equal (15 duplicate groups, 35 messages), `crkb.pst` 6,508 equal (541 groups, 1,212 messages), 0 different, 0 checks failed. This agrees with the verifier's `content_sha256` count.
- `verify-cid-links.ps1` on the tester: 60 `message.md` files, 47 links to attachments, 47 resolving, 47 equal to the metadata's rewritten total, 0 gate violations. Not run on the other two.
- `reconcile-attachments.ps1`: tester 84 records, 25,293,058 bytes, 0 violations; `crkb.pst` 7,016 records, 5,991,077,209 bytes, 0 violations. **On the `.msg` corpus it printed `reconcile_gate_violations=4`**: 3 `reconcile_extracted_file_missing` and 1 `reconcile_root_extracted_mismatch` (33 extracted records against the root's 32). The corpus has 3 embedded messages. The script tests every extracted record's file with `-PathType Leaf` (line 92), and an embedded-message record names a directory, so the 3 are not missing files; 33 is 30 by-value files in top-level messages plus those 3 records, and the root's 32 also counts the 2 by-value files inside embedded messages, which the script does not visit. The verifier, which follows embedded messages, reports 0 violations and re-derives 32. The script had been run only on the tester and `crkb.pst`, which have no embedded messages; it is not changed, and `tools/README.md` says not to use it on an archive with embedded messages.

**What this does and does not show.** It shows that on these three real archives the verifier finds 0 violations, that its counts, its tree hash and its `content_sha256` agree with the export report and with two independent scripts, that it fails with the right class and exit status when a file is removed, that it is repeatable and writes nothing, that it reads a `0.1.48` archive, and that it needs 23 MB for a 6.5 GB archive. It does not show: any status rule on a real failed message, a message past the nesting cap or an embedded message that could not be opened (none of the three archives has one, so those rules are exercised only by the synthetic tests); the three reasons added at `1.0` that no real file exercises; messages with status `partial` (the count was not recorded); a `0.1.51` export of `crkb.pst` (its archive is the `0.1.48` one; a fresh export was not repeated, per decision 24); `message.md` against `metadata.json`; a second producer; and anything about the verifier on another machine or volume.

## Review by eye of private content (M4j, 2026-12-29)

[review-protocol.md](review-protocol.md) run once by the owner on Windows. **Sampled, not reviewed:** 20 items in 13 distinct message directories, from three archives (the `.msg` corpus and tester exports at `0.1.51`, the `crkb.pst` export at `0.1.48`), with copies of the sources.

Sampled review. Export tool_version: 0.1.48, 0.1.51. Archives: 3. Protocol commit: 564b109.

| Check | Sampled | pass | fail | not_checkable | no_instance | Defects |
|---|---|---|---|---|---|---|
| 1 | 3 | 3 | 0 | 0 | 0 | none |
| 2 | 3 | 3 | 0 | 0 | 0 | none |
| 3 | 3 | 3 | 0 | 0 | 0 | none |
| 4 | 3 | 3 | 0 | 0 | 0 | none |
| 5 | 2 | 2 | 0 | 0 | 0 | none |
| 6 | 3 | 3 | 0 | 0 | 0 | none |
| 7 | 3 | 3 | 0 | 0 | 0 | none |

Blocking failures: 0.

Tree hashes (`verify_archive_tree_sha256`), in the order above:

- `961738517aa5162cf09c0b894ead71f16f4993f8ffff4df7f98cfdde7dacbb8a`
- `925ecef9fb53b4a6e0d0eb7702f27d4db5fe24746de0a1507c6ab63a85334f3f`
- `9b8e0fbca063aed8b3933a16cee6730f042c6f707c774cddd03935b06c8f1728`

**Verdicts changed after a recheck.** Four were first entered as `fail`. Three (check 4) had been judged from the wrong file or in viewers that do not load the archive's local images; all images displayed in a VS Code preview, offline, and each link resolved to a PNG or JPEG file. One (check 7) showed no difference from Classic Outlook on a second comparison of the same file.

**Departures from the protocol.** An online Markdown converter was used in one attempt at check 4, and the worksheet's `items.txt` (folder names and subjects, which the owner states hold nothing sensitive) was attached to an AI chat. The protocol now forbids online tools by name.

**Envelope values in the three archives** (counts): importance in the `.msg` corpus 0: 1, 1: 36; tester 0: 7, 1: 53; `crkb.pst` 1: 6,496, 2: 12. Sensitivity is absent or 0 in every message.
