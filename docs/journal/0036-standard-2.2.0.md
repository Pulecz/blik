# 0036 - llm_vibecoding_standard 2.1.0 -> 2.2.0 (vendored eframe skipped, docs-check green)

- **Date:** 2026-10-06
- **Commits:** this commit
- **Tier:** 1 (the handoff's tier: tooling refreshed verbatim + one Makefile line)
- **Decisions:** D-050
- **Done when:** the handoff is applied and deleted; `make docs-check` prints `check: ok`;
  `make ascii-check` clean.

> No Rust changed. The standard's own upgrade, delivered as `standard_handoff.md`.

## What + why
2.2.0 fixes the bug blik reported in journal 0034: the standard's skip list
(`STANDARD_SKIP`) now accepts code files and directory prefixes. blik sets `STANDARD_SKIP :=
vendor/eframe/` in the Makefile (33 upstream files, O-7), so the seven unicode lines in
upstream eframe no longer fail the check, and `make docs-check` is green for the first time
since the 2.1.0 upgrade. That also makes TODO_human H-6 (`make hook`) usable.

Other 2.2.0 additions do not touch blik: `STANDARD_FORK_BASE` is for forks of whole upstream
repos (blik vendors one crate and skips it), `make selftest` and the licences live in the
standard's repo. No template text changed in 2.2.0, so CLAUDE.md, DESIGN and the journal
template needed nothing beyond the stamp. Rule 20 check: no dependency manifest changed
since adoption (`git diff b1657d2 -- Cargo.toml Cargo.lock crates/*/Cargo.toml` is empty).

## Key files walked
- `standard.mk`, `scripts/check-standard.sh` - refreshed verbatim by `upgrade`.
- `Makefile` - `STANDARD_SKIP := vendor/eframe/` before `include standard.mk`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** nothing under `vendor/eframe/` is blik's text to check. **Would break if:**
  blik edits a vendored file and adds unicode there - the skip hides it. Mitigated:
  `make ascii-check` (blik's own) still reads every tracked *.rs. **DESIGN bet:** D-050.

## How to verify
- `make docs-check` -> `check: skip: 33 code or doc files under vendor/eframe/` and
  `check: ok`; `make ascii-check` -> `ASCII clean`.

## Standard feedback
- Helped: rule 24, the handoff round trip - blik's bug report (journal 0034) came back as a
  fixed release the same day, with the exact skip syntax blik needed.
- Never applied: `STANDARD_FORK_BASE` (blik is not a fork; it vendors one crate).
