# 0253 - blik's video keys against `mpv --no-config` (T-194)

- **Date:** 2026-11-07
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-246 (the written differences); T-196 fixed here (mpv's f on a video), T-195
  opened (the mpv key profile on a video); DESIGN 21
- **Done when (TASKS T-194, agreed 2026-11-07):** a headless part plays one CC0 clip in `mpv
  --no-config` and in blik, each with a socket; for each key (Left / Right / Up / Down, space, m,
  9 / 0, , / ., [ / ], l, Home, PgUp / PgDn, q) it reads time-pos / pause / mute / volume / speed /
  ab-loop after the key in both; every difference is listed in a journal entry, each a fix row or a
  written, reasoned difference.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner, 2026-11-07: "we should try to copy mpv's behaviour". blik hands a video's keys to libmpv
(D-180), so most keys should already do what mpv does; this entry measures it key by key instead of
assuming it.

The new `parity` part of video-test (run only by name, `PARTS=parity just video-test`) copies one
CC0 clip (vhd-granvia-snow-h264, 20 s, a snowy street) alone into a folder, plays it in `mpv
--no-config` and then in blik, each with a socket, and presses 25 keys in the same order on the
focused window (the focus checked before every key). 0.8 s after each key it reads the time the
key moved and the pause, mute, volume, speed and A-B loop points from each socket, and from sway
whether the player's window is fullscreen. Then each starts once more for q. `PARITY_KEYS=a,b,...`
replaces the key list for a probe.

## Measured
`PARTS=parity just video-test` (49 s, after the T-196 fix below), 25 of 26 rows the same:
- space, space: pause, play (both). m, m: mute on, off. 9, 0: volume 98, 100. ], [: speed 1.1, 1.0.
  . (period): one frame on, paused (+0.02 s); , (comma): one frame back, paused (-0.02 s); space
  plays again.
- Right +6.49 (mpv) / +6.39 s (blik); Left -6.02 / -6.04; shift+Right +1.75 / +1.74; shift+Left
  -0.25 / -0.25; Down -9.53 / -9.58 (to the start); Home -0.03 / -0.03 (the start); PgUp, PgDn: no
  chapters, nothing in both. (Each time includes the 0.8 s the clip played after the key, and a
  keyframe seek lands on the same keyframe in both.)
- l, l, l: A set; A and B set (the loop jumps back); both cleared.
- f, f: the window fullscreen, then back, in both (T-196; before the fix blik's window stayed).
- **Up (DIFF):** mpv exits 0; blik holds, paused on the last keyframe. The one difference, and by
  design: a socket makes blik a controller's player (D-244), which holds the last frame as the
  media library organizer's own mpv (`--keep-open=yes`) does; without a socket blik quits like
  mpv (T-193's checks in `PARTS=end`).
- q: both exit 0.
- A probe outside the agreed list (`PARITY_KEYS=f,f,shift+q`): shift+q (mpv's quit-watch-later)
  exits both with 0; f is in the table now (below).

## T-196: mpv's f set only libmpv's own fullscreen
The first probe read `fullscreen` from each socket and called f the same in both. It was not:
blik's socket answers that property from libmpv, and libmpv inside blik has no window of its own.
The window check (sway's `fullscreen_mode` of the player's window) showed it: after f mpv's window
was fullscreen, blik's was not (`PARITY_KEYS=f,f`: mpv window=1, blik window=0). mpv's double click
on the picture sets the same property.

The fix keeps the two in step. The event thread now also listens for libmpv's `fullscreen`
(`Mirror`, as `pause`); when it changes, the window runs blik's own fullscreen toggle (the F11 path,
with `[view] fullscreen_fit`). The other way round, every change of the window (F11, Esc's
`fullscreen_off`, sway's own fullscreen) is told to libmpv, so mpv's f, which flips libmpv's value,
always flips from the window's real state. A new core's first value only sets the starting point,
since blik tells it the window's state at once and the two events can arrive in either order.
`PARTS=fullscreen just video-test` 2/2: f fullscreens blik's window and f leaves it; after sway's
own fullscreen one f leaves it.

## The differences, each written (D-246) or a row
1. **Up past the end with a socket:** above; D-244, written.
2. **A seek past the end without a socket:** blik plays the last stretch from the last keyframe
   before the end acts (up to one keyframe interval: 2.8 s on journal 0251's 2 s-keyframe clip);
   mpv quits at once. Written in D-244: under libmpv's keep-open a keyframe seek past the end
   pauses on the last keyframe and never reports the end, so blik lets it play out.
3. **The keys blik keeps on a video (D-180):** Enter (mpv: next file; blik: the grid), Esc (mpv:
   leave fullscreen; blik: quit), Delete (mpv: the OSC's visibility; blik: trash), u (mpv: a
   subtitle setting; blik: undo), t (mpv: subtitle position; blik: the tree), c, Tab, ctrl+m,
   alt+x, F10, F11, ?, ctrl+o; the digits 1 - 8 (mpv: contrast, brightness, gamma, saturation) are
   blik's cull targets only while the cull is armed. Written: blik is a culling viewer, its file
   actions keep one key across pictures and videos (D-180); `[keys.video]` can give any of them
   back to mpv.
4. **Left held a second at the start goes to the previous file (D-185);** mpv stays at 0. Written:
   the mirror of the end moving on.
5. **`--keys=mpv` (D-154) stops at pictures:** the profile edits the viewer, grid and compare
   tables only, so on a video Esc still quits and Enter still opens the grid, against the profile's
   own rule ("Esc never quits"). A fix row: **T-195** (S), the owner's ruling first.

## Concepts explained
- **Comparing deltas, not positions.** Both players play while the test waits, so the position
  after a key depends on the moment it was read. The part records how far each key moved the time
  (after minus before) and calls two rows the same when those are within 0.5 s and every other
  property is equal; an A-B point counts as set or not (its time is the moment of the key).
- **Rows kept in step.** When a player exits (mpv after Up), the keys after it are recorded as
  "not sent", so row N of mpv's table is always the same key as row N of blik's.

## Key files walked
- `scripts/video-test.py` - `PARITY_KEYS`, `PARITY_PROPS`, `parity_part` (by name only, beside
  `load` and `cc0`), `window_fullscreen`, `fullscreen_part` (T-196, in the default run).
- `crates/blik/src/video.rs` - `FULLSCREEN_ID`, `Mirror::fullscreen`, `Video::fullscreen`.
- `crates/blik/src/main.rs` - `video_fs_win` / `video_fs_heard` in `video_frame` (`blik: video
  fullscreen on|off` under `--verbose`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** mpv's defaults are the reference (`--no-config`). **Would break if:** the owner
  compares against their own mpv config (uosc, their input.conf); then the reference changes and so
  can the table. **DESIGN bet:** D-246.
- **Assumed:** one H.264 clip stands for the others. **Would break if:** a clip with chapters
  (PgUp / PgDn) or sparse keyframes (Right lands far) behaves differently in libmpv than in mpv;
  the part takes another clip with a one-line change.
- **Risk:** the part reads blik's state through blik's socket, whose answers come from libmpv while
  a video plays (D-243's synchronous socket requests); a property that libmpv holds but blik's
  window does not show hides a difference. `fullscreen` was one (T-196); the window is now read
  from sway. Another such property (the window's size, mpv's Alt+0 / Alt+1 / Alt+2) is not read.
- **Assumed (T-196):** libmpv sends `fullscreen`'s change only when its value changes. **Would
  break if:** a repeated event with the same value made the window toggle: the window acts only
  when the heard value differs from the last heard one and from the window's state.

## The suite's time (D-231)
The whole `just video-test` took 311 s with T-193's end checks (+19 s), the hint and fullscreen
parts (+6 s), over D-231's 300 s, on a box where another program held a core and more. Trimmed in
the end part only, the checks unchanged: Up 0.8 s after the clip plays (was 1.5 s), the socket's
hold read 1.5 s after the logged end (was 3 s), the mid-list end sought to 28 s of 30 (was 25), the
last item's short clip 2 s (was 3): `PARTS=end` 24 -> 16 s, the whole suite about 300 s. The
release's own run (installed-test) is the measure.

## The release 0.6.70 (D-228)
- `just test-package` 1072 passed; namcap prints only the PKGBUILD's answered "Missing url" and the
  known dlopen warnings.
- On the packaged binary (sha256 911e288d...): `just installed-test` chrome 33/33, dialog 31/31,
  video 238/238 in 301 s (1 s over D-231's 300 s, with another program holding a core and two
  more busy: the owner accepted it 2026-11-07, the limit stays 300 s, D-231), `just ipc-test`
  266/266.
- h107.sh's blik keys replayed headless on that binary, 6 of 6: Up on the clip alone exits 0 by
  itself; Right plays the clip with the hint once; f fullscreen, f back; < then ? opens `help
  viewer, video section` (a cached picture prints no new `showing` line, so the help's mode is the
  check); Esc closes the help and blik runs on; q exits 0.

## The owner's package test (H-107, 2026-11-07)
- The installed package 0.6.70-1: `blik --version` CHECK ok; /usr/bin/blik sha256 911e288d... is
  the binary the installed-test ran on (D-228). Tagged v0.6.70.
- The clip alone (T-193): Up past the end, blik closes by itself: yes. Ends as `mpv --no-config`:
  no, "blik seeked, took 500ms or so to check that it's at end and then ended, mpv ended right
  away". That is D-246's written difference (2): the viewer's core runs keep-open (D-184), so the
  keyframe seek lands on the last keyframe and, with keep-open-pause=no (D-244), plays the tail
  before the end rule acts; mpv without its config runs keep-open=no and ends at once. Not taken
  by the owner: T-197.
- The photo and the clip (T-128, T-196): the hint ending "? lists them": yes; f fullscreen, f
  back: yes; `?` on the photo ends with mpv's keys: yes. Notes: none.

## How to verify
- `PARTS=parity just video-test` (the table, one `parity same` / `parity DIFF` pair per key).
- `PARTS=fullscreen just video-test` (T-196's two checks).
- `PARTS=parity PARITY_KEYS=f,f,shift+q just video-test` (the probe above).
