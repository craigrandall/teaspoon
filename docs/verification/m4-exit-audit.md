# M4 exit audit (2026-12-29)

Audit of [the M4 plan](../plans/m4-plan.md) against `main` at `d57ef0f`. **Update, same day:** F1 is fixed in release 0.1.52, not yet confirmed on the tester; the rest stands. **Verdict: M4 is not ready to close.** One defect, one unmet exit criterion, and gates that were neither met nor waived.

Evidence classes: **test** (runs in CI; `cargo test --locked` also run for this audit on Linux, rustc 1.97.1: 524 passed, 1 ignored), **real** (owner's runs recorded in [m4-results.md](m4-results.md)), **read** (source read for this audit).

## Exit criteria

| # | Criterion (short) | Verdict | Evidence and limit |
|---|---|---|---|
| 1 | Every message and attachment accounted for | Met | Real: `--verify-archive`, 0 violations, `.msg` corpus, tester, `crkb.pst`. One tester attachment is accounted for under the wrong status (finding F1). |
| 2 | Two runs byte-identical | Met, qualified | Real: one tree hash across fresh and repeat exports. Holds for one tool version, output roots of equal length, and the same source file name. Test: the plan does not depend on source order. |
| 3 | Attachment bytes and PST envelope match an oracle | Partly met | Real: `.msg` 30 of 30 top-level by-value against `msg_parser`; embedded ones have no oracle. `crkb.pst` 7,011 of 7,016 against Classic Outlook, 5 blocked by Outlook; envelopes agree on all 6,508. Tester exported files not compared with Outlook. |
| 4 | Path budget and collision-free names, by plan gates and read-back | Partly met | Test and real: plan gates, 0 violations. Read: `--verify-archive` has no path-length or name-collision class, so "by read-back" does not hold. |
| 5 | Content-free stdout; no absolute paths or export-time values; consent | Met | Real: consent matrix; equal hashes at different roots of equal length. Test: consent rules, relative source names, verifier report. No test scans a whole export report for names. |
| 6 | Golden and adversarial tests in CI; corpus checks gated | Met | Test: golden files, property tests on naming and planning, fixture-gated tests behind `TSP_*` variables. |
| 7 | Documentation and ADRs match the code | **Not met** | Read: finding F2. |

## Stage gates not met and not waived

| Gate | State |
|---|---|
| M4b-4: invariants tested and a table mapping each counter to a model field | The plan says "Not met yet". No waiver is recorded. |
| M4f: adversarial fixtures | Covered by synthetic unit and property tests (reserved and device names, trailing dots, long names, duplicates, case, empty names, Unicode, control characters, depth cap). No real fixture. The plan still says "M4f is not complete". |
| M4i: tester PNG and JPG equal to Outlook's Save As | Not reported. |
| M4h: fault injection | Unwritable target and failed commit: test. Damaged input: real. Full disk: not tried (the gate says "where practical"). |
| M4j: every coverage-matrix row for M4 verified or marked with its limit | [format-coverage.md](format-coverage.md) still has "Colored/highlighted text preservation" as an open M4 design question. |

A different-source refusal has not been run by hand on a recent build, but a test covers it.

## F1: a zero-byte PST attachment is recorded as failed

- Tester record: `failed`, `data_stream_missing`. Owner's check (2026-12-29): Classic Outlook's Save As writes a 0-byte file for it.
- Read, `outlook-pst` 1.2.0: a variable-length property whose heap id is 0 is returned as a null value (`ltp/prop_context.rs`), and a by-value attachment whose data is not binary fails to open (`messaging/attachment.rs`, `InvalidMessageObjectData`). The export maps that to `data_stream_missing`.
- Inference: the attachment is empty, not unreadable. No bytes are lost, but the status, the reason, the failed count, the warning and the `--fail-on-loss` exit status are wrong. The `.msg` path writes a zero-byte attachment as an empty file, so the two inputs disagree.
- Fix in 0.1.52: in the PST path only, treat a by-value attachment whose data is null as extracted with 0 bytes. No schema value is added. The tester's tree hash and that message's `content_sha256` change, so it needs a release.
- Risk: a property stored with the null type would also read as empty.

## F2: stale or contradicted documents

- `format-coverage.md` says it is not shown that Outlook agrees on every exported `crkb.pst` message; decision 21 later showed 6,508 of 6,508.
- `format-coverage.md` still marks much of the normalized model "Planned".
- The plan says the owner review is pending (M4e-2, M4f); it was run.
- Exit criterion 1 names a 29-message corpus (34 are exported); criterion 3 cites the v0.1.44 sample of 104 envelopes.
- This list is from targeted reading, not a line-by-line review of all documents.

## Open items in the plan that need a disposition

`htmd` update (9), upstream report on embedded and OLE reads (12), code-page ADR item 9 (13), the null data attachment (14, this is F1), the 8.3 short-name mechanism (15). Known and not fixed: `reconcile-attachments.ps1` reports false violations on the `.msg` corpus. None of 9, 12, 13 or 15 is an exit criterion.

## To close M4, in order

1. Confirm the F1 fix on the tester, then tag `v0.1.52`.
2. Compare the tester's exported attachments with Outlook (`tools/compare-outlook-attachments.ps1`); closes the M4i gate and the tester part of criterion 3.
3. Owner decisions: waive M4b-4; record color and highlighting as a limit and move the feature out of M4; reword criterion 4 to "plan gates" (or add the two checks to the verifier).
4. Correct the documents in F2, give each open item a disposition, and mark M4 closed.
