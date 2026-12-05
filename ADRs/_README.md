# About teaspoon Architecture Decision Records (ADRs)

A few general notes about the Architecture Decision Records (ADRs)
contained in the top-level `ADRs` folder of the `teaspoon` GitHub repo:

- They are version-controlled already; so, their filenames should be free
  of date and version markings.
- Links to other content/context are encouraged within an ADR. Be sure
  that what you specify is generally, not just specifically (e.g. to your
  local env), findable (e.g. relative paths within this repo).
- An ADR's `status` records whether the *decision* has been made, not
  whether the work it calls for is finished. When a decision needs
  evidence before it can be accepted, or when its outcome differs from
  what was written, say so in the ADR's Confirmation section. When an ADR
  changes status, record the transition (with dates) just under the title,
  so the history is readable without digging through commits.

---

## Fundamental qualification as an ADR

**An architecture decision is a choice that (a) is expensive or
disruptive to reverse, (b) constrains later work across components, and
(c) had genuine alternatives a reasonable engineer would weigh.**

---

## Sections, status history, amendments

**Required sections.** The five front-matter keys, Context and Problem
Statement, Considered Options (at least two real alternatives), and
Decision Outcome. An ADR that is new from 2026-11-30 also has Decision
Drivers, Consequences, Confirmation, and Pros and Cons of the Options. The
16 ADRs accepted before that are not retrofitted: reconstructing
rationale after the fact would be new text, and the template marks these
sections optional.

**Status.** Use a template value. `superseded by` names the superseding
ADR by file name, because this folder has no ADR numbers.

**Status history and `date`.** Under the title, one dated line for each
transition (proposed, accepted, amended, superseded), saying what changed
and who accepted it. Write only what is known: a transition that git and
the text do not show is not written. The front-matter `date` is the date
of the latest status-history line, as the template says ("when the
decision was last updated"). Evidence added to Confirmation (results,
measurements) neither needs a status-history line nor moves `date`,
unless it changes the decision's standing.

**Amending.** A small clarification that does not change the decision (under
about 300 words) is edited in place, with one status-history line and the
new `date`. A change of the decision, or an amendment above about 300
words, is a new ADR that supersedes the old one by file name; the old ADR
gets the new status and one status-history line, and its text is otherwise
left alone. An outcome that differs from what was written goes in
Confirmation, not in an extra section.

**Partial supersession.** When a new ADR changes only some points of an older one, the new ADR names the points it supersedes. The older ADR keeps its status (`accepted`), gets one dated status-history line that says it is partly superseded and links the new ADR, and its `date` moves to that line; its text is otherwise left alone. `tools/adr_check.py` checks that the linked ADR exists.

**Evidence stays out of the ADR.** Run logs, result tables, and hashes
belong in `docs/verification/`. Confirmation says whether the evidence
meets the decision and links to it.

`tools/adr_check.py` checks these rules.

---

## ADR template

*(Copied from https://github.com/adr/madr/blob/develop/template/adr-template.md,
which should be treated as the official template)*

See `adr-template.md` in the same folder as this README.

For your new ADR, make a copy of this template and fill in the sections
that the next part requires. Give it a file name that is as concise as possible while
reflecting the internal purpose line of the ADR, guided by the template's
built-in guidance.

---

## ADR resources

- https://adr.github.io
- [Markdown Architecture Decision Record (MADR)](https://github.com/adr/madr)
- [MADR template](https://github.com/adr/madr/blob/develop/template/adr-template.md)

---
