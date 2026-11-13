# 0322 - a media library organizer's tile after next / previous: a sample per file, and a repro (T-269)

- **Date:** 2026-11-13
- **Commits:** (this) the lit samples after each file's first frame and the digest's line; the
  `codecswitch` part and its runs follow in the next commit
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

## Concepts explained
- **A small state machine with the time passed in.** `FileNote::step` takes the load count, whether
  this render drew a new frame, and "now" as arguments instead of reading the clock itself, so the
  unit test can walk it through made-up times (100 ms, 1150 ms, 5100 ms) and check exactly when a
  sample is due.
- **One read, two callers.** The three-row read moved into `read_lit`, used by the size samples and
  the file samples alike, so both lines carry the same OpenGL error check (T-253).

## Key files walked
- `crates/blik/src/video.rs` - `FileNote` (when a file sample is due), `note_file` (the sample and
  its line), `read_lit` (the three rows and the GL state).
- `scripts/tile-log-digest.py` - the `file lit` line, with the decoder and VO state; `--selftest`.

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

## How to verify
- `python -I scripts/tile-log-digest.py --selftest`: 19 of 19.
- `just test` (the schedule's unit test `file_samples_follow_each_file_first_frame`).
