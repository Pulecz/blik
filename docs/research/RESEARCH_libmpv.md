# RESEARCH - libmpv inside blik's window (spike S22, T-104, D-164)

Status: LIVING inventory (D-028); findings only, verdicts in DESIGN (D-164) and S22's
RESULTS. Last verified: 2026-11-27 (T-409: mpv 0.42.0's screenshot through libmpv measured, section 2;
2026-11-26: B-91, the installed mpv 0.42.0 and blik 0.6.130 measured on HDR, section 2;
2026-11-13: mpv v0.41.0 and master fe753a7 read from their clones,
sections 7-9; 2026-11-02: mpv master's render.h via ffmpeg_'s handoff, section 2;
2026-10-16: S22 measured the bridges on the RX 9070 XT, journal 0167; before: the installed
mpv 0.41 headers and package, mpv v0.41.0's source in ../mpv_tweaking/sources/mpv, the cargo
registry; the rest marked UNVERIFIED). Changelog:
- 2026-12-23: T-529: section 7's black tile was egui's blending, left on while libmpv drew, not the
  driver. blik: no line flips.
- 2026-11-27: T-409: a screenshot inside blik takes mpv's software path (no HDR tone mapping); HDR
  screenshots come out overblown (section 2). blik: no line flips.
- 2026-11-26: D-384 (T-404): blik's cores start with `tone-mapping=hable` before the config, so an
  mpv.conf's own line wins; B-92: the default now equals hable's numbers (section 2). blik: no line flips.
- 2026-11-26: B-91 (T-401): blik's HDR frame is `vo=gpu`'s (median 1-3 levels) and differs from
  gpu-next's; `tone-mapping=hable` comes closest (section 2). blik: no line flips.
- 2026-11-13: T-266 (D-312): write_video's order (`vo_is_ready_for_frame`, `video_pts`,
  `vo_queue_frame`, player/video.c:1223-1275): a redraw can render under the next `time-pos`.
- 2026-11-13: T-266 (D-311): the next-frame flags in use for the frame ring; `time-pos` set from
  the queued frame (player/video.c:1264) is why it keys by the barrier and a count.
- 2026-11-13: T-264 (D-310): why a socket's synchronous get at a start waits for the vo (the
  dispatch lock, section 7), and the free's wait (T-267). blik: no line flips.
- 2026-11-13: T-257 (D-306): mpv's source per issue blik hit (section 7), how mpv steps back
  (section 8), what an own path replaces (section 9); master still has no Vulkan or libplacebo
  render type (section 2's UNVERIFIED for master answered). How six other embedders draw (section 10).
  libplacebo 7.360's OpenGL backend and vaapi map, read from its headers (section 9, for DESIGN 32).
  T-258 measured: the black needs the vaapi interop on radeonsi (section 7).
  blik: no line flips.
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
The owner's four pains with the media library organizer's lists (journal 0152):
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
  read here from master fe753a7, 2026-11-13, section 7]: an embedder keeps `vo=gpu`'s renderer
  on master too.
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
  - measured (B-91, 2026-11-26, mpv 0.42.0): blik's HDR frame equals `vo=gpu`'s (per-pixel median 1-3
    levels) and SDR equals gpu-next's (median 0). Against gpu-next, real HLG footage is brighter
    (mean +25 and +8.6 levels, median 19 / 24, p95 59 / 36), a synthetic PQ clip darker (-53).
    Of gl_video's settings, `tone-mapping=hable` alone closes 77-95 % of the mean gap (HLG median
    11 / 12, p95 15 / 20) and leaves SDR as it is; the synthetic clip's saturated blue stays 56
    levels off (gl_video has no perceptual gamut mapping). Since D-384 (T-404) blik's cores start
    with `tone-mapping=hable`, set before the config so a user's mpv.conf line wins (B-92: HLG median
    11 / 12 against gpu-next, SDR unchanged).
  - screenshots (T-409, measured 2026-11-27, mpv 0.42.0): mpv renders a screenshot through the video
    output "only vo_gpu or vo_gpu_next" (man page, `--screenshot-sw`); under libmpv's render API it
    takes the software converter, which "may lack some capabilities, such as HDR rendering". The same
    `screenshot-to-file ... video` on the HLG clip's frame at 10 s: blik 0.6.133 mean RGB 194 / 186 /
    177 with 37.5 % white pixels, equal to `mpv --vo=gpu --screenshot-sw=yes`; `--vo=gpu` rendered by
    the output 153 / 141 / 129, 0.4 % white. blik's window is tone-mapped; its screenshot is not.
- **Hardware decoding still has a path into libmpv's texture:** VA-API's dmabuf interop
  list starts with OpenGL [mpv v0.41.0 video/out/hwdec/hwdec_vaapi.c:129-136], and
  `gl_video_init_hwdecs` sets up the hardware decoders for libmpv's renderer
  [libmpv_gpu.c:91]. `hwdec=vaapi` can therefore stay zero-copy up to libmpv's OpenGL
  texture (UNVERIFIED in practice; S22 measures it).
- **Later mpv versions:** no Vulkan or libplacebo render type up to master fe753a7
  (2026-11-12); PR #16818 (gpu-next, OpenGL only) is a draft, RFC #18607 open (section 7).
- **The software renderer** is "extremely simple (but slow) ... everything, including color
  conversion, scaling, and OSD rendering, is done on the CPU, single-threaded"; large video
  or display sizes "can make it too slow for realtime" [render.h:128-146]. It needs stride
  and pointer aligned to 64 bytes for its fast paths [render.h:385-406].
- **Threads:** rendering should run on its own thread. The render thread may call only the
  `mpv_render_*` functions and those marked safe; with `MPV_RENDER_PARAM_ADVANCED_CONTROL` a
  wrong wait "will freeze the mpv core thread forever" [render.h:35-107].
- **Frame timing parameters:** `MPV_RENDER_PARAM_NEXT_FRAME_INFO`,
  `MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME` and `MPV_RENDER_PARAM_SKIP_RENDERING`
  [render.h:300-333]. blik: HAVE the next-frame flags (present, redraw, repeat) telling a new
  frame from a redraw for the clip compare's frame ring (T-266, D-311).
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
- **Inside blik:** blik's keys, the `--keys=mpv` profile and the media library organizer's
  keybinds working while a video plays.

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

## 7. mpv's source per issue blik hit (T-257, D-306; v0.41.0 41f6a64, master fe753a7)
Read 2026-11-13 from the clones in `reference/mpv-v0.41.0` and `reference/mpv-master`; file:line
at v0.41.0 unless marked. Master (2026-11-12) changes nothing here for Linux: its vo_libmpv.c
differs in one line (the caps come from the renderer, 362) and render.h only by the Direct3D 11
type and its two parameters (`D3D11_INIT_PARAMS` 21, `D3D11_FBO` 22). No Vulkan or libplacebo
render type on master; PR #16818 (a gpu-next render backend, OpenGL only) is a draft with
changes requested 2026-01-12 and its 0.42 milestone removed; RFC #18607 is open.
- **The 200 ms waits at a start and a seek (T-191, T-192, T-256; D-243, D-305).** vo_libmpv's
  `flip_page` waits up to 200 ms for the client's render after `draw_frame`, then logs "not
  being called or stuck" (vo_libmpv.c:504-520); the core thread waits for the first frame after
  a start or seek to be shown (`vo_wait_frame`, player/video.c:1284-1289, vo.c:892-899); observed
  properties reach the client only from the core thread (`mp_wait_events`, playloop.c:55;
  client.c:1669-1705). So any client that renders only after a property arrives waits the 200 ms
  out. A redraw never blocks (vo_libmpv.c:527-528). Same on master. A synchronous
  `mpv_get_property` (and every other call through `run_locked`) takes the core's dispatch lock
  (client.c:1059-1062, 1487), which waits until the core thread sits in its idle
  `mp_dispatch_queue_process` (misc/dispatch.c:364-376), not while it waits in `vo_wait_frame`: a
  socket's get on the render thread at a start waits the 200 ms out as well (T-264, measured in
  journal 0319). `mpv_render_context_free` loops until the vo releases the context
  (vo_libmpv.c:268-285), so a free while the vo waits in `flip_page` can wait it too (T-267).
- **A texture resized in place before libmpv's first frame (T-258).** libmpv wraps the client's
  framebuffer by id and size only: `wrap_fbo` (opengl/libmpv_gl.c) calls `ra_gl_ctx_resize`,
  which keeps the wrap while the id, width and height match and makes a new one otherwise
  (opengl/context.c:167-179); the wrap is a dummy-format texture that knows nothing of the
  storage behind it (opengl/ra_gl.c:435-458). A render before the VO exists skips the resize but
  keeps `need_resize` for later (vo_libmpv.c:352, 368; set again at 677, 734). So mpv's target
  path holds no state from the old storage that would explain a black core; the lead moves to the
  driver or to the GL state blik and egui share (T-258's capture). blik sets `TEXTURE_MIN_FILTER`
  `LINEAR` at creation (crates/blik/src/video.rs, `target`), so the texture stays complete after
  a resize; egui_glow sets filters only on its own textures (egui_glow-0.36.1 painter.rs:561-577).
  Measured 2026-11-13 (journal 0318, the branch `spike/t256`'s `BLIK_T256=old`, `PARTS=onetile`):
  the in-place resize before `VO:` left 10 of 10 tiles dark on desktop with vaapi, 15 of 15 lit
  with `hwdec=no` (`ONETILE_HWDEC=no`), and 15 of 15 lit on laptop's Iris Xe with vaapi
  (intel-media-driver 26.3.5, Mesa 26.2.6). So the trigger needs libmpv's vaapi interop on
  radeonsi (Mesa 26.2.7). On desktop GL that interop makes its plane textures at each map
  (`gl_create_textures`, `glGenTextures` of 4 names in the shared context) and imports each
  plane by `glEGLImageTargetTexStorageEXT` (hwdec/dmabuf_interop_gl.c:209-212, 75-98, 303-305).
  ANSWERED 2026-12-23 (T-529, journal 0535): no driver state breaks. libmpv drew with egui's
  `GL_BLEND` on; render_gl.h asks for it off. With it off, 0 of 20 dark on the same route.
- **An OSD-string observe is refused (T-211).** `mpv_observe_property` returns
  `MPV_ERROR_PROPERTY_FORMAT` for `MPV_FORMAT_OSD_STRING` by design (client.c:1543-1544; master
  the same); a get of the OSD string works (client.c:985-988). blik's polling stays.
- **The step back is slow, and a step sent meanwhile is lost (S29, S29b).** Section 8.
- **N clips in exact step (S29, S29b, S29c).** Each core has its own playloop and clock; the
  client API has no shared clock and no "show frame N at this refresh" call. A paused seek or
  step shows its frame through `draw_frame`, which sets `next_frame` and the update flag
  (vo_libmpv.c:494-497, 446-447); several cores each raise their own. blik's barrier (D-296)
  is the client-side substitute; the drops at a resume come from each core restarting its own
  timing (not pinned further in the source; post-release, D-306).
- **HDR on vaapi differs between cores (D-292).** The gpu renderer's peak detection keeps a
  running average per renderer in an SSBO (gpu/video.c:2760-2797), so two cores' tone maps
  depend on their own frame history; but clip screens already run `hdr-compute-peak=no` and
  `tone-mapping=bt.2390` (5050a89, crates/blik/src/video_tiles.rs), as S29b's spike did
  (spikes/clip_barrier/src/main.rs:274), and the vaapi difference stayed. Not the peak; the
  cause stays open (post-release, D-306).
- **Memory per core (T-138).** mpv's defaults per core: `demuxer-max-bytes` 150 MiB,
  `demuxer-max-back-bytes` 50 MiB (demux/demux.c, the option defaults), `hwdec-extra-frames` 6
  (video/decode/vd_lavc.c:173). blik's grid cores already set `demuxer-max-bytes=128KiB`,
  `demuxer-readahead-secs=0`, `vd-lavc-threads=2`, `hwdec=no` (crates/blik/src/video.rs, the
  grid's option list); the view and tile cores keep mpv's defaults.
- **Renderer.** The render API draws with `gl_video` (gpu/libmpv_gpu.c:88), the renderer of
  `vo=gpu`; standalone mpv 0.41 defaults to gpu-next (section 2). Unchanged on master.

## 8. How mpv steps back (for spike S31, T-259)
- `frame-back-step` runs `cmd_frame_step` with -1 (command.c:5838-5872), which calls
  `add_step_frame(mpctx, -1, true)` (playloop.c:215-227). That queues a `MPSEEK_FRAMESTEP` seek
  of -1 with `MPSEEK_VERY_EXACT` and pauses, but only while no hr-seek is active: a back-step sent
  while the last one still decodes is dropped (playloop.c:222-225). This is S29's lost step.
- The target is the current time (`calculate_framestep_pts` with -1 keeps the offset 0,
  playloop.c:279-287). A very exact seek moves the demuxer back by at least 0.5 s
  (`hr_seek_offset = MPMAX(hr_seek_offset, 0.5)`, playloop.c:355-356) to the keyframe before
  that, and decodes with no decoder frame drop (`hrseek_framedrop = !hr_seek_very_exact && ...`,
  playloop.c:424). Every frame before the current one is decoded and kept as `saved_frame`; when
  the current frame arrives, the saved one is shown instead (player/video.c:518-535).
- Its cost is therefore the decode from a keyframe at least 0.5 s back to the current frame: up
  to one keyframe interval plus 0.5 s of frames, every frame decoded in full. That fits S29b's
  0.7-1.1 s at 1080p and 1.3-2.3 s at 4K with 2 s between keyframes.
- A plain exact seek (`seek T absolute+exact`, `MPSEEK_EXACT`) also decodes from the keyframe
  before T, with mpv's `hr-seek-demuxer-offset` (default 0) and, by default, decoder frame drop
  (`hr-seek-framedrop=yes`, options.c:1022): libavcodec skips non-reference frames before the
  target (`AVDISCARD_NONREF`, vd_lavc.c:1139-1143). Consecutive seeks are merged (`queue_seek`),
  never dropped. A non-reference B-frame target can be skipped with frame drop on (mpv's own
  warning for `hr-seek-framedrop`, DOCS/man/options.rst).
- Backward playback (`play-direction=backward`; setting it seeks exactly to the current time,
  command.c:8036-8043) decodes forward in batches and reverses the decoder output; then the
  frame-step commands are "transposed" (`frame-step` moves back), and a back-step "will perform
  very expensive work to step forward by 1 frame" (DOCS/man/options.rst:585-664). The reversal
  queue is capped by `video-reversal-buffer` (1 GiB, filters/f_decoder_wrapper.c:146) and, with
  hardware decoding, by `hwdec-extra-frames` (6): the manual warns that hwdec "will probably
  exhaust all your GPU memory". `cache=yes` is required; `demuxer-backward-playback-step`
  defaults to 60 s.
- So, on libmpv, a step back as fast as a step forward is reachable only (a) within backward
  playback once the reversed batch is decoded, at the price of a direction switch (an exact seek)
  and the memory of a batch, or (b) from frames blik keeps itself: the frames blik already drew
  for each tile, kept as textures. Arm (b) reads no decoded frame from mpv, so its kept frames
  are at the tile's drawn size and include whatever mpv drew into the target (its OSD).

## 9. What blik's own path would replace (for T-260; sizes in session time)
- Demux: libavformat, the packet queue and its back cache: M.
- Decode: libavcodec with vaapi, frames imported into blik's renderer (a dmabuf into Vulkan or
  GL, or libplacebo's `pl_map_avframe`): L.
- Render: scaling, colour, tone mapping through libplacebo on blik's device: L.
- Timing: one clock for N clips, frames shown by their timestamps, a frame cache for the step
  back (video-compare's way, DESIGN 27): M.
- Audio: one clip's sound at a time (the focused tile), A-V sync to that clock: M; muted compare
  screens need none.
- mpv's protocol for the path (D-307): the command and property names the compare and the grid
  serve (`seek`, `frame-step`, `frame-back-step`, `pause`, `speed`, `ab-loop-*`, `time-pos`,
  `playlist-pos` ...), input.conf's commands for those keys: M.
- Not needed on that path: subtitles, scripts, EDL, ytdl, streaming (they stay libmpv's, D-306).
- libplacebo for that path (Arch 7.360.1, the installed headers, 2026-11-13): `pl_opengl_create`
  wraps a caller's OpenGL context, its `egl_display` and `egl_context` "Required when
  importing/exporting dmabufs as textures" (opengl.h:84-85), so it can draw on eframe's glow
  context; `pl_map_avframe` maps a `AV_PIX_FMT_VAAPI` frame by deriving a DRM PRIME dmabuf with
  `av_hwframe_map` (utils/libav_internal.h:1093-1115, 1311-1319). blik links no libav today (its
  file tools run the `ffmpeg` program, D-182). Rust bindings on crates.io: `ffmpeg-next` 9.1.0,
  `rsmpeg` 0.18.0+ffmpeg.8.0, `libplacebo-sys` 0.1.0, `ffcine-libplacebo-sys` 0.4.0 (Vulkan backend).

## 10. How other libmpv embedders draw (T-257; read 2026-11-13 from their repositories)
Clones in `reference/` (read only): celluloid b40b26a, mpvqt 8a4d1ae (Haruna's), qimgv 3127a2d,
ImPlay 3f00139, media-kit c533e44, mpv-examples e0d1a84. Per embedder: the target, the first
draw, the thread, the GL context, the pacing.
- **Celluloid (GTK 4).** Target: whatever framebuffer GtkGLArea has bound at its render signal
  (`glGetIntegerv(GL_FRAMEBUFFER_BINDING)`), at the area's size, from the first render; it never
  waits for the video's shape (celluloid-model.c:1250-1270, celluloid-controller.c:488-502).
  Thread and context: GTK's main thread, GtkGLArea's context. Pacing: the update callback queues
  a high-priority idle on the main thread, which calls `mpv_render_context_update` and queues a
  render on `UPDATE_FRAME` (celluloid-model.c:657-679). No `report_swap`, no
  `BLOCK_FOR_TARGET_TIME` (so each render may block up to `video-timing-offset`).
- **mpvqt (Haruna, KDE).** A `QQuickFramebufferObject`: Qt makes a new framebuffer object for
  each size (`createFramebufferObject`), mpv renders into it on Qt Quick's render thread, not the
  GUI thread; the update callback asks Qt for an update (mpvrenderer.cpp). No `report_swap`.
- **qimgv (an image viewer with mpv video, the closest to blik in kind; plugin player_mpv).**
  A `QOpenGLWidget`: `paintGL` renders into Qt's widget framebuffer on the GUI thread; the update
  callback schedules `update()`. While the window is minimized it renders by hand, because "this
  confuses mpv's render API, and may lead to small occasional freezes due to video rendering
  timing out" (plugins/player_mpv/src/mpvwidget.cpp:137-150): the same vo_libmpv 200 ms timeout
  blik met (section 7).
- **ImPlay (ImGui + GLFW).** A video thread of its own renders mpv into its own framebuffer when
  `mpv_render_context_update` reports a frame; the UI loop draws ImGui and swaps, then calls
  `report_swap` (window.cpp:109-121, player.cpp:155-170). ONE GL context for both threads, taken
  under a mutex (`ContextGuard`). It respecifies its texture's storage with `glTexImage2D` on the
  same texture and framebuffer before EVERY render, from the first one (player.cpp:180-192): an
  in-place storage change alone does not break libmpv on its path (cf. T-258).
- **media-kit (Flutter; its Linux GL path, 2026-08).** Its own EGL context per player, "NOT
  shared with Flutter" so that GL state cannot leak between them (video_output.cc:175-200); mpv
  renders into a framebuffer and texture of that context, exported to Flutter's context as an
  EGLImage. A size change makes a new framebuffer and texture and deletes the old ones
  (texture_gl.cc:150-195); renders pass `BLOCK_FOR_TARGET_TIME` (texture_gl.cc:247).
- **mpv's SDL example.** `ADVANCED_CONTROL` on, one thread: the main loop renders into the
  window's framebuffer 0 when the update says `UPDATE_FRAME`, then swaps
  (mpv-examples libmpv/sdl/main.c:85, 120-197).
- **Against blik's way** (one GL context shared with egui on the window thread, a texture per core
  registered with egui, D-179, D-305): nobody else waits for the video's shape before the first
  draw (blik's 0.6.90-0.6.91 did, the cause of the 200 ms start, D-305); media-kit isolates
  mpv's GL state in a context of its own, the smaller rewrite D-306 put after the release; mpvqt
  and ImPlay render off the GUI thread; Celluloid, qimgv and the SDL example render on it, as blik
  does. None plays several cores in step, and none steps back other than through mpv's own
  `frame-back-step`; blik's clip compare keeps the frames it drew since T-266 (D-311).
- **Compare tools with their own decoders** (DESIGN 27, SURVEY): pixop/video-compare and
  vivictpp keep a ring of decoded frames per input (vivictpp: 50, workers/DecoderWorker.hh:31)
  and step back by moving a cursor inside it (vivictpp src/workers/FrameBuffer.cc:165-192); a
  step past the ring seeks. That is the frame cache of T-260's own path.
