# 0523 - the private projects' names leave the code

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-388 (labels, never names)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
blik goes public one day, three of its neighbours only under another account or not at all. Their names stood in 34
code files, nearly all in comments, the rest in made-up test data. This is the first half of T-413: `crates/`,
`scripts/`, `dist/`, the bench programs, the justfile. The documents and the package lists follow in an entry of their
own.

- **A comment says what the program is to blik.** Where it said the name it says "the controller" now: the program at
  the other end of the socket. That is what a stranger reading the code needs, and it is the word the code used
  already. Where a comment cites a decision, a handoff or a journal of that project, it says "the media library
  organizer's D-166", because there the project itself is meant.
- **Test data has neutral words.** A button's id, a message's first word and an mpv profile's name are free text to
  blik. The tests send `ctl-n`, `ctl` and `player` now. Nothing in blik compares them with anything.
- **The video suite's part is called `ctltiles`** (and `CTL_ALL=1` runs its four combinations).
- **`scripts/tile-log-digest.py` has no default folder any more.** Its default was that project's own state folder. It
  asks for `--dir DIR` or `--files LOG...` and stops with a line when neither is given.
- Two more names went at the same time, of a study and of a packaging standard that are private too.

A script did the replacing, from rules for the possessive and for a cited id, and wrapped the comments again. Every
changed line was read. It broke three places, put right by hand: the PKGBUILD's list of features (run together into
one paragraph), a quote inside a quote in Python, "an controller".

## Assumptions + risks (the postmortem ledger)
- **Assumed:** no test or script outside this repo asks for the old part name or the digest's default folder. The
  owner's one use of the digest (H-117) is done.
- **Accepted:** the history keeps the names until the scrub at the first push (T-069).
- **Accepted:** `6371e6cd` and other commit ids of the organizer stay in comments: a short hash names nothing.

## How to verify
`just test`, `just test-minimal`, `python -I scripts/tile-log-digest.py --selftest`, and the ipc, dialog and video
suites on 0.6.150's package, which send the new words.
