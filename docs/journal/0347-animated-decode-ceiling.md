# 0347 - Animated GIF and WebP under blik's decode ceiling (T-298, found by T-295's fuzzer)

- **Date:** 2026-11-14
- **Commits:** (this) decode.rs `anim::decode_animated`, two unit tests
- **Tier:** 2 (a security fix that ships)
- **Decisions:** D-202 (blik's own decode ceiling, `[perf] decode_max_mb`), D-171 (the audit)
- **Done when:** the fuzzer's 72-byte GIF is refused under the ceiling before its frame buffer
  exists; an animation whose frames fit one by one but not together is refused; both tests fail
  without the fix; `just test` passes

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The first two minutes of T-295's fuzz run found a 72-byte file that made blik ask for 2.2 GB of
memory. The file says it is a GIF with a screen of 1 x 0 pixels, then places one frame far off
that screen. The `image` crate makes a canvas big enough to hold the frame where it says it is:
about 550 million pixels. A hostile GIF in a folder could make blik eat the machine's memory or
be killed for it, on its first paint or on a thumbnail.

blik already has a ceiling for this (D-202): no picture may need more decoded memory than
`[perf] decode_max_mb`. The still path checks the size from the header and hands the same limit
to the `image` crate. The animated path (GIF, animated WebP) never got it, for two reasons:
- it builds `GifDecoder::new` / `WebPDecoder::new` directly, and a decoder made that way in image
  0.25 starts with no limits at all (`ImageReader` would have applied its default);
- blik keeps every frame of an animation, so even with a limit on each frame, a long
  animation could add up past the ceiling.

Now both decoders get blik's limit before the first frame. A running total of the kept frames
refuses the animation at the frame that passes the ceiling, and the message names the key that
moves it.

Every release that decodes animated GIF or WebP through this path shipped the gap. Nobody hit it
(no report, no crash seen), so it has no POSTMORTEM entry; the KB lesson on library limits gets
it as a second story.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`image::Limits`:** the `image` crate's guard on how much a decode may allocate.
  `ImageReader` starts with a default (512 MiB); a codec's own decoder built with `new` starts
  with `Limits::no_limits()` until `set_limits` is called. The same library, two front doors,
  two different defaults.
- **The fuzzer:** libFuzzer feeds a function millions of generated inputs and keeps the ones
  that reach new code. It stops on a crash, a hang or an allocation over its memory limit
  (`-rss_limit_mb=2048`), which is how this showed: "out-of-memory (malloc(2198953680))".

## Key files walked
- `crates/blik-core/src/decode.rs` - `anim::decode_animated` (the limits, the running total), the
  tests `a_gif_frame_far_off_its_screen_is_refused_by_the_ceiling` (the fuzzer's file, inline)
  and `an_animation_whose_frames_sum_past_the_ceiling_is_refused`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a real animation fits the ceiling: the first config write sizes it to a quarter of
  the RAM (D-203), 4 GB on a 16 GB machine, which holds 400 frames of 1600 x 1600. **Would break if:** a long
  big animation refuses that played before; the message names `[perf] decode_max_mb`.
  **DESIGN bet:** D-202, D-203.
- **Assumed:** the other places that decode through `image` already pass blik's limits.
  **Would break if:** another direct `XDecoder::new` is added; the fuzz targets `image` and
  `check` run it with the ceiling at 256 MB. **DESIGN bet:** D-202.

## How to verify
- `cargo test -p blik-core --lib -- far_off_its_screen sum_past_the_ceiling`: both pass; with
  `set_limits` and the total check switched off, both fail (checked 2026-11-14).
