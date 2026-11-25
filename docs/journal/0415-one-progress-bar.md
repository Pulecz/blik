# 0415 - One progress bar for pictures and videos: a white fill over a dark track

- **Date:** 2026-11-25
- **Commits:** one per row, under "Commits by row" below
- **Tier:** 2
- **Decisions:** D-369 (DESIGN 41, option A)
- **Done when:** (T-370) a picture's bar and a video's (uosc's) look the same at rest (one
  height, a fill from the left, white over a dark track) in a picture tile, a video tile, the
  single view and a slideshow of both, checked by pixels at the bottom edge on the headless
  rig; a user's uosc.conf `timeline_style=line` kept, an mpv.conf `script-opts-append` value
  kept

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner, 2026-11-24: "the progrssbar is different in video and pictures, let's unify it".
A picture in a slideshow showed blik's own bar, a thin line in the accent colour growing from
the left with nothing under it; a video showed uosc's, a 20 px white segment riding a dark
line across the whole width. The owner picked option A of DESIGN 41's canvas: both a white
fill from the left over a dark track (D-369).

Two changes do it:
- **Videos:** blik's libmpv cores already hand mpv a few `script-opts` of their own before the
  user's config is read (thumbfast's names, D-254). They now add `uosc-timeline_style=bar`,
  which turns uosc's resting line into a fill. A script-opts entry beats uosc's own config
  file, so blik first reads its mpv folder's `script-opts/uosc.conf`: when that file names
  `timeline_style`, blik leaves its entry out and the user's style stays. An mpv.conf
  `script-opts-append=uosc-timeline_style=...` is read after blik's entry and replaces it.
  A profile that rewrites the whole `script-opts` list gets blik's entries back, as before.
- **Pictures:** the slideshow bar draws uosc's look: a black track at 90 % across the whole
  width, one pixel taller than the fill, then the fill, white unless `slideshow_progress_color`
  names another colour (the accent is no longer the default).

## Concepts explained (Rust / Wayland / GPU / terminal)
- **mpv's script-opts.** One list of `key=value` pairs that every script reads its options
  from (`uosc-<option>` for uosc). A script reads its own `script-opts/<name>.conf` first and
  then the list on top, so an entry in the list wins over the file.
- **Reading a picture off the screen.** The checks grab the bottom rows of blik's window with
  `grim` and look at the colours: white where the fill is, near black past it and on the row
  above the fill (the track's extra pixel), the background right above that. A grey
  background (`[colors] background`) and grey pictures make the edge grey wherever the
  picture sits, so the same rule holds in a tile and in the window.

## Key files walked
- `crates/blik/src/video.rs` - `UOSC_BAR`, `uosc_conf_names`, the cores' own `script-opts`.
- `crates/blik/src/collage.rs` - `App::draw_progress`, the track and the white fill.
- `scripts/video-test.py` - the `progressbar` part; `scripts/collage-test.py` - `bar_look_case`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** uosc 5.13's bar style draws the same geometry as blik's (a 2 px fill under a
  1 px border of the track, `timeline_border=1`, `progress_size=2`). **Would break if:** a
  later uosc changes its defaults; the `progressbar` part reads the pixels each release.
- **Assumed:** the user's uosc.conf sits in blik's mpv folder (`[video] mpv_config` or
  `~/.config/blik/mpv`). **Would break if:** a uosc.conf elsewhere (mpv's own folder) were
  read by blik's cores; blik's cores read only their own folder (D-180).
- **Assumed:** a slideshow with no colour set is better white than blue. **Would break if:**
  a user liked the accent bar: `slideshow_progress_color` brings any colour back.

## How to verify
- `PARTS=progressbar just video-test` and `python -I scripts/collage-test.py` on the headless
  rig (uosc from mpvtender's plugin folder, D-299).
- The owner's h170-bar.sh: a picture slideshow and a video, both bars alike.

## Results
On testpc's headless rig, the dev build (2026-11-25):
- collage-test 60 / 60, its new bar look case included: the single view's slideshow bar a white
  fill from the left, the dark track past it, the track's extra row above the fill, the grey
  background above the track.
- video-test `progressbar` 7 / 7: the same four rows for a picture (blik's bar) and then the
  slideshow's video (uosc's, half filled at half its time), in the single view and in a tiles
  window (a picture view tile, a video tile); the cores' `script-opts` carry
  `uosc-timeline_style=bar`, none with a uosc.conf naming the key, `line` with an mpv.conf
  `script-opts-append`.
- The tile checks FAILed first, both one row high. The bar was right; blik's verbose
  `tiles N LAYOUT focus K: x,y,w,h ...` line was not: it rounded each layout pane's x, y, w and h
  on its own, while the tile is drawn at snapped edges, so the logged rect could end a pixel above
  the drawn tile (the logged last row 1183, the bar's last row 1184, the focus outline right below).
  The line now names the drawn rects (8b9effd). The 26 parts that read it ran 234 / 235 on
  testpc; the one FAIL was codecswitch reading sway's tree before sway listed the window, a race
  of the test (d145399; then 8 / 8).
- h170-bar.sh's two routes on testpc, 8 / 8 (the picture shown, the video after it, uosc loaded
  from the script's relative mpv folder, q).
- The 0.6.127 package on testpc: installed-test's pick since v0.6.126, video 496 / 496, collage
  60 / 60 + 1, plugin 151 / 151 + 23, dialog 32, compare 78, chrome 118; the replay of every
  route 244 / 244.
- H-170 on the package (h170.log, 2026-11-25): run 1, the grey picture shown 1, the video after
  it 1, uosc loaded 1; both bars alike (a white fill from the left over a dark line, one height):
  y. v0.6.127 tagged.

## Commits by row
- T-370: 6997a0b; the checks b6545da, dae67d3, c460120; the tiles line 8b9effd; codecswitch's
  wait d145399; h170's routes fc7ea98 and this commit

## GUI KB feedback
None: the lesson went in directly (gui_lessons_learned 77a73cf, a Battlefield under "A texture drawn
into a rect lands on whole pixels": report the snapped rect, never the pane rounded field by field).
