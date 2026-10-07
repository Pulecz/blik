# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
with exact commands; the owner deletes an item once it is done. Results go to the journal
or DESIGN, never back into this file; `git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | the exact command or the question | what to report back.

## Run now
- **H-14** (2026-10-07, unblocks tag v0.6.7) Install and test 0.6.7: lossy WebP (journal
  0054). Packaging changed (depends += libwebp). `make dist` already staged the tarball.
  ```
  (cd dist && time makepkg -sircf)
  blik convert --to webp -o /tmp/blik-webp ~/tmp/blik_test/PHOTOS
  blik convert --to jpeg -o /tmp/blik-jpeg ~/tmp/blik_test/PHOTOS
  blik ~/tmp/blik_test/PHOTOS
  ```
  In blik: `m` on two photos, alt+x then `w` (lossy) - then alt+x then shift+w (lossless).
  Compare ~/tmp/blik_test/PHOTOS/export: the lossy .webp should be about JPEG size or
  smaller, the lossless one big.
  Report back: the makepkg time, the two convert summary lines (counts and MB only) and
  "works". Then the LLM runs namcap on the built package and tags v0.6.7.

## Decide
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands. Question: may blik sessions use ssh to it (exarch's key is authorized for
  exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
