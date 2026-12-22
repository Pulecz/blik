# 0270 - The video collage: the collage's cells play their videos (T-209)

- **Date:** 2026-11-08
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-262 (this change), D-230 (`tile_sound`), D-226 / D-260 (the other two ways
  to show several videos), D-179 (videos on glow), D-261 (a new feature in its own module)
- **Done when:** (agreed with the plan, 2026-11-08) on the headless rig, CC0 clips: `w` over 8
  clips and 2 photos at count 10, 6 cells play (each at least 90 % lit and changing over 2 s),
  the other 2 show their still, the photos unchanged; the sound follows the cursor under
  `focused`, none muted under `--tile-sound=all`, the wheel lowers one cell's volume; a 2 s
  clip loops; a reshape keeps every playing cell drawn; Enter full size and back; a mark acts,
  Delete is refused; the slideshow waits for a clip's one full play; frame gaps at most 33 ms
  with six playing; `w`, Esc and q end every core; a view tile's collage plays; `just test`,
  clippy both ways, fmt-check

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner, 2026-11-08: "let's do that video collage thing now? How silly is it?" Not silly:
S27 and S28 had measured six 1080p videos in one window with no dropped frame. Until now a
video in the collage showed as a grey cell. Now each video cell plays, in its own libmpv core,
drawn into the cell. The media library organizer asked for it (round 0342 item 4, its T-719).

The owner's rulings: at most 6 play at once; the sound follows `tile_sound` (the cursor's cell
only by default, `all` leaves every cell's sound on), and "user hovers over to each tile and
scrolls wheel down to lover their volume or mute them themselves"; a video loops in its cell.

## Concepts explained
- **A core per cell.** libmpv is mpv as a library. One "core" plays one video and draws its
  frames into an OpenGL texture blik asks for, at the size blik asks for. blik already had one
  core for the viewer and one per mpv tile; the collage now keeps up to six more, one per
  playing cell, in `CellCores` (crates/blik/src/collage_video.rs, a module of its own, as
  D-261 recommends for new features).
- **Which cells play.** A pure function in blik-core, `collage::playing_cells`, picks them:
  the cursor's cell first if it is a video, then the page order, up to six. Being pure (a list
  in, a list out), it has a unit test and no window. Each frame the front-end compares the
  wanted list with the running cores: a new one starts, a dropped one closes (a page turn, the
  cursor on a seventh video).
- **Muted before the file.** A new core gets `mute` before it opens its video, so a cell that
  should be silent never plays a moment of sound. Under `all`, blik sets no mute at all, so a
  controller's own choice holds.
- **The wheel is mpv's.** blik does not do volume arithmetic: the wheel over a playing cell is
  handed to that cell's core as mpv's own `WHEEL_UP` / `WHEEL_DOWN` keys, and mpv 0.41 binds
  them to `add volume 2` / `-2`. The tiles do the same.
- **Draw at the size known last frame.** A core renders its frame before the window paints,
  so it uses the rectangle its cell had in the previous frame, never a guess (the lesson of
  H-112, where a guessed size broke libmpv's frames); a cell that changes size is cleared and
  drawn again (journal 0236).
- **Until the first frame, the still.** The grid's thumbnail pool already makes a still frame
  for every video; a cell shows it until its core's first frame, and the cells past the cap
  keep showing it.
- **The slideshow waits.** A picture's seconds never cut a video (the GUI KB's lesson): the
  slideshow turns the page only once every video cell it would replace has come round to its
  start once. "Came round" is seen as the time going backwards (the loop restarting).
- **Full size, and the keys there.** Enter on a video cell closes the cells' cores and plays
  the video in the viewer's own core, with mpv's keys. Enter, `w` and Esc there stay the
  collage's (back, out, out). The suite part found that they did not at first: on a video,
  blik's `[keys.video]` table binds Enter to the grid and Esc to quit, so the first Enter
  opened the grid and Esc would have quit blik. The collage's two chords now come before the
  video table while a collage is open (`Keymap::collage_video_takes`, unit-tested).

## Key files walked
- `crates/blik/src/collage_video.rs` (NEW): `CellCores`, `collage_video_frame` (once a frame:
  start / stop, sound, wheel, render), `collage_video_cell` (what a cell draws),
  `collage_video_aspect`, `collage_videos_hold` (the slideshow's wait).
- `crates/blik/src/collage.rs`: `collage_shown_cells`, `collage_replaced_ids`, the video branch
  in `draw_collage`, the cells' shapes from the video.
- `crates/blik/src/main.rs`: the module, the two App fields, the slideshow's wait, the keys on
  a full-size cell, `video_shown` letting a full-size cell play, `video-collage` in
  `--version`.
- `crates/blik-core/src/collage.rs` `playing_cells`; `crates/blik-core/src/input.rs`
  `collage_video_takes`.
- `scripts/video-test.py`: the `collagevideo` part (21 checks), in `PART_AREAS` (D-263) so a
  release runs it only when its files changed.

## Measured
- `PARTS=collagevideo just video-test` 21/21 on the dev build (50 s), headless rig, the CC0
  aerial clip in four codecs, twice (the granvia clips are 0.90 lit by themselves, under the
  90 % bar):
  - six cells play, positions 2-7 (the two photos sort first); every playing cell 1.0 lit in
    two shots 2 s apart, each changing (10150-17587 changed pixels);
  - the two cells past the cap show their stills, 1.0 lit; the photos unchanged;
  - six playing: CPU 10-11 % of a core, RSS 634-643 MB (S28's six tiles on other clips: 13.1
    %, 368 MB; no bar); frame gaps at most 8.6 ms over 998 frames;
  - the sound follows the cursor (cell 2 on, then off, cell 3 on); the wheel down took cell 3
    to volume 96, no other cell moved;
  - `-`, space, Backspace, `+`, `v` while playing: every playing cell 1.0 lit within 1 s;
  - `m` marked 1, Delete refused ("not in the collage yet"), no cell stopped;
  - Enter: six cores ended, the viewer played v1.mkv unmuted, the window's middle 1.0 lit;
    Enter back: six cells played again;
  - `w`, Esc: six cores ended each time; q with the collage open exits 0;
  - `--tile-sound=all`: every cell started unmuted, no sound line on a cursor move;
  - a 2 s clip still played after 5 s on the same core; with a 1 s slideshow and a 3 s clip,
    the page turned only after the clip looped;
  - a view tile's `w` played its clip's cell.
- `just test`, `just test-minimal`, clippy both ways clean, `just fmt-check`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** six 1080p cores fit any PC blik runs on. **Would break if:** six 4K clips or a
  weak GPU (the Toshiba Z20) drop frames; not measured, the cap is a constant. **DESIGN bet:**
  D-262.
- **Assumed:** "came round to the start" means one full play. **Would break if:** someone
  seeks back inside a cell (no key reaches a cell's core, so only a controller could); the
  slideshow then moves on early.
- **Assumed:** a full-size cell needs only Enter / `w` / Esc from the collage. **Would break
  if:** someone expects the collage's arrows to step cells while a video is full size; they
  seek in the video (mpv's keys, as D-262 says).
- **Known gap (an owner question; RULED 2026-11-08, D-264: `w` on a video opens it,
  T-213):** `w` on a video is mpv's panscan (`[keys.video]` has no `w`), so a folder of
  videos only opens the collage through the socket (`["blik","collage"]`; `blik-collage`
  is the read-only page property, corrected) or a config binding;
  with a picture in the list, `w` on it opens it.
- **Assumed:** each view tile's collage having its own cap is fine. **Would break if:** two or
  more view tiles open collages of videos (up to 12+ cores); a written limit.

## The release (0.6.76)
- Package `dist/blik-0.6.76-1-x86_64.pkg.tar.zst`, its binary sha256 689bd6d2...; namcap on the
  PKGBUILD prints only the known "Missing url", on the package the known dlopen warnings.
- `just installed-test` on the package's binary: chrome 33/33, dialog 31/31, video 185/185 in
  278 s (17 of 27 parts picked by area, D-263: under D-231's 300 s again; slowest tools 60 s,
  keys 57 s, collagevideo 50 s), ipc 266/266, collage 59/59; plugin and compare skipped (no
  change since v0.6.75).
- h114.sh replayed headless on the package, a window beside it as the owner's terminal: the
  script's route (w, Right x3, 12 wheel notches down, Enter, Enter, w, q: volume 100 -> 76)
  and a minimal one (w, Right x2, Enter, Enter, 10 notches, q with the collage open, exit 0);
  `sh h114.sh --count` printed CHECK ok on both. Each count is one feature, `>= 1`.

## The owner's test (H-114, 2026-11-08)
blik 0.6.76 installed (sha256 689bd6d2..., the package's), h114.sh run. Counts: cells played
24, sound on a cell 7, a cell's volume changed 80, full size 3, back to the page 3: CHECK ok.
"cells, sound, wheel: y", "full size and back: y", notes "no". v0.6.76 tagged on 0bd9990.
The known gap ruled: "w opens the collage on a video too, mpv's 'w' can be sacrified" (D-264,
T-213).

## `w` on a video (T-213, D-264)
blik's video key table (`[keys.video]`) holds the few keys blik keeps on a video; every other key
goes to mpv. `w` joins it as `collage`, and the shipped config template lists it (a unit test
checks the template against the built-in keys). `--keys=mpv` keeps it. mpv's own `w` (panscan
-0.1) is given up there; `W` stays mpv's, and `[keys.video] w = "none"` gives `w` back. The
`collagevideo` part now opens the collage again from the clip it closed on, and from a folder
of three clips (`PARTS=collagevideo,keys,mpvkeys` 71/71); the `?` help lists `w` among blik's
video keys and not among mpv's (unit test).
The owner's check (H-115, 2026-11-09, on the 0.6.77 package): `w` on a playing clip opened the
collage, its cells played 3, CHECK ok; "w on a clip: y".

## Report to the media library organizer
`image_viewer_organizator_handoff.md` in the media library organizer's repo (2026-11-08, for
its T-719):
- gate on the `video-collage` word;
- open and close with `{"command":["blik","collage"]}`, checked on the package on a
  videos-only list (three cells played, the cursor's unmuted; again: all three ended); `w` on a
  video is mpv's;
- the cap, the sound modes and the wheel, Enter and the socket while a cell is full size;
- the limits: a cell's core is not on the socket; each view tile has its own cap;
- how blik built it, step by step, for the media library organizer to mirror.

## How to verify
- `PARTS=collagevideo just video-test` (about 50 s).
- By hand: a folder with a photo first and a few clips, `blik FOLDER`, `w`; the arrows move the
  sound, the wheel over a cell sets its volume, Enter plays one full size, Enter back.
