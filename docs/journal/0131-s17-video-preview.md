# 0131 - spike S17: a video's first frame and preview (PASS for libav in a helper)

- **Date:** 2026-10-11
- **Commits:** this commit (spikes/video_preview)
- **Tier:** 3 (spike S17)
- **Decisions:** D-142 (video through libav in a helper process, provisional until H-55)

> Plain English for an owner who does not read Rust fluently.

## What + why
T-070 asked whether blik can show a video's first frame, and a few frames looped like a GIF,
as a plugin. Two ways were measured on generated clips (4K drone-like H.264, 4K 10-bit HEVC,
1080p, a 3-minute clip, two truncated files, 50 short clips for the grid):
- **A:** run the `ffmpeg` program for each frame.
- **B:** call FFmpeg's libraries (libav*) inside the program.

The timing went through bench_kit's `cmdbench` as you asked: 5 rounds, contenders taking
turns, a timed mark held.

**B wins everywhere:**

| measurement | A | B |
|---|---|---|
| first frame of the 4K clip at screen size | 99 ms | 34 ms |
| eight-frame preview, 4K H.264 | 1.1 s | 69 ms |
| eight-frame preview, 4K HEVC | 2.7 s | 0.4 s |
| 50 thumbnails on 6 workers | 0.7 s | 0.07 s |
| memory | 300-600 MB per frame | under 170 MB |

A misses the 1 s preview bar on both 4K clips. Both fail cleanly on a file cut before its
index.

**The surprise:** linking FFmpeg into blik loads 162 libraries at every start. A program that
does nothing then takes 25 ms instead of 2, so every blik start would pay about 23 ms, videos
or not. Hence D-142: B runs in a small helper program, `blik-video`, which blik starts only
when the first video shows. blik's own start stays as it is.

**Provisional:** the test clips are synthetic and decode much faster than camera footage. Your
H-55 runs the same two paths over `~/tmp/blik_test/VIDEOS`. It prints only counts and times
per codec and size class, never a name.

Side results:
- bench_kit's disturbance monitor crashes on processes that fail within milliseconds (a
  division by zero). The kit has a handoff; this spike ran its truncated-file rounds without
  the monitor. Fixed in bench_kit 0.2.9 (its handoff, 2026-10-11); `bench.py` now requires it
  and runs the monitor on every corpus.
- The disk filled up during this entry. The root filesystem hit 100 %; blik's build folder had
  grown to 51 GB, mostly from `just test-features` building each feature alone. `just clean`
  freed it (46 GB free after, 98 %). Two documents the full disk had emptied were restored
  from git and rewritten.
- The plugin itself is T-078. Its proposed done-when waits for your agreement after H-55.
  (SUPERSEDED 2026-10-12: T-078 closed unbuilt, see the end of this entry.)

## The owner's clips (H-55, 2026-10-11)
`survey.py` over `~/tmp/blik_test/VIDEOS`: 11 clips, all H.264 8-bit, 408 to 1280 pixels tall,
none rotated; the owner: like the usual footage, "y". Medians per size class:
- B (libav in process): first frame at fit 4-14 ms, 8-frame preview 20-132 ms (max 172).
- A (ffmpeg per frame): 40-64 ms and 327-751 ms (max 823).

Both meet the bars; B is 4-10x faster. D-142 holds for H.264 up to 1280 pixels. 4K and HEVC
rest on the generated clips alone: the owner's set has none.

The owner asked the right question: "I should rather see the clips no?" The survey timed the
decodes, but nobody had looked at one decoded frame, the generated ones included. A black or
off-colour frame times the same. The frame sheets (below, H-56) close that.

## The frame sheets (2026-10-12)
The owner's question found two faults the timings hid. Details and tables: the spike's
RESULTS.md, "Looking at the frames".
- **Colours:** the spike converted every video with the colour formula for old standard-
  definition video (BT.601, swscale's default). HD video uses BT.709, so colours came out 5-7
  levels off on a 0-255 scale: a blue-ish test colour (48, 128, 192) came back as (52, 128,
  185). Telling the converter the stream's own formula and range makes path B match the
  `ffmpeg` program exactly.
- **Previews:** path B took the keyframe before each of the 8 points. A clip with one keyframe
  in 6 s (x265's default) gave the same frame 8 times, so the 412 ms 4K HEVC "preview" above
  showed one frame. Decoding on to each point gives 8 different frames: 155-458 ms on clips with
  a keyframe every 1-2 s, 2.1 s on that HEVC clip once the decoder uses all cores (9.8 s on one).
  The `ffmpeg` program needs 3.0 s there. The verdict's bar (the 3-minute 1080p clip) still
  holds.
- **For the plugin (T-078, closed unbuilt 2026-10-12):** take the colour formula from the stream; show the keyframes at
  once and fill in the exact frames in the background.

The LLM looked at the generated sheets: 9 moments in order, colours right. H-56 shows the
owner theirs and counts, per size class, how many of the keyframe previews repeat.

## The owner's look (H-56, 2026-10-12) and the end of the video line
The owner looked at a sheet for each of their 11 clips: "yes" - their clip, natural colours,
the right way up, 9 moments in order. With the stream's own colour formula path B matches
the `ffmpeg` program exactly on every clip (the default formula was up to 3.4 levels off on
the HD ones). One clip's fast preview showed 3 different frames of 8; the exact preview took
39-320 ms per clip.

Then the owner ruled the line closed: "It's up to a media library organizer to decide if blik encounters video
and lets user play the video. Blik's job is done." a media library organizer already keeps every list with a video
on mpv (a media library organizer D-105), so blik never gets one. T-078, the `blik-video` helper, is closed
unbuilt; D-142 says so. If a media library organizer ever wants blik to show videos, it asks by handoff, and this
entry and the spike's RESULTS.md hold what such a helper must do.

## Key files walked
- `spikes/video_preview/src/main.rs`: the modes `first`, `preview`, `grid` (B) and
  `hook-preview`, `hook-grid` (A); `preview-exact`, `sheet`, `diff` (2026-10-12).
- `gen.sh` (the clips), `gen-look.sh` (colour-known clips), `bench.py` (cmdbench),
  `survey.py` and `look.py` (your clips, aggregate only).
- `RUN.md` (the bar, written before the run), `RESULTS.md`, `results/` (the CSVs and
  manifests).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** testsrc2's timings rank the two paths the way camera footage would. **Would
  break if:** real clips spend most of their time in decoding, where A and B are equal; B
  still saves the process start and the memory. **DESIGN bet:** D-142.
- **Assumed:** a pipe to a helper is cheap next to the decode. **Would break if:** fit-size
  frames (14 MB) cost more to copy than to decode; shared memory is the fallback.
- **Assumed:** FFmpeg as a dependency of the `video` feature only is acceptable for the AUR
  package (D-128 presets).

## How to verify
`sh spikes/video_preview/gen.sh`, `cargo build --release --manifest-path
spikes/video_preview/Cargo.toml`, `python -I spikes/video_preview/bench.py`; yours: H-55.
