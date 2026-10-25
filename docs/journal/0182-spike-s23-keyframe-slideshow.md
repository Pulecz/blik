# 0182 - spike S23: a video's keyframes for a slideshow in its grid cell

- **Date:** 2026-10-25
- **Commits:** this commit (spikes/keyframe_slideshow, the docs)
- **Tier:** 3 (spike S23)
- **Decisions:** D-201 (the verdict; thumbfast's options and 2 decoder threads for a core that
  gathers keyframes), D-186 (the grid's core, the path measured)
- **Done when:** (T-125) spikes/keyframe_slideshow RESULTS with ms per keyframe on the S22 clips
  and a verdict; the bar, written in the plan before the run: one core has 6 keyframes of the
  worst clip at 256 px within 1 s of its start, load included.

> Plain English for an owner who does not read Rust fluently.

## What + why
T-125 asked whether a video's cell in the grid could flip through a few of its frames while it is
selected or under the pointer, like the rotating previews some file managers and media servers
show. A video file stores a full picture only now and then (a keyframe); a keyframe can be shown
after decoding just that one picture, so a slideshow of keyframes is the cheap kind.

blik's grid already draws each video's cell with a libmpv core in software (D-186): a paused,
windowless mpv inside blik that decodes on the CPU and hands back pixels. The spike measured that
same path: load a file at 1/16 of its length, then jump to 3/16, 5/16 ... 15/16, asking mpv for the
keyframe at or before each point, and turn each into a 256 px picture.

It PASSes: on the slowest clip (4K HDR10 HEVC, 30 s) six keyframes are ready in 0.78 s with the
grid core's own settings and 0.43 s with the settings mpv's thumbnail script thumbfast uses;
every 1080p clip takes 0.06-0.2 s. Every clip gave 8 different pictures.

**What the spike found besides (T-138).** libmpv starts one decoder thread per CPU core unless
told otherwise, and each thread keeps its own 4K frames. On this 32-thread box one core peaked at
864 MB on the 4K HDR10 clip; with 2 threads, 314 MB, and it was faster, because one keyframe at a
time gains nothing from many threads. blik's grid core sets no thread count, and the grid runs 6
of them. How much the grid itself reaches is not measured yet (it decodes one keyframe per file,
not eight): T-138.

**S17's libav tool.** It ran beside it as the other candidate and gave numbers that cannot be
right (up to 23.5 s, and more distinct frames than it decodes). The cause was not chased: blik
does not link libav (D-142), so the libmpv core is the path a slideshow would use.

## Concepts explained
- **Keyframe seek:** `seek P absolute-percent+keyframes` jumps to the keyframe at or before P % of
  the file without decoding up to P exactly (`hr-seek=no`); a picture appears after one decode.
- **Decoder threads (`vd-lavc-threads`):** libavcodec can decode several frames at once, one per
  thread; that speeds up playback, but for a single keyframe it only adds frame buffers.
- **thumbfast's options:** skip the deblocking filter (`vd-lavc-skiploopfilter=all`, slightly
  blockier, invisible at 256 px), allow the decoder's shortcuts (`vd-lavc-fast`), read ahead
  almost nothing (`demuxer-readahead-secs=0`, `demuxer-max-bytes=128KiB`), scale with the fastest
  filter (`sws-scaler=fast-bilinear`).

## Key files walked
- `spikes/keyframe_slideshow/src/main.rs` - a minimal libmpv core with the software renderer
  (the pattern of video.rs `ThumbCore`, written fresh), the load and the 7 seeks, timings, a hash
  per frame for "distinct", VmHWM.
- `spikes/keyframe_slideshow/run.sh`, `summary.py` - 5 runs per clip and mode, the medians.
- `crates/blik/src/video.rs` - `ThumbCore::new` (the options measured as `plain`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the S22 clips (a keyframe every 2-4 s) stand for real ones. **Would break if:** a
  clip has keyframes far apart (x265's default, often 5-10 s; S17 saw one in 6 s); then points
  land on the same keyframe and the slideshow repeats pictures (S17's finding), though no slower.
  **DESIGN bet:** D-201.
- **Assumed:** a free 32-thread box stands for the owner's. **Would break if:** a slow laptop
  (z20) takes 3-5x as long; 4K HEVC would then miss 1 s while 1080p keeps it. **DESIGN bet:**
  D-201 (the feature's done-when measures it again).
- **Risk:** each slideshow core is another libmpv core in memory (111-314 MB at its peak with 2
  threads); one at a time, for the selected cell, keeps that bounded.

## How to verify
```
python -I ../bench_kit/tools/busy.py -- cargo build --release --manifest-path spikes/keyframe_slideshow/Cargo.toml
spikes/keyframe_slideshow/target/release/keyframe-slideshow bench/scratch/s22/clips/hevc-2160p60.mkv fast 256 2
python -I ../bench_kit/tools/busy.py -- sh spikes/keyframe_slideshow/run.sh
python -I spikes/keyframe_slideshow/summary.py spikes/keyframe_slideshow/results/2026-10-25.jsonl
```
The first command prints one line: t6_ms about 350, distinct 8, vmhwm_kb about 240000.

## Open questions
- T-139: when the slideshow runs (the selected cell, the hovered one, both, or not now) is the
  owner's ruling, asked in chat 2026-10-25.

## Standard feedback
- Helped: rule 31 (searches first): thumbfast, read from its repository before the code, gave
  the options that cut the peak memory by 2-3x.
