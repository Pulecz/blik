# 0185 - the grid's video cores decode on two threads

- **Date:** 2026-10-25
- **Commits:** (this) perf(video): the grid's libmpv cores decode on 2 threads
- **Tier:** 2
- **Decisions:** D-204 (DESIGN 21)
- **Done when:** `blik --verbose --grid` on the S22 clips' folder, headless, VmHWM and the video
  thumb ms before and after `vd-lavc-threads=2` (+ thumbfast's options if they hold the frame's
  look); the change if the peak drops with no slower frames; `PARTS=grid,rotated just video-test`
  passes (T-138, written 2026-10-25 from S23)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
A video's cell in the grid shows one frame, made by a small libmpv player that runs without a
window (D-186). The grid runs up to six of them at once, one per grid worker. Each was started
with libmpv's defaults, and libmpv's default is one decoder thread per CPU core: 32 threads on
this machine. Every thread holds frames of its own, so a 4K HEVC clip asked for a lot of memory
just to give one small picture. Spike S23 (journal 0182) saw it while measuring the keyframe
slideshow: 603-864 MB for one player.

T-138 measured the grid itself. On the 8 S22 test clips, from 1080p to 4K, HDR10 and HLG among
them, blik's whole process peaked at 2.5 GB. With two decoder threads per player it peaks at
about 1 GB, and every frame arrives sooner, not later. With 32 threads, the threads cost more
to start and to coordinate than they save on a single frame.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **VmHWM.** The "high water mark" line in `/proc/PID/status` is the most physical memory
  (RSS) the process ever held. It is read after the grid finished, so it covers every player's
  peak.
- **Options as strings.** libmpv takes its settings as name / value strings before it starts
  (`mpv_set_option_string`), the same names as mpv's command line. The grid player's list
  gained one pair, `vd-lavc-threads` = `2`.

## Key files walked
- `crates/blik/src/video.rs` - `ThumbCore::new`, the grid player's option list.

## Measured (2026-10-25, desktop, bench_kit's private headless sway, 3 runs each)
The grid on the 8 S22 clips (`blik --verbose --grid`). The builds differ only in the options.
| build | VmHWM | frame ms median | frame ms max |
|---|---|---|---|
| before (libmpv's default threads) | 2519-2523 MB | 106-116 | 244-250 |
| `vd-lavc-threads=2` (shipped) | 1037-1043 MB | 78-79 | 149-154 |
| + thumbfast's options | 1011-1013 MB | 73-77 | 137-140 |

Every run: all 8 frames, none failed, mean levels 127-128 (not black). The grid's pixels against
the first run: identical for every build (mean absolute difference 0.00).

thumbfast's options are no loop filter, fast decode, no read-ahead, a 128 KiB demuxer and
fast-bilinear scaling. They save another 3 % of memory and 5 % of time. They stay out:
skipping the loop filter can show as blocks on real low-bitrate H.264, the kind phones make
(UNVERIFIED here). The
S22 clips are a synthetic test pattern encoded at a high quality, so the identical pixels here
do not prove the look holds on real clips.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** two threads are enough for one keyframe of any clip in the set. **Would break
  if:** a codec decodes a single frame much slower on two threads (an 8K AV1 keyframe); the
  frame times above say no for 4K HEVC / AV1. **DESIGN bet:** D-204.
- **Assumed:** the grid's peak is the players', not the thumbnails'. **Would break if:** a
  folder of large photos dominates; the 8-clip folder holds only videos.

## How to verify
- `PARTS=grid,rotated just video-test`: the grid makes a frame of every S22 clip, none black,
  at most 150 ms median, and turned phone clips draw turned.
- The measurement: a scratch driver (not kept) started `blik --verbose --grid` on the clips in
  bench_kit's rig and read `/proc/PID/status` after the last `blik: video thumb` line.
