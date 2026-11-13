# 0326 - the "waits after a seek" were the close's (T-268)

- **Date:** 2026-11-13
- **Commits:** (this) the `vpass` lines after each seek, B-77's raw files (B-77)
- **Tier:** 2
- **Decisions:** none new
- **Done when:** where the window thread is during each wait, named with evidence (the `vpass`
  lines widened to the passes after a seek, libmpv's log); then 0 waits after a seek in B-76's
  command, or the cause written as a limit with its numbers.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
B-76 (journal 0319) found 6 of its 24 blik runs logging one `mpv_render_context_render() not
being called or stuck` line 0.25-0.64 s after the bench's seek, only on AV1 and HEVC 10-bit
clips, with no blik call on the window thread waiting over 5 ms. It looked like a seek that
sometimes left mpv's vo without a render for 200 ms.

To place it, blik's `--verbose` pass lines (`vpass`, which T-264 printed only for the first 40
passes after a load) now start over at each seek (`blik: vpass seek N unix_ms=...`), and the bench
ran blik alone on the 12 AV1 and HEVC 10-bit clips with libmpv's log, on this build and on the
installed 0.6.95.

The log said where the wait was before the pass lines had to: the bench quits the player right
after its last seek ends (35-450 ms after the seek command, longer on AV1, whose seeks are
slower), and on 0.6.95 every one of the six stuck lines comes 1-2 ms before the core's own `quit`
command. 0.6.95's close frees the render context first and sends the core `quit` after the free
returns, so a stuck line 1 ms before that `quit` is the free's 200 ms wait: T-267, the close
waiting for a render only the closing thread could do (journal 0325). The seek only decided when
the quit came, and a heavier codec's seek made it more likely that a frame was queued at that
moment; that is why only AV1 and HEVC 10-bit showed it.

- 0.6.95 (installed): 6 of 12 runs with one stuck line, 249-644 ms after the last seek, each 1-2 ms
  before the core's `quit`.
- This build (T-267's fix, 20eecff): 0 of 12.
- B-76's whole command on this build (24 clips, blik and mpv, B-77): 0 of 24 blik runs with a
  stuck line (B-76: 6 of 24), mpv 0 of 24; first frame 114 / 137 ms, seeks 144 / 141 and 149 / 145.

## Concepts explained
- **Read the timeline from both ends.** The first reading measured each wait from the seek
  before it, and the seek looked guilty. Measured from the event after it (the quit), every wait
  lined up within 2 ms, which a seek-side cause could not explain.

## Key files walked
- `crates/blik/src/video.rs` - `frame`: the `vpass` lines start over at each seek
  (`passes_seek`).
- `bench/results/2026-11-13-desktop-videos-t268-*` - B-77's raw files.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the stuck line 1-2 ms before the core's `quit` is the free's wait (0.6.95's close
  sends `quit` right after the free). **Would break if:** another wait ends by chance just before
  the quit; six of six at 1-2 ms make chance unlikely, and the fixed build has none.
- **Known:** AV1 seeks on desktop's GPU take about 200 ms by the bench (HEVC 10-bit about 25 ms);
  that is the decoder's time to the target frame, not a vo wait (no stuck line); B-77 sets it
  beside mpv's.

## How to verify
- `BLIK=target/release/blik python -I bench/video-bench.py --rig headless --players blik --pairs 1
  --conditions fullscreen --no-grid --mpv-log --clips '*-av1.mkv'` (and `'*-hevc10.mkv'`), then
  count `not being called or stuck` in each `bench/scratch/video-bench/blik-*/mpv.log`: none.
- B-76's command (BENCHMARKS B-77).
