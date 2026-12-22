# 0509 - the replay of h189, and the folder that recommended itself

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-353 (owner tests are scripts), D-427 (the Open dialog)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
0.6.148 has two short scripts for the owner: `h189-screens.sh`, the redrawn screens in one blik, and `h189-first.sh`, the
question of a first start. Both are replayed headless in two orders first (`ROUTES=h189`, 47 checks).

**The replay found a fault.** The Open dialog lists the folders you had open lately, without the one you are in. Started as
`blik pictures`, blik knows that folder by its short name, while the list keeps full paths, so the two never matched and
the open folder stood in its own list. The dialog compares full paths now (`std::path::absolute`, which adds the current
folder and asks the disk nothing).

**The look suite grew** from 79 to 128 checks and from 23 to 35 s with the new screens. Its parts print their seconds now,
its two halves were balanced by them, and its budget is 45 s. Its longest part was read line by line; no wait in it ran out.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** testpc runs the look suite as fast as desktop. **Would break if:** it does not; the release's run says so,
  and that row then gets its own number.

## How to verify
`BLIK=$PWD/target/release/blik ROUTES=h189 python -I scripts/route-replay.py`.
