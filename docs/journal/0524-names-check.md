# 0524 - the package lists without private names, and a check that keeps them out

- **Date:** 2026-12-22
- **Commits:** this commit; the documents went in d927442, the code in 0523
- **Tier:** 2
- **Decisions:** D-388 (labels, never names)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Each benchmark run saves two files beside its numbers: a record of the machine and the list of every installed
package. 189 of those lists held the names of four of your private packages, and 70 records held them too, as programs
that were busy at the time or as titles of blik's own commits.

- **The name became its label, the version stayed.** In a list the label is one word (`a-video-re-encoder 0.4-1`). Two
  packages under the same label ("a private repo") are numbered. The record holds a checksum of its list; it was
  worked out again, after the old one had been seen to match, for all 189.
- **Nothing is lost for a comparison.** `bench/manifest.py --diff` on two old records gives the same lines as before,
  the labelled packages under their new words.
- **New records are labelled as they are written** (`bench/manifest.py`, and through it the video bench).
- **`just names-check`** looks for all 44 names of your map in every file and every path and prints the place, never
  the name. It takes 0.1 s and runs with `just ascii-check`, so before every commit of documents too. Someone without
  your map gets one line that says it was skipped.

The documents before it (d927442): 144 files. A script knew the possessive, a cited id, a sibling's path and a name
inside your quote, where the label stands in square brackets. Nine files were renamed.

## Concepts explained
- **Why the names stay out of the check's own output.** Its output lands in logs and in chat. A line of the map says
  which name it is to whoever has the map, and nothing to anyone else; release-check does the same.
- **A name inside a longer name.** One public project of yours begins with the name of a private one. The check reads
  the public names of the map too and lets those pass.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a name under six letters counts only as a whole word, a longer one also at the start of a word, as
  release-check counts. **Would break if:** release-check changes its rule; it is run in full before the first push.
- **Accepted:** the number behind a repeated label follows the order of the map. A row added above it moves the
  number, and an old and a new list then differ in that word.
- **Accepted:** the command-line bench writes its record inside bench_kit, where blik's labels do not reach. The check
  finds such a record before it is committed; bench_kit has the ask.
- **Accepted:** the git history keeps the names until the scrub at the first push (T-069). A commit message is read by
  no check, only by whoever writes it.

## How to verify
`just names-check`; `python -I bench/manifest.py --selftest`; `python -I bench/manifest.py --diff` on two files of
bench/results.
