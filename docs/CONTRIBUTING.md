# Contributing to teaspoon

`teaspoon` (binary `tsp`) mines Outlook `.pst` and `.msg` files into a Markdown archive. This file
defines the quality gate that CI runs and the rules every change follows.

## The gate

`rust-version` in `Cargo.toml` (1.88) is the declared minimum Rust version. CI builds with the
current stable toolchain only, so the minimum is declared, not tested; before relying on it, run
`cargo +1.88 check --locked`. Every change passes:

```text
cargo fmt --check
cargo check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
cargo build --release
```

`tests/golden/schema-1/` holds the JSON of every file kind of the archive schema. After a deliberate
schema change, rewrite it with `TSP_UPDATE_GOLDENS=1 cargo test schema_goldens` (the run fails on
purpose), review the diff, and run the tests again without the variable.

CI (`.github/workflows/ci.yml`) runs the same commands on Linux and Windows, with `--locked` so a
`Cargo.lock` that has drifted from `Cargo.toml` fails the build.

CI cannot run the fixture-dependent checks: real `.pst` and `.msg` fixtures are never committed
(`*.pst`, `*.ost`, `*.msg`, `*.eml`, and `_NOTES/` are ignored). A passing `cargo test` does not
show that a fixture-gated test ran, because such a test skips when its fixture variable is unset;
run it by name and confirm that it ran. A password-protected PST fixture is opened by setting
`TSP_PST_PASSWORD` for the shell session only (read it with `Read-Host -AsSecureString`; never put it in a
file, a script, or a command line) and clearing it afterwards.

## Rules

- **Privacy.** Standard output and standard error carry counts and bounded numbers with stable
  keys, never names, subjects, addresses, paths, or message content. An error message never
  includes the input path. Archive content goes only into the directory named with `--out`. A
  credential the user supplies (a PST password, say), or anything derived from it, is never
  printed, logged, stored in the archive, or put in an error message.
  Looking at exported content by eye follows the
  [review protocol](verification/review-protocol.md).
- **Loss is explicit.** An item that cannot be read, recognized, or resolved increments its own
  counter. Nothing is skipped silently.
- **Never overwrite or delete what `tsp` did not generate.** Replacing its own files needs consent
  (`--overwrite` or a yes at the prompt).
- **Malformed input must not crash the tool.** No panic, and no recursion or allocation without a
  bound, on a hostile or corrupt file. Every such bound is a named constant, and what a bound cuts
  off is counted. Code that can panic on corrupt input (a dependency that indexes without
  checking, say) is called through `shared::run_contained`, or through `shared::contained` for a
  single call whose caller can only fail as a whole (a panic becomes an error that names the step,
  never a path). Every call into `outlook-pst` goes through one of the two, and a panic in one item (a message, a subfolder) is counted as an open
  error while the walk continues. Compressed RTF goes only through
  `shared::decompress_rtf_bounded`. Text is decoded through `codepage::decode` (the one module that names an `encoding_rs` type) or the in-house decoders of `oxmsg_decode`, and the decoding of one message's body runs inside a single `run_contained` (`archive::body_outcome_with`), not one per string, because each outermost contained call swaps the global panic hook. Recursion on untrusted nesting is bounded before it starts,
  because a stack overflow cannot be caught. `run_contained` is reentrant on one thread, so a
  helper may call it inside a wider contained region (the PST message read does), but it does not
  extend across threads: never call it from a thread that a contained call spawns and waits for,
  because that thread would wait for a lock its parent holds, and the run would hang (the first PST
  export did on 2026-11-09). A test that nests it runs under a watchdog (`must_finish` in
  `src/robustness_tests.rs`), so a regression ends the test run instead of hanging it.
- **Deterministic output.** Two exports of the same input by the same build, to output roots of
  the same length, are byte-identical. The path budget is taken from the real root, so a root of a
  different length can shorten a name differently and change the tree hash (naming ADR, root-length
  note); compare exports at equal root lengths. The root `folder.json` records the tool version,
  so a version change changes the archive's tree hash: measure the hash after the version bump,
  not before.
- **No `~` in an exported name.** Rule N3 replaces it, because Windows 8.3 short-name aliasing can
  let one file replace another (naming ADR, amendment of 2026-11-09). A new path that builds a name
  goes through `naming::sanitize_component`.
- **Dependencies** must be licensed under permissive terms compatible with `MIT OR Apache-2.0`
  (no GPL, LGPL, or AGPL). A licence with an `AND` term, such as `(Apache-2.0 OR MIT) AND
  BSD-3-Clause`, must be met in full, so check every term and not only the first option. A new
  dependency needs an ADR or a note in one, which records its version and licence, what it adds
  to `cargo tree`, and what it does on hostile input (read its source). A dependency whose output
  becomes archive content (the HTML converter, a text decoder, the PST reader) is pinned with `=`, because a new
  version can change the archive's bytes. The same goes for `compressed-rtf` (its output is written as `body.rtf`),
  `cfb` (attachment bytes), `serde_json` (the bytes of every `metadata.json` and `folder.json`), and `unicode-normalization` (every exported name), all pinned since v0.1.45 (plan decision 18). `msg_parser` is not pinned: it is the oracle of the `--verify` modes and no default code path calls it.
- **One definition per fact.** A name, a limit, or a number that the code or the archive format
  depends on is defined once and derived everywhere else (see `src/layout.rs`; the envelope's property identifiers, address sets, and To/Cc/Bcc rule are in `src/envelope_props.rs`, which the `.msg` and PST readers both use).

## Documentation

Each fact has one home; every other document links to it.

| Content | Home |
|---|---|
| What a module does, a flag, an exit status, a report key | the code (`//!` headers, clap help, constants); `docs/modules.md` is generated by `tools/gen_module_table.py` |
| Why a decision was made, and the alternatives rejected | `ADRs/` (the rules are in `ADRs/_README.md`) |
| What works today and what does not | `docs/status.md` and `docs/limitations.md`, current state only |
| What changed in each release | `CHANGELOG.md`, one line per tag |
| The archive file format and its closed lists | [`docs/schema/archive-schema-1.md`](schema/archive-schema-1.md) once it is in force; until then [`docs/export.md`](export.md), Output format |
| Run results and measurements | `docs/verification/`, once, with the inputs they depend on |
| Plan, open decisions, sequencing | `docs/plans/` (`m4-plan.md`); entries older than the newest move to `m4-plan-history.md` |
| Superseded narrative, kept verbatim and not edited | `docs/history/` (the plan's own history is `docs/plans/m4-plan-history.md`) |
| The one-page summary | `README.md`, at most one printed US Letter page |
| Verification scripts and documentation tools | `tools/`, each listed in `tools/README.md` |

Rules:

- A change that alters behavior, output keys, or the archive format updates the affected documents in
  the same commit, ADRs included. `tools/docs_check.py` fails when the crate version in `Cargo.toml` is
  not named in `CHANGELOG.md` or `docs/status.md`.
- Status text states only the current fact. A correction replaces the sentence it corrects; the earlier
  statement stays in the changelog or the plan history, not beside it.
- Where the code says a fact (a flag, a module's role, an exit status, a report key), the documents link to
  the code instead of restating it.
- A run result is recorded once, in `docs/verification/`, with its inputs (tag, tool version, output root
  length, fixture); other documents link to it. A result names what was run and what was not; a claim that
  was written but not run is marked as such.
- A document names a verification script by its file name, and the script is in `tools/`.
- The README keeps to its word budget, checked by `tools/docs_check.py` and by `tools/readme_page.py`.
- ADRs follow `ADRs/_README.md` (checked by `tools/adr_check.py`); the CI job `docs` runs the checks.

## License

`teaspoon` is licensed under either of the MIT license (`LICENSE-MIT`) or the Apache License,
Version 2.0 (`LICENSE-APACHE`), at your option. Unless you state otherwise, a contribution you
submit is licensed under the same terms.
