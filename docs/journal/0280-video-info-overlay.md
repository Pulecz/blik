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
mpv's own stats page on and off. Under `--keys=mpv` (the media library organizer's key set) blik's
picture info moves from shift+i to i: one key per meaning everywhere.

## Concepts explained
- **OSD strings.** libmpv can report a property either as a raw value (`29.97002997`) or the way
  mpv's own on-screen display prints it (`29.970`, `1830 kbps`). blik shows the second, so its
  numbers read like mpv's, and a check can compare them with mpv's `${property}` text exactly.
- **Watched, never asked.** The window thread may never wait on libmpv (D-243), so blik does not ask
  "what is the bitrate?" when it draws. It tells libmpv once, at the core's start, to report changes
  to these eleven properties; the event thread keeps the latest of each. The window reads that copy
  and rebuilds the lines at most once a second.
- **libmpv will not watch an OSD string.** The first build asked libmpv to report the eleven values
  in the OSD form directly; libmpv refuses that (`mpv_observe_property` returns -9, "unsupported
  format for accessing property"), and blik ignored the answer, so the overlay showed only blik's own
  lines (name, position, size, time). Now blik watches the plain values (libmpv reports a change only
  when the value differs) and its event thread, which may wait on the core (D-243 binds only the
  window), reads each changed value once more as mpv's OSD prints it. A refused watch now prints
  `blik: libmpv refused to watch ...`.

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
- **Assumed:** nobody relied on mpv's 5-second `i` stats in blik. **Would break if:** a media
  library organizer's user misses it; shift+i (the toggle) still shows the full page.
- **Assumed:** eleven observed properties cost nothing when the overlay is off. **Would break if:**
  `video-bitrate` events wake the window; they do not (no wake for these ids).

## How to verify
```
python -I ../bench_kit/tools/busy.py -- cargo test --release -p blik --features heif,libwebp,wasm video_info_lines
python -I ../bench_kit/tools/busy.py -- cargo test --release -p blik-core --features wasm config input
PARTS=info just video-test
```
Results: the unit tests PASS (blik-core 480). `PARTS=info` (2026-11-10, the owner's encoder paused),
an SDR 1280 x 720 60 fps clip with sound and batch 1's 4K HLG clip, each under both key sets: 13 PASS.
The lines equal `mpv --no-config`'s (`1280 x 720 px`, `MKV, H264`, `60 fps`, `audio aac mono`, `SDR
bt.709 bt.1886`; `3840 x 2160 px`, `MKV, HEVC`, `59.9401 fps`, `audio opus stereo`, `HDR hlg
bt.2020`) and `hwdec vaapi`; the frame gaps' 95th percentile 17.0 ms while it shows; shift+i's stats
page changes the corner by 19-26 % and leaves no trace when off. 0.6.81 FAILs 9 (no overlay, `i`
reaches mpv); its 4 frame-pace checks pass trivially with nothing drawn.
