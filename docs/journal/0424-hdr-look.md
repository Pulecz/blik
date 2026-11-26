# 0424 - blik's HDR look against mpv, measured and tuned (T-401, B-91)

- **Date:** 2026-11-26
- **Commits:** the `bench: blik's HDR look against mpv ...` commit
- **Tier:** 2 (a measurement and its script; no app code)
- **Decisions:** D-179, D-306 (libmpv draws with mpv's older gl_video renderer, not gpu-next)
- **Done when:** a B-n row records blik's HDR frame against mpv `--vo=gpu-next` and `--vo=gpu`
  (mean level, per-channel difference) and each gl_video setting tried; a setting that closes
  3/4 of the mean gap goes to the owner as a row

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner asked: "So blik can play HDR content same as mpv or is there some issue?"

blik plays videos through libmpv. libmpv draws with mpv's older renderer, the one behind
`mpv --vo=gpu`, not the newer gpu-next that plain mpv uses by default (D-179, D-306). S22
measured HDR once, on a synthetic clip, in October. This entry measures it again on today's
blik and mpv 0.42, on two real HDR videos as well, and tries the settings the old renderer has.

## The answer
- **SDR videos (almost everything): identical.** blik, `mpv --vo=gpu` and mpv's default gpu-next
  give the same picture (per-pixel median 0, p95 1 level of 255).
- **HDR videos: blik looks exactly like `mpv --vo=gpu`** (median 1-3), because it is the same
  renderer. It does **not** look like plain mpv:
  - The two real HLG clips (CC0, a train at a station and a boat) come out **brighter**: by 25
    and 8.6 levels on average, per-pixel median 19 / 24, p95 59 / 36.
  - The synthetic PQ clip (test bars at the top of the PQ range) comes out **darker** by 53
    levels.
- **One setting comes close: `tone-mapping=hable`.**
  - It closes 77 %, 79 % and 96 % of the average gap on the three HDR clips.
  - On the real clips the per-pixel median drops to 11 / 12, p95 to 15 / 20.
  - SDR stays exactly as it was (checked twice).
  - The synthetic clip's saturated blue stays 56 levels off: gpu-next maps colours outside the
    screen's range perceptually, and the old renderer has no such mode.
- **Settings that did not help:**
  - curves: mobius, reinhard, clip, and bt.2390 with knee 0.5 or 2;
  - target-peak 400;
  - gamut mapping modes clip and desaturate (no change on the HLG clips);
  - peak detection off, and target-peak 100, made it worse.
- **What would match exactly:** the libplacebo path of DESIGN 32 (spikes S32 / S32b), which
  draws with gpu-next's own library. It is built after the public release (D-306).

## How it was measured, and three mistakes in the script along the way
`bench/hdr-look.py` puts each player fullscreen on bench_kit's headless rig, pauses it on one
frame near 10 s, grabs the video's middle with grim and compares the bytes. Each blik setting
goes through its own mpv profile and is read back over the socket.

The first runs did not repeat. Each cause was in the script, and each was fixed:
1. **The frame before the seek.** A 4K HEVC seek takes about 0.4 s to decode, and the screen
   stayed still long enough to pass the "two equal grabs" test. Fix: wait for the seek's end
   (mpv's `playback-restart`, or blik's `seeking` true then false).
2. **A frame boundary.** A seek to exactly 10.0 s sits on the line between two frames of a
   30 fps clip, so rounding picked either. Fix: seek to the middle of a frame, at each clip's own
   rate.
3. **The window before fullscreen.** The wait took any window wider than 1000 px, so some grabs
   came from the tiled 3440x1416 window and others from the 3440x1440 fullscreen one. Grabs of
   two sizes were then compared byte by byte, rows misaligned. Before the cause was found this
   looked like a blik defect: "blik shows another frame after a paused seek, 5 of 6 starts".
   One look at the two grabs showed the reference was the garbled one. Fix: wait for the output's
   rect, and refuse to compare grabs of different sizes.

Runs 10 and 11 then agreed within 0.3 of a level.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the owner's mpv uses gpu-next's defaults. **Would break if:** the owner's mpv.conf
  sets its own tone mapping; then "the same as mpv" means that setting instead.
- **Assumed:** two real HLG clips and one synthetic PQ clip stand for HDR in general. No real PQ
  (HDR10) clip with a CC0 licence was found (SOURCES-videos.toml's searches). **Would break if:**
  real PQ footage behaves differently; hable's gain is measured on HLG.
- **Assumed:** a paused frame shows the look of playback. The old renderer's peak detection
  follows the frames before; during playback its numbers may differ from a paused frame's.

## Rows
- T-401 done.
- The owner's ruling, asked at this plan's end: make `tone-mapping=hable` blik's default for
  videos (T-404 opened, waiting on the ruling).
