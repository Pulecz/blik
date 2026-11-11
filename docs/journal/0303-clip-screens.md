# 0303 - Clip screens: ffmpegger's screens of labelled clips, one at a time as tiles

- **Date:** 2026-11-11
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-291 (T-216 built now), D-265 (clip compare for ffmpegger), D-217 (the
  `loadlist` flag slot), D-226 (each tile an mpv with its own list)
- **Done when:** `blik --clip-screens FILE` and the socket's `loadlist FILE clip-screens` open
  FILE: one clip a line, `PATH<TAB>LABEL` (no label: the file name), a blank line between
  screens, 2..6 clips a screen (`[video] tiles`' cap), the first the reference; a screen with 1
  clip, more than 6 or a missing file is refused with its line number before anything opens; a
  screen's clips are the tiles (layout `best`), each tile's label on a plate at its top left, the
  reference's prefixed `REF`, the status plate `screen K of M`; PageDown / PageUp
  (`[keys.tiles]` `clip_screen_next` / `clip_screen_prev`, only while screens are open;
  otherwise the tile's mpv as now) show the next / previous screen, the cores reused where the
  count allows, the focus on tile 1, at the first or last screen the plate says so and nothing
  changes; verbose `blik: clip screen K of M: N clips` and `blik: clip label N: TEXT`; the socket
  property `blik-clip-screen` (get, set K); `PARTS=clipscreens just video-test` checks it
  headless.

> Plain English for an owner who does not read Rust fluently.

## What + why
ffmpegger picks a film's CRF by eye: it encodes the film's hardest 10 s at a ladder of CRFs
and asks blik to show the pairings, "original and crf1, next screen, original and crf2, ...
every option" (the owner, 2026-11-08). This is the first of its four asks (DESIGN 27): the
screens themselves. ffmpegger writes a list file, blik shows one screen at a time as video
tiles, each tile labelled, and PageDown / PageUp walk the screens. The tiles still play
independently; holding them on one frame is T-217, after spike S29c (D-291).

The list is plain text so ffmpegger can write it with a print statement:
```
/films/x/src.mkv	source
/films/x/crf22.mkv	CRF 22  41 MB  VMAF p1 94.1

/films/x/src.mkv	source
/films/x/crf28.mkv	CRF 28  19 MB
```
blik reads the whole file before it opens anything. A screen of one clip, a screen past the
tile cap, a missing file or a URL stops it with the line's number, so a broken list never
shows half its screens.

## Concepts explained
- **One parser, no window.** `clip_screens::parse` lives in blik-core and takes the file test as
  an argument (`is_file`), so its unit tests feed it fake paths without touching the disk. The
  command line and the socket both call it, so both refuse the same lines the same way.
- **Reusing the players.** A tile is a libmpv core with its own list (D-226). Going from a
  screen of three clips to one of two keeps cores 1 and 2 and loads their new files
  (`load_list`), and closes core 3; going up to four starts two more. Starting a core is the
  slow part, so the step costs only what the count change needs.
- **A key that means two things.** PageDown is mpv's previous-chapter key on a tile. The tiles' key table
  maps it to `clip_screen_next`, but the lookup drops that command when no screens are open, so
  plain `--tiles` behave as before and the key reaches the focused tile's mpv.
- **The plate.** Each label is drawn on an opaque rectangle in the palette's panel colour, 6 px
  in from the tile's corner, so it reads over any frame of the film.

## Key files walked
- `crates/blik-core/src/clip_screens.rs` - `parse`, `plate_label`, `LEAST`; the format and its
  errors.
- `crates/blik/src/video_tiles.rs` - `clip_screens_open`, `clip_screen_show`,
  `clip_screen_step`, the plates in `tiles_content`, the PageDown filter in `tiles_key`.
- `crates/blik/src/ipc.rs` - `clip_screens_load`, `clip_screen_set`, `blik-clip-screen`.
- `crates/blik/src/main.rs` - `--clip-screens FILE`, its refusals.
- `crates/blik-core/src/input.rs`, `default-config.toml` - the two commands and their keys.
- `scripts/video-test.py` - `clipscreens_part`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** ffmpegger's clips are files on a local disk. **Would break if:** it serves them
  over http; the list refuses URLs today (a tile could play them, the parse would need to stop
  checking `is_file` for them).
- **Assumed:** a step that reuses a core shows the new file's first frame promptly. **Would
  break if:** a core keeps the old clip's last frame on screen while the new one loads; the
  label would then sit over the wrong picture for a moment. T-217's barrier will wait for the
  frame shown anyway.
- **Assumed:** the plate in the top-left corner never hides what is being judged. **Would break
  if:** a film's damage sits in that corner; the label is short, and T-218's flash shows the
  whole reference.
- **Risk:** while screens are open, PageDown / PageUp no longer reach a tile's mpv (its chapter
  keys); a 10 s trial clip has no chapters, a longer clip loses them there.

## Results (2026-11-11)
(filled after the run)

## How to verify
```
PARTS=clipscreens just video-test
```
