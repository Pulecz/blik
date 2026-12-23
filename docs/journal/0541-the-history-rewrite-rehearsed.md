# 0541 - The history rewrite, rehearsed (T-069)

- **Date:** 2026-12-23
- **Commits:** this commit; the last rehearsal's numbers follow in docs/public-release.md
- **Tier:** 2
- **Decisions:** none

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Before the first push every commit is rewritten: private names, this PC's name, addresses and home folders go out of all of the
history, not only out of today's files. That can be done once, so it was tried on a copy. blik's own repository was not touched.

The rewrite took 5 minutes and every count agreed: 1740 commits, 135 tags, no old hash left. The checking program then went
from 139,596 failures to 2,894. Three kinds stayed:
- **Names with a capital letter.** The rewriting tool looks for a name exactly as the map writes it, the checking tool does not
  care about capitals. So a name at the start of a sentence stayed, and the rewriting tool's own last check said "0 left". The
  copy of the map gets those spellings as rows of their own; the tool's makers are told.
- **Made-up home folders and the maintainer's address in old versions of files.** `scripts/release-drops.py` reads every line
  the history ever added, in 3 seconds, and writes the list the tool takes. On the day it is run again.
- **Other people's text** in vendored code, and two texts of tests. They stay, each with a reason in `.release-check`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a line that is wrong is wrong wherever it stands in that file; the list works by whole lines. **Would break if:**
  the same line were right somewhere else in the same file.
- The counts in `.release-check` are exact and include the history, so they can only be written on the day.

## How to verify
`python -I scripts/release-drops.py > drop.tsv`; then the steps of docs/public-release.md.
