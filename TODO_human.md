# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
with exact commands; the owner deletes an item once it is done. Results go to the journal
or DESIGN, never back into this file; `git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | the exact command or the question | what to report back.

## Run now
- **H-24** (2026-10-07, unblocks tag v0.6.16) Install and test 0.6.16: `blik dupes` (journal
  0077) and bulk rotate over marked images (journal 0078). Writes only into ~/tmp/blik_test/h24.
  ```
  (cd dist && makepkg -sircf)
  mkdir -p ~/tmp/blik_test/h24/sub
  cp ~/tmp/blik_test/PHOTOS/P1260112.JPG ~/tmp/blik_test/h24/
  cp ~/tmp/blik_test/PHOTOS/P1260112.JPG ~/tmp/blik_test/h24/sub/copy.JPG
  magick ~/tmp/blik_test/PHOTOS/P1260112.JPG -resize 50% ~/tmp/blik_test/h24/half.jpg
  magick ~/tmp/blik_test/PHOTOS/P1260112.JPG -crop 1024x768+0+0 +repage ~/tmp/blik_test/h24/aligned.jpg
  magick ~/tmp/blik_test/PHOTOS/P1260112.JPG -crop 1000x750+0+0 +repage ~/tmp/blik_test/h24/odd.jpg
  blik dupes -r ~/tmp/blik_test/h24
  blik dupes -r --json ~/tmp/blik_test/h24 2>/dev/null | cut -c1-60
  blik dupes -r ~/tmp/blik_test/PHOTOS | tail -n 1
  blik ~/tmp/blik_test/h24
  rm -rf ~/tmp/blik_test/h24
  ```
  - First `blik dupes`: an "exact (2 files ..." group with P1260112.JPG and sub/copy.JPG, and a
    "near (2 files, distance up to N)" group with P1260112.JPG and half.jpg. aligned.jpg and
    odd.jpg are in no group.
  - The `--json` line: two lines starting `{"kind":"exact"` and `{"kind":"near"`.
  - On PHOTOS: only the summary line (no names).
  - In the viewer, Enter for the grid:
    1. mark P1260112.JPG, aligned.jpg and odd.jpg with m;
    2. alt+r: a prompt "Rotate CW 3 images" with counts (aligned.jpg is lossless, odd.jpg
       needs a re-encode);
    3. press s: the status says "rotated CW 3: ... lossless, 0 re-encoded, ... skipped", the
       thumbnails turn;
    4. u: "undo: N of N files back";
    5. alt+r again, Enter: the re-encode count is 1 or more; u again.
  - q quits.

  Report back:
  - the dupes groups ok or what differed, and the PHOTOS summary line;
  - the prompt's three counts and the status lines after s, u, Enter, u.

## Decide
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands. Question: may blik sessions use ssh to it (exarch's key is authorized for
  exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
