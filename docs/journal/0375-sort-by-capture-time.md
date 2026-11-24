# 0375 - shift+o sorts by capture time (T-327)

- **Date:** 2026-11-24
- **Commits:** this entry's commit
- **Tier:** 2
- **Decisions:** D-341 (R4: the time order after colour in shift+o's cycle), D-257, D-280
- **Done when:** blik-core unit tests for the order and its fallbacks; the plate names the
  state; a plugin-test case on generated pictures with set EXIF times; the pass's time on
  public-camera in BENCHMARKS as a B-n.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
shift+o used to step through the list's own order, sharpest first, and by colour. It now has a
fourth step, oldest first by when each photo was taken. The time comes from the photo's EXIF
(DateTimeOriginal, else DateTimeDigitized), and from the file's modification time when there
is none.
- **Shown on the plate.** The finished line says how many pictures were ordered by the file's
  time ("order: by time (2 by the file's time)"). A copy or a download resets that time, so a
  culler should know.
- **Ties.** Photos with the same second keep the list's order, usually the camera's
  numbering, so a burst stays in shooting order.
- **No plugin needed.** Sharpness and colour need the assess / colours plugins. The time order
  does not, so with the assess plugin off, or in a build without plugins, shift+o goes from
  the list's order straight to the time order. The line says what was left out, where it used
  to refuse with an alert.

The times are read by a small pass of their own (blik-core `capture::Pass`) on the same number
of worker threads as the thumbnails. A folder on the NAS is therefore never read on the window
thread. The list re-sorts at most twice a second while the pass runs, as the sharpness pass
does, and the cursor stays on its picture.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A stable sort.** `sort_by` in Rust keeps equal elements in their original order. That is
  what keeps a burst in the camera's order without a tie-breaker.
- **`Option` ordering.** The comparison puts `Some(time)` before `None` by hand, so pictures
  without a time go last instead of first, as Rust's default `Option` order would put them.

## Key files walked
- `crates/blik-core/src/capture.rs` (NEW) - `read`, `time_order`, `Pass`: the time of one
  file, the order, and the workers.
- `crates/blik/src/main.rs` - `sort_next`, `sort_by_time`, `poll_time_pass`: the cycle, the
  time step and the pass's results each frame.
- `scripts/plugin-test.py` - TI, TB, and X / Z / CO updated for the longer cycle.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** EXIF times and file times are both local times and compare as one clock.
  **Would break if:** a camera records UTC; its photos then sort hours away from phone
  pictures with file times (OffsetTimeOriginal is not read). **DESIGN bet:** D-341.
- **Assumed:** an EXIF read is cheap. **Would break if:** a folder of JPEGs without EXIF sits
  on a slow mount: kamadak-exif reads such a JPEG to its end looking for the segment, so each
  costs its whole size. B-83's ten photos on sshfs took 1527 ms beside the read-ahead.
  **DESIGN bet:** D-341.

## How to verify
- `cargo test -p blik-core --lib capture`: the order, the three sources, the pass.
- `just bench-build`, then `python -I scripts/plugin-test.py`. Expect 123/123 checks PASS,
  TI's order e, d, c, n.png, b, a, and TB's time pass line.
