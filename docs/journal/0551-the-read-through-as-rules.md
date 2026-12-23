# 0551 - The owner's read-through becomes rules

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-450 (amended)

## What + why
You read the list of what the public history would show and ruled each point. This commit turns the rulings into rules of `just
public-copy`, so they hold for the old history and for every commit after it. What the list held is not written here: a file
that says what was taken out would publish it.

Two kinds of rules:
- **What anybody may read** is in `scripts/release-drops.py`: no list of every installed package, no names of programs that
  only happened to run during a benchmark, no links to private pages.
- **What names the thing itself** is in two files outside the repo, `blik-words.tsv` (a text and what stands there instead) and
  `blik-drop.tsv` (whole files and lines).

A test name in `ipc.rs` and `video-test.py`, and a comment in `Cargo.toml`, changed here as well, so the program's source in
the copy stays byte for byte the one of this repo. README says what inspired blik.

## Concepts explained
- **Why programs get numbers and not one common name:** a record lists windows as `"name": count`. Two entries with the same
  name in one JSON object are one entry to most readers, and a count would vanish. The numbers start again in each file, in the
  order the history first names them, so a later commit never renumbers an older one.

## Decision ledger
- **Assumed:** a search of every line the history ever added, for the words of the list, finds what the list meant. Breaks if:
  the same thing is said in other words. auditer reads the copy after this.
- **Risk:** the needed programs are a list by hand. A program missing from it is hidden, never shown, so a miss costs a detail
  of a record.
- **Trap:** one list of patterns was a plain string with line breaks in it, and Python refused the file. The self-test showed
  it at once.
- **Rejected:** exact lines in the drop list for each phrase. A line that is edited later would no longer match, and lines with
  a tab or in a commit message cannot be such rows at all.

## How to verify
`python -I scripts/public_copy.py --selftest`: 17 checks in 7 s, six of them new.

## What this unlocks / next
- The last copy with `--anew`, then auditer (T-107).
