# Build, run and CLI modes

*Moved unchanged from `README.md` (section "Build and run; Modes; Password-protected PSTs (v0.1.39)") at tag `v0.1.46`; the README is now a one-page summary.*

## Build and run

```
cargo run --release -- .\sample.pst
cargo run --release -- .\folder-of-msgs\
cargo run --release -- .\sample.msg
cargo run --release -- --verify .\folder-of-msgs\    # differential check against msg_parser + structural gates
cargo run --release -- --verify .\sample.msg
cargo run --release -- --verify-envelope .\folder-of-msgs\   # envelope (subject, sender, recipients) vs msg_parser
cargo run --release -- --verify-envelope --recursive .\folder-of-msgs\   # ... including subdirectories
cargo run --release -- --verify-deencap .\folder-of-msgs\    # RTF de-encapsulation vs msg_parser's html_from_rtf (M4e-1)
cargo run --release -- --verify-deencap --dump-deencap .\dump .\folder-of-msgs\   # also write both HTML strings and the RTF per message to .\dump
cargo run --release -- --verify-bodies .\folder-of-msgs\   # M4e-2c: does the Markdown keep every visible word of the HTML, in order? (counts only)
cargo run --release -- --verify-bodies --recursive --dump-bodies .\words .\folder-of-msgs\   # also write the two word lists of each message with a difference to .\words
cargo run --release -- --verify-attachments .\folder-of-msgs\   # M4f-2c: are the extracted attachment bytes the ones msg_parser sees? (counts only)
cargo run --release -- --verify-attachments --recursive .\folder-of-msgs\   # ... including subdirectories
cargo run --release --features bakeoff -- --bakeoff-md --bakeoff-dump .\md .\dump   # M4e-0: HTML-to-Markdown bake-off over a --dump-deencap directory
cargo run --release -- .\sample.pst --out .\tsp-out --dry-run        # plan an export; print the naming census
cargo run --release -- .\folder-of-msgs\ --out .\tsp-out --dry-run
$s = Read-Host -AsSecureString "crkb password"                         # v0.1.39: the password of a password-protected PST (never an argument)
$env:TSP_PST_PASSWORD = [Net.NetworkCredential]::new('', $s).Password
cargo run --release -- .\protected.pst                                 # refused (exit code 2) unless TSP_PST_PASSWORD verifies
cargo run --release -- .\sample.msg --out .\tsp-out                  # export (.msg; a Unicode .pst too since v0.1.41)
cargo run --release -- .\folder-of-msgs\ --out .\tsp-out --overwrite
```

`cargo test` runs the unit tests: classification, decoding (including the `PT_STRING8` code page chain and synthetic ANSI `.msg` fixtures built at test time), counters, every verify-comparison outcome, the structural gates, the naming and planning rules (including property tests), the body pipeline (selection, preprocessing, padding, loss, and the real converter), the archive renderers (against committed golden files in `tests/golden/`, including an envelope-rich message), the envelope comparison rules, the body-form reader, and the export writer (against synthetic `.msg` files built at test time, including native-HTML, RTF-only, failure cases, and by-value attachments: large, empty, duplicate-named, unnamed, with missing data, and by other methods, with their `cid:` links rewritten; and the stager's chunked copy of a stream, which must equal a whole-file add and survive short reads, an interrupt, an empty source, and a failing source).

One test is gated on a local corpus. Real `.msg` fixtures are deliberately not in this repository, so `fixture_corpus_verify_is_clean` runs only when `TSP_FIXTURE_DIR` points at a directory of `.msg` files, and otherwise skips with a note:

```
$env:TSP_FIXTURE_DIR = "C:\path\to\msgs"
cargo test fixture_corpus_verify_is_clean -- --nocapture
```

It asserts zero mismatches on every comparable field and zero on every structural gate, allowing exactly the documented RTF-dictionary divergence. Failure messages carry counts only, never content. (It covers `--verify`; `--verify-envelope` is run by hand.)

The memory gate's synthetic corpus comes from an ignored test: set `TSP_BIG_CORPUS_DIR` to a new directory and run `cargo test --release generate_a_large_synthetic_corpus -- --ignored`. `TSP_BIG_COUNT` (default 200) is the number of messages, `TSP_BIG_MB` (default 2) the size of each message's HTML and plain-text bodies, and `TSP_BIG_ATTACH_MB` (default 0, none) adds one by-value attachment of that many megabytes to every message (use a small `TSP_BIG_COUNT` with it, since each message carries its own copy). Measure with `measure-peak.ps1`: the peak working set should not grow with the message count or with the attachment size.

Input may be:

- a `.pst` file — full PST diagnostic (and `--dry-run`, and, since v0.1.41, `--out` to export a Unicode PST); a password-protected PST is refused unless its password is in `TSP_PST_PASSWORD` (see Password-protected PSTs below),
- a `.msg` file — MSG diagnostic through the custom MS-OXMSG parser,
- a directory — every `.msg` file directly inside it is scanned  
(non-recursive; skipped subdirectories are reported as  
`subdirectories_skipped`). With `--dry-run` or an export, a directory is instead handled **recursively**, mirroring its subdirectories as folders, down to 64 levels; directories below that are counted (`source_directories_beyond_depth_cap` in a dry run, `export_source_directories_beyond_depth_cap` in an export), not silently skipped.

Real PST/MSG fixtures are required to perform the behavioral portion of any milestone. No personal mail data is embedded in this repository.

CI (`.github/workflows/ci.yml`) runs format, check, clippy (`-D warnings`), test, and a release build on Linux and Windows, with `--locked`; `docs/CONTRIBUTING.md` defines the gate. It cannot exercise real PST/MSG parsing, because the fixtures are excluded from the repo, so the corpus-gated test and the fixture runs remain a manual step on a machine that has the fixtures.

## Modes

| Command | What it does |
|---|---|
| `tsp <input>` | Default diagnostic: PST input uses the PST path; `.msg` input uses the custom MS-OXMSG extraction path. |
| `tsp --verify <msg input>` | Differential verification: runs the custom extraction path and `msg_parser` (the oracle) over the same files and prints match/mismatch counts per field — never the values compared — followed by the custom path's structural gate counters and `structural_gate_violations`. When any gate is nonzero, a `structural_breakdown=follows` marker and the privacy-safe structural breakdown are printed as well, to make the violation triageable. |
| `tsp --verify-envelope <msg input>` | Envelope differential verification (M4d): compares the envelope the export writes (subject, sender name and email, the To/Cc/Bcc lists with each recipient's name and email) with `msg_parser`, field by field, and prints match/mismatch counts only. For each email it reports which of the custom path's two properties (`PidTagEmailAddress` or the SMTP address) equalled the oracle's string. Also prints presence counts for the fields `msg_parser` cannot supply (sent-representing, times, importance, sensitivity, conversation fields, transport headers). Scans a directory non-recursively. Cannot be combined with `--verify`, `--out`, or `--dry-run`. |
| `tsp --verify-deencap <msg input>` | De-encapsulation differential verification (M4e-1, complete: recognition and presence agree with `msg_parser`; every difference in the recovered HTML was traced to `msg_parser`): for each message, recognizes encapsulated HTML by the MS-OXRTFEX 10-token rule, recovers the HTML with the in-house de-encapsulator, and compares it with `msg_parser`'s `html_from_rtf()` in graded steps (identical, equal ignoring whitespace, equal ignoring whitespace and non-ASCII, same visible text, different), plus the recognition rule against the whole-document `\fromhtml1` search. Prints counts, flags, code page numbers, and byte-size differences only. Cannot be combined with `--verify`, `--verify-envelope`, `--out`, or `--dry-run`. |
| `--dump-deencap <dir>` | With `--verify-deencap`, writes for each message `NNN.custom.html`, `NNN.msg_parser.html`, and `NNN.rtf` (the decompressed RTF) into `<dir>`, where `NNN` is the message's position in the scanned list, so a pair can be compared locally. The directory must be new or empty. This is the only place message content goes; standard output stays content-free and no file name comes from the message. |
| `tsp --bakeoff-md [--bakeoff-dump <dir>] <dir>` | HTML-to-Markdown bake-off (M4e-0; first run 2026-10-10: no candidate failed, `htmd` default mode leads, and it was then chosen by the converter ADR). Needs a build with `--features bakeoff`, which compiles in the candidate converters (`htmd`, `html2markdown`, `html-to-markdown-rs`). Runs each over the `NNN.custom.html` files in `<dir>` (the `--dump-deencap` output) and a built-in set of synthetic cases, and prints content-free scores: panics, errors, nondeterminism, visible words missing, structure kept, noise left. `--bakeoff-dump` saves each candidate's Markdown locally for review. |
| `tsp --verify-bodies <msg input>` | Content-preservation check (M4e-2c; `v0.1.32`; 0 differences over the 31 HTML bodies of the corpus). For each message whose selected body is HTML (native, or recovered from the RTF) it runs the export's own preprocessing and conversion and compares, in order, the visible words of the HTML with the words of the Markdown. Prints counts only: words in each, words matched in order, words missing from the Markdown, extra words in it, Markdown syntax words excused, the messages with a difference (by position in the scanned list, with their missing, extra, and run counts), and `body_check_gate_violations` (0 expected). HTML words: the text outside tags after the production preprocessing, without the content of a closed `head`; entities decoded (a named entity outside the built-in table is counted, not guessed); block elements and `br` separate words, inline elements join them. Markdown words: link text kept, link destinations and image alt text and destinations dropped, backslash escapes undone. On both sides the emphasis and code characters (asterisk, underscore, tilde, backtick) and the invisible padding characters are removed from every word. Markdown syntax words (runs of hash, greater-than, hyphen, plus, vertical bar, colon, or equals characters, and ordered-list numerals such as `1.`) are excused only where they do not match the HTML's next word. The comparison is greedy and in order (window of 64 words), so a non-zero count is approximate and zero is exact. Cannot be combined with the other verify modes, `--out`, or `--dry-run`; `.msg` input only. |
| `--dump-bodies <dir>` | With `--verify-bodies`, writes `NNN.html.words.txt` and `NNN.markdown.words.txt` (one normalized word per line, `NNN` the message's position in the scanned list) for every message with a difference into `<dir>`, which must be new or empty. This is the only place message content goes. |
| `tsp --verify-attachments <msg input>` | Attachment payload differential (M4f-2c; `v0.1.35`; 30 of 30 matches on the corpus). For each top-level by-value attachment, hashes the bytes the export would write (through the export's own reader, in chunks) and compares the SHA-256 and length with `msg_parser`'s payload for the attachment at the same position in storage order. Prints counts only: attachments on each side, matches and mismatches, missing or unreadable streams, positions where the two disagree on the method, the same comparison with the order ignored, bytes matched, and `attachment_payload_gate_violations` (0 expected). Embedded messages are not opened. `.msg` input only; cannot be combined with the other verify modes, `--out`, or `--dry-run`. |
| `tsp <archive dir> --verify-archive` | Archive read-back verifier (v0.1.51, decision 26): checks an exported archive from the archive alone, writes nothing and needs no source. The input is the directory that holds the root `folder.json`. Prints counts only. Exit code 0 when there is no violation, 4 when there is at least one, 1 when the input is not an archive. Cannot be combined with `--out`, `--dry-run`, `--recursive` or another `--verify*` mode. See "The archive verifier" below. |
| `--recursive` | With `--verify-envelope`, `--verify-deencap`, `--verify-bodies`, or `--verify-attachments`, scans a directory input down to 64 levels instead of only its top level; directories below that are counted in `subdirectories_skipped`. |
| `tsp <input> --out <dir> --dry-run` | Plans an export of the input into `<dir>` without writing anything, and prints content-free counts (`plan_*` for the plan and its gates, `source_*` for facts about the source, `folder_identity_*` for PST folder identity availability). Shows how many names need sanitizing or shortening, how many collide, the longest planned path against the Windows budget (259 UTF-16 units), and whether any gate is violated. An ANSI PST is refused as by the export (exit 2, nothing written). |
| `tsp <msg, dir, or pst> --out <dir>` | Exports `.msg` or Unicode `.pst` input to `<dir>/<input name>/` (see Export below). Prints counts only (`export_*` keys, plus the plan keys). Exit code 0 on success (also when a message or attachment could not be read and is recorded as failed, with a warning on standard error), 2 when it refused and wrote nothing, 1 on an error, and 3 when `--fail-on-loss` was given and the archive was written but something is missing from it (see the flag). A Unicode `.pst` exports since v0.1.41 (see "Exporting a PST" below); an ANSI PST is refused with exit code 2, as is a protected one without its password (the export and `--dry-run`; inventory still opens an ANSI PST, see `limitations.md`). |
| `--overwrite` | Consent, without asking, to replace files that an earlier export by `tsp` generated and that this export would change. Without it, `tsp` asks (interactive terminal) or refuses with exit code 2 (not interactive). |
| `--no-source-hash` | Do not record the SHA-256 of the source in the archive root's `folder.json`. |
| `--fail-on-loss` | With `--out`: exit with code 3, after the archive is written and read back, when a message or attachment could not be read (each is recorded as `failed` and counted in `export_messages_failed` and `export_attachments_failed`), part of the input was not exported (`export_source_open_errors`, `export_source_directories_beyond_depth_cap`), or a folder held less than it says (`export_source_folder_count_shortfalls`). Without it such an export exits 0 and prints the matching warning on standard error. An attachment that is not extracted by design (an OLE object, a by-reference attachment) is not a failure. Cannot be combined with `--dry-run`. |
| `TSP_PST_PASSWORD` (environment variable) | v0.1.39: the password of a password-protected PST, read by the PST diagnostic, by `--dry-run`, and by the PST export (v0.1.41). A protected PST is refused (exit code 2, nothing on standard output) unless it is set and matches; an unprotected PST ignores it. Never printed, and there is no command-line option. See Password-protected PSTs below. |

The transitional `--oxmsg` (structural diagnostic) and `--extract` (alias of the default) flags were removed in M3g. Passing either is a command-line error.

## The archive verifier (`--verify-archive`, v0.1.51)

`tsp <archive dir> --verify-archive` starts at the root `folder.json`, follows every `children` list, reads every
`metadata.json`, and checks what the files say against each other and against the files on disk. It never reads the
source, writes nothing, and prints counts only: no name, path or value from the archive is printed, and a violation is
located by its position (`3.1` is the second child of the fourth child of the root; `.a2` after a position is the third
attachment record of that message). The directory is the one that holds the root `folder.json`, for example
`C:\o.tester\tsp-tester`.

```powershell
tsp C:\o.tester\tsp-tester --verify-archive
```

What it checks:

- **The tree.** `schema_version` is `1.0`, `kind` fits the place, `export_state` is `finished`, and no `.tsp-tmp` is left
  beside the archive. A directory that holds a `folder.json` or `metadata.json` but is not in its parent's `children`
  is a violation; a listed child without a directory is too. Other files (your own) are counted as `foreign_files` and
  are not violations.
- **Values.** Every closed-list value is in the registry (`src/vocab.rs`, tested against section 10 of the schema
  document), and `status_reasons` follow the registry's order.
- **Status rules** (schema section 8). A `failed` message has exactly `message_unreadable` and null sections; a message
  at the nesting cap has exactly `embedded_depth_capped` and holds only `metadata.json`; `complete` has no reasons and no
  attachment that was not extracted; `attachments_not_extracted` equals the number of such records and the reason
  `attachments_not_extracted` is present exactly when it is above zero.
- **Files.** Every recorded attachment file and kept body form (`body.html`, `body.rtf`, `body.txt`) exists with the
  recorded size and SHA-256; `message.md` exists; nothing in `attachments/` or beside `metadata.json` is unrecorded.
- **`content_sha256`.** Recomputed from the JSON of each message (schema section 9), by code that does not use the
  writer's types, and compared with the recorded value.
- **Counts against the plan.** The root `counts` are compared with counts re-derived from the tree. `folders`,
  `messages`, `messages_failed`, `attachments_extracted` and `embedded_messages_extracted` are exact. For
  `attachment_files_not_written` and `embedded_messages_not_extracted` the rule is: a record that was not extracted
  counts as an embedded message not extracted when its reason is `embedded_unreadable` or `embedded_depth_capped`, and
  as a file not written otherwise. The attachments inside an embedded message that could not be opened are not in the
  archive, so a difference there is reported, not adjusted. `associated_items_skipped` cannot be derived and is printed
  as recorded.
- **The tree hash.** `verify_archive_tree_sha256` is the hash of the files `tsp` wrote (the formula of the export's
  `export_tree_sha256`), so it can be compared with the hash of the run that wrote the archive.

Output keys: `inventory=privacy_safe`, `input_kind=archive_verify`, `archive_schema_version`, `archive_tool_version`,
`archive_export_state`, `archive_source_kind`, `folders_found`, `messages_found`, `messages_complete`,
`messages_partial`, `messages_failed`, `embedded_messages_found`, `attachment_records_extracted`,
`attachment_records_not_extracted`, `attachment_records_failed`, one `verify_archive_attachment_reason reason=<r>
count=<n>` line per reason, `attachment_files_checked`, `attachment_bytes_checked`, `body_files_checked`,
`foreign_files`, `content_hash_checked`, `content_hash_mismatch`, `plan_counts_mismatch` with one
`verify_archive_count_mismatch field=<f> recorded=<a> found=<b>` line for each difference,
`associated_items_skipped_recorded`, `verify_archive_tree_sha256`, one `verify_archive_violation class=<c> count=<n>`
line per class found, up to 20 `verify_archive_at class=<c> position=<p>` lines, and `verify_archive_violations=<n>`.
Only strings that are in the registry, or a short version-like token, are printed from the archive.

The violation classes (closed; a test compares this list with the code):

| Class | Meaning |
|---|---|
| `file_missing` | a file the archive records or requires (`folder.json`, `metadata.json`, `message.md`, an attachment, a kept body form) is not there |
| `file_size_mismatch` | a recorded file has another size than its record says |
| `file_hash_mismatch` | a recorded file has the recorded size and another SHA-256 |
| `file_not_recorded` | a file or directory in `attachments/`, or a body form beside `metadata.json`, that no record names |
| `entry_not_listed` | a message or folder directory that its parent's `folder.json` does not list |
| `listed_entry_missing` | a child that a `folder.json` lists, or an extracted embedded message, has no directory |
| `metadata_unparseable` | a `metadata.json` is not a JSON object |
| `folder_unparseable` | a `folder.json` is not a JSON object |
| `schema_version_unsupported` | a file's `schema_version` is not `1.0` |
| `value_outside_vocabulary` | a closed-list value is not in the registry |
| `status_inconsistent` | a status, reasons, record fields or kind contradict each other or their place |
| `attachment_count_field_mismatch` | `attachments_not_extracted` is not the number of records that were not extracted |
| `content_hash_mismatch` | `content_sha256` is not the hash of the message's own record |
| `counts_mismatch` | the root `counts` differ from the counts re-derived from the tree (the fields are named in `verify_archive_count_mismatch` lines) |
| `export_state_not_finished` | the root's `export_state` is `in_progress` |
| `staging_left_over` | a `.tsp-tmp` directory is beside the archive |

What it does not prove: that the archive matches its source (the dry run and `compare-trees.ps1` do that), that
`message.md` matches its `metadata.json` (no hash of `message.md` is recorded), or that a `cid:` rewrite resolves
(`tools/verify-cid-links.ps1` does). It shares `src/vocab.rs` with the writer, so the closed lists are not an independent
check; the independent checks are `tools/check_content_hash_study.py --verify` for `content_sha256` and
`tools/reconcile-attachments.ps1` for the attachment records.

## Password-protected PSTs (v0.1.39)

A PST can carry a password. In the format that password is not encryption: MS-PST stores a CRC-32 of it in `PidTagPstPassword` on the message store and says an implementation must enforce the check, but the password is not used as a key and the data can be read without it. Since v0.1.39 `tsp` enforces the check, in the diagnostic and in `--dry-run`, and since v0.1.41 in the PST export (the same function):

- Right after opening the store it reads `PidTagPstPassword` (0x67FF). Absent or zero means unprotected, and nothing changes.
- A protected PST needs its password in the environment variable `TSP_PST_PASSWORD`. There is no command-line option, so the password does not appear in a process list or a shell history. Without it, or with a wrong one, `tsp` refuses with exit code 2 (the status of any refusal: it understood the input, declined to proceed, and the caller can fix the cause) and prints nothing on standard output. Any other failure, such as a PST that does not open, exits 1. An unprotected PST ignores the variable.
- The check compares the stored value with a CRC-32 of the password's bytes (reflected polynomial 0xEDB88320, initial value 0, no final XOR). The MS-PST pages do not state this scheme; it was found against a real protected PST, where exactly one of 16 candidates matched.
- Only ASCII passwords are verified. A password with another character is refused with its own message, because the encoding Outlook used for it is not verified.
- The password and the stored hash are never printed, logged, or put in an error message. The report gains one line, `pst_password=`: `none` for an unprotected PST, `verified` when the password matched, and `not_applicable` in a `.msg` dry run.
- This is conformance with the format, not security: any tool that skips the check can read the file. A PST whose header marks its data as encrypted by Windows Information Protection (`bCryptMethod` 0x10) is a different case: `outlook-pst` does not know that method, so such a file fails to open with a generic error, and no password changes that.

```powershell
$s = Read-Host -AsSecureString "crkb password"
$env:TSP_PST_PASSWORD = [Net.NetworkCredential]::new('', $s).Password
tsp .\protected.pst
Remove-Item Env:TSP_PST_PASSWORD
```

The decisions are recorded in `ADRs/pst-password-protection.md`.
