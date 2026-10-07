# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
with exact commands; the owner deletes an item once it is done. Results go to the journal
or DESIGN, never back into this file; `git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | the exact command or the question | what to report back.

## Run now
- **H-20** (2026-10-07, unblocks tag v0.6.13) ONE combined test of 0.6.13 (journals
  0065-0070): bytes choose the decoder, XMP into PNG / WebP, `blik fixext` + `blik
  rawsplit`, checkerboard, `n` filter, F11, drop to open, ctrl+c, and the crop ratio left
  over from H-19. Everything runs on a copy in ~/tmp/blik_test/h20.
  ```
  (cd dist && makepkg -sircf)
  mkdir ~/tmp/blik_test/h20
  cp ~/tmp/blik_test/PHOTOS/*.JPG ~/tmp/blik_test/h20/
  f=$(ls ~/tmp/blik_test/h20/*.JPG | head -1)
  cp "$f" ~/tmp/blik_test/h20/renamed.png
  blik fixext ~/tmp/blik_test/h20
  blik fixext --apply ~/tmp/blik_test/h20
  printf raw > "${f%.JPG}.RW2"
  blik rawsplit --apply ~/tmp/blik_test/h20
  ls ~/tmp/blik_test/h20/RAW
  blik undo
  blik undo
  ls ~/tmp/blik_test/h20/RAW ~/tmp/blik_test/h20/renamed.png
  exiftool -q -overwrite_original -XMP:Subject=blik-test "$f"
  blik convert -o ~/tmp/blik_test/h20/out --to webp "$f"
  blik convert -o ~/tmp/blik_test/h20/out --to png "$f"
  exiftool -q -s -s -s -XMP:Subject ~/tmp/blik_test/h20/out/*
  magick -size 400x300 xc:none -fill red -draw "circle 200,150 200,60" ~/tmp/blik_test/h20/alpha.png
  blik ~/tmp/blik_test/h20/alpha.png
  printf '[edit]\ncrop_aspect_ratios = ["2:1"]\n' > ~/tmp/blik_test/crop.toml
  blik --config ~/tmp/blik_test/crop.toml "$f"
  rm -rf ~/tmp/blik_test/h20 ~/tmp/blik_test/crop.toml
  ```
  Expected from the commands: the fixext dry run lists `renamed.png -> renamed.jpg` and
  "extension already right 10"; rawsplit "1 files moved"; `ls .../RAW` shows the .RW2;
  after the two undos `ls` says RAW does not exist and renamed.png is back; exiftool prints
  `blik-test` twice.
  In the first viewer (`alpha.png`, a red circle on transparency):
  1. A grey checkerboard around the circle. Enter (grid): the alpha.png cell has it too;
     Enter back.
  2. Press `+` until the edge looks blocky (over 200 %): sharp square pixels. `n` three
     times: the status line says nearest, linear (soft), auto.
  3. F11: fullscreen; F11 again: back, same scale mode as before.
  4. Press `l` (a photo), ctrl+c, paste into an app that takes images (a browser text box,
     GIMP "paste as new image"): the photo. ctrl+shift+c, paste into a terminal: its path.
  5. Drag a file from your file manager onto the window: expected to do NOTHING on Wayland
     (winit has no Wayland file drop yet, journal 0069) - tell me if it does something.
  6. q quits.
  In the second viewer (the crop config): alt+c, drag with Shift held: the box snaps only
  to 2:1 or 1:2. Esc cancels (do NOT press Enter). q quits.
  Also: blik wrote ~/.config/blik/config.toml.new (new default keys) - diff + merge it into
  your config.toml, then delete it.
  Report back: the command outputs that differ from "expected", and items 1-6 + crop "ok"
  or what differed. Then the LLM runs namcap on the built package (wl-clipboard is a new
  optional dependency) and tags v0.6.13.

## Decide
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands. Question: may blik sessions use ssh to it (exarch's key is authorized for
  exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
