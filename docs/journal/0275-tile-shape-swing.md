# 0275 - T-222: a tile whose video restarts swings every tile's size

- **Date:** 2026-11-10
- **Commits:** d69bd8d the digest, 124ea83 its folded runs; (this commit) the fix
- **Tier:** 2
- **Decisions:** D-268 (a tile keeps its last shape between files), D-226 (the mpv tiles), D-255
  (`--log-file`), D-243 (the window thread never waits)
- **Done when (TASKS T-222, 2026-11-10):** headless `PARTS=tilechurn just video-test` plays four
  tiles with lists of short lit clips of mixed shapes and one restarting clip; each file change or
  restart reshapes a tile at most once, every lit line after 1 s reads at least 0.9, no render size
  exceeds the area; it FAILs on 0.6.78 and PASSes on the fix; the digest of H-116's logs names what
  the swinging tile's video did (restarts, reinits, hwdec) as counts, here; if the dark tile does
  not reproduce headless, T-221 stays open on h117's digest.

> Plain English for an owner who does not read Rust fluently.

## What + why
H-116's render lines (journal 0273) showed the tile bug's shape for the first time: in a play of
four tiles, one tile swings between 4:3 and 16:9, every other tile resizes with it, dozens of
times, and that tile is the one that draws dark. 16:9 is what the layout gives a tile whose video
reports no shape, which mpv does between files and while a video starts again. Why that tile's
video keeps starting again is in the same libmpv logs, but those also hold the owner's file names
and URLs, so the session never reads them.

## The digest (`scripts/tile-log-digest.py`)
Code goes to the data: the owner runs the digest on the logs, the session reads its output only.
It prints, per tile log, a timeline and counts built from mpv's own fixed messages:
- blik's `blik: render` lines;
- each decoder open (codec name), hardware or software decoding, a hwdec fallback, the decoder's
  and the VO's size and pixel format, the decoder's end;
- `vo stuck` (libmpv's "mpv_render_context_render() not being called or stuck");
- video EOF and mpv's end code;
- commands by name (loadfile, seek, quit, ...), properties set by name, never their values;
- errors and warnings counted by module.

A guard stops the whole run, printing nothing, if a line would hold a token that is not a number,
a size, a word of the digest's vocabulary or a short lowercase name: a path, a URL, a capital
letter or a dot outside a number stops it. `--selftest` plants a name and a URL in every message
the digest reads and checks neither is printed (14/14 with folded runs).

## What the owner's logs said (H-117, the first run)
The counts of the 13 tile logs (the timelines of that run were cut short, see 124ea83):
- the four tiles of one play changed files 45 times between them; the dark tile (log 10) opened
  16 videos, 15 of them jumps to another entry, from the owner's keys: 14 `playlist_next`, 1
  `playlist_prev`, 15 `seek`, 31 key presses;
- every video decoded on vaapi, no hwdec failure or fallback in any log;
- libmpv's "mpv_render_context_render() not being called or stuck" came 52-110 times in five of
  the tiles (2 in the fourth tile of that play); the headless replay logs it once, at the start;
- log 3's helper never got a file in 21 s and quit: a tile with nothing to play is black.

## The fix (D-268)
`video.rs` keeps a tile's last shape while mpv reports none, between two files and while a video
starts again (`held_aspect`). Before, the shape went to 0, the layout drew that tile at its 16:9
guess, reshaped every tile, and reshaped them all again when the new file's shape came. A tile's
first file still starts at 16:9. The video collage reads the same value, so its cells hold their
shape between files too.

The new part `tilechurn` (scripts/video-test.py) plays four helpers as a media library organizer starts them, each with
a list of short lit clips: tile 1 one 4:3 clip ten times over, tiles 2 and 3 files of one shape,
tile 4 files of two shapes in turn. Only tile 4's shape changes, so a tile may reshape once per
tile 4 file at most:
- 0.6.78: tiles reshaped 28 / 18 / 18 / 18 times in 9.2 s, tile 4 opened 6 files: FAIL;
- the fix: 0 / 0 / 0 / 6: PASS.
Its other checks PASS on both: every lit sample 1.00, every grim shot of tiles 1-3 lit, no render
larger than the window. So the dark tile itself still does not reproduce headless; T-221 stays
open on h118's digest of the owner's next a media library organizer play.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the dark tile comes from the size churn (H-112 broke libmpv's drawing with one size
  change; H-116's dark tile swung most). **Would break if:** h118 shows a dark tile on 0.6.79
  with few reshapes. Then the cause is in the file changes themselves (the owner's keys, the http
  streams, the stuck renders), and T-221 takes it from there. **DESIGN bet:** D-268.
- **Assumed:** holding the last shape is right for every file a tile gets. **Would break if:** a
  list holds audio-only files: the tile keeps the last video's shape for them (written in D-268).
- **Assumed:** every value the digest prints comes from a message mpv writes itself, in a fixed
  shape, never from a title or a URL. **Would break if:** an mpv version prints a title inside one
  of those messages (say, a decoder line). The guard then stops lowercase words only if they hold a
  dot, a slash or a capital; a lowercase one-word title in such a slot would pass. **DESIGN bet:**
  D-255.

## How to verify
```
python -I scripts/tile-log-digest.py --selftest
python -I ../bench_kit/tools/busy.py -- cargo test -p blik held_aspect
python -I scripts/rig-preflight.py
PARTS=tilechurn just video-test
BLIK=/usr/bin/blik PARTS=tilechurn python -I scripts/video-test.py   # 0.6.78: the first check FAILs
```

## The release (0.6.79)
The package's check() passed 559 tests; its first build died in check() on a full disk (`/` at
100 %, blik's build files about 28 G of it, cleaned). installed-test on the package's binary: chrome
33/33, dialog 31/31, video 224/224 in 337 s (arustiles 59, keys 57, collagevideo 52, tiles 26,
tilechurn 11; tools / rotated / containers skipped by area), still past D-231's 5 minutes. h118's
scripted and minimal routes replayed on the package with tilechurn's logs as a media library organizer names them:
CHECK ok both, a `/` in a free-text answer asked again, the planted name in neither log.

## The owner's play on 0.6.79 (H-118, 2026-11-10)
v0.6.79 tagged on f5e5fa6 (/usr/bin/blik matched the package, sha256 829f6bfc...). The owner played
three tiles from a media library organizer and saw the bug on tile 2. The digest (guarded, numbers only):
- tiles 2 and 3 kept one render size their whole life: the swing is gone (D-268 holds);
- tile 2 got no seek: a 640x480 H.264 video on vaapi came up, and 1 s after blik's first draw
  the tile read lit 0.00; a 1280x720 video later read 0.35 / 0.55 / 0.38; a media library organizer switched its
  videos with `stop` and `loadfile` and set pause 4 times; libmpv logged two stuck renders.
So this entry's first assumption broke: the dark tile is not the size churn. Neither is a media library organizer's
resume seek (`seek AT absolute` on each `file-loaded`, a media library organizer internal/mpv/mpv.go), which this tile
never got. Next (H-119): the owner's A/B on their screen without a media library organizer, tiles with a media library organizer's mpv
profile (`--mpv-config=~/.config/mpv --mpv-profile=a media library organizer`: uosc, thumbfast, vaapi), tiles with
blik's own defaults, and one video at a time with a media library organizer's profile.

## The owner's A/B without a media library organizer (H-119, 2026-11-10)
The owner ran blik 0.6.79 on two of the videos that broke in a media library organizer, on their own screen, three
ways (h119.sh; the digest of each run's libmpv logs, numbers and mpv's words only; the paths were
read at a prompt and never logged, the logs removed at the end):
- (a) as tiles with a media library organizer's mpv folder and profile (`--mpv-config=~/.config/mpv
  --mpv-profile=a media library organizer`: uosc, thumbfast, vaapi), the way a media library organizer starts them: no bug seen;
- (b) as tiles with blik's own defaults: no bug seen;
- (c) the first video alone with a media library organizer's profile: no bug seen.
Both videos HEVC 640x480 on vaapi; every lit sample 0.86-1.00 in the tiles (c: 0.50-0.53, a
640x480 picture in a 3436x1383 area, black bars on the sides). So the dark tile needs something
only a media library organizer adds: its http streams, its `stop` / `loadfile` / pause sequence, or the helper that
never got a file (asked of a media library organizer).

One lead from the same runs: with a media library organizer's profile libmpv logged "render not being called or stuck"
41 times in each tile of run a (both tiles in the same two bursts, about 5 s and 28 s after the
start) and 13 times in run c, each burst with 6 cplayer warnings (their text is not in the
digest); with blik's defaults (run b) none. H-118's dark tile had 2 of them. T-224.

The owner's note: "I muted and after clicking seekbar it unmuted". The session first answered
that this was tile_sound "focused" working as built (in run a a click on the other tile's seekbar
moved the focus, and blik unmutes the focused tile); the owner: "This happened even in last run
on single tile, it's a bug! per-tile mute must work". Run c, one video with no tiles,
holds the `cycle` (m), the seekbar's seeks and one client-side `Set property: mute`; no tile rule
explains it (POSTMORTEM 2026-11-10). The owner's ruling: a mute set with m holds, in a single
video and per tile across focus moves. T-223.

The stuck-render lead, probed headless the same day (T-224, closed): with uosc + thumbfast and the
pointer over the seekbar for 10 s, no stuck line and no warning, in two tiles and in one video.
With the window out of sight for 5 s (another workspace shown), every log, with or without the
profile, got 24 stuck lines (one each 200 ms, both tiles together) and mpv's "Audio/Video
desynchronisation detected!" warning, six log lines; back in sight, every tile read lit 1.00. The
owner's run a burst was 7 + 17 = 24 lines with 6 warnings, both tiles at once: their window was out
of sight then, and the profile is not the cause. The digest now names that warning (`warning av
desync`), so a burst reads as "out of sight" at once. H-118's dark tile had 2 stuck lines, under
half a second unseen; it does not explain the dark tile.
