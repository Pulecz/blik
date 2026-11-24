# RESEARCH: Emulsion

> D-159 (2026-10-13): blik is GPL-3.0-or-later (D-129), so this file's "behavior + ideas
> only" guard is superseded where the licence named below allows code reuse: MIT, BSD,
> Apache-2.0, MPL-2.0, LGPL and GPL-2.0-or-later / GPL-3.0-or-later code may be copied with
> its notices; GPL-3.0-only code only per case with the owner. T-089 re-reads the code.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-11-14 (round 2 section, reference/emulsion d04cd67). Changelog: 2026-11-24
the folder watch flipped to HAVE (T-326); 2026-11-14 round 2 (T-089): the decoders, the
texture grid, the first paint read from the clone, licence MIT confirmed; 2026-11-10 colour
management flipped to HAVE (0.6.84, T-052, journal 0292); 2026-09-01 natural sort flipped to
HAVE (v0.5 default); 2026-08-29 written; 2026-08-29 unfrozen (rule change); 2026-08-29
verified pass (unverified claims resolved, blik status refreshed). 2026-09-01 blik
memory-budget / decode-to-fit lines superseded (v0.4.2, journal 0024). Source:
reference/emulsion/ (behavior + ideas only), git HEAD d04cd67 dated 2026-04-02 [git log -1
in the clone]; GitHub API for release/issue state, accessed 2026-08-29. License: MIT
(confirmed at reference/emulsion/LICENSE.txt:1 and Cargo.toml:7) - described behavior only,
no code copied. Lang: Rust; own widget toolkit "gelatin"
[reference/emulsion/subcrates/gelatin/Cargo.toml:4] over winit 0.30.12 + glium 0.36 +
glutin-winit [subcrates/gelatin/Cargo.toml:19-22; Cargo.lock:3644-3645, 1103-1104]; OpenGL
3.3 core context [subcrates/gelatin/src/window.rs:407-408]. Wayland-native through winit's
wayland backend (wayland-client 0.31.11, smithay-client-toolkit 0.19.2
[Cargo.lock:3235-3236, 2671-2672]); README warns "Wayland support is limited ... expect high
CPU usage and the title text not being shown" [README.md:7]. Identity: "A fast and
minimalistic image viewer" [Cargo.toml:4] for single-image viewing; DISCONTINUED by its
author [README.md:3; GitHub description "DISCONTINUED - ...",
api.github.com/repos/ArturKovacs/emulsion accessed 2026-08-29]. Last release v12.3
2026-04-02 [api.github.com/repos/ArturKovacs/emulsion/releases/latest, accessed 2026-08-29;
Cargo.toml:3 says 12.3.0; CHANGELOG.md:3 heading says "12.0 on 2026-04-02" - heading/tag
mismatch]; previous release 11.0 2024-05-05 [CHANGELOG.md:8]; last commit 2026-04-02 (git
log); 35 open issues, 440 stars, not archived [same API].

## 1. Render path + idle behavior (event-driven, with two wake-up leaks)
Window is created hidden with title "Loading" and shown right after GL setup, before any
decode [subcrates/gelatin/src/window.rs:214-218, 353]. glium display on a glutin surface
picked for sRGB capability, vsync swap interval 1 [window.rs:370-426]. Redraw happens only
when a widget invalidates a shared `RenderValidity` flag [window.rs:72-95, 624-626,
173-184]. Control flow: every `new_events` resets to Wait, then each window's root widget
returns a `NextUpdate` (Soonest / WaitUntil(t) / Latest) and the soonest wins
[subcrates/gelatin/src/application.rs:190-196, 43-66; subcrates/gelatin/src/lib.rs:159-169].
The picture widget returns Latest when paused with no pending load
[src/playback_manager.rs:372-376] -> idle is reactive. Leaks: (a) while any load is pending
the widget polls with WaitUntil(now+50 ms) instead of being woken by the worker
[playback_manager.rs:378, 399-402, 503-508] (an `ImageLoaded` user event is declared but the
loop is built with `()` [src/main.rs:70-75, 121]); (b) the app handler returns
WaitUntil(now+1 s) on every window event until the update check has been "presented"
[main.rs:378-397], and that flag only flips if the update-check thread ran
[main.rs:337-359]. Verified shape of (b): the handler's NextUpdate is aggregated only from
`window_event` [application.rs:198-211]; the 1 s timer wake goes through `new_events` (reset
to Wait) and `about_to_wait` (redraw only if a widget invalidated) [application.rs:173-196],
which produce no WindowEvent, so the leak is exactly ONE extra timer wake per window event,
not a self-sustaining loop - but it is permanent for the whole run whenever the update
thread was never spawned (check disabled, or last check < 24 h ago: main.rs:346,
configuration.rs:97-103), because `update_check_done` is only ever stored by that thread
[main.rs:117, 349-352]. Mouse-move events are throttled to one per 2 ms [window.rs:54,
515-522]. Wayland workarounds: alpha forced to 1 after drawing because compositors blend
framebuffer alpha [window.rs:692-696]; explicit framebuffer resize on Wayland
[window.rs:480-484]; title set deferred to the redraw because setting it in
MainEventsCleared crashed on Wayland [window.rs:591-598]; app_id chosen by sniffing
XDG_SESSION_TYPE [window.rs:239-249]. blik: HAVE (v0.4.1 reactive egui repaint; measured 0%
idle and 0% occluded CPU on 2026-08-29, BENCHMARKS.md). PROPOSED: REJECT the 50 ms load
poll, the per-event 1 s timer and the toolkit; KEEP blik's wake-on-completion via
request_repaint.

## 2. Open-to-pixels strategy
Window first, image later: the first draw returns Soonest without waiting for the image so
the chrome paints immediately [src/widgets/picture_widget.rs:672-679]. Decoding runs on a
worker pool of clamp(cpu_count, 2, 4) threads [playback_manager.rs:169-172;
src/image_cache/image_loader.rs:324-349]; results stream back as Start / Frame / Done /
Failed messages on a channel [image_loader.rs:282-301, 391-414] and the main thread uploads
frames to GPU when it polls [src/image_cache/mod.rs:548-577, 649-743]. A global
PRIORITY_REQUEST_ID makes workers skip any request that is not the focused one while a
focused load is outstanding [image_loader.rs:40-45, 361-379]. Verified cost of that skip: a
worker that pulls a non-focused request re-sends it to the same channel and immediately
loops back to `recv` with no sleep or backoff [image_loader.rs:366-378], and the focused id
is only cleared back to NON_EXISTENT when that load's Done or Failed message is processed on
the main thread [mod.rs:715-736] - so for the whole duration of a focused decode every OTHER
worker (up to 3 of the 4) busy-spins on the mutex + channel pair, re-queueing the same
prefetch requests. At most 5 pending requests [mod.rs:303]. No scaled decode, no
progressive, no embedded preview: full RGBA8 decode always [image_loader.rs:140-143]. blik:
HAVE (v0.4.1 prefetch window radius 3 with in-flight handoff; measured open warm 269 ms /
cold 300 ms on 2026-08-29 - the debt is the 191 ms wgpu/winit window map, ruled v0.8 startup
cost). PROPOSED: REJECT - nothing here beats blik's generation-gated worker, and the busy
re-queue is a bug to avoid, not a pattern. [2026-09-01 v0.4.2 SUPERSEDES the radius-3 / 512
MiB mechanism: `[perf] cache_mb` (default 256) caps the cache, the radius is derived 1..8
from it and the current entry's size, neighbours are cached at FIT size (fast_image_resize),
full-res re-decoded on demand when zoomed past fit; headless --selftest RSS on the 16 MP
folder 506 -> 150 MB, windowed numbers pending the next bench - journal 0024]

## 3. Cache + prefetch
GPU-texture cache keyed by a per-file request id; capacity = total RAM / 8 bytes
[playback_manager.rs:157-167], cost estimated as w*h*6 per frame (mipmaps included)
[mod.rs:81-87]; eviction sorts entries by distance from the current index and keeps the
nearest that fit [mod.rs:454-482]. Prefetch walks FORWARD ONLY (index += 1) until the
estimate fills the budget [mod.rs:745-760] - riffling backwards is never prefetched. Every
cache hit re-stats the file to compare mtime [mod.rs:611-621]. Images larger than the GPU
limit are split into a grid of textures sized min(max_texture_size/2, 4096) [mod.rs:118-186]
and drawn cell by cell [picture_widget.rs:1048-1107]; up to 4 mipmap levels are generated
and the shader picks a LOD from the zoom [mod.rs:233-244; picture_widget.rs:1091]. blik:
HAVE (v0.4.1 byte-bounded 512 MiB window in BOTH directions; measured 498 MB RSS = 7 x 63 MB
full-res frames, ruled v0.8 perf debt: `[perf] cache_mb` default 256 with the prefetch
radius derived, plus O-8 scaled decode-to-fit). PROPOSED: REJECT forward-only prefetch,
RAM/8 budget and stat-per-hit; REJECT the texture-grid split (v0.8 O-8 decode-to-fit makes
it moot for viewing; blik downscales oversize images before upload today); the zoom-picked
LOD is subsumed by the v0.8 nearest/linear toggle by zoom. [2026-09-01 v0.4.2 SUPERSEDES the
radius-3 / 512 MiB mechanism: `[perf] cache_mb` (default 256) caps the cache, the radius is
derived 1..8 from it and the current entry's size, neighbours are cached at FIT size
(fast_image_resize), full-res re-decoded on demand when zoomed past fit; headless --selftest
RSS on the 16 MP folder 506 -> 150 MB, windowed numbers pending the next bench - journal
0024]

## 4. Formats
image crate 0.25 [subcrates/gelatin/Cargo.toml:19] + resvg/usvg 0.41 [Cargo.toml:83-85].
Extension allow-list jpg/jpeg/png/apng/gif/webp/tif/tiff/tga/bmp/ico/hdr/pbm/pam/ppm/pgm,
avif only behind the `avif` feature (= image's avif-native) [image_loader.rs:258-274;
subcrates/gelatin/Cargo.toml:13; README.md:27]. Unknown extension -> the file is opened and
512 bytes sniffed [image_loader.rs:86-104], and the folder filter runs that per entry on a
side thread [src/image_cache/directory.rs:96-104, 291]. SVG is rasterised to a 4096 px
longest side [image_loader.rs:171-173]. GIF and APNG animate through image's
AnimationDecoder, 0-delay frames coerced to 100 ms [image_loader.rs:194-221, 243-249]. EXIF
orientation via kamadak-exif, applied as a GPU matrix, never baked [image_loader.rs:106-138;
picture_widget.rs:70-118]. No JXL, HEIF, RAW anywhere [Cargo.toml:67-88]. blik: HAVE (v0.4.1
JPEG/PNG/GIF/WebP/AVIF+HEIF/SVG with EXIF orientation; JXL and RAW-embedded-preview ruled
v0.9). PROPOSED: REJECT - nothing to add; the sniff-on-unknown-extension is the weaker
cousin of the v0.8 magic-byte sniff already ruled.

## 5. Color management None. Textures are uploaded as sRGB textures and the surface asks for
an sRGB framebuffer [mod.rs:244; window.rs:376-381, 395]; no ICC / lcms symbol in the tree
(grep icc|lcms over src and gelatin: 0 hits). blik: HAVE (0.6.84, T-052, journal 0292: a
profile that is not sRGB, ICC or a HEIF / AVIF colour tag, is converted to sRGB at decode
through moxcms in the viewer and the grid; `[view] colour_management`); nothing here.

## 6. Keyboard model + config
Two TOML files: `cfg.toml` (read-only for the app) and `cache.toml` (written: window
geometry, theme, fit mode, antialias) under the "Emulsion" project dirs
[src/configuration.rs:1-8, 42-66; main.rs:502-523]. `[bindings]` maps action name -> list of
"Mod+Key" strings; defaults live in code; modifiers alt / ctrl / logo / cmdctrl
[src/input_handling.rs:10-32, 34-54, 113-154, 156-171]. `[[commands]]` = trigger keys +
program + args + envs with `${img}` / `${folder}` substitution, executed with a blocking
`status()` on the UI thread [configuration.rs:172-178; input_handling.rs:82-111, 105]. Held
keys ramp a pan/zoom velocity each frame [picture_widget.rs:248-311, 858-915]. CLI: one path
plus `--folders N` / `--absolute` for the title [src/cmd_line.rs:33-49]; title shows N
parent folders [configuration.rs:181-208]. blik: HAVE (v0.4.1 TOML config + `[keys]` tables;
no exec hooks - IPC/hooks = O-3 POST-1.0 as ruled). PROPOSED: POST-1.0 the argv-vector +
`${img}`/`${folder}` token shape as the O-3 hook syntax, run async; REJECT the blocking
spawn on the UI thread; KEEP the read-only-config / written-state split (blik: config.toml
vs $XDG_STATE_HOME/blik/targets.toml from v0.5).

## 7. Cull
`Delete` = trash::delete of the shown file, then the folder is re-read
[picture_widget.rs:618-628]; no undo, no move/copy, no marks (grep). The folder is also
re-read whenever the window gains focus, keeping the current filename else the same index
[picture_widget.rs:952-960; directory.rs:221-257] - a zero-cost staleness trigger instead of
inotify. blik: HAVE cull (v0.2+ trash + single-level undo + numbered targets + marks);
HAVE on staleness since 0.6.118 (T-326): the inotify watch on the folder joins new files and
drops gone ones; blik's own file ops update the list directly as before. PROPOSED: ADD v0.8
(table stakes) refresh-the-folder-on-window-focus as the cheap staleness trigger ahead of
the post-1.0 inotify watch - one event, one rescan, keep-current-by-name.

## 8. Navigation / list / playback
read_dir of files + symlinks, natural sort via lexical_sort [directory.rs:259-282];
next/prev wrap around [directory.rs:171-189]; jump by N with modular index [mod.rs:519-526];
a bottom-bar slider is the folder position [main.rs:292-298; picture_widget.rs:686-690].
Playback: `play_anim` steps the folder at 25 fps [playback_manager.rs:99-102];
presentation = 6 s per image [playback_manager.rs:387-389]; random presentation shuffles the
whole folder once and pops [playback_manager.rs:537-549]. Drag-hover: hovering a file over
the window previews it and cancelling restores the previous image
[picture_widget.rs:917-951]. blik: HAVE (v0.4.1 next/prev/first/last with auto-repeat,
`[view] sort` name|mtime|size + reverse, slideshow `s`); natural sort HAVE (v0.5 `[view]
sort = "natural"`, the default); random and next_dir/prev_dir PLANNED without a slice.
PROPOSED: REJECT the slider (chrome); REJECT hover-preview - v0.8 drag-in to open (ruled)
lands without a preview; the shuffle-once-and-pop random order is the right shape when
random nav is scheduled.

## 9. Gallery / thumbnails / edit stack
None of either: the only "grid" is the texture-cell grid (grep thumb|gallery). Rotation/flip
are view-only matrices (sec 4). blik: HAVE grid (v0.3); structural edit ruled v0.6.
PROPOSED: n/a.

## 10. Filtering heuristic (pixel-peep)
Antialias Auto = linear magnification while a texel is under 4 px on screen, nearest above;
user can force always/never/previous [picture_widget.rs:42, 361-370, 1081-1087;
configuration.rs:33-40]. blik: MISSING (nearest/linear filter toggle by zoom ruled v0.8).
PROPOSED: ADD v0.8 the 4x-texel auto threshold as the default rule inside the ruled toggle
(auto / always / never).

## Architecture notes (mechanism only)
- gelatin: one window owns a root widget tree; widgets invalidate a shared validity flag;
  each widget's before_draw returns its own next wake time and the window aggregates to
  winit ControlFlow [application.rs:173-196; window.rs:449-452, 631-701].
- Pipeline: Directory (ids per file) -> ImageCache (pending set, GPU cache) -> ImageLoader
  (channel + N threads) -> streamed frames -> main-thread upload [mod.rs:270-297].
- Still images are 1-frame animations; frame index wraps, so a partially loaded animation
  can be shown while frames still arrive [mod.rs:253-268, 588-647].

## Top 3 to steal (mechanism, not code)
1. Per-subsystem "next wake" contract aggregated by min (Soonest / WaitUntil / Latest) -
   blik does this ad hoc with request_repaint_after [crates/blik/src/main.rs:513,605]; make
   it an explicit rule for animation, slideshow, thumbs, and the v0.5 tree counts.
2. Refresh-the-folder-on-window-focus + mtime revalidation as the cheap "is the list stale"
   trigger (sec 7) - the v0.8 stand-in for the post-1.0 inotify watch.
3. The 4x-texel antialias threshold (sec 10) as the default of the v0.8 nearest/linear
   toggle.

## Reject / overkill for blik
- gelatin itself (custom toolkit, discontinued project), its 50 ms load poll and the
  per-event 1 s timer; the busy re-queue of non-focused loads; forward-only prefetch; RAM/8
  GPU cache; stat per cache hit; texture-grid split.
- Blocking external commands on the UI thread; the network update checker [main.rs:525-589].
- Bottom bar, help-screen PNGs, dark/light theme chrome - blik keeps no persistent chrome.

## Round 2 (2026-11-14, T-089): the decoders, big pictures and the first paint
Source: reference/emulsion/ (HEAD d04cd67, 2026-04-02; no newer commit on 2026-11-14). Licence
MIT: LICENSE.txt:1, Cargo.toml:7. Under D-159 the code may be copied with its notice.
- **Every format through the `image` crate, full size** [src/image_cache/image_loader.rs:140-143
  `simple_load_image`: `image::load(...).into_rgba8()`; subcrates/gelatin/Cargo.toml:19 image
  0.25.1]. So JPEG goes through image 0.25's zune-jpeg and WebP through the pure-Rust image-webp
  0.1.2 [Cargo.lock:1300-1301]. AVIF only with the `avif` feature [subcrates/gelatin/Cargo.toml:13],
  off by default [Cargo.toml:59]. No JPEG XL.
- **Big JPEG:** no scaled decode and no progressive display; the whole picture decodes at full
  size, then uploads (blik's scaled first paint, D-162, has no counterpart here).
- **Big pictures as a grid of textures, never shrunk** [src/image_cache/mod.rs:156-176]: each cell
  at most `min(max_texture_size / 2, 4096)` px a side, the reason in the comment at :151-155 (smaller
  chunks are easier to swap out of GPU memory). The full-size pixels stay on the GPU, so the
  memory grows with the picture (blik draws a fit copy and tiles only strips, T-115).
- **SVG rendered at 4096 px on its long side** [image_loader.rs:154-178, resvg 0.41].
- **The first paint:** worker threads decode into CPU buffers sent over a channel; the window
  thread uploads [src/image_cache/mod.rs:270-282 the pipeline's own comment; image_loader.rs:324-336
  `ImageLoader::new(threads)`]. Prefetch fills the cache in both directions.
- **Archives:** none.
- Findings for blik: none new; blik already does each of these or better.
