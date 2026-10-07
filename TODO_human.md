# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
with exact commands; the owner deletes an item once it is done. Results go to the journal
or DESIGN, never back into this file; `git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | the exact command or the question | what to report back.

## Run now
- **H-16** (2026-10-07, unblocks tag v0.6.9) Install and test 0.6.9: `blik strip`, `blik
  orient` (journal 0056). They only READ ~/tmp/blik_test/PHOTOS and write into new folders
  next to it. `make dist` already staged the tarball.
  ```
  (cd dist && makepkg -sircf)
  blik strip -o ~/tmp/blik_test/out-strip ~/tmp/blik_test/PHOTOS
  blik strip --gps-only -o ~/tmp/blik_test/out-gps ~/tmp/blik_test/PHOTOS
  blik orient -o ~/tmp/blik_test/out-orient ~/tmp/blik_test/PHOTOS
  exiftool -q -q -if '$Make' -p x ~/tmp/blik_test/out-strip | wc -l
  exiftool -q -q -if '$GPSLatitude' -p x ~/tmp/blik_test/out-gps | wc -l
  exiftool -q -q -if '$DateTimeOriginal' -p x ~/tmp/blik_test/out-gps | wc -l
  exiftool -q -q -if '$Orientation# and $Orientation# != 1' -p x ~/tmp/blik_test/out-orient | wc -l
  ```
  Expected: the four counts are 0, 0, 10 (every photo keeps its date), 0. orient may skip
  rotated photos as "not MCU-aligned" (a camera size like 4592x3448 is not a multiple of 16)
  - that count is part of the result; upright ones are copied. Open a few files
  of each folder in blik: upright, colours as the originals. Remove the folders when done:
  `rm -r ~/tmp/blik_test/out-strip ~/tmp/blik_test/out-gps ~/tmp/blik_test/out-orient`.
  Report back: the three summary lines and the four counts (numbers only) + "works". Then
  the LLM tags v0.6.9.

## Decide
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands. Question: may blik sessions use ssh to it (exarch's key is authorized for
  exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
