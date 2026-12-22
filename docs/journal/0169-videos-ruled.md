# 0169 - H-74 passed; videos inside blik ruled: glow, mpv's keys, OSC and config

- **Date:** 2026-10-16
- **Commits:** (this) - docs only
- **Tier:** 1 (rulings; the code is T-116 / T-117, journal entries of their own)
- **Decisions:** D-179 (ruled), D-180, D-181, D-182, D-183; amends D-169
- **Done when:** the rulings and T-116's done-when are written down before its code
- **Tag:** -

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner ran H-74 (h74.sh, 2026-10-16): spike S22's two GPU windows on a video of their own,
then their own mpv. Both played "all perfect" on VA-API and looked and played like mpv:
- dmabuf (blik keeps wgpu): 1960 frames drawn, first 110.5 ms, a frame drawn in 0.758 ms on
  average (19.3 ms at most), 66 keys used;
- glow (blik on OpenGL): 1774 frames, first 72.4 ms, 0.117 ms on average (11.5 ms at most),
  83 keys used: "didn't see difference, numbers are obviously better, so even more perfect".
- "worth it: yes, but lots of keybindings need to be done and the OSD and move by frame
  functionalities of mpv will be needed too".

Afterwards in chat: the arrows, volume and keys must work like mpv, the mouse too (right click
pauses), "mpv parity"; a customisable OSD later, as in mpv_tweaking; "seems opengl was best";
A/V sync the owner checks on more videos, and it is a bench_kit target. And on the project:
blik is a MEDIA viewer, "user can browse folder with mixed pictures and videos and with blik it
will just work" (their XnViewMP crashed on 9 of 10 folders holding a video); a critique called
blik "minimal but huge"; the owner's answer is the build features and the PKGBUILD, so a
minimal build stays possible. Then: "With this working blik can be main player for [the media
library organizer]".

The rulings, from two rounds of questions the same day:
- **Renderer (D-179):** glow, the default for everyone once a headless check shows pictures are
  not slower on it; wgpu stays as `renderer = "vulkan"` and for `--no-gpu` (T-117).
- **Input, OSD, config (D-180):** libmpv's own input system, not a copy of mpv's keys in blik.
  On a video mpv's keys and mouse act at once; blik keeps its file actions. m mutes, Ctrl+M
  marks (the opposite is a config edit). A video plays with sound when riffling lands on it.
  Right at the end of a video goes to the next file. mpv's own OSC and OSD, configured from
  blik's own mpv folder; the media library organizer passes another folder and profile for its
  seek-bar previews.
- **The pitch (D-181):** a fast culling viewer for pictures and videos.
- **libmpv and ffmpeg (D-182):** the system mpv package, behind a cargo feature `video`; clip
  cutting later through the ffmpeg program.
- **Benchmarks (D-183):** after the glow release, by handoff to bench_kit, with four new kinds
  of check.

## Concepts explained
- **libmpv's embedding profile.** libmpv starts with mpv's config, OSC, default key bindings and
  window keyboard input switched off (`mpv --show-profile=libmpv`: config=no, osc=no,
  input-default-bindings=no, input-vo-keyboard=no). Each can be switched back on. With the
  bindings on, blik hands each key to mpv by name (`keypress Right`) and mpv looks it up in its
  input.conf as the mpv program would; with the OSC on, mpv draws its bar into the picture blik
  shows. So mpv parity comes from mpv itself, not from blik copying it.
- **keep-open.** mpv normally ends a file at its last frame and moves on; with keep-open it
  stays there, so blik decides what happens next (Right goes to the next file).

## Key files walked
None yet; DESIGN 21 names the parts T-116 will add.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** pictures on glow are as fast as on wgpu. **Would break if:** T-117's check shows
  a slower start, open or next, or more VRAM. Then glow is used only with the video feature.
  **DESIGN bet:** D-179.
- **Assumed:** uosc and thumbfast run inside libmpv as in the mpv program. **Would break if:**
  they need a VO window of their own (thumbfast spawns a helper mpv; uosc draws OSD overlays).
  Checked in S22's window before T-116 (plan step 2). **DESIGN bet:** D-180.
- **Assumed:** the switch between picture keys and video keys is learnable. **Would break if:**
  the owner's H-75 finds riffling into a video confusing. Mitigations: the one-line hint, Right
  at the end moves on, `[keys.video]`. **DESIGN bet:** D-180.
- **Assumed:** A/V sync inside blik equals mpv's (the same core, blik only draws). **Would
  break if:** blik's frame pacing on glow delays the picture; S22 could not measure it (the
  probe read 0.0), the owner checks by eye and bench_kit measures it (D-183).

## How to verify
`just docs-check`; the rulings read back in DESIGN's ledger (D-179 .. D-183) and DESIGN 21.
