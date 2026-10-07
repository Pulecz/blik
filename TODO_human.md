# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
with exact commands; the owner deletes an item once it is done. Results go to the journal
or DESIGN, never back into this file; `git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | the exact command or the question | what to report back.

## Run now
- **H-19** (2026-10-07, unblocks tag v0.6.12) ONE combined test of 0.6.12 (journals
  0060-0064): the `blik check` camera-preview fix, the "damaged JPEG" line in the viewer,
  shift+alt+s, `[edit] crop_aspect_ratios`, the `?` key help. Everything below reads
  ~/tmp/blik_test/PHOTOS only; changes happen in the copy ~/tmp/blik_test/check-copy.
  ```
  (cd dist && makepkg -sircf)
  blik check ~/tmp/blik_test/PHOTOS; echo "exit $?"
  mkdir ~/tmp/blik_test/check-copy
  cp ~/tmp/blik_test/PHOTOS/*.JPG ~/tmp/blik_test/check-copy/
  f=$(ls ~/tmp/blik_test/check-copy/*.JPG | head -1); head -c 3000000 "$f" > "$f.cut.jpg"
  blik check ~/tmp/blik_test/check-copy; echo "exit $?"
  blik "$f.cut.jpg"
  printf '[edit]\ncrop_aspect_ratios = ["2:1"]\n' > ~/tmp/blik_test/crop.toml
  blik --config ~/tmp/blik_test/crop.toml "$f"
  magick identify -format '%f %wx%h\n' ~/tmp/blik_test/check-copy/export/*
  rm -rf ~/tmp/blik_test/check-copy ~/tmp/blik_test/crop.toml
  ```
  In the first viewer (`blik "$f.cut.jpg"`, the cut copy):
  1. An amber line bottom-left: `damaged JPEG: cut off (no end-of-image marker) - the
     missing part shows grey`.
  2. `?` opens the key list (sections navigate ... app); Esc closes; F1 opens it too. Enter
     (grid), `?` there; Enter back; `t` (tree), `?` shows the tree's keys; Esc, `t`.
  3. Press `l` (the next photo, intact). Then shift+alt+s: a box with 2048. Type `big` +
     Enter: it stays open with "size big: a number 1-65535". Clear it, type `800` + Enter:
     "shrink: 1 written ..." in the status line. q quits.
  In the second viewer (the crop config): alt+c, then drag with Shift held: the box snaps
  only to 2:1 or 1:2. Esc cancels (do NOT press Enter - it would write the crop). q quits.
  Expected: first check `10 ok, 0 warning, 0 damaged`, exit 0; second `10 ok, 0 warning, 1
  damaged`, exit 1; `magick identify` prints one file 800x601 (601x800 for a portrait).
  Report back: the two check summary lines + exit codes, the identify line, and for items
  1-3 and the crop "ok" or what differed. Then the LLM tags v0.6.12.

## Decide
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands. Question: may blik sessions use ssh to it (exarch's key is authorized for
  exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
