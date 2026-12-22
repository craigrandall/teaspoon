# Review protocol for private content (M4j)

A by-eye check of exported archives for what no script or oracle covers. It does not re-check counts or hashes, and it supplements differential verification without replacing it. It is a **sample**: a rare defect can pass it, so a result is reported as "sampled", never as "reviewed".

State: not yet run. Results are recorded in [m4-results.md](m4-results.md).

## Who and when

The project owner only. It runs once to close M4j (decision 27 in [the plan](../plans/m4-plan.md)). After that, the affected checks run again when a change alters `message.md` or `metadata.json`.

## Checks

| Check | Question | Compare with |
|---|---|---|
| 1 | Are the document title and invisible padding gone from `message.md` and kept in `body.html`? Does `message.md` read properly? | `body.html` |
| 2 | Is any text visible in Outlook missing from `message.md`? (`--verify-bodies` cannot see what preprocessing removed.) | Classic Outlook |
| 3 | Are flattened tables still understandable? | Classic Outlook |
| 4 | Do rewritten `cid:` images display? | Markdown preview |
| 5 | Is the nested embedded message complete? | Classic Outlook |
| 6 | Does non-Latin text look as it does in Outlook? This shows visual agreement, not that the text is correct. | Classic Outlook |
| 7 | Do the `.msg` envelope fields with no oracle (sent-representing, times, importance, sensitivity, conversation, transport headers) match? | Classic Outlook |

## Handling private content

- Work on copies: a copy of a PST (Outlook can change the file it mounts) and a copy of the `.msg` folder.
- Disconnect the network before opening Outlook or any preview. A remote image can tell a sender that the message was opened.
- In Outlook, never send a read receipt.
- Read `message.md` as plain text, with a preview only for check 4, in an editor whose AI assistant is off.
- Open no attachment except the inline images of check 4.
- No content, screenshot, name, subject, address or path goes into a chat, an AI assistant, an issue or a commit.
- The worksheet, the copies and any export made for the review stay outside the repository and out of cloud-synced folders.

## Run

1. For each archive, `tsp <archive dir> --verify-archive` exits 0. Keep the `verify_archive_tree_sha256` line.
2. `uv run tools/review_sample.py sample --out <worksheet dir> <archive dir> ...` picks up to 3 messages per check. It takes one from each archive in turn, in `content_sha256` order, and takes equal content once, so nobody chooses the messages.
3. Open `items.txt` in the worksheet folder. For each item, set `verdict` in `results.csv`, and `defect` for a `fail`.
4. `uv run tools/review_sample.py record <worksheet dir>` prints the table to record.
5. Delete the worksheet folder and the copies.

## Verdicts

`pass`, `fail`, `not_checkable` (the comparison could not be made), or `no_instance` (set by the script).

A `fail` has one defect class:

| Defect | Blocks M4j |
|---|---|
| `missing_content` | yes |
| `wrong_value` | yes |
| `wrong_text_decoding` | yes |
| `unreadable_layout` | no |
| `image_not_shown` (the file is extracted but does not display) | no |
| `leftover_noise` (title, padding or other clutter remains) | no |

## Record

Only the output of `record` and the tree hash lines go into `m4-results.md`. There is **no free text** about a reviewed message. A defect is described only after it is reproduced with synthetic input.

## Pass rule

Every check has a verdict, each `fail` is fixed or listed in [limitations.md](../limitations.md), and no blocking failure is open. A `not_checkable` or `no_instance` result is listed in `limitations.md` as not shown.
