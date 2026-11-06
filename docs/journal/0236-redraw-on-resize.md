# 0236 - A reshaped tile or video area is drawn again at once (T-179)

- **Date:** 2026-11-06
- **Commits:** (this commit)
- **Tier:** 2 (proposed as 1, a shipped-bug fix; its 261 changed lines are past the tier 1
  bound, so the commit hook makes it 2; the proof: "Headless + your rerun (Recommended)")
- **Decisions:** D-179 (glow, libmpv's OpenGL renderer), D-226 (a core per tile), D-232
- **Done when (TASKS T-179, agreed 2026-11-06):** a headless check (`PARTS=redraw just
  video-test`) FAILs on 0.6.62's code and PASSes after the fix (solid two-tone pictures and
  clips in tiles reshaped by a new tile, alt+l and a closed tile; a paused clip in a resized
  viewer); a tile with no frame yet shows black; released as 0.6.63; the owner's rerun of
  a media library organizer's test and of blik alone shows no garbage.

> Plain English for an owner who does not read Rust fluently.

## What + why
a media library organizer's tests on DP-1 (2026-11-06) showed tiles full of blocks: pieces of other tiles'
pictures, green and magenta noise, grey noise. A tile stayed like that for seconds, then
came clean. The owner had seen it in blik alone too. Pictures and videos both.

Each video tile, and the viewer's video area, is an OpenGL texture that libmpv draws into
and egui shows. The texture has the size the tile has on screen. The tiles' layout follows
each item's shape, so when a tile moves on to a picture of another shape, the layout
changes and the tiles get new sizes. blik then gave the texture new storage of the new size
without any content, and waited for mpv to say "a new frame is ready" before drawing into
it. A size change is not a new frame, so mpv said nothing. Until the next frame the screen
showed whatever the new storage held. On the RX 9070 that is memory blik used a moment
before: other tiles' pictures, a closed tile's frames, half-decoded video (the green and
magenta). A picture never gets a next frame, so under a media library organizer's `--image-display-duration=5`
it kept the garbage for its whole 5 s. A paused video kept it until it played on.

The fix does two things when a texture is new or resized. It clears the texture to black
at once, so nothing undefined can ever be on screen. Then it asks mpv to draw its current
frame into it in the same frame, whether mpv has a new one or not; mpv's render call
redraws the frame it holds. A tile whose picture is still downloading therefore shows
black until it arrives (the owner: "Black until frame (Recommended)").

## Measured (headless rig at 3440x1440, desktop, the release build)
- The new check `PARTS=redraw just video-test` uses pictures and clips whose left and
  right halves differ in colour (a leftover texture of another size shows them sheared or
  swapped, which one solid colour would hide). Before the fix (0.6.62's code): 2 of 8
  PASS. Each reshaped picture tile read 0.0 of its colours after a helper added a clip,
  after alt+l (both times) and after a tile quit, and so did the paused clip in a viewer
  resized to 1600x900 and to 1200x1000. After the fix: 8 of 8, every share 1.0.
- `PARTS=tiles,tilesock,tilehttp,gridshow,keys just video-test` 106 of 106; `just test`
  511, `just test-minimal` 438, clippy with the package features and with
  `--no-default-features` (0 warnings), `just fmt-check`.

## Concepts explained
- **A texture's storage without data.** `tex_image_2d` with no pixels gives storage whose
  content OpenGL leaves undefined. Drivers do not zero it; on amdgpu it is often a block the
  same process freed shortly before. Anything shown from it must be drawn or cleared first.
- **mpv's "update" flag.** libmpv calls blik when it has something to draw; blik asks
  `mpv_render_context_update`, which answers "a new frame" only for a new frame. blik may
  call the render function at any time; without a new frame mpv draws the one it holds.
  So a resize, which mpv does not know about, is blik's to redraw.

## Key files walked
- `crates/blik/src/video.rs`: `Video::target` (new or resized storage, `clear_black`),
  `Video::frame` (draws on a new frame or new storage).
- `scripts/video-test.py`: `redraw_part`, `two_tone`, `halves_shown`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** mpv's render call with no new frame redraws its current frame at the new
  size (the check's paused clip and still pictures show it does). **Would break if:** a
  later mpv drops the held frame after some time; the tile would then show black, not
  garbage.
- **Assumed:** egui's painter sets its own GL state at each paint (scissor, colour mask,
  clear colour), so the clear changes nothing it relies on. The scissor test is put back as
  found anyway. **Would break if:** an eframe update stops resetting the colour mask; the
  check would show it as wrong colours.
- **Risk:** a window dragged to a new size redraws every tile once per size step, as mpv's
  own window does; no loop, one draw per egui frame at most.
- **Not covered:** the parked H-87 (rare artifacts in some videos) was never placed; a
  paused or resized video in 0.6.43 .. 0.6.62 showed exactly this, so H-87 may be the same
  fault. It stays parked until the owner looks again with 0.6.63.

## The owner's package test (H-100, 2026-11-06)
- The installed package 0.6.63-1: `blik --version` CHECK ok; /usr/bin/blik sha256
  2852f614... is the binary the installed-test ran on (D-228).
- On DP-1, "any garbage?": blik's tiles window with five tiles added one by one, alt+l three
  times and q twice: no; a paused clip whose window was resized twice: no; a media library organizer's tiles test
  as at 20:58 the same day: no. Notes: none. The owner: "H100 done". Tagged v0.6.63; the
  repo's tmp/ with the a media library organizer screenshots deleted (the owner's ruling).

## How to verify
- `PARTS=redraw just video-test` (8 checks, about 15 s).
- On a screen: the owner's H-100 (h100.sh): blik's own tiles and a paused clip, then a media library organizer's
  test as on 2026-11-06.
