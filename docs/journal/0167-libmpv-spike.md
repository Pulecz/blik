# 0167 - S22: libmpv inside blik's window, three bridges

- **Date:** 2026-10-16
- **Commits:** this commit
- **Tier:** 3 (spike S22)
- **Decisions:** D-179 (the verdict; the bridge is the owner's), D-164, D-142 superseded
- **Done when:** spikes/libmpv_embed RUN.md + RESULTS.md with a Verdict per bridge, and a
  proposal for the owner (T-104)

> Plain English for an owner who does not read Rust fluently.

## What + why
You asked for videos to play inside blik instead of in a second mpv window (D-164). mpv's
library, libmpv, can only draw through OpenGL or on the CPU; blik draws with wgpu on Vulkan.
The spike built a small window three ways and measured each against mpv itself on 8
generated clips (1080p and 4K, 30 and 60 fps, H.264, HEVC, AV1, HDR10 and HLG), 3 runs each,
in bench_kit's private headless desktop:
- **sw:** libmpv draws on the CPU, blik shows the result as a picture. 0 dropped frames, but
  1.1 to 2.5 CPU cores for one video (mpv: 2 % of one), and no HDR tone mapping. FAIL.
- **glow:** blik's window runs on OpenGL; libmpv draws straight into a texture blik shows.
  Hardware decoding, 0 drops, CPU at most 1.38x mpv's, seeks faster than mpv's, HDR the same
  as mpv's `vo=gpu`. PASS.
- **dmabuf:** blik keeps wgpu; libmpv draws in its own OpenGL context, and each frame is
  handed to wgpu as a shared GPU buffer. Hardware decoding, 0 drops, HDR the same, but about
  one point of a core more than mpv (1.56-1.82x on 4 of 8 clips) and one seek 1.42x. FAIL by
  small margins; the likely cost is the simple "wait until OpenGL is done" step.

## What the build found
- libmpv needs the window's Wayland connection to decode on the GPU; without it, it quietly
  decoded on the CPU (110 % of a core on 4K).
- libmpv's draw call waits for the frame's due time by default (16 ms); that would freeze
  blik's window thread. Switched off.
- For the shared buffer, an OpenGL context "without a screen" (Mesa's surfaceless platform)
  could not take the decoder's frames; one made on blik's own Wayland connection could.
- Two colour and orientation traps: the shared texture first came out one gamma too dark
  (egui works in gamma space), and both OpenGL bridges first showed the picture upside down,
  which test colour bars hide; a diagonal line showed it. Both fixed before the captures
  were compared.

## What it does not settle
- **The look:** libmpv draws like mpv's older `vo=gpu`, not your `vo=gpu-next`. SDR video is
  the same; HDR comes out much darker (mean level 55 against 94 on these clips).
- **A/V sync:** the probe read 0.0 ms for every player, mpv included, so it measured nothing
  in this rig. The app task measures it on a real sound device.
- Your screen, the Toshiba, subtitles, keys while a video plays.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the headless rig's numbers carry over to DP-1. **Would break if:** the real
  compositor's presentation changes libmpv's pacing; the app task's owner test checks it.
- **Assumed:** a GPU fence instead of `glFinish` brings dmabuf within the CPU bar. **Would
  break if:** the extra point of a core comes from elsewhere (UNVERIFIED).
- **Assumed:** 12 s of play shows the drops. **Would break if:** drops come in bursts over
  minutes.

## How to verify
`sh spikes/libmpv_embed/make-clips.sh`, `cargo build --release --offline` in the spike, then
`python -I ../bench_kit/tools/busy.py -- python -I spikes/libmpv_embed/run.py --runs 3 --shots`;
the RUN lines give RESULTS.md's numbers.

## Keys for your try (2026-10-16, H-74)
You chose to try the spike on your own videos before T-116 ("basic keys for pause, seek and q
will do, how about audio m for mute and 9 and 0 for volume"). The test window now takes mpv's
default keys: Space, Left / Right (5 s), Down / Up (60 s), m, 9 / 0, q. `run.py --keys` replays
each one headless on both GPU bridges and reads back what it changed: 22 checks pass. On the
way: a 60 s seek clamps at the clip's last keyframe, and a seek before the start lands on 0, so
the checks allow a keyframe's distance (2 s here). The measured S22 numbers are unchanged.
