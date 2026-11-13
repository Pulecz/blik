# 0322 - a media library organizer's tile after next / previous: a sample per file, and a repro (T-269)

- **Date:** 2026-11-13
- **Commits:** 2df4732 the lit samples after each file's first frame and the digest's line; (this)
  the `render gap` line, the `codecswitch` part and its runs
- **Tier:** 2
- **Decisions:** none new (T-221's render notes, D-243: no wait on the core from the window thread)
- **Done when:** T-269's: the render notes sample 1 s and 5 s after each new file's first frame,
  the digest names its decoder and whether a VO line came, its `--selftest` passes;
  `PARTS=codecswitch` run on 0.6.94 and 0.6.92's binary; then the cause named and fixed, or the
  samples shipped and the owner's next broken play read through the digest.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
After h136 (0.6.94) the owner saw a media library organizer's tile bug again: "Rectangles on black" after next or
previous, in some plays, a different video each time, fine on a second try. a media library organizer starts each
blik tile with `--log-file`, and since T-221 blik writes into that log the share of three rows of
the tile's picture that is lit, 1 s and 5 s after each change of the tile's size. The digest
(`scripts/tile-log-digest.py`, numbers only) of the six logs since the install shows one play
where a step back onto an H.264 1920x1080 file, right after an AV1 file at the same size, was
followed by 14 "not being called or stuck" lines from mpv and an audio / video desync within 4 s,
and the next sample read 0.00 / 0.06 / 0.77 (top, middle, bottom row): a picture mostly black with
a lit part, which fits what the owner saw. But a next or previous between files of one size
changes no size, so no sample was planned for that file: the one that caught it was a 5 s sample
of an earlier size change. The logs cannot tell which file broke, how long, or whether it was a
dark scene.

So the tile now also samples 1 s and 5 s after each file's first video frame. "The file's first
frame" is the first render that libmpv marks as a new frame (not a redraw of the old one) after
libmpv reported the file loaded, whoever asked for it: blik, a media library organizer's socket, or mpv's own `>` key.
The digest prints each such line with the decoder mpv opened for that file and whether the file
brought a new video output configuration (`vo new`) or kept the old one (`vo same`), read from
mpv's own lines around it; blik reads nothing more from the core to write it.

**A repro, and where it fell short.** The new part `codecswitch` (`PARTS=codecswitch just
video-test`, by name only) starts a tile the way a media library organizer does: the tiles window, one helper with
`--tile-into` and `--log-file`, an `[a media library organizer]` profile with vaapi decoding, one `loadlist` of 50000
lines (a media library organizer's size; the owner's log showed about 50000 `loadfile` lines per play). The list holds
three generated clips with sound over and over: H.264 1920x1080, AV1 1920x1080 and a portrait AV1
810x1440, so a step back from AV1 onto H.264 at one size, the owner's broken switch, comes often.
The part jumps to the middle of the list as a media library organizer jumps to a clicked item, then presses mpv's `>` and
`<` 30 times at 0.4-1.5 s apart. After each switch the new clip's area on the screen must be at least
90 % lit within 1.5 s, and every 5th switch three more shots 1 s apart. The owner's plays also load
uosc and thumbfast (their logs show `load_script`, about 130 `overlay_add` and 1084 `mouse` lines), so
by default the profile loads both from mpvtender's plugin folder, and the pointer sweeps uosc's
timeline between switches; a check makes sure thumbfast really drew thumbnails.

On the installed 0.6.94: 90 of 90 switches lit (first frame on the screen 0.066-0.096 s), without
uosc, with uosc on a pointer that missed the timeline, and with thumbfast drawing 237-263 thumbnails a
play: 270 switches, none dark, vo_libmpv's stuck line twice a play, both at the start. Nothing
reproduced. A 0.6.92 run would have told a regression only if 0.6.94 had failed, so it was not run.

**A second line: render gaps.** The owner's broken play had 14 stuck lines and an audio / video
desync within 4 s: for a while libmpv got no render. The tile now also logs `blik: render gap N ms`
when its passes (each window frame that draws it or takes its frame) come 200 ms or more apart while
the video plays; 200 ms is how long vo_libmpv waits before its stuck line. With the file samples this
splits the next report four ways: a gap with the stuck lines means blik's passes stopped (the window
thread held, or the window out of sight); stuck lines without a gap mean the passes ran and the tile
drew nothing; dark file samples with neither mean libmpv drew broken frames (the driver side, T-265's
family); lit samples while the owner saw rectangles mean the fault is after the framebuffer (egui's
drawing of it, the compositor). On the dev build `codecswitch` checks both lines: 23-24 file samples
a play, all lit; the tiles window put on another workspace of the rig for 1 s leaves one gap line
(1001 ms); no gap during the switches.

It also found a cost nobody had named: every play's start has one gap of 539-586 ms. `load_list`
sends the 50000 files to mpv one synchronous call each on the window thread, and the window draws
nothing until the last; the owner's logs show the stuck lines at each start the same way. That is
T-270, its own row: it delays the first frame, it is not the rectangles.

**The owner's first plays on 0.6.95 (H-137).** Two plays in a media library organizer, no break seen. The tile logs hold
38 file samples and one render gap: 576 ms at a start, the list load (T-270). Four 1 s file samples
read dark (0.00 to 0.06 lit) on files the owner saw whole, so a dark sample right after a file's start
is usually a black opening, not the bug; the 5 s sample, and the owner's word on when it broke, are
what tell them apart. T-269 waits on the next broken play.

## Concepts explained
- **A small state machine with the time passed in.** `FileNote::step` takes the load count, whether
  this render drew a new frame, and "now" as arguments instead of reading the clock itself, so the
  unit test can walk it through made-up times (100 ms, 1150 ms, 5100 ms) and check exactly when a
  sample is due.
- **One read, two callers.** The three-row read moved into `read_lit`, used by the size samples and
  the file samples alike, so both lines carry the same OpenGL error check (T-253).

## Key files walked
- `crates/blik/src/video.rs` - `FileNote` (when a file sample is due), `note_file` (the sample and
  its line), `read_lit` (the three rows and the GL state), `render_gap` / `note_pass` (the gap line).
- `scripts/tile-log-digest.py` - the `file lit` line, with the decoder and VO state, and the `render
  gap` line; `--selftest`.
- `scripts/video-test.py` - `codecswitch_part`; `lit_clip` makes AV1 and adds sound.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the first new video frame after FILE_LOADED is the new file's (mpv drops the old
  file's queued frames when it ends). **Would break if:** an old frame is still queued then: the
  file's samples would start one frame early, a few ms, which changes no reading at 1 s.
- **Assumed:** the bug shows in the tile's own framebuffer, which is what the samples read. **Would
  break if:** the broken look comes later, in egui's drawing of the texture or the compositor: the
  samples would read lit while the owner sees rectangles. The `codecswitch` part reads the screen,
  not the framebuffer, for that reason.
- **Known limit:** three rows of the picture, twice a file. A broken frame that lasts under a second
  between the samples leaves no number.
- **Assumed:** the repro misses something of the owner's desktop, since it passed 270 of 270. Its
  differences: real files (long, varied bit rates, 4K AV1), a real screen's refresh, a media library organizer's other
  commands (`script_message_to`), other windows. **Would break if:** the bug needs one of them; then
  the owner's next broken play, read through the two new lines, says which half to look in.
- **Assumed:** a gap of 200 ms or more while playing is worth a line. **Would break if:** a hidden
  window on the owner's desktop logs a line per hide; one line per gap, so a long hide is one line.

## How to verify
- `python -I scripts/tile-log-digest.py --selftest`: 20 of 20.
- `just test` (`file_samples_follow_each_file_first_frame`,
  `a_render_gap_counts_only_while_playing_and_past_vo_libmpvs_wait`).
- `PARTS=codecswitch just video-test`: 6 of 6 (`CODECSWITCH_NOTES=0` on a binary before 0.6.95,
  `CODECSWITCH_OSC=0` without uosc and thumbfast, `CODECSWITCH_HWDEC=no`, `CODECSWITCH_LIST=99`).
