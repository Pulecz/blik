# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
with exact commands; the owner deletes an item once it is done. Results go to the journal
or DESIGN, never back into this file; `git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | the exact command or the question | what to report back.

## Run now
- **H-12** (2026-10-07, unblocks tag v0.6.5) Install and test 0.6.5: `blik shrink` and
  `blik convert` (journal 0050). `make dist` already staged the tarball.
  ```
  (cd dist && makepkg -sircf)
  find PHOTOS -type f -exec sha256sum {} + | sort | sha256sum     # before
  blik shrink -o /tmp/blik-shrunk -r PHOTOS
  blik convert -o /tmp/blik-avif --to avif /tmp/blik-shrunk
  find PHOTOS -type f -exec sha256sum {} + | sort | sha256sum     # after: must match
  ```
  PHOTOS = any photo folder of yours (it is only read). Open a few outputs in blik: upright,
  sharp, about 2048 px. Report back: the two summary lines (counts and MB only) and "works"
  (or what does not). Then the LLM tags v0.6.5.

## Decide
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands. Question: may blik sessions use ssh to it (exarch's key is authorized for
  exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
