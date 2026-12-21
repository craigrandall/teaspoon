---
status: "accepted"
date: 2026-12-04
decision-makers: Craig
consulted: Claude (Anthropic)
informed: n/a — single-developer project
---

# Archive schema freeze: closed lists and content identity

*Status history: proposed 2026-11-21 (the M4g proposal); accepted 2026-11-21 by the owner (approved as recommended). Acceptance records the decision, not the work (see Confirmation for what is implemented). The field set of the content hash was confirmed as final for schema `1.0` on 2026-12-04, after the Q11 study was re-run on the `v0.1.46` export. This ADR supersedes in part the [archive file contract ADR](archive-file-contract-and-schema-evolution.md) (rule 5, rule 6, and the evolution policy) and the [identity ADR](message-and-folder-identity-and-provenance.md) (point 5); each of them records that in its own status history and otherwise stands.*

## Context and Problem Statement

Two accepted ADRs left things open until the metadata stage (M4g). The file-contract ADR decided the rules every archive file follows but kept the field-level schemas as drafts (`0.1-draft`), left the status vocabulary open, and said new reasons may appear until it is closed. The identity ADR left the content identity (Q11) open. Archives are meant to outlive the tool, and a reader may switch on a status or a reason. What must schema `1.0` freeze: how the version is written, what each status means and whether the lists are closed, how a change is classified, how content identity is defined, and whether each message lists its duplicates?

## Decision Drivers

- A consumer may switch on a closed value, so a value added later must not pass for an additive change.
- Loss is explicit: what is absent from the archive is recorded as a reason or a count, and what the tool never keeps is declared once, not repeated on every message.
- A message directory is self-contained: no file may depend on other messages.
- Reproducibility: the content identity can be recomputed from the archive alone.
- Evidence first: the field set of the hash was tested against real duplicates before it is frozen.
- Honest maturity: one producer and two fixtures so far.

## Considered Options

* **A. Freeze at `1.0` with a major.minor version string, closed lists, the scope declared once, a strict content hash, and no `identical_to` (chosen).**
* B. Keep the schemas as drafts (`0.1-draft`) for now.
* C. Freeze at `1.0` but keep the status and reason lists open, so that a new reason is additive.
* D. Define content identity as `identical_to`: a list, or a pointer to the first occurrence, in each message's metadata.
* E. Define content identity as a semantic hash over normalized content instead of the captured fields.

## Decision Outcome

Chosen option: "A", because the stable parts are now known and evidenced, and a consumer can only rely on a schema whose lists cannot grow silently. The decisions below were approved on 2026-11-21; the schema document [`docs/schema/archive-schema-1.md`](../docs/schema/archive-schema-1.md) is the normative text for every JSON file from `1.0`.

1. **Version** (supersedes rule 5 of the file-contract ADR). `schema_version` is the string `"1.0"` in every JSON file: a major part (breaking changes) and a minor part (additive changes), one value for the whole archive. Through release `v0.1.47` the value was `0.1-draft`; such archives carry no compatibility promise and are re-exported.
2. **Status and reasons** (supersedes rule 6). `complete`: everything in scope was captured in the normal output form (no reasons). `partial`: something in scope was not captured, or a normal output form fell back (one or more reasons). `failed`: the message could not be read (the one reason `message_unreadable`). Status says what is absent from the archive, not how faithful the Markdown is: the inherent limits of a successful conversion are counts in `body.loss`. What the tool does not keep or export at all (the raw property bag, named properties, associated items, anything outside the IPM subtree) is declared once in the root `folder.json` `scope`. Every closed list is in the registry of the schema document and is closed from `1.0`.
3. **Evolution policy** (supersedes the policy in the file-contract ADR). A new optional field or file is a minor change. A major change is removing or renaming a field, changing a type, a meaning, or the derivation of a value, and adding a value to any closed list. A reader refuses a major it does not know: in `tsp` the ownership check refuses such a target (`refused_target_newer_schema`), even with `--overwrite`, while `0.1-draft` and `1.x` count as owned. The version does not cover the text of `message.md`, directory names, `tool_version`, or tree hashes (schema document, section 12).
4. **Content identity** (supersedes point 5 of the identity ADR). `content_sha256` is a strict SHA-256 over a fixed subset of the message's own `metadata.json` fields (scheme `tsp-content-1`, defined in section 9 of the schema document), recorded in metadata only, never in names. It includes each attachment's recorded SHA-256 and, for an extracted embedded message, that message's own `content_sha256`. A plain-text rendering that accompanies an HTML or RTF original is not covered. Equal hashes mean nothing the tool captured differs; they are not a claim of semantic equivalence, and the hash of one message read from a `.msg` and from a PST is not promised to be equal. The field set is final for `1.0` and changes only with a major version.
5. **`identical_to` is not part of schema `1.0`.** A list grows quadratically in a large group, a pointer to the first occurrence ties the schema to the planner's order, and either makes one message's file depend on other messages. Duplicates are a group-by on `content_sha256`, and the export report counts duplicate groups and duplicate messages. A later `duplicate_of` would be an additive change.

### Consequences

* Good, because a consumer can switch on a status or reason without a new value ever arriving as a minor change.
* Good, because each message directory stays self-contained and its hash can be recomputed from the archive alone.
* Good, because loss stays explicit without repeating the tool's fixed scope on every message.
* Bad, because every addition to a closed list is a major version and a re-export, and the registry has to be complete before the freeze; exporting what is not exported yet (OLE objects, PST embedded messages) is likely to add values.
* Bad, because the strict hash unifies two messages that differ only in a cached plain-text rendering, and separates two that differ in any captured field; it is identity of capture, not of meaning.
* Bad, because every archive written before the freeze (every one through `v0.1.47`) is a draft that has to be re-exported.

### Confirmation

* Evidence for the field set of the hash: the Q11 study re-run after the names fix on the `v0.1.46` export, recorded in [`m4-results.md`](../docs/verification/m4-results.md): 533 of 558 Internet-message-ID groups are identical under the hash, against 458 before the fix, and the 25 that remain differ in content. The test vector in the schema document is printed by `tools/check_content_hash_study.py --test-vector`; the Rust implementation has to reproduce it.
* The registry's labels match the code: for the adjustments and the body loss and preprocessing labels as read in `v0.1.46`, and for every list by a test in `src/vocab.rs` that compares it with section 10 of the schema document, in both directions, and fails for a registry list it does not compare (since M4g-2, first increment).
* **Implemented in `v0.1.47` (M4g-1):** `src/vocab.rs` for those lists; `failed` and its reason; the new reasons; the common field set with null sections; the root's `export_state`, `scope`, and counts. 489 tests pass; the exports of the `.msg` corpus, the tester, and `crkb.pst` are recorded in [`m4-results.md`](../docs/verification/m4-results.md).
* **Implemented in `v0.1.48`** (M4g-2, first increment; no output change): the other closed lists are in the same module and under the same test.
* **Implemented in `v0.1.48`** (M4g-2, second increment): `content_sha256` (decision 4), reproducing the test vector of the schema document; null for a failed record and for one at the nesting cap; and `export_content_duplicate_groups` and `export_content_duplicate_messages` in the export report, which count the top-level messages that share a hash (decision 5). `tools/check_content_hash_study.py --verify` recomputes every recorded hash from the archive.
* **Implemented in `v0.1.48`** (M4g-2, third increment): every JSON file carries `schema_version` `1.0` (decision 1); the ownership check refuses a newer major with `refused_target_newer_schema`, even with `--overwrite`, and counts `0.1-draft` and `1.x` as owned (decision 2); `tests/golden/schema-1/` holds a golden file of each file kind, and CI recomputes their content hashes. A root with a missing or malformed version is refused as not owned.
* **Reader-side enforcement (v0.1.51, M4j):** `--verify-archive` rejects a value outside the closed lists, checks `status_reasons` against the registry's order and the status rules of schema section 8, and recomputes `content_sha256` from the JSON by code that does not use the writer's types (it reproduces the test vector of section 9). `src/vocab.rs` holds each list as an array too, and a test compares each array with section 10 of the schema document in order. Confirmed on 2026-12-21: 0 violations on the `.msg` corpus, `tsp-tester.pst` and the `0.1.48` export of `crkb.pst`, with `content_sha256` equal for all 37, 60 and 6,508 records (`docs/verification/m4-results.md`). Not yet confirmed: the three reasons added at `1.0` that no real file exercises.
* Not yet confirmed: that the major.minor scheme and the additive/breaking split are enough; that the closed lists are complete for producers other than Outlook; the three reasons added at `1.0` that no real file exercises (`message_unreadable`, `recipients_incomplete`, `body_form_unreadable`: none occurs on the corpus, the tester, or `crkb.pst`, and the PST paths have no fixture, so only the `.msg` side has synthetic tests); and the equality of the hash across a `.msg` and a PST copy of one message.

## Pros and Cons of the Options

### A. Freeze at `1.0` with closed lists and a strict hash

* Good, because a reader can rely on every list and on the meaning of `status`.
* Bad, because a missed value costs a major version.

### B. Keep the schemas as drafts

* Good, because it commits to nothing.
* Bad, because nothing can rely on the archive, every change silently forces a re-export, and the file-contract ADR promised to freeze once the schemas were proven, which the study now supports.

### C. Freeze with open lists

* Good, because a new reason needs no major version.
* Bad, because a consumer cannot switch on a value that may grow, so an additive change can break a reader.

### D. `identical_to` in each message

* Good, because duplicates are visible in each file.
* Bad, because a list grows quadratically in a large group, a pointer ties the schema to planner order, and the file then depends on other messages.

### E. A semantic hash

* Good, because it could unify messages that are equal in meaning.
* Bad, because it needs normalization rules for bodies, headers, and attachments that nobody has tested, and its inputs are no longer the recorded fields, so it cannot be recomputed from the archive.

## More Information

* The field-level schemas and the registry: [`docs/schema/archive-schema-1.md`](../docs/schema/archive-schema-1.md).
* The rules this ADR supersedes in part: [archive file contract and schema evolution](archive-file-contract-and-schema-evolution.md) (rule 5, rule 6, the evolution policy) and [message and folder identity and provenance](message-and-folder-identity-and-provenance.md) (point 5).
* Revisit when: a producer other than Outlook, or the first major bump, shows that the closed lists or the additive/breaking split are not enough.
