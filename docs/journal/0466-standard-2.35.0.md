# 0466 - Standard 2.34.0 -> 2.35.0

- **Date:** 2026-12-22
- **Commits:** `this commit`
- **Tier:** 1
- **Decisions:** none new
- **Done when:** `just docs-check` passes on the 2.35.0 stamp and the handoff file is gone

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The standard's handoff of 2026-12-22, applied on the owner's "yes apply standard handoff". `make upgrade`
replaced docs/rules.md and scripts/check-standard.sh and the stamp. By hand, from the diff it printed:
CLAUDE.md's lines for rules 26 (new calibration numbers), 38 and 45, TODO_human.md's header (the session
deletes a done item, the owner never has to) and DESIGN's Walkthroughs text.

What changes for a session here:
- **Rule 45, new:** a hard-to-undo action (deleting, renaming, publishing, writing another repo) needs the
  owner's yes to that action, or an approved plan with a step that names it and its target.
- **Rule 38:** a walkthrough is written only when the owner asks. None was filed here, so nothing is dropped.
- **Rule 33:** a command prints at most about 100 lines into the chat; longer output goes to a file.

## Key files walked
- `docs/rules.md` - the rules' full texts, never edited here.
- `CLAUDE.md` - "Rules of the standard", one line per rule.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** blik's own additions sit outside the replaced files. **Would break if:** someone edits
  docs/rules.md here; `make upgrade` then refuses and the merge is by hand.

## How to verify
`just docs-check` (stamp v2.35.0, no failure); `grep -c 'rule:45' docs/rules.md`.

## Standard feedback
- Helped: rule 24, the bench_kit handoff of the same day was re-read from disk and found rewritten since it was
  first listed (a new part on 0.4.2), so nothing stale was applied.
- Helped: rule 43, the click bench that could not run came back as one quoted error line and its cause, and the
  fix is on blik's side.
- Hurt: none this time.
- Never applied: rule 40, no rewrite is planned before the public release.
