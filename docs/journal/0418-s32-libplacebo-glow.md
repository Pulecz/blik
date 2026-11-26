# 0418 - S32: libplacebo on eframe's glow context, vaapi frames by dmabuf (FAIL on colour)

- **Date:** 2026-11-26
- **Commits:** the `spike: S32 FAIL ...` commit (spikes/libplacebo_glow/)
- **Tier:** 3 (spike S32)
- **Decisions:** D-378 (the spike now); DESIGN 32 (pieces 2 and 3); D-292, D-318
- **Done when:** T-262's: no frame takes a CPU copy, a 4K60 SDR clip plays with 0 drops at no more than
  1.25x a libmpv tile's CPU, SDR within 2 levels of mpv gpu-next's per channel, two vaapi HDR clips of one
  source the same (the HDR tone map written down against mpv's)

> Plain English for an owner who does not read Rust fluently.

## What + why
DESIGN 32 is blik's own video path for the clip compare, after the public release:
- libav decodes on the GPU (vaapi);
- libplacebo, the library inside mpv's gpu-next, draws the frames;
- the drawing happens inside blik's own window, on eframe's OpenGL context, the one blik already draws
  with.

The owner moved its two spikes forward (D-378). S32 asks whether the frames reach the screen without a
copy through main memory, whether 4K60 plays smoothly and cheaply, and whether the colours match
standalone mpv.

The answer is three yes and one no:
- **No copy:** every frame stayed a GPU surface, handed to libplacebo as a dmabuf.
- **Smooth and cheap:** a 4K60 clip played 20 s with no dropped frame, at 0.72x the CPU of blik's
  libmpv tile. That tile dropped 21 frames of the same clip on the same rig.
- **HDR between decoders:** two decoders of one HDR clip came within 1 level of each other. S29b's two
  libmpv cores were up to 47 apart, which is why D-292 sends HDR clips to software today.
- **SDR colour:** the frame is within 3 levels of mpv's, not the 2 the bar asked for. The spike's green
  sits half a level low on average in dark greens.

mpv's own software decode gives the identical image, so the decode and the GPU hand-off are exact. The
difference is a drawing setting that mpv sets and the spike does not. Five candidates were tried and
ruled out, and mpv would not print its shader for a side-by-side read. HDR shows the same thing
plainly: with libplacebo's default settings against mpv's, the picture differs by 30-58 levels on
average. So the build would copy mpv's drawing settings. A follow-up spike S32b (T-398) would check
that first; it is the owner's call.

## Concepts explained
- **dmabuf:** a Linux handle to a buffer in GPU memory that another API can open. The vaapi decoder's
  frame is exported as one and imported as an OpenGL texture, so no pixel passes through the CPU.
  libplacebo does it in `pl_map_avframe_ex`. The spike gives that call no upload textures, so a frame
  that needed a CPU upload would fail loudly instead of slipping through.
- **A C shim:** libplacebo's libav helpers are inline C in a header. The spike compiles a small C file
  (src/shim.c) that holds the decode, the map and the render, and Rust calls its functions.
- **libplacebo on eframe's context:** libplacebo is told which EGL display and context to use, taken
  while eframe's context is current. It draws into a texture that egui shows like any picture. libplacebo
  leaves some OpenGL state bound, so the spike resets it after each frame.

## Key files walked
- `spikes/libplacebo_glow/src/shim.c` - `s32_clip_open` (vaapi or nothing), `s32_render` (the map, the
  render, the dmabuf count; mode 1 copies mpv's screenshot settings).
- `spikes/libplacebo_glow/src/main.rs` - the eframe app: `play` on the clip's own clock (a frame never
  drawn is a drop), `shot`, `pair`.
- `spikes/libplacebo_glow/run.py` - the arms on bench_kit's headless rig, mpv's reference screenshots, the
  pixel comparisons, the CPU from /proc, blik's tile through its socket.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** mpv's unscaled `screenshot-to-file video` is what "mpv gpu-next's pixels" means (target
  sRGB, as vo_gpu_next.c renders it). **Would break if:** the owner means the window's own output, which
  depends on the display's settings. **DESIGN bet:** DESIGN 32's colour paragraph.
- **Assumed:** one run per arm on this PC stands for testpc. **Would break if:** another GPU maps dmabufs
  differently (Intel, NVIDIA); the clip compare would need the check there too. **DESIGN bet:** D-378.
- **Assumed:** CPU from /proc for the spike against the tile's two processes is a like-for-like
  comparison: same clip, sound off, same window size. **Would break if:** the tile spent its CPU on
  something the build path also needs (subtitles, OSD). **DESIGN bet:** DESIGN 32 piece 3.

## How to verify
- `cd spikes/libplacebo_glow && cargo build --release --offline`, then from the repo root
  `python -I spikes/libplacebo_glow/run.py --blik /usr/bin/blik` (needs bench/scratch/s22/clips from
  spikes/libmpv_embed/make-clips.sh). Each arm prints its numbers; RESULTS.md lists them.
- The SDR placing runs: `S32_NO_BUILTIN=1`, `S32_SRC_BLACK=0.2`, `S32_CHROMA_LEFT=1` on the spike and
  `S32_MPV_EXTRA="--hwdec=no"` on mpv, each with the `sdr` arm.
