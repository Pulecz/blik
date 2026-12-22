# 0493 - blik's strip on a single video (T-495)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-415 (the first of its four build rows)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
A picture alone in the window has had blik's strip since 0.6.146; a video in the same window had mpv's bar or uosc. With
`[video] single_ui = "blik"` the video gets the strip too: previous, back, pause, forward, next, the time band with a
mark where each chapter starts, the sound with its slider, fullscreen. The default stays `"uosc"`, which changes nothing.

Under `"blik"` mpv runs without its own bar and without any script of the mpv folder or profile, because two sets of
controls over one video fight for the same presses. `mpv.conf` and `input.conf` still count.

- **Who gets a press.** The video hands every pointer event to mpv. The strip takes back what starts on it: a press
  there, its release wherever it comes (a drag may end off the strip), and the wheel over the sound. The wheel over the
  time stays mpv's volume, as anywhere on the video.
- **A seek by key shows the strip** for 2 s with the pointer at rest, and mpv's own thin bar is off (`osd-bar=no`).
  Without that, the arrow keys drew a second bar of another look across the middle.
- **One code for three strips.** The band, the plate, the slider and the "show for 2 s" clock moved out of the tiles' and
  the pictures' files into `strip_parts.rs`; the single video is its third user.
- **A view tile's video** has the same strip at a tile's 24 px, without fullscreen (the row at the top has it), and the row
  leaves out the buttons the strip shows. The window, not the view, knows which tile you hear, so the view hands the
  sound's click back to it (T-488's rule).

**A fault in 0.6.146, fixed here:** at a folder's end on a video, `>` put up the end-of-folder card but nothing drew it,
because the video's drawing returns before the place where the card is drawn. Its search for the next folder was
never read either, so the second `>` did nothing. The card is now drawn on a video too.

## Key files walked
- `single_strip.rs` (new): the layout, who leaves when it is narrow (back and forward first, pause never), the drawing.
- `strip_parts.rs` (new): what the three strips share.
- `video.rs`: `Role::Strip`, the viewer's core without osc and scripts. `Observed` (a property read from mpv's own events)
  was built only with the sockets; the strip reads `chapter-list` through it, so it is in every build with video.

## Evidence
The new video part `single` 11 of 11 in 10 s on desktop; 12 neighbour parts (uosc, t369, tilebuttons, viewtile, mute ...)
143 of 143; 873 unit tests, 684 in the minimal build, clippy over the 13 feature sets. Read by eye on a public clip with
chapters: band, marks, plate, slider, the strip after an arrow key.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a seek that starts within 1 s of a key is the key's. **Would break if:** a script or a controller seeks in
  that second: the strip would show once for no key of yours. Harmless.
- **Assumed:** mpv keeps `osd-bar` for the bar alone; the words ("Volume: 35%") still show. An `osd-bar=yes` in the user's
  mpv.conf has no effect under `"blik"`.
- A socket's controller sees no card at the folder's end, as before: the list is the controller's.

## How to verify
`PARTS=single python -I scripts/video-test.py`; by hand: `[video] single_ui = "blik"` in config.toml, a video with chapters.
