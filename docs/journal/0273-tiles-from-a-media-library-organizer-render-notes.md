# 0273 - T-221: a media library organizer's tiles with portrait clips not reproduced; render sizes and lit shares into libmpv's log

- **Date:** 2026-11-10
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-226 (the mpv tiles), D-227 (a socket per tile), D-255 (`--log-file`), D-260 (view
  tiles, H-112's fix)
- **Done when (TASKS T-221, 2026-11-10):** `PARTS=arustiles just video-test` replays a media library organizer's launch
  and every tile is at least 90 % lit; the check FAILs on 0.6.77 and PASSes on the fix. If it never
  FAILs: the tile logs get a line per render size change, the owner's a media library organizer play gives the sequence
  through h116, and the fix is its own row. This entry is the second branch.

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner, 2026-11-10: "I am still getting the 'small tiles bug' when I am launching videos from
a media library organizer, the same videos launched in blik itself play fine". On the screen: "Few lit rectangles, or
only bottom 20px of video playing or whole tile black". That is H-112's look (a view tile, 0.6.74,
fixed in 0.6.75 by keeping its core from rendering before its cell was known). In blik the owner
had played the videos one at a time, never as tiles, so that comparison could not tell a media library organizer from
the tiles. Journal 0271 had replayed a media library organizer's launch in five variants, all with landscape clips;
the owner's three clips were portrait (1440x2160, 1176x1764, 1248x1664, the H-115 digest).

The new part `arustiles` (scripts/video-test.py) replays a media library organizer's launch as a media library organizer's code does it:
- the helpers come with no file;
- each tile's socket gets `loadlist` of a local `.pl` file holding the clip's http:// URL (a media library organizer's
  own list file; the first try used an http:// list, which a media library organizer never sends);
- then `blik-tiles-layout best`;
- a plain blik beside halves the screen, then closes (the browser beside, then a retile);
- generated portrait clips at the owner's three sizes, H.264 and HEVC, with and without an mpv
  profile turning on vaapi;
- a view tile variant: a media library organizer sends a list holding a picture as a `--tile-view` helper. Its tile
  joins first, two plain tiles join after it, and the window beside closes. That is a later
  size change, which H-112's fix does not cover.

On the 0.6.77 package all 9 checks PASS: every tile's clip area is 100 % lit on every shot, vaapi
on every core. So the bug is not reproduced, and no fix is made blind.

What ships instead is evidence on the owner's own screen. a media library organizer already starts each helper with
`--log-file`: libmpv's log of that tile, kept in `~/.local/state/a media library organizer/players/*.mpv.log`. blik's
own lines from the tiles window go nowhere, because the window is started detached with its
output closed (tile_into.rs). So blik now writes into that libmpv log through mpv's `print-text`
command:
- each change of a tile's framebuffer size (`blik: render 818x1227 (was 322x483)`);
- 1 s and 5 s after each change, the share of three rows of what libmpv drew that is lit
  (`blik: render 322x483 lit 1.00 1.00 1.00 after 1.0 s`).

A broken tile then leaves its size sequence and a low lit share in a file a media library organizer keeps. The owner's
digest (h116) prints only those lines: sizes and numbers, no names.

The headless replay shows each plain tile's start: 1280x720, 1720x968, 1255x706, 858x483, 322x483,
then 818x1227 after the retile. That is five size changes in under a second while the helpers join.

## Concepts explained
- **`print-text`:** an mpv command that prints a line. In libmpv with a log file it lands in that
  log at info level, tagged `[cplayer]`, in time order with libmpv's own lines. blik sends it through
  its calls thread (T-192), so the window thread never waits.
- **Reading back three rows:** `glReadPixels` copies pixels from the GPU to the CPU and makes the GPU
  finish what it was doing first. Three rows twice per size change cost microseconds a few times a
  minute; a core without a log file reads nothing.
- **"Lit":** any colour channel over 12 (of 255), as the headless checks count it. A dark scene
  reads low too, so a low number is a lead, not a verdict; the sequence of sizes before it is the
  part that matters.

## Key files walked
- `crates/blik/src/video.rs` - `Video::note_size`, `Video::note_lit`, `lit_share`, `RenderNote`.
- `scripts/video-test.py` - `arustiles_part`, `arustiles_view`, `render_notes`, `lit_clip`,
  `fitted`; `NOTES=0` for a binary before T-221.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the owner's broken tiles come from a sequence the headless replay does not reach
  (the real display, the browser's real size, the real files). **Would break if:** the owner's
  log shows the same sizes as the replay and still a low lit share. Then the files are the
  difference (a stream property the generated clips lack). **DESIGN bet:** D-226.
- **Assumed:** libmpv logs `print-text` lines in its log file. Checked: the replay's logs hold
  them, at `[i][cplayer]`. **Would break if:** a libmpv build logs `cplayer` info lines elsewhere.
- **Assumed:** two three-row reads per size change cost nothing visible. **Would break if:** a
  layout that changes size every frame (a drag, an animation) reads back every second. Tiles
  change size only when one joins, leaves, fills or changes layout. **DESIGN bet:** D-243.
- **Assumed:** the view tile's later reshape is fine on 0.6.77 (measured: 1.0 lit after two joins
  and a retile). **Would break if:** the owner's lists hold pictures, the log shows a view tile's
  low lit share, and H-112's fix needs to cover later size changes too.

## The release's share (0.6.78)
0.6.78 changes video.rs and main.rs, so its release video suite runs every part, and arustiles
added about 90 s to 0.6.75's 312 s, past D-231's 5 minutes. arustiles now runs two of its four
codec x profile variants by default: H.264 without a profile and HEVC with vaapi, plus the view
tile. All four had read 100 % lit. `ARUS_ALL=1` runs all four.

Measured on the package (installed-test, 2026-11-10): 295/295 PASS in 424 s, still past D-231.
Every part ran, because video.rs changed. The slowest were tools 59 s, arustiles 59, keys 57,
collagevideo 53 and containers 30. The parts other than arustiles took about 365 s, against
0.6.75's 312 for the same set. The owner rules the trim (the final report of 2026-11-10).
h116's two routes replayed on the package: CHECK ok both.

## How to verify
```
python -I scripts/rig-preflight.py
PARTS=arustiles just video-test
BLIK=/usr/bin/blik NOTES=0 PARTS=arustiles python -I scripts/video-test.py  # before T-221
```
The owner's part is h116: a media library organizer plays the videos that broke, and a digest prints the `blik: render`
lines of the newest tile logs.

## The owner's play (H-116, 2026-11-10, 0.6.78)
The owner played the videos that broke from a media library organizer again and saw the bug ("bug seen: yes"). The
digest read 13 tile logs, 229 `blik: render` lines; only sizes and numbers reached the session
(the owner's free-text answer did not: POSTMORTEM 2026-11-10). What the lines show:
- in a play of four tiles each tile changes size dozens of times, in step, between two sizes:
  642x482 and 673x505, 815x458 and 856x482, 687x458 and 722x482;
- the tile that swings between two shapes, 642x482 (4:3) and 815x458 (16:9), is the dark one:
  lit 0.02 0.02 0.00 after 1.0 s and again after 5.8 s, lit 0.33 0.64 0.69 (lighter toward the
  bottom, the owner's "only bottom 20px"), later 0.00;
- another tile shows a 16:9 856x482 between each of its own shapes (271x482, 482x482);
- one tile never drew (no render line); one drew once at 1716x1287 in a 965 px tall window.

16:9 is the shape the layout gives a tile while `video-params/aspect` is unavailable, which
happens between files and while a video starts again. So a tile whose video keeps restarting
reshapes every tile twice a restart. This entry's first assumption broke: the sequence the
headless replay did not reach is files changing inside a tile's list, never sizes alone. The fix
is T-222.
