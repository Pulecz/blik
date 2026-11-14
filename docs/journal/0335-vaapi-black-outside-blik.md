# 0335 - Spike S34: blik's open / close order alone blacks no core outside blik (T-286)

- **Date:** 2026-11-14
- **Commits:** (this) spikes/vaapi_black
- **Tier:** 3 (spike S34)
- **Decisions:** D-316 (its heal stays; this places nothing yet)
- **Done when:** T-286's: S34 replays blik's core open / close order outside blik on radeonsi;
  PASS when the black reproduces and the shortest sequence is named, FAIL: the difference to blik
  written into T-286 as the next step

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
In blik's collage on this PC's Radeon, the first video core started after a close decodes black
on VA-API (T-285). 0.6.98 heals it by switching that core to software decoding (D-316). The cause
is still open, and the heal is to come out once it is fixed. You asked whether the bug can be
reproduced reliably. In blik it can: the `blackheal` route blacks the same core every run.

The spike asks the next question: is blik's order of opening and closing video cores enough, in
a program that is not blik? It is not. A small eframe window with one libmpv core per cell, set
up and closed as blik's cells are, replayed blik's 14 core-changing steps of that route: 27 cores
opened, 21 closed. All 27 drew a lit picture 1 s after their first frame, including the two that
go black in blik.

So the black needs something blik does besides that order. Mesa or libmpv may still be where it
breaks, but blik's use of them is part of the trigger. Five such differences are listed in
RESULTS.md, for example:
- blik decodes and uploads the window's photo in the same frame;
- blik opens libmpv with `dlopen` at the first video;
- blik's cores take their calls from a calls thread.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Steps from a log:** blik prints a line for each layout, each core that stops and each that
  plays. run.py turns these lines into a steps file, so the spike repeats exactly what blik did
  and nothing is retyped by hand.
- **`screenshot-raw video`:** mpv's command for the decoder's current frame as raw bytes, without
  the GL drawing. On the render API it cannot read a VA-API frame (libswscale refuses the format),
  so a decoder read needs `vaapi-copy`.
- **Why the next step goes from blik's side:** blik blacks a core in every run, the spike in
  none. Turning off one of blik's differences at a time, in an experiment build with the heal
  off, needs one run per difference. Adding them to the spike one at a time would need each one
  rebuilt first.

## Key files walked
- `spikes/vaapi_black/src/main.rs` - `App::apply`, `App::open`, `App::close`: the steps, blik's cell
  options and close order; the 1 s framebuffer read and the decoder read thread.
- `spikes/vaapi_black/run.py` - `steps_from_log`, `sequence`: the steps from blik's log; the rig.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** one run of arm A decides, since blik blacks that core in every run. **Would break
  if:** the black is rare outside blik, not absent; a second run would not have settled that
  either. **DESIGN bet:** D-316.
- **Assumed:** the five differences in RESULTS.md cover the trigger. **Would break if:** none of
  them changes blik's black. Then the GL context's own options (NativeOptions) or the process
  environment are next. **DESIGN bet:** none yet.

## How to verify
`python -I ../bench_kit/tools/busy.py -- python -I spikes/vaapi_black/run.py full` from the repo
root (after `cargo build --release --offline` in spikes/vaapi_black). It prints 27 cores with
their framebuffer rows, and "black or unsampled cores 0 of 27".
