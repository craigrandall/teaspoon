---
status: "accepted"
date: 2026-12-04
decision-makers: Craig
consulted: Claude (Anthropic)
informed: n/a — single-developer project
---

# Archive file contract and schema evolution

*Status history: proposed 2026-10-04; accepted 2026-10-04 by the owner. Amended 2026-10-18 (M4f-1; proposed, counts as accepted when the owner commits it): files that are byte copies of source content (the kept body files and the extracted attachments) are exempt from file rules 1 and 2, as the [body ADR](body-selection-original-bodies-and-formatting-loss.md) already decided for the body files (see the exemption after rule 8), and rule 6 is now partly met for attachments (see Confirmation). This ADR decides the rules every archive file must follow and how the formats may change; it does **not** freeze the field-level schemas, which stay drafts (`0.1-draft`) until the metadata stage (M4g) has settled what they must carry. Amended 2026-11-09 (release v0.1.41; accepted by the owner): the byte-identical claim holds for output roots of the same length, not for any two directories (see "Determinism and the output root" after the exemption). Amended 2026-11-15 (release `v0.1.43`): the `body` object gains `decoding` (an additive change to a draft schema; [body ADR](body-selection-original-bodies-and-formatting-loss.md), decision 10), and the root-length dependence was shown again on `crkb.pst` (see the same section). Partly superseded 2026-12-04 by the [schema freeze ADR](archive-schema-freeze-closed-lists-and-content-identity.md) (accepted 2026-11-21): its decisions 1 to 3 replace rule 5, rule 6, and the evolution policy below; everything else in this ADR stands.*

## Context and Problem Statement

[Deterministic Markdown archive](deterministic-markdown-archive.md) says `metadata.json` carries whatever the normalized model captured and that the same input must produce the same archive. M4c wrote the first real `message.md`, `metadata.json`, and `folder.json` files. Archives are meant to outlive the tool that wrote them, so later tools (and later versions of `tsp`) will read them. What rules must every file obey so that archives stay byte-reproducible and readable by future code, and how may the formats change without silently breaking old archives?

## Decision Drivers

- Reproducibility: two exports of the same input must be byte-identical, and a comparison should be one hash.
- Portability: nothing in the archive may depend on the machine, the user, or the time of export.
- Longevity: a reader must be able to tell which format version wrote a file.
- Loss is explicit: what was not extracted must be recorded in the file, not implied by its absence.
- Honesty about maturity: formats not yet proven should say so.

## Considered Options

* **A. A small set of binding file rules now, a `schema_version` in every JSON file, an additive-evolution policy, and field-level schemas frozen only when proven (chosen).**
* B. Freeze the full field-level schemas now.
* C. No versioning; the tool defines the format and readers follow the tool.
* D. Put metadata in YAML front matter inside `message.md` instead of separate JSON files.

## Decision Outcome

Chosen option: "A", because the stable part (determinism rules, versioning, loss recording) is known and worth fixing now, while the field list depends on envelope, attachment, body, and identity work that has not been done; freezing it early would force a breaking change or a wrong schema.

**File rules (binding for every file `tsp` writes into an archive):**

1. **Encoding.** UTF-8 without a byte-order mark, LF line endings, a trailing newline.
2. **JSON.** Pretty-printed with two-space indentation; object fields in a fixed, documented order; no unordered maps (so output cannot vary by hash seed or platform); numbers as JSON integers or strings, never floating point for identifiers or times; `null` for a known-absent value and omission only where the schema says so.
3. **No machine-specific values.** No absolute paths, user names, host names, or process IDs. Source files are referred to by their name or by a path relative to the input directory with `/` separators.
4. **No export-time values.** No export timestamps, durations, or run IDs. A time in a file is a time from the source. (File modification times are not part of the contract.)
5. **Every JSON file has `schema_version`.** Today's value is `0.1-draft`, meaning "may change without notice". A numbered version (`1`, `2`, ...) is assigned only when a schema is frozen.
6. **Status and loss are recorded.** Each message carries a status (`complete`, `partial`, or `failed`) and a list of reasons drawn from a closed vocabulary; anything not extracted (attachments, formatted bodies, envelope fields) appears as a reason or a count, never as silence. The vocabulary is closed when the schemas are frozen; until then new reasons may appear.
7. **Names are not data.** Directory names derive from the naming ADR and carry no meaning a reader may rely on; everything a tool needs is in the JSON files (see the [identity ADR](message-and-folder-identity-and-provenance.md)).
8. **Provenance is recorded, privacy is the user's.** Archives contain message content by design; what a tool prints about them stays content-free ([output posture ADR](export-output-posture-consent-and-ownership.md)).

**Exemption (added 2026-10-18, M4f-1; first decided for the body files in the [body ADR](body-selection-original-bodies-and-formatting-loss.md)):** rules 1 and 2 govern the files the tool generates. A file that is a byte copy of source content, namely the kept `body.html`, `body.rtf`, and `body.txt` and the extracted attachments under `attachments/`, is not generated and is exempt from them: it may be binary, may contain a byte-order mark or CR/LF line endings, and has no trailing-newline requirement. Rules 3 to 5 concern values the tool writes into its own files and do not constrain the content of a copy. The `metadata.json` of the message records each such file's size and SHA-256 (rule 6; see the [attachment ADR](attachment-extraction-streaming-copy-and-records.md)).

**Determinism and the output root (added 2026-11-09, v0.1.41; the byte-identical goal above is qualified, not dropped):** rules 3 and 4 keep machine-specific and export-time values out of the files, but one input to the archive is the *length* of the output root: the [naming ADR](export-naming-collisions-and-path-budgets.md) budgets every path from the real root, so a root of a different length can shorten a name differently. Names, the `adjustments` of the shortened entries, `planned_longest_relative_path_units` in the root `folder.json`, and therefore the tree hash then differ. Two exports of the same input are byte-identical when the output roots have the same length (trivially, the same directory), and for any roots at which the budget cuts no name (as for the `.msg` corpus). Observed on `tsp-tester.pst` on 2026-11-09: roots of 22 and 23 units gave longest relative paths of 231 and 230 and different tree hashes. This is by design, since shortening against the real root is what keeps every path creatable, and it follows from rule 7: a reader must not rely on a directory name staying the same across exports to different roots; the identity ADR gives the stable keys. Observed again on `crkb.pst` on 2026-11-15: an export at a root of 14 units and one at 17 units differed in 103 files (19 message directories and 41 attachment files under shorter names, 62 and 41 files respectively), in the 10 `folder.json` and 5 `metadata.json` files that name them, and in `planned_longest_relative_path_units` (239 against 236); two exports by two builds at roots of 17 units differed only where the code had changed.

**Evolution policy once a schema is frozen (numbered `schema_version`):**

* **Additive changes** (new optional fields, new reasons in an open list, new files) keep the version number's major part; readers must ignore fields they do not know.
* **Breaking changes** (removing or renaming a field, changing a meaning or type, reordering semantics) require a new major version, are recorded in the change history, and mean existing archives are re-exported rather than rewritten in place.
* A reader must refuse, with a clear message, a `schema_version` major it does not know; it must not guess.
* `0.1-draft` files carry no compatibility promise and are expected to be re-exported.

### Consequences

* Good, because byte-identical archives and a single tree hash are possible, and reviewers can diff two exports directly.
* Good, because future readers can detect the writer's format and refuse politely.
* Good, because the draft label is honest about what is and is not settled.
* Bad, because fixing field order and a no-maps rule constrains how the model can be serialized.
* Bad, because until M4g every archive written is a draft that will have to be re-exported.

### Confirmation

* Golden files (`tests/golden/hello/`) compare `message.md` and `metadata.json` byte for byte, both from the pure renderers and from a real export; CI runs them on Linux and Windows.
* Determinism is tested (two exports to different directories of the same root length, byte-identical), and was observed on the real `.msg` corpus: the same `export_tree_sha256` across three runs and two output directories (at short roots where the budget cut no name; at a root of 17 units the longest path was 198 of 259). For a PST export the same holds at one root (a repeat export wrote 0 files and printed the same hash, 2026-11-09), and the dependence on root length is demonstrated: roots of 22 and 23 units gave different hashes. Read-back compares every written file with what was planned.
* Rules 1, 2, 3, 4, and 5 hold for the M4c output by construction (the renderers are pure, use ordered structs, and are fed no paths or times other than the source's) and are checked by the golden and determinism tests. Rule 6 is partly implemented: M4c always writes `partial` with reasons, because most fields are not extracted yet. Since M4f-1 (2026-10-18) every attachment has a record with a status and a reason from a draft vocabulary (the [attachment ADR](attachment-extraction-streaming-copy-and-records.md)), so the attachment part of rule 6 is implemented as a draft; the closed vocabulary is still M4g. Since M4f-2a (2026-10-20) the generated files of embedded messages (the nested message directories, and the `metadata.json` that records a message at the depth cap) follow the same rules, are produced by the same renderers, and were exported twice with identical results on the real corpus (3 embedded messages). Since M4f-2b (2026-10-21) a link in `message.md` to an extracted attachment is a relative `attachments/<name>` destination with the name percent-encoded, so it holds no absolute path or other machine-specific value (rule 3); the attachment records gain a boolean `inline` and the body object's `cid_references` gains rewrite counts (additive changes to a draft schema); and the corpus export was repeated with identical results (217 files unchanged, 0 written).
* Planned: JSON schema tests on synthetic archives, a check that no absolute path or export-time value appears in any metadata file, and archive read-back verification (M4g, M4j).
* Not yet confirmed: that a numeric `schema_version` scheme and the additive/breaking split are enough; the closed reason vocabulary is not yet defined.

## Pros and Cons of the Options

### A. Binding file rules, versioning, additive evolution, schemas frozen when proven

* Good, because it fixes what is known and defers what is not.
* Bad, because early archives are explicitly disposable.

### B. Freeze the full schemas now

* Good, because readers could be written immediately.
* Bad, because the envelope, bodies, attachments, and identity fields do not exist yet; a frozen schema would be wrong or incomplete, and any later change is a breaking one.

### C. No versioning

* Good, because less to write.
* Bad, because old archives become unreadable without anyone noticing.

### D. YAML front matter in `message.md`

* Good, because one file per message.
* Bad, because the archive ADR chose separate `metadata.json` so Markdown stays a projection; front matter also mixes content and metadata and is hard to keep deterministic for large property bags.

## More Information

* Draft field lists as built: [`docs/plans/m4a-export-rules.md`](../docs/plans/m4a-export-rules.md) section 3.2, and a worked example in [`docs/examples/m4c-example-archive.md`](../docs/examples/m4c-example-archive.md).
* Revisit when: the metadata stage (M4g) defines the closed status vocabulary and freezes the first numbered version.
