# 0041 - llm_vibecoding_standard 2.2.0 -> 2.5.3

- **Date:** 2026-10-06
- **Commits:** this commit
- **Tier:** 1 (the handoff's tier: tooling refreshed verbatim, template text merged)
- **Decisions:** none new (D-050 still holds: `STANDARD_SKIP := vendor/eframe/`)
- **Done when:** the handoff is applied and deleted; `make docs-check` ok with the new
  spike-verdict check; `make ascii-check` clean.

> No Rust changed. The standard's own upgrade, delivered as `standard_handoff.md`.

## What + why
Four standard releases landed the same day. What changed for blik:

- The commit-msg hook (installed by `make hook`, TODO_human H-6) now also refuses a
  `Tier: 2` commit that stages code without its docs/journal entry, and a `Reasoning:`
  without all of `What was wrong:` / `Evidence:` / `Ruled out:`. blik already follows both;
  the hook makes a slip impossible. H-6 is ready to run: no hooks are installed yet.
- `docs-check` check 7: a spike folder with a RUN.md must have a RESULTS.md verdict. All of
  blik's spike folders pass.
- DESIGN "Risk register (section 8)" gains a table whose `Blocks` column is a milestone id
  or `-` (R-1 v0.1 ... R-9 v0.8); spikes/README's Status table gains the same column.
  Before, "blocks" was prose and could not be checked against a tag.
- CLAUDE.md: the plan-checklist convention in "Session close" (`- [ ] step` lines, a
  `done N of M` chat line) and a `# Compact instructions` section saying what survives a
  context compaction (the plan file and its checklist first).
- POSTMORTEM: "Which assumptions broke" lines now read `D-nnn, journal NNNN: <line>`; the
  2026-10-06 entry was rewritten that way (its second line had no ledger line to cite, and
  says so).

Rule 20 check: no dependency changed since adoption (`git diff b1657d2` on the manifests
shows only the 0.6.1 version line).

## Key files walked
- `standard.mk`, `scripts/check-standard.sh`, `scripts/commit-msg.sh` - refreshed verbatim.
- `CLAUDE.md`, `DESIGN.md` (risk table), `spikes/README.md`, `POSTMORTEM.md`,
  `TODO_human.md` (H-6).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the milestone ids in the new Blocks columns are right (taken from ROADMAP and
  the spike dates). **Would break if:** a spike gated a different milestone than its PASS
  date suggests - harmless for done spikes; for open ones (S3, S7, S10) the id is the
  milestone ROADMAP names. **DESIGN bet:** D-024.

## How to verify
- `make docs-check` -> `check: ok`; `make help` still lists `hook`; `make ascii-check`.

## Standard feedback
- Helped: rule 24 again - the handoff named every template hunk; the stale-handoff rewrite
  (2.5.3) is why this one arrived at all.
- Helped: the Blocks column - writing it showed R-6 and R-7 block v1.0 with no spike, which
  the prose never said.
- Never applied: plan-progress mod (optional, not installed); STANDARD_FORK_BASE.
