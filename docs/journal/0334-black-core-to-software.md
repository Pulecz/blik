# 0334 - A video core that reads black on VA-API decodes in software (T-285)

- **Date:** 2026-11-14
- **Commits:** 918c7ba the heal and the `blackheal` part; f8fca9a the release 0.6.98; f05df98
  the info check
- **Tier:** 2
- **Decisions:** D-316 (new), D-315 (amended)
- **Done when:** T-285's: placed (decode, libmpv's render, or the presentation), fixed if blik's,
  a check that FAILs on 0.6.97's route and PASSes on the fix, the owner's play clean (H-141)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
H-139 on 0.6.97: after a page turn, a collage cell showed blocks on black and stayed so. h140
played the same page on the owner's display with libmpv's log per cell. On blik's hardware
decoding (vaapi), one cell went black: the first video on the right of row 1, after Backspace.
With hardware decoding off, no cell did. The cell's own log said libmpv's render into blik's
framebuffer read black (lit 0.00) at 1 s and at 5 s.

Headless, the owner's key route (rebuilt from H-139's blik.log) blacked the same cores in 10 of
10 runs. Each was the first core started after a close: page 2's one video after space, and page
1's first video after the Backspace that follows.

Three levers in blik's own order of work changed nothing:
- starting the new cores before the old ones close;
- starting them 200 ms after the closes;
- vaapi-copy for every core, where frames are copied to main memory and no GL interop is used.
  One core still went black, so the black frames come from libmpv's VA-API decoder itself, not
  only from the interop that hands its frames to OpenGL.

What worked: switching only that core to software decoding while it plays (mpv's `hwdec`
property set to `no`). The next sample, a second later, read lit 1.00, on screen too.

The owner ruled "Heal now + cause next" (D-316). Every blik core now takes the lit samples T-221
added for the logs, with or without a log file. Two black reads in a row while the core decodes in
hardware switch that core to software decoding for its life, with a line on stderr:
`blik: video: frames read black on hwdec vaapi, this video decodes in software (T-285)`.
The other cores keep vaapi. The cause is T-265's, next.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Hardware decoding through VA-API:** the GPU's video unit decodes into GPU surfaces; libmpv
  either imports them into OpenGL as textures (the interop, `vaapi`) or copies them back to main
  memory first (`vaapi-copy`). Both went black in one core, so the decoder output is black there.
- **A live `hwdec` change:** mpv re-creates the video decoder when the property changes. The core,
  its render context and blik's texture stay. The first frames after the switch are decode errors
  until the next keyframe, then the picture comes back (lit 1.00 at the next sample).
- **`Option` to a plain struct:** `render_note` was `Option<RenderNote>`, absent without a log file.
  It is now always there with a `logged` flag. The samples run on every core, and only their log
  lines need the file.

## Key files walked
- `crates/blik/src/video.rs`:
  - `RenderNote` with `logged`, `black_row` and `healed`;
  - `black_read`, the three rows under 0.02;
  - `heal_due`: two black reads in a row on a hardware decoder, once a core;
  - `watch_black`: the switch and its line, then the samples start again, so a log shows the core
    lit after it;
  - `note_lit` and `note_file` feed every sample into `watch_black`.
- `scripts/video-test.py` - `blackheal_part`: the owner's route up to that Backspace. Each key
  waits for its layout line, its new cores' first frames and their 1 s samples. After space and the
  Backspace, every playing cell must show lit on screen within 6 s.

## The owner's test (H-141)
The owner ran h141.sh twice on the installed 0.6.98.
- Run 1 reproduced H-139's black: v8 alone on page 2 after `-`, then page 1's first video after
  Backspace. Both showed their video again within 1-2 s. These are the two cores that stay black
  on 0.6.97, and 1-2 s is the heal's timing: two black reads at about 1 s, then software decoding.
- The rerun's first step deleted run 1's folder (`rm -rf` of ~/tmp/blik_test/h141), so run 1's
  count of cores switched is lost. The heal on the owner's display rests on that timing, not on
  a count (POSTMORTEM 2026-11-14; an hNN.sh rerun now keeps each run).
- Run 2 turned no page (its blik.log: ten cells throughout, no `-`, space or Backspace), so it could
  not show the black.
- installed-test's video part FAILed twice in the info part while the box was loaded. One FAIL
  was the hwdec check: it compared the overlay against `hwdec-current` read once, before the
  overlay, and that read returned None during the decoder's start. f05df98 reads it with each
  overlay line. The part alone passed 17/17 before the fix and after it.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a core that reads black twice in a row on a hardware decoder is the decoder's black,
  not the video's. **Would break if:** a video starts on black (a fade-in). Then its core decodes in
  software for good: CPU, no wrong picture (six cells 1.4-1.5 cores on software, against 0.15,
  B-78). **DESIGN bet:** D-316.
- **Assumed:** the switch to software lights a broken core. **Would break if:** the software
  decoder in a broken core also drew black. The heal arms lit it in 2 of 2 cores, and `blackheal`
  in 1 of 1. **DESIGN bet:** D-316.
- **Assumed:** three rows read back at 1 s and 5 s cost nothing a user sees. **Would break if:** a
  read stalled the GPU long enough to drop a frame. They were T-221's reads already, with a log
  file, since 0.6.79. **DESIGN bet:** D-316.
- **Assumed:** the cause is outside blik (libmpv's decoder, Mesa's VA driver). **Would break if:**
  T-265's minimal repro, without blik, never goes black. Then blik's use of libmpv is the cause and
  the heal hides blik's own bug. **DESIGN bet:** D-316, T-265.

## How to verify
- `PARTS=blackheal just video-test`. On 0.6.97 (`BLIK=/usr/bin/blik`) it FAILs after Backspace
  (cell 2 lit 0.015 for 6 s); on the fix it PASSes, with one core switched to software decoding.
- `cargo test -p blik heal_due black_read`.
- The owner's H-141: h140's play A on 0.6.98, a yes / no on blocks, and the count of cores
  switched.
