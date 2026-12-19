# tools/

Two kinds of script live here. Every script prints counts and structural facts only, never message content.

## Documentation tools (stdlib Python; run from the repo root; no fixtures needed)

| Script | What it does | Run |
|---|---|---|
| `docs_check.py` | Relative links resolve, the crate version is named in `CHANGELOG.md` or `docs/status.md`, the README stays within its one-page word budget, cited paths and scripts exist | `uv run tools/docs_check.py` |
| `adr_check.py` | Checks every ADR against `ADRs/_README.md` and `ADRs/adr-template.md` | `uv run tools/adr_check.py` |
| `gen_module_table.py` | Builds `docs/modules.md` from each module's own `//!` header; `--check` fails when it is out of date | `uv run tools/gen_module_table.py` |
| `shrink_check.py` | Proves a documentation change lost no fact token (code spans, hashes, versions, dates, numbers, stage ids) and measures duplication | `uv run tools/shrink_check.py BEFORE_DIR AFTER_DIR` |
| `_repo_files.py` | Shared helper: the files these tools examine are the ones git tracks plus the ones it would add, with `.gitignore` applied, so local scratch such as `_NOTES/` is never read (outside a git work tree they walk the folder and approximate `.gitignore`) | imported, not run |
| `readme_page.py` | Renders `README.md` to US Letter and requires exactly one page (needs `wkhtmltopdf` and `pdfinfo`) | `uv run --with markdown tools/readme_page.py` |

## Verification harness (needs real exports or fixtures, which are kept outside the repo)

| Script | What it checks |
|---|---|
| `verify-split.ps1` | Output of the current build equals the output of the pre-split baseline tag on the same inputs (SHA-256 of the raw output bytes). Its parameter defaults name local fixture folders; pass your own paths. |
| `measure-peak.ps1` | Peak working set and peak paged memory of a run (the M4h-0 memory gate) |
| `verify-cid-links.ps1` | In an exported archive, every `attachments/` link resolves, is a recorded extracted attachment, and the `cid:` rewrite counts agree (M4f-2b) |
| `reconcile-attachments.ps1` | Every attachment record of an exported archive against the files on disk, by size and SHA-256 (M4f-1) |
| `check_codepage_export.py` | A v0.1.42 export against a v0.1.43 export of the same PST: only the messages that had undecodable bytes may change |
| `check_names_export.py` | An export before and after the attachment-names fix (0.1.46): only names, `cid:` targets and the longest path may change |
| `check_content_hash_study.py` | The Q11 study: how well a strict content hash groups duplicate messages against Internet message IDs; `--verify` recomputes every recorded `content_sha256`; read-only |
| `dump-outlook-envelope.ps1` | Dumps the raw envelope properties of a PST as Classic Outlook reads them (the oracle); the file holds real addresses, so keep it local |
| `count-outlook-attachments.ps1` | Folder, item and attachment counts of a PST as Classic Outlook reads them, and the messages whose attachment count differs from the export's |
| `compare-outlook-attachments.ps1` | The bytes of a PST export's attachment files against what Classic Outlook saves, matched per message by SHA-256; writes each attachment briefly to a temporary folder |
| `check_envelope_export.py` | Two PST exports made before and after the envelope drop (0.1.44): only the envelope object and the header lines of `message.md` may differ |
| `compare_outlook_envelope.py` | Compares an export's PST envelopes with that Outlook dump, joined on node ID |
| `ansi-refusal-run.ps1` | Runs `tsp` on a copy of one ANSI PST as inventory, `--dry-run` and export; expects the export and the dry run to refuse with exit 2, no standard output and nothing left on disk, and records what inventory does; counts only (the ANSI fixture is outside the repo; its run is in `docs/verification/m4-results.md`) |
| `damaged-pst-run.ps1` | Builds damaged copies of a small PST (truncated, mid-file, header) and runs `tsp` on each (inventory, `--dry-run`, export, export with `--fail-on-loss`); reports exit classes, leftovers and whether `--fail-on-loss` agrees with the plain export, counts only. With `-Count N` it adds a seeded sweep of N corruptions at seed-chosen offsets (recorded in `sweep.csv`) and reports the exit-class distribution and the failed-message and failed-attachment counts against the control |

These scripts are not run by CI: a green CI run does not show that any of them passed.
