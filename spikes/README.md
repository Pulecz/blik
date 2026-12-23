# spikes/

Throwaway prototypes that de-risk a DESIGN decision BEFORE any app code is written. Each
spike is a self-contained sub-project in its own directory with its own Cargo.toml and its
own target/ (gitignored).

## Rules
- One spike answers one risk. It exists to produce a measured PASS/FAIL verdict, not
  shippable code.
  A spike split in two keeps its number and adds a lowercase letter to it; the checks read both.
- Two docs per spike:
  - RUN.md - which DESIGN risk it answers, prerequisites, what the session runs and what the
    owner does (or, out of the session's reach, the script and its report; standard rule 4,
    2.9.0). Ends by pointing at RESULTS.md.
  - RESULTS.md - opens with a bold `Verdict: PASS/FAIL`, then environment, measurement
    tables (real numbers vs the stated budget), a Decision section, gotchas found, and
    "follow-ups folded elsewhere" (which DESIGN sections / open questions were updated).
- Spike code is NEVER promoted into app code. Lift the patterns and numbers into DESIGN +
  journal 0000, then write app code fresh.
- Heavy measurements on the owner's real image folders are the owner's to run (CLAUDE.md
  execution model).

## Blocking spikes (must PASS before Phase 3 app code)
- S1 gui_hotpath - egui vs winit+wgpu (optional gpui): decode -> GPU texture ->
  zoom/pan/rotate + a virtualized thumbnail grid over 5k-50k images. Decides D-005 (GUI
  stack).
- S2 decode_lazyload - image + fast_image_resize: open-to-pixels latency, neighbor prefetch,
  EXIF-orientation, big-folder scan. Validates principle 1.
- S3 formats - webp / avif / heif (libheif-rs) / svg (resvg) / animated GIF: what decodes,
  cost, gotchas.
- S4 tui_feasibility - ratatui-image in foot (sixel): display quality + whether any
  interaction is usable. Decides D-006 (TUI in scope or not).
- S5 scan_watch - notify on large dirs, incremental grid population.

Non-blocking / later: thumbnail cache design; opt-in SQLite metadata schema.

## Feature spikes (after app code began - the gate never ended)
- cull - the keystroke-cull data model (mutable playlist, id-keyed prefetch, trash + undo) -
  PASS (v0.2).
- grid - S1 Phase 2, the virtualized thumbnail grid + worker pool - PASS (v0.3).
- tree_panel - S6, the folder-tree side panel + context menu + drag-and-drop + modal prompts
  inside the fork's `ui()`, lazy whole-filesystem model, background counts - PASS
  (2026-08-28; gates v0.5).
- decode_crates - v0.4.2 perf core: the fit SCALER (image::imageops 92 ms vs
  fast_image_resize 17 ms on 16 MP) and JPEG / PNG decoder candidates (turbojpeg 30%
  faster + DCT scaling; zune-png no gain) - PASS scaler + turbojpeg-for-v0.8, FAIL zune-png
  (2026-09-01; journal 0024).
- edit_writeback - S8, lossless JPEG rotate/flip write-back (turbojpeg transform, EXIF byte
  patch, atomic overwrite) - PASS (2026-09-16; gates the v0.6 slice; journal 0028).
- crop_transform - S9, TransformCrop semantics for the v0.6.x crop slice: region is
  DESTINATION space (crate doc wrong), origin-only MCU snap, grid swaps under 90-degree
  nets - PASS (2026-10-01; journal 0031).

## Status
Status words: `not started`, `ready` (RUN.md written, not run yet, rule 4; no RESULTS.md
yet), `running` (being run, no RESULTS.md yet; docs-check notes its age), `PASS`, `FAIL`
(copied from RESULTS.md). Every other started spike has a RUN.md and, once run, a RESULTS.md
with the verdict. `just docs-check` reads this table: a started spike (any status but `not
started`) needs a `spikes/*/RUN.md` titled `# Sn - `. Spikes without an S id (cull,
decode_crates) are listed above only.
| Spike | Status | Blocks | RESULTS |
|---|---|---|---|
| S1 | PASS 2026-08-27 (egui primary; phase 2 grid PASS) | v0.1 | gui_hotpath/, grid/ |
| S2 | PASS 2026-08-26 | v0.1 | decode_lazyload/ |
| S3 | not started (formats; confirm when a format lands) | v0.9 | |
| S4 | not started (TUI cull strip, post-1.0) | - | |
| S5 | not started - superseded 2026-08-28 (scan is readdir-fast, R-3) | - | |
| S6 | PASS 2026-08-28 | v0.5 | tree_panel/ |
| S7 | PASS 2026-11-10 (raw_preview: blik's own walk finds the largest preview and the orientation in 9 of 9 formats, LibRaw 8, rawler 5; D-288, journal 0293) | 0.6.84 | spikes/raw_preview/RESULTS.md |
| S8 | PASS 2026-09-16 | v0.6 | edit_writeback/ |
| S9 | PASS 2026-10-01 | v0.6 | crop_transform/ |
| S10 | PASS 2026-10-08 (blik on lavapipe: VRAM 0, idle 0 %, next 42 ms vs 37 on the GPU, zoom step 21.5 ms; ~0.8 s CPU per zoom step, +170 MB RSS) | v0.8 | no_gpu/ |
| S11 | PASS 2026-10-07 (narrow: gap + dHash; chain mode fits motion, anchor mode fits bursts; kept as a tool) | v0.7 | burst_grouping/ |
| S12 | FAIL 2026-10-07 (zeroed block inside WebP / AVIF data undetectable; JPEG needs libjpeg-turbo, not zune-jpeg) | v0.7 | decoder_strictness/ |
| S13 | PASS 2026-10-07 (moxcms in floating point within 1 of lcms2 on every 8-bit colour of 5 profiles; 16.7 MP in 43 ms; PQ refused) | v0.7.x (T-041) | srgb/ |
| S14 | PASS 2026-10-09 (blik's ~50 ms start swing is the bench's grim probe loading sway during set_window: 10-12 ms without it, 28-73 with it, headless; the sway IPC poll is harmless) | T-057 | wgpu_start/ |
| S15 | FAIL 2026-10-09 for its lead (X11 viewers' lost windows: 0 of 114 launches without the night's probe load, all lazy Xwayland starts; 4 of 124 with it; a window-less keeper does not hold Xwayland) | T-058 | xwayland_race/ |
| S16 | FAIL 2026-10-11 for its lead (60 hidden busy clients move blik's probe delay +0.8 ms, a tenth of the DP-1 drift; the control failed too: next-image times fall into two groups one 175 Hz refresh apart, and a median of 15 jumps between them) | T-061 | busy_clients/ |
| S17 | PASS 2026-10-11 for path B (libav* in process: 4K first frame 34 ms, 8-frame preview 21-412 ms, 50-clip grid 0.07 s; 2026-10-12: the 412 ms was one frame repeated on a one-keyframe 4K HEVC clip, exact frames on threads 155-458 ms and 2.1 s there; swscale's default matrix shifts HD colours 5-7 levels, the stream's fixes it; H-56: the owner's sheets right; closed 2026-10-12, the media library organizer routes videos to mpv, no helper built), FAIL for path A (ffmpeg per frame: 4K preview 1.1-2.7 s); linked into blik libav costs +23 ms every start, so a helper process; the owner's H.264 clips confirmed it (H-55) | T-070 | video_preview/ |
| S18 | PASS 2026-12-23 (compiles after 147 changed lines, one picture on screen over DirectX 12; Vulkan crashes in Intel's driver, OpenGL stays white; videos, libraries and tests are the real work; journal 0548) | T-071 | windows_try/ |
| S19 | PASS 2026-10-11 for wasmtime (24 MP blur 350 ms vs 190 native, 1.84x with compile and copies; no start cost; +11.3 MB stripped); wasmi 19.7x (+2.4 MB) | T-077 | wasm_filter/ |
| S20 | PASS 2026-10-13 for libjxl (jpegxl-rs 0.16 on the system libjxl 0.12): 12 MP JPEG XL 245 -> 28 ms, 17.7 MP 363 -> 35 ms against jxl-oxide 0.12.6, pixels within 1 level; +0.07 MB stripped against jxl-oxide's +2.85 MB; adopted D-168 (T-105) | T-082 | jxl_decoders/ |
| S21 | PASS 2026-10-16 for tiles of 4096 rows with one overlap row (1600 x 32000 and x 65000 at the width fit: every source pixel kept against a 4-8x shrink, 0-3 of 3459 frames dropped at 175 Hz, the seam max 1 level with the overlap, 5 without); blik takes the lazy variant (the tiles in view plus one each side, first paint 17-20 ms, at most 100 MiB of texture), D-178 (T-115) | T-114 | strip_tiles/ |
| S22 | PASS 2026-10-16 for the glow bridge (eframe on OpenGL: hwdec vaapi, 0 drops on 1080p60 and 4K60 H.264 / HEVC / AV1, CPU at most 1.38x mpv --vo=gpu, keyframe seeks faster, HDR within 3 levels of vo=gpu); FAIL for dmabuf (wgpu kept: CPU 1.56-1.82x on 4 of 8 clips, +0.9-1.4 points of a core, one seek 1.42x) and sw (86-105x CPU, no HDR); A/V sync not measured; libmpv looks like vo=gpu, HDR much darker than gpu-next; the bridge is the owner's (D-179) | T-104 | libmpv_embed/ |
| S23 | PASS 2026-10-25 for a libmpv core in software: 6 keyframes of the worst S22 clip (4K HDR10 HEVC) in 779 ms with the grid core's options, 427 ms with thumbfast's options on 2 decoder threads (bar 1 s, load included), 8 of 8 distinct on every clip; peak RSS 864 against 314 MB (T-138) | spikes/keyframe_slideshow | D-201, T-125, journal 0182 |
| S24 | PASS 2026-10-25 for a non-interlaced PNG streamed row by row: a 216 MP picture fits 3440 x 1440 at a 10 MiB peak (today 1444 MiB) in 1.35x the time, a 1:1 window peaks at 21 MiB; 1:1 elsewhere costs a re-decode (0.5-1.2 s) or a raw file written in the same pass (823 MiB of disk, 2 ms a window); interlaced not streamed | spikes/big_png | T-142, journal 0186 |
| S25 | FAIL 2026-10-29 on the peak bar (RGBA + 10 %): a 216 MP grid HEIF decoded tile by tile into one RGBA buffer peaks at 1.29-1.47x RGBA (today 2.24x; 1840 -> 1129 MiB on 4 threads); PASS on time with a libheif context per worker (0.81x today on 4 threads, 0.44x on 8; one shared context decodes one tile at a time, 2.8-3x), pixels equal, 20 of 20 runs stable; T-148 waits on the owner | - | heif_tiles/ |
| S26 | FAIL 2026-10-29: no way turns an EXIF-turned JPEG at <= RGBA + 15 % and <= 1.3x today's time: in place 1.09x / 4.5x, 16 strips 1.12x / 4.1x, 4 strips 1.31x / 1.67x, libjpeg-turbo's lossless turn 3.14x / 3.3x and pixels up to 7 levels off (216 MP, today 2.06x / 652 ms); a scanline decode turned as it goes is unmeasured; T-151 keeps 6 / 8 as today | - | exif_turn/ |
| S27 | PASS 2026-11-06: six 1080p clips with sound as six libmpv tiles in one glow window drop no frame in 3 x 30 s, at 0.74x the CPU (13.8 % against 18.6 %) and 0.86x the VRAM (921 against 1077 MB) of six blik windows placed as the media library organizer does; vaapi and PipeWire on every core (D-225) | T-160 | video_tiles/ |
| S28 | PASS 2026-11-07 (bar 2): the collage's cells over one list (a cell loads the entry six on at its end) against D-226's tiles, six 1080p cells with sound, after one warm-up per mode 3 x 30 s: 0 drops, CPU 1.02x, RSS 1.01x, VRAM 1.02x, the switch 59 ms median in both; bar 1 FAILed on one cells run at load1 21.8 (journal 0254) | T-171 | collage_video_cells/ |
| S29 | FAIL both ways (2026-11-10, journal 0272): tiles hold 6 x 4K with 0 drops at 11 % CPU and play within 1 frame, but pause / step 1-5 apart, the loop drifts, one vaapi 4K HDR tile's colours differ; the `xstack` stack is in step (0 apart) but drops 46 at 4 x 4K, 36-54 % CPU; 4K back-steps ~1.8 s both ways | T-215 | clip_lockstep/ |
| S29b | FAIL 2026-11-11 on the load bar alone: blik's barrier (native steps one at a time, blik's own loop, all resumed in one window frame) holds every pause, seek and step at spread 0, steps exact, playing / 0.25x / the loop 100 % within 1 frame; 1-2 drops a core at 4-6 x 4K at the start and a wrap's resume (vaapi; `hwdec=no` 0 at 6-8 cores of CPU); vaapi's 4K HDR source twice differs up to 47 levels; mpv gives `lavfi-complex` no hardware device, so `xstack_vaapi` never runs | T-220 | clip_barrier/ |
| S29c | FAIL 2026-11-11: no config at 0 drops a core. With the barrier waiting for every tile's frame shown, 4K HDR on `hwdec=no` and 1080p drop 1 a core at the start only, 4K SDR on vaapi 1-2 more at loop-wrap resumes; the position-only barrier resumes cold (727 drops while playing at 6 x 4K SDR, 21 with `framedrop=no`, cause UNVERIFIED); the decoder queue hurts on vaapi, the stagger gains nothing; T-217 built anyway with `framedrop=no` (D-296) | T-240 | clip_resume/ |
| S30 | PASS 2026-11-11 for the page lattice (pages of one height; each boundary scored by a gutter run or its seam's outlier ratio, the median boundary 3 or more, the largest page count): 22 of 22 boundaries of the three T-084 strips right, none false, none on a photo, 11-21 ms a strip after the decode; gutter rows alone 11 of 22 with 4 false (a page's own flat sky), seams alone miss busy pages; FAIL by design on a strip cut inside its first page | T-113 | strip_pages/ |
| S31 | FAIL 2026-11-13 (laptop): no arm steps back within 1.25x of the step forward; a ring of the last 60 drawn frames does it in 10.1-10.5 ms (forward 15.7-81.6), any other frame is an exact seek with non-reference frames skipped, 87-1369 ms by the clip's keyframe distance and the tile count (the caveat); the back cache saves nothing, backward playback misses 8 s barriers at 4K in software | T-259 | clip_stepback/ |
| S32 | FAIL 2026-11-26 (this PC, radeonsi): libplacebo 7.387 on eframe 0.37's glow context takes vaapi frames as dmabufs with no copy (2710 of 2710 planes), plays 4K60 with 0 drops at 0.72x the CPU of blik's libmpv tile (which drops 21), two decoders of one HDR clip within 1 level; the SDR frame is within 3 levels of mpv gpu-next's, not 2 (G 0.5 low on average in dark G; the decode bit-exact, the render parameter not placed); HDR 30-58 levels off with libplacebo's defaults | T-262 | libplacebo_glow/ |
| S32b | FAIL 2026-11-26 (this PC, radeonsi): S32's path with mpv 0.42 gpu-next's own render parameters copied (update_render_options, video_screenshot); SDR still within 3 levels of mpv's, not 2, HDR still 30-58 off on average (the same to 0.1); the HDR metadata agrees and peak detection alone is not the cause; the gap is not placed (T-405); journal 0425 | T-398 | libplacebo_mpv/ |
| S33 | PASS 2026-11-26 (this PC, RX 9070 XT), the derive arm: six 4K24 HEVC clips on one clock (a barrier on the window thread, a ring of 40 drawn frames per clip) show the clock's frame on all six screens' pixels 60 of 60, step back in the ring 5.0 ms against 5.0 forward, 0 drops at the start, both resumes and the loop; the plain arm FAILed (18 and 8 drops: libav's vaapi-to-dmabuf map waits for the decode, on the window thread); a step past the ring about 2 s with a 2 s GOP | T-263 | clip_clock/ |
| S34 | FAIL 2026-11-14 (desktop, radeonsi): blik's collage cell open / close order from the blackheal route, replayed outside blik with blik's cell options and close order, lights 27 of 27 cores at 1 s, the two positions blik blacks included; the cause is in something blik does besides that order (RESULTS lists five, the next step bisects from blik's side); `screenshot-raw video` cannot read a vaapi frame on the render API | T-286 | vaapi_black/ |
| S35 | PASS (2026-11-24, journal 0374: the host links no libjxl, 16 of 16 outputs byte-equal, the paused line with libjxl hidden, exit 0; decodes within 2.2 % of the linked build, noise; a start 0.51 against 1.40 ms): libjxl in a cdylib opened with dlopen at the first JPEG XL; PASS = the host links no libjxl and decodes the T-105 fixtures through the module byte for byte, starts and prints the paused line with libjxl hidden, decodes within 3 % or 1 ms of the linked build | T-349 | jxl_module/ |
| S36 | PASS 2026-12-22 (this PC, sway 1.12, wlroots 0.20.3, Vulkan, headless): eframe's own window tagged BT.2020 through `wp_color_manager_v1`. On an HDR screen 8 P3 colours within 1.0 of the calculated value (29 off without), blik's own within 1, 0 wrong frames of 308 in 20 switches; on a plain screen it loses up to 6 levels, so blik asks what the screen is | T-460 | wide_colour/ |
| S37 | PASS 2026-12-23 (this PC, sway 1.12, wlroots 0.20.3, Vulkan, headless): an HDR video as PQ in eframe's own window. 100, 203 and 400 nits within 0.7 levels, blik's own colours within 1, mpv's subtitle the same code, no steps in a ramp, 0 wrong frames in 20 switches, no 4K frame dropped; one own line missed (2.7 levels of red in pure green, limit 2, sway's conversion, 0.003 nits). The build must ask mpv nothing on the window thread | T-526 | hdr_brightness/ |
| S38 | PASS 2026-12-23 (this PC, mpv 0.42.0, VA-API, headless), two conditions: 2 to 6 copies of one video at 25, 29.97, 30 and 50 a second, H.264, HEVC, AV1, 720p to 4K, jump to within half a frame of one moment in 0.03 to 1.1 s and do not drift in a minute (1 ms). A start must hold back a copy whose frame is ahead (29.97 beside 25: 23 ms for good); six 4K copies take up to 2.4 s a jump; uneven frame times land one frame ahead | T-530 | play_in_step/ |
