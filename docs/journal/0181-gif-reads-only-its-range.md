# 0181 - a GIF reads only its A-B range

- **Date:** 2026-10-25
- **Commits:** 805612d (the fix and its test), 44de810 (the histogram plugin under Rust 1.99's
  clippy, found by this change's checks), the release commit of 0.6.50
- **Tier:** 2
- **Decisions:** D-197 (the GIF's filters, unchanged), D-200 (its progress: frames read, then
  frames into the encoder)
- **Done when:** (T-136, the plan's approval 2026-10-25) the GIF's `-t` bounds the input; a unit
  test on a generated clip (a smooth range, then many colours) whose GIF PSNR fails on the old
  argv and passes on the new; `PARTS=tools just video-test`; just test, test-minimal, clippy x2,
  fmt; the owner's long clip makes its GIF in seconds (H-85; H-84 never ran).

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner at H-83: "webp took like 3s to generate for 20s clip, why did gif took like 5
minutes?", and "lots of colors are lost". Both were one bug, shipped in 0.6.48.

A GIF holds at most 256 colours, so ffmpeg first picks the 256 that suit the clip
(`palettegen`) and then draws every frame with them (`paletteuse`). `palettegen` can only pick
once it has seen every frame, so it gives out its palette when its input ends. blik told ffmpeg
the length with `-t` after the input, which means "stop writing the output after 20 s": it trims
what comes out of the filters, not what goes in. The input therefore never ended at B. ffmpeg
decoded on to the end of the file, `palettegen` counted the colours of everything after A, and
only then did the GIF's 20 s get written. On the owner's 22.6 minute episode that is about 20
minutes of decoding, and a palette fitted to the rest of the episode, not to the range.

The fix puts `-t` before the input, where it means "read only this much". The WebP never had the
problem: its encoder needs no palette, so ffmpeg stopped at B.

Why the tests missed it: every test clip is 20 s long, so reading to the end cost under a
second, and the GIF's own length (45 frames for 3 s) was right all along.

## Measurements
- **How far ffmpeg reads** (`showinfo` before the split, the CC0 `vhd-granvia-snow-h264.mp4`,
  A = 2 s, 3 s): the shipped argv read frames up to 17.99 s (the clip's end), the fixed one up
  to 2.99 s.
- **The unit test's clip** (2 s red to yellow, then 28 s of blue, green, magenta and cyan;
  320x180; the GIF of 0.2-1.8 s against the same frames of the source): 58.7 dB fixed, 40.7 dB
  by the shell with the shipped argv, 42.1 dB in the test with the bound turned off. The bar is
  50.
- **The owner's huba.mkv** (AV1 Main 10, 1080p, 23.976 fps, 22.6 min; numbers only; A = 1200 s,
  B = 1220 s, so the shipped argv read only the last 155 s): 26.9 s shipped, 4.7 s fixed; PSNR
  26.4 -> 27.9 dB, SSIM 0.743 -> 0.823; 25.1 -> 22.6 MB. From early in the episode the shipped
  argv reads about 8 times as much, which fits the owner's 5 minutes. The GIF stays far from the
  source even with its palette from the range (28 dB, where the generated clip reaches 59):
  that is T-137, better GIF colours.

## Concepts explained
- **Input and output options in ffmpeg:** an option before `-i` applies to reading that file
  (`-ss 1200 -t 20 -i FILE`: seek, then read 20 s); the same option after the input applies to
  the output file written next. With a filter between them that waits for its input's end, the
  difference is the whole rest of the file.
- **PSNR / SSIM:** two scores of how close one picture is to another. PSNR in decibels (higher
  is closer; 40 is hard to tell apart by eye, under 30 shows), SSIM 0 to 1 (1 the same).

## Key files walked
- `crates/blik-core/src/videotools.rs` - `argv` (the GIF's `-t` before `-i`, the null output
  without its own), the tests `argv_per_tool` and `gif_palette_comes_from_the_range`.
- `plugins/histogram/src/lib.rs`, `crates/blik-core/build.rs` (44de810) - the plugin's inner
  wasm build runs under clippy's wrapper; Rust 1.99 added a lint its loop hit, and build.rs
  blamed a missing target.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** an input `-t` after `-ss` reads the range only, for every container blik opens.
  **Would break if:** a demuxer ignores it; then the GIF is slow again and the unit test (MKV)
  would not see an MP4-only failure. **DESIGN bet:** D-197.
- **Risk:** the progress's first half (frames read) now ends at B exactly; before, its own `-t`
  did the same, so the bar moves as in 0.6.49.

## How to verify
- `cargo test -p blik-core --lib videotools` (11 tests; `gif_palette_comes_from_the_range` says
  its dB on a failure).
- `PARTS=tools just video-test` -> 52/52.
- The owner's H-85 on 0.6.51 (H-84 never ran), PASSED 2026-10-25: huba.mkv's range 14.3-41.6 s
  made its GIF within about 10 s ("gif time: y"), GIF and WebP both made; the GIF's colours
  close to the WebP's ("yes", "everything is good now"), so T-137 closed.

## GUI KB feedback
- The lesson is committed in the KB itself (gui_lessons_learned d510949,
  `lessons/images-and-video.md`, "A filter that waits for its input's end needs the input
  bounded").

## The fleet's video run on 0.6.50 (B-29)
The owner, 2026-10-25: "there is 3 reliable pcs now, testpc, z20 and laptop"; the pick for
them is batch 1's blik-against-mpv run again, on 0.6.50 (handoff to bench_kit the same day). It
gives laptop its first numbers, gives T-126 a baseline on a third box, and is where a playback
regression shows now that `just video-test` leaves out its `load` part (D-199).

Filed 2026-10-25 from bench_kit's handoff (base bench_kit 1a78670; testpc 117 min, z20 142 min,
every row valid, no refusal); `--judge` per CSV, verdicts in
`bench/results/2026-10-25-videos-b29.verdict.md`:
- testpc: 12 PASS / 12 BOTH-DROP in each condition, as in B-28; the BOTH-DROPs are its
  57.731 Hz output (both players 22-27 of 713-719 frames). Medians blik / mpv: first frame
  587 / 228 ms, seek 10 s 407 / 179, seek 2 s 327 / 117.
- z20: fullscreen 0 / 1 FAIL / 23, window 1 PASS / 0 / 23. H.264 Full HD: blik drops 186-235
  where mpv drops 38-160; leningradskaya-aerial fullscreen FAILs at 23 / 0, CPU 32.4 / 12.4 %.
  Medians: 1330 / 1134, 408 / 42, 784 / 607 ms.
- Verdict: B-28 repeats; no playback regression from 0.6.45 to 0.6.50.
- laptop (later the same day, after exarch's VA-API driver; blik 0.6.51, playback unchanged;
  120 min): 24 PASS in each condition, every codec in hardware; blik's CPU 1.16-1.53x mpv's,
  0 drops in every judged row; medians 603 / 254, 323 / 113, 271 / 76 ms; grid median 214 ms.
