# RESEARCH - libmpv inside blik's window (spike S22, T-104, D-164)

Status: LIVING inventory (D-028); findings only, verdicts in DESIGN (D-164) and S22's
RESULTS. Last verified: 2026-11-02 (mpv master's render.h via ffmpeg_'s handoff, section 2;
2026-10-16: S22 measured the bridges on the RX 9070 XT, journal 0167; before: the installed
mpv 0.41 headers and package, mpv v0.41.0's source in ../mpv_tweaking/sources/mpv, the cargo
registry; the rest marked UNVERIFIED). Changelog:
- 2026-11-02: ffmpeg_'s handoff (2026-11-01): mpv master `add72571ea` adds a Direct3D 11
  render type and still has no Vulkan or libplacebo one, so section 2's "two render types,
  `vo=gpu`'s renderer" holds past 0.41 on Linux. Its offer to place the rare artifacts
  (renderer, decode or blik) is H-87. blik: no line flips.
- 2026-10-16: blik plays videos through libmpv on glow (T-116, journal 0171): found that
  eframe owns a texture once registered (no call frees it; blik resizes its storage in place),
  and that libmpv's `apply-profile` after start does not load a profile's scripts
  (`load-script` does, S22's second run). blik: HAVE libmpv playback in the window.
- 2026-10-16: S22 answered section 6's first three questions (below); found that libmpv
  needs `MPV_RENDER_PARAM_WL_DISPLAY` for VA-API and blocks in its render call by default.
- 2026-10-13: the owner asked about vaapi and `vo=gpu-next`: section 2 now says, from
  mpv's source, why libmpv still draws through OpenGL with vo=gpu's renderer, and that
  hardware decoding has an OpenGL path; section 4 measures HDR against standalone gpu-next;
  a not-taken route (libplacebo directly).
- 2026-10-13: created for D-164 ("libmpv inside blik please"); the render API, the licence,
  three bridges into blik's wgpu window, what S22 measures, clip sources.

## 1. Why
The owner's four pains with a media library organizer's lists (journal 0152):
- mixed lists jump between two windows;
- mpv shows the pictures of mixed lists;
- two keysets and two on-screen displays;
- mpv's start and seek speed. A second mpv window per video was rejected on tiling sway. So
  libmpv draws inside blik's own window: blik keeps the pictures, the list, the keys and the
  grid, and libmpv plays the videos.

## 2. What libmpv offers (mpv 0.41.0, Arch 1:0.41.0-6)
- **Two render types only:** `MPV_RENDER_API_TYPE_OPENGL` and `MPV_RENDER_API_TYPE_SW`
  [/usr/include/mpv/render.h:52-53]. There is no Vulkan type. mpv master (`add72571ea`,
  2026-11-01) adds a Direct3D 11 type and still no Vulkan or libplacebo one
  [mpv master include/mpv/render.h:481-485, read by ffmpeg_, its handoff 2026-11-01;
  UNVERIFIED here]: an embedder keeps `vo=gpu`'s renderer on master too.
- **Another player changes the renderer, not the decoder.** GStreamer (gst-libav) and libVLC
  decode through FFmpeg's libavcodec too, with dav1d for AV1
  [../ffmpeg_/research/07-playback-engines.md]. rav1d crashes mpv on streams where dav1d
  only warns [../ffmpeg_/spikes/S3-rav1d/RESULTS.md]: not a swap.
- **Standalone mpv is a different path.** The owner's mpv plays with `vo=gpu-next`
  (libplacebo), the first and so the default video output [mpv v0.41.0
  video/out/vo.c:70-74]. It can run on Vulkan (`mpv --gpu-api=help`: `vulkan waylandvk`),
  and decodes with `hwdec=vaapi` (../mpv_tweaking/config/mpv.conf). None of that is what
  an embedding program gets.
- **What an embedding program gets** is the `libmpv` video output:
  - it has two render backends, gpu and sw [mpv v0.41.0 video/out/vo_libmpv.c:114-118];
  - the gpu backend has a single context, OpenGL [mpv v0.41.0
    video/out/gpu/libmpv_gpu.c:8-13];
  - its renderer is `gl_video_init`, the same one `vo=gpu` uses [mpv v0.41.0
    video/out/gpu/libmpv_gpu.c:88, video/out/vo_gpu.c:309]. It is not libplacebo, so
    gpu-next's renderer is not reachable through libmpv in 0.41;
  - consequence: a video inside blik draws like `vo=gpu`, not like the owner's mpv.
    gpu-next-only options in mpv.conf do not apply, and HDR tone mapping comes from
    vo=gpu's code.
- **Hardware decoding still has a path into libmpv's texture:** VA-API's dmabuf interop
  list starts with OpenGL [mpv v0.41.0 video/out/hwdec/hwdec_vaapi.c:129-136], and
  `gl_video_init_hwdecs` sets up the hardware decoders for libmpv's renderer
  [libmpv_gpu.c:91]. `hwdec=vaapi` can therefore stay zero-copy up to libmpv's OpenGL
  texture (UNVERIFIED in practice; S22 measures it).
- **Later mpv versions:** whether upstream added a Vulkan or libplacebo render type after
  0.41 is UNVERIFIED. S22 checks mpv's master branch first; such a type would make bridge
  1 below unnecessary.
- **The software renderer** is "extremely simple (but slow) ... everything, including color
  conversion, scaling, and OSD rendering, is done on the CPU, single-threaded"; large video
  or display sizes "can make it too slow for realtime" [render.h:128-146]. It needs stride
  and pointer aligned to 64 bytes for its fast paths [render.h:385-406].
- **Threads:** rendering should run on its own thread. The render thread may call only the
  `mpv_render_*` functions and those marked safe; with `MPV_RENDER_PARAM_ADVANCED_CONTROL` a
  wrong wait "will freeze the mpv core thread forever" [render.h:35-107].
- **Frame timing parameters:** `MPV_RENDER_PARAM_NEXT_FRAME_INFO`,
  `MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME` and `MPV_RENDER_PARAM_SKIP_RENDERING`
  [render.h:300-333].
- **Hardware decode interop:** `MPV_RENDER_PARAM_WL_DISPLAY` ("Wayland display, sometimes
  used for hwdec") [render.h:241-247] and the DRM display parameters [render.h:338-344].
- **Licence:** Arch's mpv is "GPL-2.0-or-later AND LGPL-2.1-or-later" (pacman -Qi mpv). That
  fits blik's GPL-3.0-or-later (D-159).

## 3. Three ways into blik's window
blik draws with egui on wgpu (Vulkan), through the vendored eframe (O-7).

1. **OpenGL to Vulkan, zero copy.**
   - libmpv draws into an OpenGL framebuffer in a hidden EGL context on the same GPU.
   - The frame's texture is exported as a dmabuf (EGL's dmabuf export, Mesa) and imported
     into Vulkan (`VK_EXT_external_memory_dma_buf`).
   - Then it is wrapped as a wgpu texture: wgpu 30 has `Device::create_texture_from_hal`
     [wgpu-30.0.1 src/api/device.rs:341], and egui can draw a registered wgpu texture.
   - Risks: synchronisation between the two APIs (fences / semaphores), format and
     modifier agreement, AMD-specific behaviour (UNVERIFIED, the spike's main question).
2. **blik on OpenGL (eframe's glow backend).**
   - The vendored eframe has a `glow` feature [vendor/eframe/Cargo.toml:71]. egui_glow
     0.36.1 takes a native GL texture as an egui texture:
     `Painter::register_native_texture` [egui_glow-0.36.1 src/painter.rs:649].
   - libmpv draws into an FBO whose texture egui then shows: the simplest bridge.
   - Cost: blik's renderer moves from wgpu to OpenGL, for video lists or for good. That
     undoes measured choices (T-048, D-110: the renderer; S10 `--no-gpu` on lavapipe). The
     numbers decide.
3. **Software:** libmpv's sw renderer into memory, uploaded as a texture each frame.
   - The floor: simple.
   - The CPU cost at 1080p / 4K is the question; likely too slow at 4K, by the header's own
     warning.

Not possible: putting mpv's own window inside blik's. Wayland has no foreign window
embedding, and `--wid` is for X11 and Windows (UNVERIFIED for 0.41's exact list).

- **Not taken:** libplacebo and FFmpeg driven directly on blik's own Vulkan device. That is
  gpu-next's renderer without mpv, with VA-API frames imported into Vulkan. But blik would
  then own A/V sync, audio output, seeking and subtitles: the player work D-164 declined
  (journal 0152).

## 4. What S22 measures (per bridge, on the same clips, against mpv itself)
- **Speed:** start to the first frame; seek time (keyframe and exact).
- **Smoothness:** frame pacing at 24, 30 and 60 fps (dropped or late frames over a minute);
  A/V sync drift.
- **Load:** CPU and GPU (bench_kit's procstat and gpuload probes); idle CPU when paused
  (blik's 0 % rule).
- **Hardware decode:** whether `hwdec` stays zero-copy through the bridge.
- **HDR:** HDR10 and HLG through the render API, tone-mapped to the SDR window; whether HDR
  can pass through at all. The reference is standalone mpv on gpu-next with the owner's
  mpv.conf: libmpv uses vo=gpu's renderer (section 2), so a visible difference is expected,
  and S22 says how large it is.
- **Inside blik:** blik's keys, the `--keys=mpv` profile and a media library organizer's keybinds working while a
  video plays.

## 5. Test clips (D-153: CC0 or public domain only)
- **Generated by blik's own scripts:** ffmpeg test sources (`testsrc2`, gradients, moving
  patterns) encoded at 1080p and 4K in H.264, HEVC and AV1, and HDR10 / HLG through x265
  with BT.2020 primaries and the PQ / HLG transfer. They are ours, deterministic and free to
  publish. Synthetic content stresses the decoder differently from footage.
- **Real footage:** NASA's public-domain video, Wikimedia Commons files tagged CC0 (each
  file's terms checked, as T-068 did for pictures).
- **Not usable:** the Blender open movies (Big Buck Bunny, Sintel, Tears of Steel) are CC
  BY, not CC0 (UNVERIFIED per file, but D-153 excludes CC BY anyway).
- mpv_tweaking is asked for its knowledge (handoff 2026-10-13).

## 6. Open questions
- Does the EGL-dmabuf-Vulkan import work on the owner's RX 9070 XT with Mesa (radeonsi +
  RADV), and at what cost per frame? ANSWERED (S22): yes, on an EGL display made on the
  window's own wl_display (Mesa's surfaceless platform refused every VA-API surface with
  EGL_BAD_MATCH); wgpu-hal 30 enables the dmabuf and DRM-modifier extensions itself; render
  plus glFinish 0.6-1.9 ms a frame; shared as `Rgba8Unorm` (egui-wgpu works in gamma space).
- Can hwdec (VA-API) frames reach the GL texture without a copy inside libmpv's GL renderer?
  ANSWERED (S22): yes (`hwdec-current` vaapi, EGL dmabuf interop), once libmpv gets
  `MPV_RENDER_PARAM_WL_DISPLAY`; without it libmpv decoded in software.
- How does libmpv's frame timing work when blik owns the swap (eframe's present, sway's
  presentation feedback)? PARTLY (S22): with `BLOCK_FOR_TARGET_TIME` 0 the render call
  returns at once (it waits ~16 ms by default) and the update callback paces the frames:
  0 drops at 60 fps; libmpv's own interpolation and display-sync were not tried.
- Audio: libmpv opens its own output (PipeWire); one stream per playing video, nothing for
  blik to do (UNVERIFIED).
