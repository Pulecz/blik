# 0550 - The copy that goes public

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-450

## What + why
blik goes public with its history, but without the private names in it. The rehearsal (journal 0541) was done by hand on a
clone. Now one command does it, `just public-copy`, because it has to run again for every commit that follows.

The point of it: **a commit gets the same new id each time.** So auditer can read the copy today, and what is built next week
comes on top of what it read, in place of a new history that nobody has read. The script checks this at the end of every run,
and when one id would change it stops and leaves the copy alone.

What could change an id is a name put on the list that old text holds, or a line taken out of the history. Both come from the
owner's read-through, so that comes before auditer.

## Concepts explained
- **Why ids depend on everything before:** a commit's id is computed from its files, its message and its parent's id. One
  changed word in an old commit gives that commit, and every later one, a new id.

## Decision ledger
- **Assumed:** `scrub-history` gives the same result for the same input. Seen on the made-up repo of the self-test; on the real
  one when the next copy is made. Breaks if: its makers change how it replaces a name; then the run is refused.
- **Risk:** the ids depend on two private files outside the repo. If they are lost after the push, the copy cannot grow by this
  way.
- **Trap:** `git clone --single-branch` brought 33 of 138 tags without a word. The first run refused itself over it; the tags
  are fetched by name now, and the self-test has a second tag.
- **Rejected:** a `.release-check` written in the copy: it would be a commit that this repo does not have, and the next run
  would be refused.

## How to verify
`python -I scripts/public_copy.py --selftest` (1 s); `just public-copy` says how many commits are new.

## What this unlocks / next
- The owner's read-through, then the last copy with `--anew`, then auditer (T-107).
