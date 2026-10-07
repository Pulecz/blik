# 0051 - llm_vibecoding_standard 2.5.3 -> 2.6.0

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 1 (the handoff's tier: tooling refreshed verbatim + template text)
- **Decisions:** none new
- **Done when:** the handoff is applied and deleted; `make docs-check` prints `check: ok`;
  `make ascii-check` clean.

> No Rust changed. The standard's own upgrade, delivered as `standard_handoff.md`.

## What + why
The owner dropped `standard_handoff.md` (2.5.3 -> 2.6.0) mid-session; docs-check turned red
on the GUI-slice docs commit, which is how it was noticed. The project rule is to apply a
handoff before other work, so the slice waits one commit.

- `make -C ../llm_vibecoding_standard upgrade DEST=$PWD` refreshed `standard.mk`,
  `scripts/check-standard.sh`, `scripts/commit-msg.sh` and bumped the `Standard:` line.
- Template hunks applied to CLAUDE.md: the plan-checklist sentence moved from "Session
  close" into the plans rule (written when a plan is approved, not remembered at the end);
  rule 13 now reads "Ask before launching subagents; do not propose them either".
- spikes/README.md gained the status-word legend (`ready` = RUN.md written, the owner runs
  it).
- No dependency manifest changed since 2.5.3 except version numbers and the package
  description, so no `D-nnn` backfill.

Relevant to blik: the tier-1 bound no longer counts the standard's own helper files, and the
width pass skips them - so `STANDARD_WIDTH := 92` (blik's real wrap) is now possible; not
switched here (a separate change with its own docs-check pass).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the refreshed hooks behave like the old ones for a top-level adopter.
  **Would break if:** the nested-adopter path logic misfires here - the next commit-msg
  run shows it at once. **DESIGN bet:** none.

## How to verify
- `make docs-check` -> `check: ok`; `grep -n '^Standard:' CLAUDE.md` -> v2.6.0.

## Standard feedback
- Helped: rule 15 (the tier-1 bound) refused the 337-line move-refactor as tier 1 this
  session (359735c); folding it into the tier 2 commit with its journal was the right call.
- Hurt: rule 15, the same refusal - a pure move with tests counts as 337 changed lines, so
  a "behaviour unchanged" refactor cannot be its own commit; a move-detection allowance
  (git `--find-renames`-style, or lines that only moved) would keep refactors separable.
- Never applied: the `ready` spike status (no blik spike is owner-run yet; S12 may be).
