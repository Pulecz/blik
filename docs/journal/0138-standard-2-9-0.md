# 0138 - llm_vibecoding_standard 2.8.1 -> 2.9.0

- **Date:** 2026-10-12
- **Commits:** this commit
- **Tier:** 1 (the refreshed helper files count for neither tier-1 bound; the rest is *.md)
- **Decisions:** none new
- **Done when:** the handoff is applied and deleted; `just docs-check` prints `check: ok`;
  `just ascii-check` clean.

> No Rust changed. The standard's own upgrade, delivered as `standard_handoff.md`.

## What + why
The handoff arrived during the 0.6.33 release (03:27). `docs-check` is red while it exists,
so it went in before the next docs commit (H-50's result, journal 0139).
- **Tooling:** `make -C ../llm_vibecoding_standard upgrade DEST=$PWD` refreshed
  `standard.just` (the new `STANDARD_CODE_UNICODE` list, empty here),
  `scripts/check-standard.sh`, `scripts/commit-msg.sh` and the `Standard:` line. It wrote a
  `standard.mk` again, which blik dropped for the justfile (D-104); deleted again, as in
  journal 0101.
- **Rule 4 (real-device work is a conversation):** CLAUDE.md's EXECUTION MODEL now says what
  the session runs itself (bench chunks on DP-1 with the owner's go per run, headless tests,
  selftests) and what an `H-n` holds: numbered steps with each command inline, only what the
  owner's hands or judgement must do, printed in chat when created, a system action agreed
  alone. The owner's photo folders stay code-goes-to-the-data. blik's package tests stay
  scripts (D-096): the GUI judgement is the owner's, the script carries the commands.
  TODO_human's header and spikes/README's RUN.md line follow; older items get the shape when
  next touched.
- **Rule 26 (estimates):** blik had it as D-137 since 2026-10-11; the plans line now carries
  `(~N min)` and the progress line `(~X min, Y in)`, as the template does.
- **Rule 27 (no first-person authorship for the owner):** a new hard rule in CLAUDE.md.
- **Session close:** an `H-n` added or continued has its remaining steps in the final message;
  blik's close block already had its `Estimates:` line.
- **Not taken:** the localized-UI clause of rule 11 (`STANDARD_CODE_UNICODE`). blik has no
  localized text and keeps its stricter ASCII rule (D-045).
- **Rule 20 backfill:** none needed; the two new crates of 0.6.32 / 0.6.33 have D-144 and D-145.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the installed pre-commit hook (written by an older `just hook`) runs the
  repo's `scripts/check-standard.sh`, so the refreshed checks apply without reinstalling it.
  It passes no `STANDARD_CODE_UNICODE`, which defaults to empty, blik's value.
- **Assumed:** hNN.sh scripts fit rule 4's "never a copy-paste list". **Would break if:** the
  standard reads a package test on a reachable machine as session-run work; then the GUI
  steps stay the owner's and the script's headless parts move to the session.

## How to verify
- `just docs-check` -> `check: ok`; `just ascii-check`.

## Standard feedback
- Helped: rule 4. H-50 (journal 0139) ran as a conversation the same night: the session ran
  both bench chunks and the comparison, and the owner's only step was closing windows.
- Helped: rule 26, already lived here as D-137; the plan-progress band named the overrun of
  step 1 (a lost run) at once.
- Hurt: the upgrade writes `standard.mk` into a justfile repo that deleted it on purpose, a
  second time (journal 0101 asked the same).
- Hurt (small): check 12's note fired on TODO_human's own header line saying an item never
  points at RUN.md; reworded to "a spike doc".
- Never applied: rule 11's `STANDARD_CODE_UNICODE` (no localized text); rule 27's check
  found nothing.
