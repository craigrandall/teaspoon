# Design principles and privacy rules

*Moved unchanged from `README.md` (section "Design principles; Privacy design rules") at tag `v0.1.46`; the README is now a one-page summary.*

## Design principles

1. `.pst` and `.msg` are input formats, not the domain model.
2. Format adapters produce a common Outlook-item representation.
3. Markdown is a projection, not the canonical representation.
4. Unknown/unmapped properties are preserved or reported rather than silently discarded.
5. Extraction loss is explicit.
6. Source provenance is part of the output model.
7. Evidence distinguishes specification support, implementation support, tests, and independent verification.

## Privacy design rules

- Never print input paths, display names, subjects, bodies, addresses, attachment filenames, or entry IDs — including in error messages.
- A credential the user supplies (the PST password in `TSP_PST_PASSWORD`), or anything derived from it such as its stored hash, is never printed, logged, stored in the archive, or put in an error message.
- Message-class names, property IDs/types, CLSIDs, and code page numbers are treated as bounded vocabularies, not content, and may be reported by value.
- `--verify`, `--verify-envelope`, `--dry-run`, export, and the default extraction read real content (and, for planning, names) into memory to compute booleans, counts, and match counts, but never print it.
- An export writes message content only into the directory the user names, and records no absolute path and no export-time value in the archive.
- Loss must be explicit: every unreadable, unrecognized, or unresolvable item increments its own counter, and an export records what it did not extract and what formatting the conversion lost.
