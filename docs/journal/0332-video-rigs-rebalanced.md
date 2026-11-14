# 0332 - the video suite's rigs rebalanced, tiles split, the budgets measured (T-241)

- **Date:** 2026-11-13
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-314 (budgets after three green runs: each suite's longest + 25 %, the video
  suite 150 s on desktop; D-300 ends)
- **Done when:** the video suite's slowest rig and solo parts read from its `rig k, N s since the
  start` lines, a merge there if one is left; three green `just installed-test` runs in a row on
  desktop inside the new budgets; testpc's fleet run green and its budgets set the same way.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
The video suite runs its parts on four headless rigs at once, then five parts alone on rig 1
(their timing bars would measure the other rigs' load). Its run on the installed 0.6.96, read from
each part's `rig k, N s since the start` line:
- the four rigs ended at 88, 93, 80 and 99 s: the split had used each part's seconds from 0.6.85
  (`PART_SECONDS`), and since then `tools` grew from 32 to 38 s, `containers` fell from 18 to 14
  (journal 0330), and `firstframe` and `clipback` had no row at all (each counted as 10 s);
- the alone phase took 42 s (99 -> 141): `tiles` 21, `clipsync` 10, `collageload` 5, `clipzoom`
  4, `grid` 1;
- 142 s in all, 8 s under the 150 s the owner ruled: too thin for three runs in a row.

Two changes, no check dropped:
- **`PART_SECONDS` from this run.** With every part's measured seconds the four rigs' shares come
  out at 84-85 s each (with the old numbers 74-93).
- **`tiles` split.** Of its eight launches only the first has timing bars (no tile drops a frame
  over 10 s; a closed tile's vo goes within 150 ms and its free within 50 ms). That launch stays
  `tiles`, alone; the other seven (`tile_sound = "all"` with `tile_focus = "click"`,
  `--tile-sound`, the layouts and alt+l's name, the config's layout, shift+w, wgpu's refusal) are
  the new part `tilesettings`, beside the others. Checks: 23 + 13 = the 36 of before.

The run after: 133 s (rigs ended at 93-97 s, the alone phase 34 s); 408 of 409 checks.

## The FAIL: a collage cell dark for over 1 s (T-277)
The one FAIL was collagevideo's `-, space, Backspace, + and v while playing: every playing cell
at least 90 % lit within 1 s`: after Backspace one playing cell was fully dark (0.0) a second
after the key. The same check FAILed 1 of 6 runs in journal 0309 and was not reproduced in 0313;
T-250 closed with the grid's fix and left it unexplained.

Measured since: collagevideo beside the heaviest parts (tools, arustiles, keys on four rigs), six
runs, all PASS; the key to every cell lit took 0.12-0.29 s (Backspace 0.12-0.13 s). So the bar is
not tight: the FAIL is one cell dark eight times longer than usual. A lead from the code, UNVERIFIED:
a cell shows its core's texture from the moment mpv reports a position (`collage_video_cell`,
crates/blik/src/collage_video.rs), and mpv sets the position before it queues the first frame
(D-312), so a new core whose first frame is late shows black instead of its still. The other kind
is T-258's: an older core's texture black after a reshape. The check now tells them apart on a
miss: it names each dark cell, whether its core started after the key, and when every cell was
lit (looking 5 s more); every run prints each key's seconds to all lit. T-277 (S) waits on the
next FAIL's numbers.

## The runs (desktop, `FLEET=0 VIDEO=all SUITES="video chrome dialog plugin ipc compare collage"`)
On the installed 0.6.96, after this entry's commit:
- run 1: green, 192 s (video 136, lanes 56); the release run of 0.6.96 had taken 323 s;
- four tries refused or broken by the box, not by blik: the owner's browsers took 2 to 5 cores
  between the preflight and a rig's own load check (the video suite refused alone once; later a
  lane suite or collage's alone part refused); every suite that ran passed;
- run 3: green, 191 s;
- runs 4 and 5: T-277's FAIL twice (journal 0333 has its numbers); run 4 also FAILed collagevideo's
  `Enter on a video cell plays it full size ...` once, its numbers lost (run 5's `.out` replaced
  run 4's; each run's `.out` is kept since).
testpc (the fleet, 0.6.96, 2 rigs, 2 lanes): green, 348 s (video 246, lanes 101), 2026-11-11's
432 s before.

On the 0.6.97 package's binary (T-277 fixed): run p1 green, 192 s (video 137, lanes 55).

testpc (the fleet, 2 rigs, 2 lanes), five full runs on the 0.6.97 package's binary: video 246-247
s, lanes 101-102 s, 347-349 s in all. Runs 3, 5 and 6 green; runs 2 and 4 FAILed `w in a view
tile with a clip: its collage cell plays, lit` (T-278, below); run 4 also FAILed collage-test's
`the bar grows over the picture's time` (3438 then 1429 pixels: a slideshow step fell between its
two grabs, so the second measured the next picture's bar). Fixed in the check (d154dd1): the two
grabs are paired inside one picture's time, up to three pairs, a pair with a step between dropped.
Three full runs on the 0.6.96 binary passed the view tile check; the T-277 check FAILs there, as it
must (0.6.96 logs no first frame line).

## The FAIL on testpc: a view tile's collage cell in a 3:2 cell (T-278)
`w` in a view tile with a clip opens a collage of two cells, a photo and the clip, which plays.
The check waited for the clip's cell 90 % lit, then took one more shot and judged that. Both full
run FAILs read 0.856 lit in a 1353x902 cell, the layout's 3:2 for a shape it does not know yet, with
the cell's first frame logged. The first reading here (2ee01f6: the core's 16:9 never reached the
layout) was wrong; the check's detail, widened twice (c5dff36, 2a599ea, 01c5b24: the layout's last
lines, the window's frame lines, the core's passes), placed it in 11 more testpc video suite runs:
- the layout's last line had the 16:9 cell (1539,309,1461,822): the shape did reach it;
- the window's frame lines ran from 110 ms to 8-23 ms before the check, in every run: the window
  painted throughout, and the wait had met its condition at its first shot;
- the check's rect comes from `blik: collage playing`, printed before the paint from the last
  pass's layout, so it is one pass older than the layout's own line.

So: the cell opens at 3:2 (no still knows the clip's shape when the collage opens), is lit
there at once, and takes the core's 16:9 a pass or more after its first frame. A shot taken
across that reshape measured the old 3:2 rect over the new 16:9 cell, whose gaps above and
below are dark: 0.856 (the 40 px rows above and below alone make 0.911; the other 5 % is
UNVERIFIED, the shot may have caught the pass that drew the old texture into the new cell).
The PASS runs read either rect at 1.0 lit. blik drew the cell right; the check raced its
reshape. 4 FAILs in 11 testpc runs on 0.6.97, none in 3 on 0.6.96: T-277 starts the cell's
texture at the core's first frame, nearer the shape's arrival, which moves the race's odds,
not blik's picture. The check now waits until the playing rect is in the layout's last line
at the clip's shape (ffprobe's width / height, within 2 %), measures that rect, and checks
it is still the layout's after the shot (578cc0f); its name says so: `w in a view tile with
a clip: its collage cell plays at the clip's shape, lit`. A parse slip in it (the layout
line split at its first colon) crashed the part in testpc runs 12-13 and desktop's p2-p3;
fixed in 8024f37. testpc's video suite runs 14-18 on the 0.6.97 package then PASSed the
check five in a row (T-278 done).

## The other FAILs the runs met (T-279 .. T-281)
desktop's full runs on the 0.6.97 package after T-278's fix: p4 green, p5 and p6 not; then
p7-p11 and the video suite alone, 28 runs by 2026-11-14 01:30 (three more refused by the
load check before they began), some loaded by other work on the box (an ffmpeg at 2.8 cores,
others, podman; the grid frame's bar FAILed twice on that, its runs not counted). Each FAIL
became a row, its check widened to say whether the window painted (`painting`: the window's
frame lines, the cores' passes, `blik: why:`), T-241 waiting:
- **T-279** (open): Enter on a collage video cell plays the clip full size and unmuted, the
  window painting at 50 frames a second and blik drawing 306-310 video frames, yet the
  window's middle stays 0.016 lit for 6 s. The viewer's texture is made once, before
  libmpv's first frame, and never resized (its first passes: `0:0/1/1`, then new frames), so
  it is not T-258's trigger; hwdec is vaapi. 7 of those 28 runs on desktop (the video suite
  alone 6 of 20, 3 of them in 5 runs with `CV_LOG=1`; full runs 1 of 8), never on testpc (21
  runs). With `CV_LOG=1` each of the part's launches writes a libmpv log and the FAIL reads
  its `blik: render ... lit` samples: whether libmpv drew black into blik's framebuffer or
  blik painted something else; `CV_HWDEC=no` plays the part without vaapi.
- **T-280** (open): p6, one rig: uosc's next moved the core and not blik's list in 5 s, then
  a view tile's frames 134 ms apart; not seen again in 27 runs; its checks now name the
  painting.
- **T-281** (done, the check's): T-277's check waited 10 s for a first frame that could not
  come. Its NOTE's order showed space's page turn closing page 1's six cores in one pass
  (each core's vo first, T-267), the check's Backspace sent inside that pass: blik then
  started page 2's own core and the next pass, Backspace's page, stopped it. Each reshape
  key now waits until a `collage playing` line follows its last layout line (bc5c2f8). The
  10 s waits were also the video suite's 140-145 s against 131-135 s.

## The budgets
D-314: after three green runs in a row, each suite's longest + 25 %, rounded up; desktop's video
150 s (D-300's 160 s ends). testpc's rows from its green runs above: video 309, plugin 59 (41 s
beside the others + 6 s alone), ipc 45, compare 17, collage 39 (25 + 6), chrome 19, dialog 38,
lanes 128 (before: 282, 100, 45, 17, 42, 19, 38, 261).

## Concepts explained
- **Weights for a split are measurements, not constants.** The longest-first split is only as
  even as the seconds it is given; a part that grew or shrank since they were measured unbalances
  every run until they are measured again.
- **Alone means only the timing.** A part runs alone for its timing bar; the rest of its checks
  have no reason to wait for the others.

## Key files walked
- `scripts/video-test.py` - `PART_SECONDS`, `tile_clips`, `tiles_part`, `tilesettings_part` (NEW),
  `PART_AREAS`, `PART_ORDER`, `collagevideo_part`'s lit check.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the parts' seconds stay near this run's. **Would break if:** a part grows a lot; the
  rigs unbalance again, which the `rig k` lines show.
- **Assumed:** tilesettings' launches hold beside the other rigs (they wait on events, no time
  bar). **Would break if:** one hides a bar in a wait; it would FAIL only in the parallel phase.

## How to verify
- `BLIK=/usr/bin/blik BLIK_OLD=none python -I scripts/video-test.py`: `rigs: 4, then 5 part(s)
  alone`, 409 checks, the `rig k` lines.
