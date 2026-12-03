---
status: "accepted"
date: 2026-11-30
decision-makers: Craig
consulted: Claude (Anthropic), ChatGPT
informed: n/a — single-developer project
---

# Deterministic Markdown archive

*Status history: accepted 2026-08-29 (the date in this ADR's front matter; the repository's first commit is 2026-08-31, so git holds no earlier state). Cross-references added 2026-10-04 and 2026-10-18 (links only; see More Information). Confirmation added 2026-11-30 (no change to the decision).*

## Context and Problem Statement

Once `teaspoon` can extract a message's normalized representation, it needs
somewhere durable to put it. Markdown is human-readable and AI-friendly,
but Markdown alone can't represent everything a message carries (raw
properties, attachment bytes, extraction diagnostics). How should the
output be laid out on disk so that it is both durable/canonical and
Markdown-readable, and so that the same input always produces the same
archive?

## Decision Drivers

- Markdown is explicitly a *projection* of the normalized model, not the
  canonical data — the canonical data must survive even where Markdown
  can't represent it (see
  [format-independent-domain-model.md](format-independent-domain-model.md)).
- The archive needs to be reproducible: re-running `teaspoon` on the same
  input should not silently reshuffle or rename prior output.
- Attachments need a home that's addressable from `message.md` without
  embedding binary content inline in Markdown.

## Considered Options

* A deterministic, per-message folder containing `message.md`,
  `metadata.json`, and an `attachments/` subfolder.
* A single flat Markdown file per mailbox or folder, with attachments
  extracted alongside it under generated names.
* A database (e.g., SQLite) as the canonical store, with Markdown generated
  on demand as a view rather than stored as the archive itself.

## Decision Outcome

Chosen option: "A deterministic, per-message folder", because it keeps each
message's Markdown, metadata, and attachments co-located and addressable by
relative path, which a single flat file or a database-as-canonical-store
would not give as directly — the stated goal is a *file-based*, durable,
human-browsable archive, not a queryable store that happens to export
Markdown.

### Consequences

- Good, because each message's Markdown, metadata, and attachments are
  co-located and can be inspected, diffed, or moved as a unit.
- Good, because Markdown stays a projection: `metadata.json` can carry
  whatever the normalized model captured, even properties Markdown has no
  natural way to render.
- Bad, because message identity, filename sanitization, collision handling,
  and attachment relationship semantics must all be specified before
  production export — none of that is designed yet.
- Bad, because a per-message-folder layout produces many small files and
  directories for a large mailbox, which is less compact than a flat file
  or database, though this is judged acceptable given the durability and
  browsability goals.

### Confirmation

Added 2026-11-30; the decision is unchanged.

- Layout: every export writes one folder per message holding `message.md` and `metadata.json`,
  with an `attachments/` subfolder for extracted attachments. The file rules are in
  [archive-file-contract-and-schema-evolution.md](archive-file-contract-and-schema-evolution.md), and
  a worked example is in [`docs/examples/m4c-example-archive.md`](../docs/examples/m4c-example-archive.md).
- Determinism: golden files in `tests/golden/` pin the exact bytes of `message.md` and
  `metadata.json` and run in CI; an export prints a tree hash (`export_tree_sha256`) and reads back
  everything it wrote. The measured baselines are in
  [docs/verification/m4-results.md](../docs/verification/m4-results.md).
- Qualification: two exports of one input are byte-identical only for the same tool version and
  for output roots of the same length. The planner shortens names to fit the path budget, which is
  taken from the root, and the root `folder.json` records the tool version (see
  [export-naming-collisions-and-path-budgets.md](export-naming-collisions-and-path-budgets.md)).

## More Information

Message identity/provenance strategy (deterministic archive folder naming
when `PidTagInternetMessageId` is missing or duplicated) was explicitly
deferred by this ADR. See
[loss-aware-normalized-representation.md](loss-aware-normalized-representation.md)
for how `metadata.json` is expected to carry extraction diagnostics.

*Added 2026-10-04 (links only; this ADR's status and decision are
unchanged).* The items this ADR deferred are decided by four further ADRs,
accepted on 2026-10-04:
[export naming, collisions, and path budgets](export-naming-collisions-and-path-budgets.md),
[message and folder identity and provenance](message-and-folder-identity-and-provenance.md),
[export output posture, consent, and ownership](export-output-posture-consent-and-ownership.md), and
[archive file contract and schema evolution](archive-file-contract-and-schema-evolution.md).
They complete this ADR and do not supersede it. The body and
formatting-loss policy is still to be decided (after the HTML-to-Markdown
comparison). A worked example is in
[`docs/examples/m4c-example-archive.md`](../docs/examples/m4c-example-archive.md).

*Added 2026-10-18 (links only; this ADR's status and decision are unchanged).* Extraction of attachments into the `attachments/` subfolder is decided by [attachment extraction: chunked copy, per-attachment records, and failure handling](attachment-extraction-streaming-copy-and-records.md).
