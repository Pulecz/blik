# 0286 - a video's info names an MP4 as MP4

- **Date:** 2026-11-10
- **Commits:** (this) `container_name`, its unit test, the MP4 clip in `PARTS=info`
- **Tier:** 2
- **Decisions:** none new (T-229's done-when, the owner's H-122 text)
- **Done when:** a list name shows the entry that matches the file's extension (else the first),
  `MP4, H264` on an MP4; a unit test of the choice; `PARTS=info` checks an MP4 too (T-229).

> Plain English for an owner who does not read Rust fluently.

## What + why
The `i` panel on an MP4 read `MOV,MP4,M4A,3GP,3G2,MJ2, H264`. blik shows libmpv's `file-format`,
and for the MP4 family that is the name list of one demuxer in ffmpeg (one reader serves all six
file kinds). An MKV reads `MKV`, because the Matroska demuxer's own name is a single word. Now a
list is cut to the entry that matches the file's extension, so an `.mp4` reads `MP4, H264`, an
`.m4a` `M4A`, a `.mov` `MOV`; a file whose extension is not in the list (or a URL without one)
gets the list's first name. The tiles' panel (journal 0285) gets the same rule.

## Concepts explained
- **A demuxer.** The part of ffmpeg that reads a container (the box around the video and sound
  streams). One demuxer reads MOV, MP4, M4A, 3GP, 3G2 and MJ2, which are close relatives, so it
  carries all six names, and mpv reports the whole list.

## Key files walked
- `crates/blik/src/main.rs` - `container_name` (the choice) and `video_info_text`'s new `ext`;
  the single video's caller passes the shown file's extension.
- `crates/blik/src/video_tiles.rs` - the tile's caller passes the extension of the tile's file.
- `scripts/video-test.py` - `info_reference` makes mpv's line the same way; `PARTS=info` plays a
  generated MP4 with blik's keys and checks the reference reads `MP4, ...`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the extension names the file kind. **Would break if:** a file's extension lies
  (an MP4 named `.mov`); then the panel says MOV, which is what the file claims to be, and the
  same holds for `blik check`'s view of names.

## How to verify
```
python -I ../bench_kit/tools/busy.py -- cargo test -p blik --features blik/heif,blik/libwebp,blik/wasm --bin blik container_name
PARTS=info just video-test
```
Results: the unit test PASSes. `PARTS=info,tileinfo` on 0.6.83's package binary (2026-11-10, the
owner's encoder paused): 21 / 21 PASS in 46 s. The MP4 clip's reference line reads `MP4, H264`
and blik's panel says the same (`sdr.mp4`, `2/2`, `1280 x 720 px`, `MP4, H264`); the MKV clips
keep `MKV, H264` / `MKV, HEVC`.

## T-228, the grid check inside the suite (same commit's script part)
`scripts/video-test.py` now repeats every FAIL with its numbers in the summary, and `AS_GIVEN=1`
runs `PARTS` in the order given, a part twice if named twice. The placement (0.6.83's package,
2026-11-10, the owner's encoder paused): `AS_GIVEN=1 PARTS=grid,keys,quiet,off,profile,end,hint,
fullscreen,mpvkeys,riffle,parity,grid`, 80 / 80 PASS in 151 s; the grid frame's median 102 ms
first, 112 ms after the parts that run before it in the suite; the full suite in installed-test
PASSed it too. The parts before it add about 10 ms, the 150 ms bar keeps 38, so neither the bar nor
the order changed; 0.6.82's one FAIL stays unplaced, and the next one prints its numbers.

