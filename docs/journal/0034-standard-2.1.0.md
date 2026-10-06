# 0034 - llm_vibecoding_standard 1.3.0 -> 2.1.0

- **Date:** 2026-10-06
- **Commits:** this commit
- **Tier:** 2 (tooling refresh is over the tier-1 bound of 3 files / 50 lines)
- **Decisions:** D-045
- **Done when:** the handoff is applied and deleted; `make docs-check` red only on the
  seven vendored eframe files (a standard bug, reported); `make ascii-check` clean.

> No Rust changed. This is the standard's own upgrade, delivered as `standard_handoff.md`.

## What + why
The standard shipped 2.0.0 and 2.1.0 on the same day blik adopted 1.3.0 (journal 0033). The
handoff asked for: the tooling refresh (`make -C ../llm_vibecoding_standard upgrade`), the
template text merged by hand, the old `check` target renamed, and a journal entry with
standard feedback. What changed for blik:

- The standard's target is now `make docs-check` (docs only, under a second). That removes
  the name collision of journal 0033, so blik's cargo check is `make check` again, as it
  was before the adoption; `cargo-check` is gone.
- Width: the standard's default is 128 now. blik's docs stay wrapped at 92 (no rewrap
  back); new prose may run to 128.
- ASCII: the standard now checks ASCII in CODE and allows unicode in docs. blik keeps its
  own stricter rule (ASCII everywhere, `make ascii-check`), so nothing changes in practice.
- CLAUDE.md: the read order starts with "apply any `*_handoff.md` first"; a short
  `## Self-test` section (four questions answered from the docs); the shell rule (scripts
  in sh/bash, no zsh-only syntax); the sibling-handoff rule; `make hook` listed as the
  owner's (it runs chmod, which blik's rules forbid the agent).
- `scripts/commit-msg.sh` arrives (the tier-1 bound check, installed only by `make hook`).
- docs/journal/TEMPLATE.md gains a `## Standard feedback` section.

One finding: the new code-ASCII pass fails on seven upstream files in `vendor/eframe`, and
the standard's STANDARD_SKIP cannot exempt code files (its validation only accepts entries
that matched a doc). Reported as `../llm_vibecoding_standard/image_viewer_organizator_handoff.md`
with the line numbers; `docs-check` stays red on exactly those files until the standard
fixes it. Patching blik's copy of the checker was ruled out: `upgrade` refuses edited
tooling, so a local fix would block every later upgrade.

## Concepts explained (process)
- Handoff: a cross-repo message dropped as an untracked file in the receiver's root. The
  receiver applies it first, deletes it, commits; the sender never edits the receiver's
  other files. blik used the same channel back to report the checker bug.

## Key files walked
- `standard.mk`, `scripts/check-standard.sh`, `scripts/commit-msg.sh` - refreshed verbatim.
- `Makefile` - `include standard.mk`; `check` = cargo check again.
- `CLAUDE.md`, `docs/journal/TEMPLATE.md`, `DESIGN.md` (D-045).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a red `docs-check` on vendored files is tolerable until the standard fixes
  STANDARD_SKIP. **Would break if:** a real docs failure hides among the vendor lines -
  mitigated: the vendor lines are the only failure today, and any other failure prints its
  own `check:` line. **DESIGN bet:** D-045.
- **Assumed:** blik's stricter ASCII-in-docs rule costs nothing extra. **Would break if:** a
  doc genuinely needs unicode (a place name, a symbol) - then that file's case is decided
  then, against D-045.

## How to verify
- `make docs-check`: only `vendor/eframe/...: non-ASCII` lines and the code-ASCII summary.
- `make help` lists `check` (cargo) and `docs-check`; `make ascii-check` -> `ASCII clean`.

## Standard feedback
- Helped: rule 24, the upgrade handoff was exact (command, merge steps, what changed); the
  `upgrade` target's refuse-if-edited guard made "never patch the checker locally" obvious.
- Helped: rule 19, grounding the plan found the `make check` collision before any edit.
- Hurt: 1.3.0's 92-column rule cost blik a 4894-line rewrap, which also folded eight
  section labels into list items (fixed in fd552dd); 2.0.0 dropped the 92 default the same
  day. A width change that forces a mass rewrap deserves a soak period before adopters run
  it.
- Hurt: the 2.0.0 code-ASCII pass has no working exemption for vendored upstream code
  (STANDARD_SKIP validation, reported by handoff).
- Never applied: rule 14 (no external review this cycle); rule 20 (no dependency changed
  since adoption).
