# tools/

Two kinds of script live here. Every script prints counts and structural facts only, never message content.

"Last verified at" names the build or commit a script was last run against with a result recorded in `docs/verification/m4-results.md`, the date and the inputs. "Not recorded" would mean that no recorded result names the script; an old entry means the script has not been run on a recent build, so check it against the current report keys before relying on it.

## Documentation tools (stdlib Python; run from the repo root; no fixtures needed)

| Script | What it does | Run | Last verified at |
|---|---|---|---|
| `docs_check.py` | Relative links resolve, the crate version is named in `CHANGELOG.md` or `docs/status.md`, the README stays within its one-page word budget, cited paths and scripts exist | `uv run tools/docs_check.py` | CI job `docs`, every push to `main` and pull request to `main` |
| `adr_check.py` | Checks every ADR against `ADRs/_README.md` and `ADRs/adr-template.md` | `uv run tools/adr_check.py` | CI job `docs`, as above |
| `gen_module_table.py` | Builds `docs/modules.md` from each module's own `//!` header; `--check` fails when it is out of date | `uv run tools/gen_module_table.py` | CI job `docs`, as above (`--check`) |
| `shrink_check.py` | Proves a documentation change lost no fact token (code spans, hashes, versions, dates, numbers, stage ids) and measures duplication | `uv run tools/shrink_check.py BEFORE_DIR AFTER_DIR` | by hand per documentation change; last 2026-12-19, sandbox, against `917e595` |
| `_repo_files.py` | Shared helper: the files these tools examine are the ones git tracks plus the ones it would add, with `.gitignore` applied, so local scratch such as `_NOTES/` is never read (outside a git work tree they walk the folder and approximate `.gitignore`) | imported, not run | used by the four above |
| `readme_page.py` | Renders `README.md` to US Letter and requires exactly one page (needs `wkhtmltopdf` and `pdfinfo`) | `uv run --with markdown tools/readme_page.py` | by hand; last 2026-12-19, sandbox (`wkhtmltopdf`), `README.md` at `917e595`: 1 page |

## Verification harness (needs real exports or fixtures, which are kept outside the repo)

| Script | What it checks | Last verified at |
|---|---|---|
| `verify-split.ps1` | Output of the current build equals the output of the pre-split baseline tag on the same inputs (SHA-256 of the raw output bytes). Its parameter defaults name local fixture folders; pass your own paths. | `v0.1.50` (`4cc6f3b`), 2026-12-19: identical on default, verify and PST output (docs/verification/m4-results.md, "M4j and M4h final-build runs") |
| `measure-peak.ps1` | Peak working set and peak paged memory of a run (the M4h-0 memory gate) | `v0.1.50`, 2026-12-19, `crkb.pst` export: 111 MB working set, 107 MB paged (same section) |
| `verify-cid-links.ps1` | In an exported archive, every `attachments/` link resolves, is a recorded extracted attachment, and the `cid:` rewrite counts agree (M4f-2b) | `v0.1.50`, 2026-12-19, tester and `crkb.pst`: all links resolve (same section) |
| `reconcile-attachments.ps1` | Every attachment record of an exported archive against the files on disk, by size and SHA-256 (M4f-1) | `v0.1.50` build, script as of `917e595`, 2026-12-19, tester and `crkb.pst`: 0 violations (same section). No earlier recorded result names it; it was stale from `v0.1.47` until `917e595` |
| `check_codepage_export.py` | A v0.1.42 export against a v0.1.43 export of the same PST: only the messages that had undecodable bytes may change | `v0.1.43`, 2026-11-15, `crkb.pst` (section "v0.1.43") |
| `check_names_export.py` | An export before and after the attachment-names fix (0.1.46): only names, `cid:` targets and the longest path may change | `v0.1.46`, 2026-11-23, before/after the names fix (section "v0.1.46", which does not name the script) |
| `check_content_hash_study.py` | The Q11 study: how well a strict content hash groups duplicate messages against Internet message IDs; `--verify` recomputes every recorded `content_sha256`; read-only | `--verify`: `v0.1.50`, 2026-12-19, tester and `crkb.pst`: all recorded hashes equal (same section); the study itself: `v0.1.46` export, before the freeze |
| `dump-outlook-envelope.ps1` | Dumps the raw envelope properties of a PST as Classic Outlook reads them (the oracle); the file holds real addresses, so keep it local | commit `1e3f91d`, 2026-12-14, the `0.1.48` export of `crkb.pst` (section "Decision 21"); no Outlook comparison at `v0.1.50` |
| `count-outlook-attachments.ps1` | Folder, item and attachment counts of a PST as Classic Outlook reads them, and the messages whose attachment count differs from the export's | 2026-12-14 to 2026-12-15, `crkb.pst` (named in `CHANGELOG.md` at `v0.1.48.1`; the results section does not name it) |
| `compare-outlook-attachments.ps1` | The bytes of a PST export's attachment files against what Classic Outlook saves, matched per message by SHA-256; writes each attachment briefly to a temporary folder | 2026-12-15, the `0.1.48` export of `crkb.pst`: 7,011 of 7,011 matched (section "Decision 21") |
| `check_envelope_export.py` | Two PST exports made before and after the envelope drop (0.1.44): only the envelope object and the header lines of `message.md` may differ | `v0.1.44`, 2026-11-16 to 2026-11-18, tester and `crkb.pst` (section "v0.1.44") |
| `compare_outlook_envelope.py` | Compares an export's PST envelopes with that Outlook dump, joined on node ID | commit `1e3f91d`, 2026-12-14, the `0.1.48` export of `crkb.pst`: 6,508 envelopes, 0 mismatches (section "Decision 21") |
| `ansi-refusal-run.ps1` | Runs `tsp` on a copy of one ANSI PST as inventory, `--dry-run` and export; expects the export and the dry run to refuse with exit 2, no standard output and nothing left on disk, and records what inventory does; counts only (the ANSI fixture is outside the repo; its run is in `docs/verification/m4-results.md`) | `v0.1.50`, 2026-12-19, `RUST_BACKTRACE` unset: Findings 0 (same section as `verify-split.ps1`) |
| `compare-trees.ps1` | Two exported archives file by file (relative path, size, SHA-256); counts only; passes when nothing is on one side only, nothing differs, no file is unhashed, and the root `folder.json` is identical or differs in `tool_version` alone. Made from the `Compare-Tree` console function that compared the `0.1.50` and `0.1.48` exports of `crkb.pst` | Tested on constructed trees on Linux (PowerShell 7.7.1), 2026-12-20. Run on Windows (PowerShell 7.7.1), 2026-12-20: the `.msg` corpus, `tsp-tester.pst` and `crkb.pst`, `0.1.50` against `0.1.48`, all `result=pass` (same section as `verify-split.ps1`) |
| `damaged-pst-run.ps1` | Builds damaged copies of a small PST (truncated, mid-file, header) and runs `tsp` on each (inventory, `--dry-run`, export, export with `--fail-on-loss`); reports exit classes, leftovers and whether `--fail-on-loss` agrees with the plain export, counts only. With `-Count N` it adds a seeded sweep of N corruptions at seed-chosen offsets (recorded in `sweep.csv`) and reports the exit-class distribution and the failed-message and failed-attachment counts against the control | `v0.1.50`, 2026-12-19, tester, sweep of 50 seeds: Findings 0 (same section) |

These scripts are not run by CI: a green CI run does not show that any of them passed.
