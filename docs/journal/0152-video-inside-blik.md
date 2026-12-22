# 0152 - Decide session: six more plugins, and videos inside blik through libmpv (spike S22)

- **Date:** 2026-10-13
- **Commits:** this commit
- **Tier:** decide session (no code)
- **Decisions:** D-163 (plugins I-N), D-164 (the MPV item: libmpv inside blik, spike S22),
  D-165 (`[advanced] jpeg_scaled_first_paint`); D-142 superseded only if S22 PASSes
- **Done when:** the rulings are rows, the tasks exist (T-098..T-104), the research has begun
  (RESEARCH_libmpv.md)

> Plain English for an owner who does not read Rust fluently.

## What + why
You accepted six more plugin ideas (D-163) and raised video again:
> "MM plugin will be a spike for playing videos in blik, clone mpv, research, maybe fork blik to
> fully support video to be as universal player for [the media library organizer]. Current blik limitations for video
> are pain points, mpv works well for videos but miserably for images, that's why blik was
> born. Fight me on this idea."

The session argued against cloning mpv or forking blik into a universal player:
- **Scale:** mpv is about 25 years of player work (MPlayer 2000, mpv 2012, on FFmpeg and
  libplacebo). Picture decoding is the easy part. The hard parts are A/V sync, audio output,
  hardware decoding, HDR, subtitles, exact seeking and frame timing on Wayland.
- **blik's edge** comes from doing one thing; a universal player gives that up.
- **D-142 was a day old:** "It's up to [the media library organizer] to decide if blik
  encounters video ... Blik's job is done".

It proposed three cheaper paths:
- (a) libmpv drawn inside blik's window;
- (b) a hand-off of each video to an mpv window;
- (c) poster frames in blik, with Enter opening mpv.

You named all four pains:
- mixed lists jump between two windows;
- mpv shows the pictures of mixed lists;
- two keysets and two on-screen displays;
- mpv's slow start and seek.

Then you rejected (b):
> "On sway every opened window shifts the other so all are seen, having a playlist of images +
> videos and having mpv open while blik stays blank would be bad user experience. therefore
> libmpv inside blik please."

So D-164:
- blik will play a list's videos itself, through libmpv inside its own window, as native code;
- spike S22 first, after T-083: CC0 clips, H.264 / HEVC / AV1 at 1080p and 4K, HDR included;
- a fork or a clone of mpv is not on the table now.

You also asked for a switch for T-081's scaled first paint (D-165).

## The hard part S22 must answer
libmpv 0.41 draws a frame in only two ways: into an OpenGL framebuffer, or in software into
memory (`/usr/include/mpv/render.h`, lines 52-53). blik draws through wgpu, on Vulkan. S22
compares three bridges (RESEARCH_libmpv.md):
1. **OpenGL to Vulkan, zero copy:** libmpv draws in a hidden OpenGL (EGL) context; the frame
   moves to Vulkan as a dmabuf and wgpu shows it.
2. **blik on OpenGL:** eframe's glow backend, where libmpv's texture is used directly.
3. **Software:** the floor, in CPU cost.
Wayland gives no way to put another program's window inside blik's, so libmpv must draw
into blik's own surface.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** one of the three bridges holds 4K at 60 fps with steady frame pacing. **Would
  break if:** none does; then D-142 stays, and the fallback is (c).
- **Assumed:** libmpv's GPL-2.0-or-later licence fits blik's GPL-3.0-or-later (D-159). **Would
  break if:** a needed piece came under other terms (checked in S22).
- **Assumed:** the four pains are real and lasting. **Would break if:** the media library
  organizer's lists turn out rarely mixed; the spike measures the player, not that.

## GUI KB feedback
- A house-style point from the owner (2026-10-13): never hand part of one task to a second
  window on a tiling compositor. Each new window reshapes the others, and the first app sits
  blank beside it. Embed the content, or keep it in one window. blik's case: video in a mixed
  picture list (D-164).
