# 0217 - A grown window gets a bigger fit copy, not the full photo (T-166)

- **Date:** 2026-11-05
- **Commits:** `7976302` (the request and the re-fit), (this commit) (the re-fit's upload)
- **Tier:** 2 (the draw path's full-decode request and the prefetch bounds)
- **Decisions:** D-162 (the decode-to-fit first paint), D-010 (repaint reactively)
- **Done when:** headless, a one-photo folder after the window grows: the shown entry is its
  fit copy (blik's log: a fit landing, no full one) while not zoomed, shift+l under 100 ms;
  zooming in still gets the full decode.

> Plain English for an owner who does not read Rust fluently.

## What + why
blik decodes a photo at the size of the window (D-162) and only decodes it at full size when
you zoom in past that. To know when you have zoomed in, the draw code compared what the view
needs with the size of the picture on screen. When the window grows (bench_kit's headless rig
starts blik at 1067 x 800, then makes it the whole screen), the picture on screen is the
small copy from the first window, so the view "needed more" right away, without any zoom, and
blik asked for the full decode. The full photo (70 MB for 17.7 MP) then stayed the shown
entry: in a one-photo folder nothing ever shrank it again. The read-ahead radius fell to 1,
and every shift+l put the LUT on 17.7 MP: 579 ms, against about 90 ms on the fit copy.

The fix has two parts:
1. The draw code asks for the full decode only when the view needs more than both the
   picture on screen AND the fit copy for the current window. A grown window alone no longer
   counts as a zoom.
2. The re-fit itself had been waiting: blik's prefetch worker already marks its pictures
   stale when the window grows, but only looked at that on the next list change (a key). Now
   `set_limits` says when it marked them, and the app hands the worker its list at once, so
   a bigger fit copy is decoded right after the window grows.

**A follow-up found while building T-092: the re-fit never reached the screen.** blik uploads a
new texture when the picture changes, the frame changes, or a FULL entry replaces a fit copy; a
bigger fit copy replacing a smaller one was none of these. So after `7976302` the window showed
the first 1067 x 800 texture stretched to the screen until a key (the LUT press uploaded the
1888 x 1416 copy, which is why the first check looked right). Before `7976302` the full decode
hid this: it always uploaded. The upload rule now also fires when the cached fit copy is bigger
than the texture, compared at the size the upload makes (at most `max_tex`), so a picture past
the GPU's limit does not upload every frame; `--verbose` prints `blik: refit ... texture WxH`.
It never shipped (no package between the two commits).

## Measured (headless, cc0-camera-07.jpg alone in a folder, load1 16-23 from another job)
- 0.6.55 (`/usr/bin/blik`): first fit at 1067 x 800, then a full decode (`blik: full ...
  4864x3648`), radius 8 -> 1; shift+l: `lut a-mono.cube 4864x3648 578.7 ms`.
- This build: first fit at 1067 x 800, then a second fit decode (78.7 ms) at the screen's
  size and no full one, uploaded before any key (`blik: refit ... texture 1888x1416
  upload_ms=1.3`); radius stays 8; shift+l: `lut a-mono.cube 1888x1416 95.5 ms`, again
  83.2 ms. Three `=` presses: the full decode lands (`blik: full ... 4864x3648`) and the LUT
  follows it (586 ms), as before.
- Whether the owner's own screen gives blik a smaller first window: UNVERIFIED (H-90's "not
  super fast, but quick enough" fits both the 90 ms and the 580 ms case). T-167 measures the
  press from the key to the screen.

## Concepts explained
- **A stale comparison.** The bug compared the target (what the view needs) with what was on
  screen, which lags one decode behind any change of size. The fix compares the target with
  what the current window's fit copy will hold, which does not lag.
- **`-> bool` on `set_limits`.** A Rust function can return a value the caller may use or
  ignore; here `true` means "your pictures are now stale, send the list again". The first
  frame's call ignores it, since it sends the list right after anyway.

## Key files walked
- `crates/blik-core/src/prefetch.rs` - `Prefetcher::set_limits` returns whether it dirtied
  the window; `Limits::wanted` is public so the app can ask the fit copy's size; the test
  `set_limits_dirties_when_a_fit_bound_appears_or_grows` checks the returns.
- `crates/blik/src/main.rs` - the `limits` field (the bounds of the last frame); the draw
  region calls `refocus` when `set_limits` returns true; the draw path's full request
  compares against `max(texture, fit copy)`; the upload's `refit` condition.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a re-fit per window size step is cheap enough while a window is dragged
  bigger. **Would break if:** a slow drag on a 100 MP picture queues a decode per frame;
  the worker drops a stale list after the one decode in flight, so at most one wasted
  decode per step. **DESIGN bet:** D-162.
- **Assumed:** the fit copy for the window is what a not-zoomed view needs (both come from
  the same `Limits::wanted`). **Would break if:** a view's region were bigger than the
  bounds' region (the compare view's panes are smaller, so they need less, never more).
- **Not changed:** after a zoom in and back out, the full frame stays the entry, as since
  D-162 (the app keeps what it uploaded). A LUT then runs on the full frame until the next
  picture.

## How to verify
- `cargo test -p blik-core prefetch`.
- The headless check (the session's scratch script): blik on a one-photo folder in the kit's
  rig, `--verbose`: a second `landed` line, a `blik: refit` line and no `blik: full` before
  any key; shift+l's `blik: lut` line names the fit size.
- `just plugin-test` (63 checks) and `just compare-test` (60 checks) pass.

## The owner's test (H-92, 2026-11-05, blik 0.6.56)
shift+l on the CC0 photo alone in its folder: "fast enough, I am no benchmark suite"; faster
than in H-90: "can't tell, I guess it was"; nothing went wrong. The headless numbers above
(95.5 ms against 0.6.55's 578.7 ms) stay the measure.
