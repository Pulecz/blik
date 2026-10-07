# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
with exact commands; the owner deletes an item once it is done. Results go to the journal
or DESIGN, never back into this file; `git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | the exact command or the question | what to report back.

## Run now
- **H-25** (2026-10-07, unblocks the T-035 default threshold; part 1 of the 0.6.17 test,
  parts 2-3 follow with the package) Are `blik dupes`' near groups on your PHOTOS really the
  same shot? blik prints the groups with their file names for you; only your verdict comes back.
  ```
  blik dupes -r ~/tmp/blik_test/PHOTOS
  ```
  For each `near (N files, distance up to D):` group, open its files together (a list of files
  is a playlist; space / backspace step through it), e.g.:
  ```
  blik ~/tmp/blik_test/PHOTOS/FIRST.JPG ~/tmp/blik_test/PHOTOS/SECOND.JPG
  ```
  (FIRST / SECOND = the names that group lists.)
  Report back: per group, "same" or "different" plus its D, e.g. `1: same 2, 2: different 4, ...`.
  Also: merge ~/.config/blik/config.toml.new (0.6.15 / 0.6.16 added [session], [open_with] and
  the o / e keys), then delete it.

## Decide
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands. Question: may blik sessions use ssh to it (exarch's key is authorized for
  exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
