# 0033 - llm_vibecoding_standard v1.3.0 adoption

- **Date:** 2026-10-06
- **Commits:** `6582152` (rewrap), `277b5aa` (headings + code lines), `ebbd3d7`
  (standard.mk + `make check`), `fd552dd` (decisions ledger), this commit (CLAUDE, TASKS,
  TODO_human)
- **Tier:** 2
- **Decisions:** D-044 (adopt; supersedes D-007), every row D-001..D-043 (backfill)
- **Done when:** `make check` prints `check: ok`; the rewrap word-stream proof passes on
  every file; `make ascii-check` clean; no legacy `D-[0-9]` / `D-5a` / `D-5b` id left;
  TODO_human.md carries the v0.6.0 package test.

> Plain English for an owner who does not read Rust fluently. No Rust changed in this
> entry (only comment ids); it is about the paper trail.

## What + why
blik grew up inside the owner's documentation method (it is named in the standard's
lineage) but never adopted the versioned standard that method became. The owner ruled
2026-10-01 to adopt v1.3.0 in full once the crop slice shipped. What that changed:

- `make check` now runs the standard's own checker (`standard.mk` +
  `scripts/check-standard.sh`, copied verbatim): ASCII, 92-column prose, the version stamp
  in CLAUDE.md, journal files vs the JOURNAL.md index, TASKS `done NNNN` vs journal files,
  every cited D-nnn vs the DESIGN ledger, risk register spikes vs spikes/README, spike
  Verdict lines. blik's old `make check` (cargo check) is now `make cargo-check`.
- All checked docs were rewrapped from ~110 to 92 columns (4894 lines). The reflow was
  proven whitespace-only: for every file the word stream before and after is identical, and
  so are the counts of headings, list items and fences.
- DESIGN gained a "Decisions ledger": the ten original decisions renamed to the standard's
  zero-padded form (D-1 -> D-001 ... D-5a -> D-009, D-5b -> D-010) plus 34 rulings still in
  force, each one line with date, section and source. The old prose decision log (sec 10)
  stays as history. Also a block table tagging each architecture block KEEP / RETHINK /
  UNVALIDATED and a short evidenced defect list D1-D4.
- New TASKS.md (the LLM's queue, 19 rows, T-001 = the owner's broken-AVIF report) and
  TODO_human.md (the owner's queue: H-1 the v0.6.0 package test, H-2..H-5 decisions).
- CLAUDE.md rewritten to the standard's shape (read order, hard rules each with the reason
  that earned it, Git with fixed Reasoning labels and a `Tier:` line, session-close block).
  HANDOFF.md shrank to in-head knowledge + the self-test; ROADMAP.md lost its dated status
  log (the journal holds every line of it) and keeps the milestone order.

## Concepts explained (process, not Rust)
- Decision ids: a section number moves when a section is inserted; an id never does. Journal
  ledgers, TASKS and postmortems cite D-nnn so they still point at the right ruling a year
  later, and `make check` catches a citation of a ruling that was never recorded.
- Two queues: TASKS.md is what the LLM can do; TODO_human.md is what only the owner can do
  (root, real folders, decisions). An owner item is deleted when done - the result goes to
  the journal or DESIGN - so the file stays short enough to scan.
- Tiers: 1 = trivial (commit message only), 2 = feature (agreed "done when" + journal), 3 =
  risky (a PASS spike first). The commit body names the tier.

## Key files walked
- `standard.mk`, `scripts/check-standard.sh` - the checker; `Makefile` includes it.
- `DESIGN.md` - "Decisions ledger", sec 4 block tags + defects, "Risk register (section 8)".
- `TASKS.md`, `TODO_human.md`, `CLAUDE.md`, `HANDOFF.md`, `ROADMAP.md`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a word-stream-identical reflow cannot change meaning. **Would break if:**
  structure lived in line breaks rather than markdown. It did once: eight one-line section
  labels (DESIGN catalog "Structural edit", "TUI / terminal", ...) were folded into the list
  item above them - render-identical, so the proof passed, but the raw text lost its shape.
  Found by a follow-up scan and fixed in `fd552dd`; other lazy-continuation lines that the
  scan listed are ordinary paragraph tails. **DESIGN bet:** D-044.
- **Assumed:** the id rename reached every citation. **Would break if:** an old name
  survives somewhere a reader trusts. Commit messages and tags before 2026-10-06 still say
  D-5b etc. (git history is immutable); DESIGN sec 3 records the mapping. **DESIGN bet:**
  D-044.
- **Assumed:** 44 load-bearing rows are enough. **Would break if:** a later postmortem needs
  a ruling that exists only in the sec 10 prose. Then that ruling gets its row on demand.
  **DESIGN bet:** D-044 (owner chose load-bearing over full backfill).
- **Assumed:** keeping ROADMAP.md and HANDOFF.md (not standard artifacts) costs less than
  folding them in. **Would break if:** status drifts between CLAUDE.md, ROADMAP and HANDOFF
  again - mitigated by moving all live status into CLAUDE.md only. **DESIGN bet:** D-044.

## How to verify
Superseded the same day by journal 0034 (standard 2.1.0): the docs check is now
`make docs-check`, and `make check` is cargo check again.
- `make check` -> `check: ok`; `make ascii-check` -> `ASCII clean`; `make help` lists
  `check` and `cargo-check`.
- `git grep -nE '\bD-[0-9][ab]?\b' -- ':!vendor' ':!reference'` prints nothing.

## Open questions
- None new in DESIGN; the owner decisions raised here are TODO_human H-2..H-5.
