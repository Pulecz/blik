# 0303 - Clip screens: ffmpegger's screens of labelled clips, one at a time as tiles

- **Date:** 2026-11-11
- **Commits:** 0730bf9 (the screens, the part, PARTS through the fleet wrapper); a70c65f, 74e23fc
  (the part's own two slips, the socket fix); (this) the results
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
`PARTS=clipscreens` on testpc (this PC busy, D-294), the release build of 74e23fc: 14/14 PASS in
6 s. Before that, two runs FAILed:
- the first, 2 checks, both the part's own: its label read kept the `clip label N:` prefix, and
  it asked sway for the window before waiting on it;
- the second, 3 checks, blik's: on the tiles window's socket `blik-clip-screen` went to the
  focused tile's mpv ("property not found"). `video_ipc` keeps blik's own properties out of a
  core by two lists; both named `blik-tiles-layout` and not the new one. Fixed in 74e23fc.

What the part saw: the three faulty lists refused by line (4, 7, 2) with exit 2; screen 1's
three plates lit (the panel colour at each corner, 135-149 bright pixels of text); screen 2
kept two of the three cores (no new core started); screen 3 started two more for its four;
PageDown at the last screen and the socket's wrong list changed nothing.

## The release's suites (0.6.86, on testpc)
`just installed-test` on the package's binary went to testpc (this PC's preflight FAILs while
it encodes, D-294): every suite inside its testpc budget, 439 s of 543 s (466 s by the clock with
the payload). chrome 33/33, dialog 31/31, plugin 147/147, ipc 266/266, compare 60/60, collage
59/59; video 345 PASS lines and one FAIL, the grid bar that testpc misses on its own CPU (189 ms
against D-186's 150; H-127 asked which bar testpc holds: ruled D-295, testpc's own row 228 ms
and a NOTE against 150). 0.6.85 on the same scripts and box fails
the same bar and prints the same 331 other PASS lines; 0.6.86 adds exactly the 14 clipscreens
checks. Journal 0302's "338/340" for 0.6.85 is not this count (the line it read is UNVERIFIED).
That run also showed a failed suite's CHECK line gave a repeated FAIL instead of the suite's own
count; installed-test now prints the count (`0/6 checks PASS; FAIL: 6` on a run made to fail).

h128.sh's two routes, replayed on testpc with the package's binary (a scratch driver, the
script's own verdicts on blik's output): the scripted one (PageDown, PageDown at the last,
PageUp, q three times) and a minimal one in another order (PageUp at the first, PageDown,
PageUp, q three times) both print CHECK ok four times, and q three times closes the window.

On desktop (12:23, its encodes paused; journal 0302's section): 307 s of 381 s, every suite PASS
but the collage's frame-gap check, which fails beside the other rigs on 0.6.85 too (T-243);
the grid bar holds here (99-116 ms); h128's two routes print CHECK ok.

## The owner's package test (H-128, 2026-11-11)
blik 0.6.86 installed from the package; /usr/bin/blik's sha256 begins 1fb8e5d1c14f7f51, the
package binary's. h128.log: the version check ok, the four verdicts CHECK ok (REF on screen 1
seen 7 times, screen 2 3 times, screen 1 again 3 times, an end of the list 4 times), and yes to
all three questions: the labels on plates, screen 2's two tiles, the last screen's plate. Tagged
v0.6.86 on 86aafb6. The owner's two notes both go to T-217, the screen's one transport:
- "on switching to page if the clip already finished play it from start, if it not finished
  resume". Today a screen shown again starts its clips from 0. Ruled per screen, inside T-217,
  because the transport there gives a screen one position.
- "synced play so . rolls each same frame should be supported": T-217's frame step on every
  tile at once, after spike S29c (T-240).

## How to verify
```
PARTS=clipscreens just video-test
```
