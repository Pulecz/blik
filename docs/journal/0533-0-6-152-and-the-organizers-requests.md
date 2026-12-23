# 0533 - 0.6.152, and the organizer's two requests

- **Date:** 2026-12-23
- **Commits:** d470ed3, aa52d15, this commit
- **Tier:** 2
- **Decisions:** none new
- **Tag:** v0.6.152

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
**Two answers over each other.** The media library organizer's buttons answer under the button that was clicked. The
answer is wider than the button, so rating up and then down within 1.5 s printed two texts into each other. Now a tile
shows one answer, the newest. The older one is no longer true anyway.

**Copies of one video in step.** Its second request of the day: 2 to 6 copies of the same video, played at the same moment,
although they differ in frame rate, length and size. What blik has (`--clip-screens`) was built for short clips of one
rate and counts frames, and frame 250 is second 10 in one copy and second 5 in another. It read that in our DESIGN and is
right. Filed as T-530, not built: how long an exact jump takes in a whole 4K film is unknown, so a trial (S38) comes first.

**A name in a commit message.** The rule says labels, never the private projects' names, in files and commits, but the
check read only files. Today a name went into both; the check found the file, and the unpushed commit was amended. It reads
the messages since the last tag too now.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a second answer always replaces the first. **Would break if:** a controller answers two different things on
  one tile at once; the first is then shown shorter than 1.5 s.

## How to verify
The suites on the package on testpc, 2026-12-23: 1578 checks, no fail, 448 s. `just wide-test` with
`BLIK=bench/scratch/pkg-0.6.152/usr/bin/blik`: 58 of 58. `python -I scripts/names_check.py --selftest`.
