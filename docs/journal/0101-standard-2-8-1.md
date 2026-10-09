# 0101 - llm_vibecoding_standard 2.6.0 -> 2.8.1

- **Date:** 2026-10-09
- **Commits:** this commit
- **Tier:** 2 (the handoff says tier 1; the refreshed tooling alone is over the tier-1 bound of
  3 files / 50 lines outside *.md, and blik's own kill guard goes with it)
- **Decisions:** none new
- **Done when:** the handoff is applied and deleted; `just docs-check` prints `check: ok`;
  `just ascii-check` clean; `just bench-test` passes.

> No Rust changed. The standard's own upgrade, delivered as `standard_handoff.md` (2.6.0 ->
> 2.8.0; the upgrade landed 2.8.1, whose only change is the plan-progress mod).

## What + why
The owner ruled to apply the handoff after the overnight bench (journal 0102), so the repo
and the CPU stayed quiet while it measured. The run is over; the handoff comes first now,
because `docs-check` is red while the file exists and no docs commit passes the hook.
- **Tooling:** `just` has no `upgrade` of its own, so `make -C ../llm_vibecoding_standard
  upgrade DEST=$PWD` refreshed `standard.just`, `scripts/check-standard.sh`,
  `scripts/commit-msg.sh` and the `Standard:` line. It also wrote a `standard.mk`, which blik
  dropped for the justfile (D-104, 727cf0f); deleted again.
- **Template text into CLAUDE.md:** the session-close block is not a plan step, and the
  plan is ticked with the Edit tool; `## Parked` for owner-deferred `H-n`; a pending
  sibling handoff from blik is rewritten, never stacked; never kill by name (rule 25). Also
  the close block's `parked H-n` word. TODO_human.md gets its empty `## Parked` section.
- **Check 11 (never kill by name) replaces blik's guard:** the new check scans every
  tracked code file on every commit (the pre-commit hook runs `docs-check`). It flagged
  `scripts/no-kill-by-name.py` itself: the guard's docstring and regex name the commands, and
  the check strips comments only, not strings. One check in one place is enough, so the
  guard is deleted, `just bench-test` no longer calls it, and bench/README.md points at
  check 11. The guard came from unda (journal 0098); the standard asked unda the same keep-or-drop
  question.
- **`STANDARD_TYPOGRAPHY` stays `note`:** blik's `just ascii-check` already fails every
  non-ASCII byte in tracked docs (D-045), a superset of the dashes, quotes, ellipsis and
  emoji that `fail` would catch.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** check 11's file list (check 9: tracked code by extension or shebang, minus
  `STANDARD_SKIP`) covers what the deleted guard did (bench, scripts, crates, spikes).
  **Would break if:** a kill by name hides in an extensionless file without a shebang (the
  justfile); the old guard missed that one too.
- **Assumed:** the installed pre-commit hook, written by an older `just hook`, calls the
  repo's `scripts/check-standard.sh`, so check 11 runs in it now. It passes no
  `STANDARD_TYPOGRAPHY`, which defaults to `note`, the value blik keeps.

## How to verify
- `just docs-check` -> `check: ok`; `just ascii-check`; `just bench-test`.
- `git grep -n 'no-kill-by-name' -- ':!docs/journal'` prints nothing.

## Standard feedback
- Helped: rule 24, the red `docs-check` while a handoff exists. It forced the upgrade
  before the night's docs commit instead of after it (the calibrate commit 5dd42b9 had to
  move the file aside to get through the hook).
- Hurt: rule 25's check 11 flags a guard that implements rule 25 (its docstring and regex
  are strings, not comments). A repo with its own guard has to drop it or obfuscate it; a
  marker such as `check-standard: kill-patterns` on the line would let a guard stay.
- Hurt: the upgrade writes `standard.mk` into a justfile repo that deleted it on purpose; it
  could skip it when `standard.just` is present and `standard.mk` is not.
- Never applied: `## Parked` (no owner-deferred item yet).
