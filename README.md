# teaspoon (tsp)

Standalone Rust CLI that mines Outlook `.pst` and `.msg` files into a deterministic, loss-aware Markdown archive. (`tsp` is "pst" backwards. ツ)

**Privacy first:** everything `tsp` prints is counts and structural facts, never bodies, subjects, addresses, names, paths or bytes. An export writes message content only into the directory you name.

## What it does

- **Inspect** a `.pst`, a `.msg`, or a directory of `.msg` files: a privacy-safe inventory.
- **Plan** an export with `--dry-run`: naming, collision and path-budget census, no files written.
- **Export** to a Markdown archive: one folder per message with `message.md`, `metadata.json`, the original body forms and the attachments (embedded messages as nested folders). `.msg` input since M4c, Unicode `.pst` since v0.1.41; a password-protected PST needs `TSP_PST_PASSWORD` (never an argument). Two exports are byte-identical only for the same tool version and output roots of the same length.
- **Verify** `.msg` results against `msg_parser` with the `--verify*` modes. No independent open-source comparison exists for a PST yet ([limitations](docs/limitations.md)). `--verify-archive` checks an exported archive from the archive alone.

## Design principles

1. `.pst` and `.msg` are input formats, not the domain model.
2. Format adapters produce a common Outlook-item representation.
3. Markdown is a projection, not the canonical representation.
4. Unknown or unmapped properties are preserved or reported, never silently discarded.
5. Extraction loss is explicit.
6. Source provenance is part of the output model.
7. Evidence distinguishes specification support, implementation support, tests, and independent verification.

## Quick start (PowerShell; Rust 1.88+, edition 2024)

```
cargo run --release -- .\sample.pst                                  # inventory
cargo run --release -- .\sample.pst --out .\tsp-out --dry-run        # plan only
cargo run --release -- .\sample.pst --out .\tsp-out                  # export
```

## Status

Version 0.1.51. The archive schema is `1.0`; `0.1.47` and earlier wrote `0.1-draft`. Not exported yet: OLE objects, by-reference attachments, and, for a PST, embedded messages and OLE objects (each is counted or recorded as not extracted).

## Documentation

- [Status by milestone](docs/status.md), [Known limitations](docs/limitations.md), [Change history](CHANGELOG.md)
- [CLI modes](docs/cli.md), [Export and output format](docs/export.md)
- [Architecture](docs/ARCHITECTURE.md) and [module table](docs/modules.md), [Design and privacy rules](docs/design-and-privacy.md)
- [ADRs](ADRs/_README.md), [Plan](docs/plans/m4-plan.md), [Verification results](docs/verification/m4-results.md), [Contributing](docs/CONTRIBUTING.md)

Licensed under MIT OR Apache-2.0 ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
