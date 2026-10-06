# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
with exact commands; the owner deletes an item once it is done. Results go to the journal
or DESIGN, never back into this file; `git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | the exact command or the question | what to report back.

## Run now
- **H-8** (2026-10-06, unblocks tag v0.6.1) Install and test 0.6.1 (the HEIF/AVIF fix,
  journal 0038; packaging fixes, journal 0040). `make dist` already staged the tarball.
  ```
  (cd dist && makepkg -sircf)
  namcap dist/blik-0.6.1-1-x86_64.pkg.tar.zst
  blik tmp_broken_avifs/cr
  blik --grid tmp_broken_avifs/cr
  ```
  Report back: "works" (+ namcap output if it prints an E: line). Then the LLM tags v0.6.1;
  tmp_broken_avifs/ can be deleted after.

## Decide
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands. Question: may blik sessions use ssh to it (exarch's key is authorized for
  exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
- **H-6** (2026-10-06, optional) `make hook` installs the pre-commit (docs-check) and
  commit-msg (tier-1 bound) hooks. It runs chmod, so it is yours. `make docs-check` is
  green since standard 2.2.0 (journal 0036), so the hook will not block commits.
  ```
  make hook
  ```
  Report back: nothing needed.
