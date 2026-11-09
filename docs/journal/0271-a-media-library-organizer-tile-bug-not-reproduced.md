# 0271 - a media library organizer's "tile bug" on plain video tiles: not reproduced headless (T-214)

- **Date:** 2026-11-08
- **Commits:** (this commit; docs only)
- **Tier:** 1 (a measured result, no code)
- **Decisions:** D-226 (the mpv tiles), D-227 (a socket per tile), D-260 (view tiles, H-112's fix)
- **Done when:** (the plan, 2026-11-08) the owner's words placed against blik's history; a media library organizer's
  launch reproduced headless in its variants; a fix proven by a check that fails before, or
  the owner's own log read through a redacting command

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
a media library organizer round 0349 (2026-11-08, evening). The owner played videos from a media library organizer as blik tiles on 0.6.76
(`players = blik-one-window`, three plain tiles) and said: "blik players has that tile bug
button again on it" and "blik was solving 'tile bug' yesterday, few versions back, with the a-b
video". The tile bug of "the a-b video" is H-112: on 0.6.74 a VIEW tile's clip showed "only few
rectangles", because its core first drew at the whole window's size and then at its cell's, and
libmpv drew broken frames from then on. 0.6.75 fixed it for view tiles (fdc6741). a media library organizer plays a
list of videos as PLAIN tiles, whose cores also change size at their start: a tile is drawn at
the whole window until the next helper joins, then at a half, then at a third, then at a media library organizer's
layout. So the same failure on plain tiles was the first suspect.

## What was run (headless rig, the 0.6.76 binary, CC0 clips only)
a media library organizer's launch, read from its code (`blikTileArgs`, `blikArgs`, the open sequence):
- the tiles window with the helpers' flags: `--tiles --tile-sound=all
  --image-display-duration=inf --keys=mpv --mpv-config=DIR --mpv-profile=a media library organizer`;
- three helpers within 0.15 s, each with its own socket and `--log-file`;
- `DIR` a copy of the owner's mpv folder (its `hwdec=vaapi`, and uosc + thumbfast under
  `[a media library organizer]`); the original was only read.

The variants and what each tile showed (lit share of four shots 1 s apart):
- each helper with its file, a blik window beside (the owner's terminal): 1.0 / 1.0 / 1.0;
- a media library organizer's own order: helpers with no file, then `loadlist` of an `http://` playlist (a local
  server answering 0.3 s late), then `blik-tiles-layout best`, then the neighbour window closed
  (a retile): 1.0 / 1.0 / 1.0, every tile whole on the shot;
- the same with 4K clips (AV1, H.264, HEVC 10-bit), and again after the 20 s clips ended
  (keep-open holds the last frame): 0.995-0.997 every shot.

The owner's own play (21:45, three tiles): blik's stderr logs of the three helpers are empty
(0 lines each), so blik printed no error; libmpv's logs hold 1031-1596 lines each, not read here
(the owner's media: their names stay with the owner).

## What is next
- H-115 asks the owner to run a digest of the three libmpv logs. It prints only the warning,
  error and video-output lines, with every path and URL replaced. It also asks what the "button"
  looked like.
- T-214 waits on it.

## 0.6.77 (T-213 with the digest)
- Package `dist/blik-0.6.77-1-x86_64.pkg.tar.zst`, binary sha256 92537cca...; `just
  installed-test` on it: chrome 33/33, dialog 31/31 (refused once on a busy box, rerun), video
  76/76 in 120 s (keys, hint, mpvkeys, collagevideo; collagevideo now picked by input.rs too),
  ipc 266/266.
- h115.sh's digest tried on the CC0 runs' logs with planted names (a path with spaces, a URL, a
  quoted title, an Opening line): none printed. Its `w` route (w, w, q) and a minimal one (w,
  q with the collage open) replayed on the package beside another window: CHECK ok both.

## The owner's test (H-115, 2026-11-09)
blik 0.6.77 installed (sha256 92537cca..., the package's); h115.sh run; v0.6.77 tagged on d29673b.
- The digest of the three libmpv logs of 21:45: three portrait clips (1440x2160, 1176x1764,
  1248x1664), each decoded on vaapi nv12; 0 errors and 0 warnings in each; blik's own logs 0 lines.
- What the tile bug looked like: "THERE WAS NO ISSUE, IT ALL LOOKED FINE"; not tried again on 0.6.77
  ("DUD, I have to import the videos to a media library organizer first"). In chat: "H-115 done, I didn't really get it,
  since all worked in there".
- Verdict: no defect. The words "that tile bug button again" reached blik relayed by a media library organizer's
  session (a media library organizer journal 0349) with no description of what was on the screen, and the owner reports
  nothing wrong. T-214 closed.
- Lesson: a bug relayed by another session is first checked with the owner (what was on the
  screen, a shot) before a reproduction; here five variants and a log digest were spent on a
  bug nobody saw. a media library organizer is asked to carry the owner's own description in a relayed report.

## Report to a media library organizer
a media library organizer round 0349 applied and answered in `../a media library organizer/image_viewer_organizator_handoff.md`
(2026-11-08):
- the bug named (H-112's few lit rectangles, fixed for view tiles in 0.6.75);
- not reproduced on 0.6.76 plain tiles with a media library organizer's own launch, so nothing in a media library organizer's line is
  known to cause it;
- H-115 collects the owner's digest and description, and a later handoff follows;
- `w` on a video opens the collage from 0.6.77 (D-264), `--keys=mpv` included; a tile's `w`
  stays its mpv's.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** "that tile bug" is H-112's few lit rectangles. **Would break if:** the owner
  meant something else (a control or a "button" drawn over a tile, uosc's for instance); H-115
  asks. **BROKE (H-115, 2026-11-09):** the owner saw no issue at all; the report was a relayed
  phrase, not a symptom.
- **Assumed:** CC0 aerial / boat clips behave like the owner's videos. **Would break if:** the
  owner's clips differ in a way that matters (portrait phone clips, an odd size, 10-bit
  4:2:2, a stream that starts late); the digest's `VO:` lines name their formats. The digest:
  the owner's clips were portrait (1440x2160 and smaller), vaapi nv12, and played with no
  error; no difference that mattered.

## How to verify
- The scratch script ran from the session's scratchpad; the variants are listed above. A rerun:
  the `tiles` and `tilesock` parts of `just video-test` start tiles the same way.
