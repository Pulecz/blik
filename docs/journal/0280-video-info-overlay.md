# 0280 - A video's info in blik's own `i` overlay

- **Date:** 2026-11-10
- **Commits:** (this) the overlay, the keys, `[info] video_fields`, `PARTS=info`
- **Tier:** 2
- **Decisions:** D-274
- **Done when:** `i` on a playing video shows blik's overlay with the `[info] video_fields` fields
  (default the twelve of D-274, in order) and hides it again; the values equal `mpv --no-config`'s on
  the same file, read through the socket; shift+i shows mpv's stats page in both key sets; under
  `--keys=mpv` i shows blik's info on a picture and on a video; an unknown name warns; the frame gaps
  while it shows stay under 33 ms; `PARTS=info just video-test` (T-211).

> Plain English for an owner who does not read Rust fluently.

## What + why
Until now `i` on a video went to mpv, which showed its own stats page: different from a picture's
info in look and content. The owner asked for blik's info on a video too, with a few of the
values mpv's stats page reads (2026-11-08), and ruled the details at this batch's start: the twelve
fields plus a colour line, configurable; "i for blik style info and shift+I for mpv style", in
both key sets (D-274).

Now `i` on a video draws the same panel a picture's info uses, at the top left: name, position in
the list, dimensions, container and codec ("MKV, AV1"), file size, modified time, time / duration,
frame rate, video bitrate, audio codec and channels, the hardware decoder in use ("no" for
software), and the colour (SDR or HDR, with the transfer and primaries, "HDR hlg bt.2020").
`[info] video_fields` picks and orders them, as `[info] fields` does for pictures. shift+i turns
mpv's own stats page on and off. Under `--keys=mpv` (a media library organizer's key set) blik's picture info moves
from shift+i to i: one key per meaning everywhere.

## Concepts explained
- **OSD strings.** libmpv can report a property either as a raw value (`29.97002997`) or the way
  mpv's own on-screen display prints it (`29.970`, `1830 kbps`). blik asks for the second, so its
  numbers read like mpv's, and a check can compare them with mpv's `${property}` text exactly.
- **Watched, never asked.** The window thread may never wait on libmpv (D-243), so blik does not ask
  "what is the bitrate?" when it draws. It tells libmpv once, at the core's start, to report changes
  to these eleven properties; the event thread keeps the latest of each. The window reads that copy
  and rebuilds the lines at most once a second.

## Key files walked
- `crates/blik-core/src/config.rs` - `VideoInfoField` (12), `default_video_info_fields`,
  `[info] video_fields` (one parser with `[info] fields`, `field_list_from_toml`).
- `crates/blik-core/src/input.rs` - `Command::VideoStats` (`video_stats`), i / shift+i in
  `[keys.video]`; the `--keys=mpv` profile no longer binds shift+i on pictures.
- `crates/blik/src/video.rs` - `INFO_PROPS`, the Mirror's `info`, `Video::info`, `duration`,
  `command_soon`.
- `crates/blik/src/main.rs` - `video_info_text` (the lines, unit-tested), `App::video_info_lines`
  (once a second; `--verbose` prints them when they change), `draw_info_panel` (shared with pictures),
  `blik: info on|off` under `--verbose`.
- `scripts/video-test.py` - `info_part` and `info_reference` (`PARTS=info`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** libmpv's observed OSD string equals what `${property}` prints. **Would break if:** the
  two use different formatting; the check then FAILs on the numbers, not the overlay.
- **Assumed:** nobody relied on mpv's 5-second `i` stats in blik. **Would break if:** an a media library organizer user
  misses it; shift+i (the toggle) still shows the full page.
- **Assumed:** eleven observed properties cost nothing when the overlay is off. **Would break if:**
  `video-bitrate` events wake the window; they do not (no wake for these ids).

## How to verify
```
python -I ../bench_kit/tools/busy.py -- cargo test --release -p blik --features heif,libwebp,wasm video_info_lines
python -I ../bench_kit/tools/busy.py -- cargo test --release -p blik-core --features wasm config input
PARTS=info just video-test
```
Results: the unit tests PASS (blik-core 480). The rig part waits for a quiet box (the same load as
journal 0279); its results go here.
