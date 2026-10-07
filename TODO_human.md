# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
with exact commands; the owner deletes an item once it is done. Results go to the journal
or DESIGN, never back into this file; `git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | the exact command or the question | what to report back.

## Run now
- **H-21** (2026-10-07, unblocks tag v0.6.14) Install and test 0.6.14: the leaner build
  (journals 0071, 0072) - same features, ~2.7 MB smaller binary, AVIF output now a build
  switch (on), the PKGBUILD reads a `_features=` line. Everything writes into
  ~/tmp/blik_test/h21 only.
  ```
  (cd dist && makepkg -sircf)
  ls -l /usr/bin/blik
  mkdir ~/tmp/blik_test/h21
  blik convert -o ~/tmp/blik_test/h21 --to avif ~/tmp/blik_test/PHOTOS/P1260112.JPG
  printf '<svg xmlns="http://www.w3.org/2000/svg" width="400" height="300">' > ~/tmp/blik_test/h21/t.svg
  printf '<rect width="400" height="300" fill="red"/>' >> ~/tmp/blik_test/h21/t.svg
  printf '<circle cx="200" cy="150" r="80" fill="blue"/></svg>' >> ~/tmp/blik_test/h21/t.svg
  blik ~/tmp/blik_test/h21/t.svg
  blik ~/tmp/blik_test/PHOTOS
  rm -rf ~/tmp/blik_test/h21
  ```
  Expected: `/usr/bin/blik` about 28.4 MB (0.6.13: 31.1 MB); convert prints "1 written"
  with an .avif in h21; the SVG viewer shows a red rectangle with a blue circle; the photo
  viewer behaves as in 0.6.13 (riffle a few, Enter grid, `?`). q quits each.
  Optional, for `make test-features` (a dev tool, never a build dependency): `sudo pacman -S
  cargo-hack`.
  Report back: the size, "ok" or what differed. Then the LLM runs namcap on the built
  package (the PKGBUILD changed) and tags v0.6.14.


## Decide
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands. Question: may blik sessions use ssh to it (exarch's key is authorized for
  exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
