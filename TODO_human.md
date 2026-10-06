# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
with exact commands; the owner deletes an item once it is done. Results go to the journal
or DESIGN, never back into this file; `git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | the exact command or the question | what to report back.

## Run now
(none)

## Decide
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands. Question: may blik sessions use ssh to it (exarch's key is authorized for
  exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
- **H-6** (2026-10-06, ready now - you said yes) `make hook` installs two git hooks:
  pre-commit runs `make docs-check`; commit-msg (standard 2.5.3) refuses a `Tier: 1` commit
  over 3 files / 50 lines outside *.md, a `Tier: 2` code commit without a docs/journal
  entry staged, and a `Reasoning:` without all three labels. No hooks exist yet, so it will
  not refuse. It runs chmod, so it is yours.
  ```
  make hook
  ```
  Report back: nothing needed (the next agent commit goes through the hooks).
