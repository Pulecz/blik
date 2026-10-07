# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
with exact commands; the owner deletes an item once it is done. Results go to the journal
or DESIGN, never back into this file; `git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | the exact command or the question | what to report back.

## Run now
- **H-17** (2026-10-07, unblocks tag v0.6.10) Install and test 0.6.10: `blik check`, `blik
  stats` (journal 0058). Read-only on ~/tmp/blik_test/PHOTOS; the damage test runs on a copy
  in ~/tmp/blik_test/check-copy. `make dist` already staged the tarball.
  ```
  (cd dist && makepkg -sircf)
  blik check ~/tmp/blik_test/PHOTOS; echo "exit $?"
  blik stats ~/tmp/blik_test/PHOTOS
  mkdir ~/tmp/blik_test/check-copy
  cp ~/tmp/blik_test/PHOTOS/*.JPG ~/tmp/blik_test/check-copy/
  f=$(ls ~/tmp/blik_test/check-copy/*.JPG | head -1); head -c 3000000 "$f" > "$f.cut.jpg"
  blik check ~/tmp/blik_test/check-copy; echo "exit $?"
  rm -r ~/tmp/blik_test/check-copy
  ```
  Expected: first check `10 ok, 0 warning, 0 damaged`, exit 0 (a damaged or warning line on
  a good camera photo is a false alarm - report its reason text). stats: 10 images, your
  camera, dates 2022-11-30 .. 2023-05-05 on 10 days. Second check: `10 ok ... 1 damaged`,
  exit 1.
  Report back: the two check summary lines + exit codes, and "stats looks right" (or the
  stats output - it holds no file names). Then the LLM tags v0.6.10.

## Decide
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands. Question: may blik sessions use ssh to it (exarch's key is authorized for
  exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
