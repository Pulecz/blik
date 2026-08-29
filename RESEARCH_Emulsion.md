# RESEARCH: Emulsion

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last verified: 2026-08-29. Changelog: 2026-08-29 written; 2026-08-29 unfrozen (rule change).
Source: reference/emulsion/ (behavior + ideas only); GitHub API for release/issue state, accessed 2026-08-29.
License: MIT (confirmed at reference/emulsion/LICENSE.txt:1 and Cargo.toml:7) - described behavior only, no code copied.
Lang: Rust; own widget toolkit "gelatin" [reference/emulsion/subcrates/gelatin/Cargo.toml:4] over winit 0.30.12 + glium 0.36 + glutin-winit [subcrates/gelatin/Cargo.toml:19-22; Cargo.lock:3644-3645, 1103-1104]; OpenGL 3.3 core context [subcrates/gelatin/src/window.rs:407-408]. Wayland-native through winit's wayland backend (wayland-client 0.31.11, smithay-client-toolkit 0.19.2 [Cargo.lock:3235-3236, 2671-2672]); README warns "Wayland support is limited ... expect high CPU usage and the title text not being shown" [README.md:7].
"A fast and minimalistic image viewer" [Cargo.toml:4] for single-image viewing; DISCONTINUED by its author [README.md:3; GitHub description "DISCONTINUED - ...", api.github.com/repos/ArturKovacs/emulsion accessed 2026-08-29]. Last release v12.3 2026-04-02 [api.github.com/repos/ArturKovacs/emulsion/releases/latest, accessed 2026-08-29; Cargo.toml:3 says 12.3.0; CHANGELOG.md:3 heading says "12.0 on 2026-04-02" - heading/tag mismatch]; previous release 11.0 2024-05-05 [CHANGELOG.md:8]; last commit 2026-04-02 (git log); 35 open issues, 440 stars, not archived [same API].

## 1. Render path + idle behavior (event-driven, with two wake-up leaks)
Window is created hidden with title "Loading" and shown right after GL setup, before any decode [subcrates/gelatin/src/window.rs:214-218, 353]. glium display on a glutin surface picked for sRGB capability, vsync swap interval 1 [window.rs:370-426]. Redraw happens only when a widget invalidates a shared `RenderValidity` flag [window.rs:72-95, 624-626, 173-184]. Control flow: every `new_events` resets to Wait, then each window's root widget returns a `NextUpdate` (Soonest / WaitUntil(t) / Latest) and the soonest wins [subcrates/gelatin/src/application.rs:190-196, 43-66; subcrates/gelatin/src/lib.rs:160-169]. The picture widget returns Latest when paused with no pending load [src/playback_manager.rs:372-376] -> idle is reactive. Leaks: (a) while any load is pending the widget polls with WaitUntil(now+50 ms) instead of being woken by the worker [playback_manager.rs:378, 399-402, 503-508] (an `ImageLoaded` user event is declared but the loop is built with `()` [src/main.rs:70-75, 121]); (b) the app handler returns WaitUntil(now+1 s) on every window event until the update check has been "presented" [main.rs:384-397], and that flag only flips if the update thread ran [main.rs:337-359] - UNVERIFIED whether this self-sustains beyond one extra wake per event. Mouse-move events are throttled to one per 2 ms [window.rs:54, 515-522]. Wayland workarounds: alpha forced to 1 after drawing because compositors blend framebuffer alpha [window.rs:692-696]; explicit framebuffer resize on Wayland [window.rs:480-484]; title set deferred to the redraw because setting it in MainEventsCleared crashed on Wayland [window.rs:591-598]; app_id chosen by sniffing XDG_SESSION_TYPE [window.rs:239-249].
blik: HAVE (reactive egui, idle 0.0% measured). PROPOSED: REJECT the 50 ms poll and the toolkit; blik wakes on completion via request_repaint.

## 2. Open-to-pixels strategy
Window first, image later: the first draw returns Soonest without waiting for the image so the chrome paints immediately [src/widgets/picture_widget.rs:672-679]. Decoding runs on a worker pool of clamp(cpu_count, 2, 4) threads [playback_manager.rs:169-172; src/image_cache/image_loader.rs:324-349]; results stream back as Start / Frame / Done / Failed messages on a channel [image_loader.rs:282-301, 391-414] and the main thread uploads frames to GPU when it polls [src/image_cache/mod.rs:548-577, 649-743]. A global PRIORITY_REQUEST_ID makes workers skip (re-send to the same queue) any request that is not the focused one while a focused load is outstanding [image_loader.rs:40-45, 361-379] - the re-send is a busy re-queue (inference from the loop shape; UNVERIFIED cost). At most 5 pending requests [mod.rs:303]. No scaled decode, no progressive, no embedded preview: full RGBA8 decode always [image_loader.rs:140-143].
blik: HAVE (S2 prefetch window + in-flight handoff). PROPOSED: REJECT - nothing here beats blik's generation-gated worker.

## 3. Cache + prefetch
GPU-texture cache keyed by a per-file request id; capacity = total RAM / 8 bytes [playback_manager.rs:157-167], cost estimated as w*h*6 per frame (mipmaps included) [mod.rs:81-87]; eviction sorts entries by distance from the current index and keeps the nearest that fit [mod.rs:454-482]. Prefetch walks FORWARD ONLY (index += 1) until the estimate fills the budget [mod.rs:745-760] - riffling backwards is never prefetched. Every cache hit re-stats the file to compare mtime [mod.rs:611-621]. Images larger than the GPU limit are split into a grid of textures sized min(max_texture_size/2, 4096) [mod.rs:118-186] and drawn cell by cell [picture_widget.rs:1048-1107]; up to 4 mipmap levels are generated and the shader picks a LOD from the zoom [mod.rs:233-244; picture_widget.rs:1091].
blik: HAVE (byte-budget window in BOTH directions). PROPOSED: REJECT forward-only + stat-per-hit; DEFER the texture-grid split for images beyond wgpu's texture limit (O-8 decode-to-fit makes it moot for viewing).

## 4. Formats
image crate 0.25 [subcrates/gelatin/Cargo.toml:19] + resvg/usvg 0.41 [Cargo.toml:83-85]. Extension allow-list jpg/jpeg/png/apng/gif/webp/tif/tiff/tga/bmp/ico/hdr/pbm/pam/ppm/pgm, avif only behind the `avif` feature (= image's avif-native) [image_loader.rs:258-274; subcrates/gelatin/Cargo.toml:13; README.md:27]. Unknown extension -> the file is opened and 512 bytes sniffed [image_loader.rs:86-104], and the folder filter runs that per entry on a side thread [src/image_cache/directory.rs:96-104, 291]. SVG is rasterised to a 4096 px longest side [image_loader.rs:171-173]. GIF and APNG animate through image's AnimationDecoder, 0-delay frames coerced to 100 ms [image_loader.rs:194-221, 243-249]. EXIF orientation via kamadak-exif, applied as a GPU matrix, never baked [image_loader.rs:106-138; picture_widget.rs:70-118]. No JXL, HEIF, RAW anywhere [Cargo.toml:67-88].
blik: HAVE (HEIF/AVIF/SVG/GIF/WebP) and beyond. PROPOSED: REJECT - nothing to add.

## 5. Color management
None. Textures are uploaded as sRGB textures and the surface asks for an sRGB framebuffer [mod.rs:244; window.rs:376-381, 395]; no ICC / lcms symbol in the tree (grep icc|lcms over src and gelatin: 0 hits).
blik: MISSING (same). PROPOSED: DEFER (per DESIGN).

## 6. Keyboard model + config
Two TOML files: `cfg.toml` (read-only for the app) and `cache.toml` (written: window geometry, theme, fit mode, antialias) under the "Emulsion" project dirs [src/configuration.rs:1-8, 42-66; main.rs:502-523]. `[bindings]` maps action name -> list of "Mod+Key" strings; defaults live in code; modifiers alt / ctrl / logo / cmdctrl [src/input_handling.rs:10-32, 34-54, 113-154, 156-171]. `[[commands]]` = trigger keys + program + args + envs with `${img}` / `${folder}` substitution, executed with a blocking `status()` on the UI thread [configuration.rs:172-178; input_handling.rs:82-111, 105]. Held keys ramp a pan/zoom velocity each frame [picture_widget.rs:248-311, 858-915]. CLI: one path plus `--folders N` / `--absolute` for the title [src/cmd_line.rs:33-49]; title shows N parent folders [configuration.rs:181-208].
blik: HAVE (TOML keymap; exec argv hooks PLANNED). PROPOSED: ADD the argv-vector + `${img}`/`${folder}` token shape for blik's planned exec hook, but run it async; REJECT the blocking spawn.

## 7. Cull
`Delete` = trash::delete of the shown file, then the folder is re-read [picture_widget.rs:618-628]; no undo, no move/copy, no marks (grep). The folder is also re-read whenever the window gains focus, keeping the current filename else the same index [picture_widget.rs:952-960; directory.rs:221-257] - a zero-cost staleness trigger instead of inotify.
blik: HAVE (trash + undo + numbered targets). PROPOSED: ADD refresh-on-focus as the trigger for blik's "lazy folder rescan (only if stale)" - PARTIAL today (rescan exists, focus trigger does not).

## 8. Navigation / list / playback
read_dir of files + symlinks, natural sort via lexical_sort [directory.rs:259-282]; next/prev wrap around [directory.rs:171-189]; jump by N with modular index [mod.rs:519-526]; a bottom-bar slider is the folder position [main.rs:292-298; picture_widget.rs:686-690]. Playback: `play_anim` steps the folder at 25 fps [playback_manager.rs:99-102]; presentation = 6 s per image [playback_manager.rs:387-389]; random presentation shuffles the whole folder once and pops [playback_manager.rs:537-549]. Drag-hover: hovering a file over the window previews it and cancelling restores the previous image [picture_widget.rs:917-951].
blik: HAVE (nav, sort, slideshow); random PLANNED. PROPOSED: REJECT the slider (chrome); DEFER hover-preview.

## 9. Gallery / thumbnails / edit stack
None of either: the only "grid" is the texture-cell grid (grep thumb|gallery). Rotation/flip are view-only matrices (sec 4).
blik: HAVE grid; structural edit PLANNED. PROPOSED: n/a.

## 10. Filtering heuristic (pixel-peep)
Antialias Auto = linear magnification while a texel is under 4 px on screen, nearest above; user can force always/never/previous [picture_widget.rs:42, 361-370, 1081-1087; configuration.rs:33-40].
blik: PLANNED (nearest/linear toggle by zoom). PROPOSED: ADD the 4x-texel auto threshold as blik's default rule.

## Architecture notes (mechanism only)
- gelatin: one window owns a root widget tree; widgets invalidate a shared validity flag; each widget's before_draw returns its own next wake time and the window aggregates to winit ControlFlow [application.rs:173-196; window.rs:449-452, 631-701].
- Pipeline: Directory (ids per file) -> ImageCache (pending set, GPU cache) -> ImageLoader (channel + N threads) -> streamed frames -> main-thread upload [mod.rs:270-297].
- Still images are 1-frame animations; frame index wraps, so a partially loaded animation can be shown while frames still arrive [mod.rs:253-268, 588-647].

## Top 3 to steal (mechanism, not code)
1. Per-subsystem "next wake" contract aggregated by min (Soonest / WaitUntil / Latest) - blik does this ad hoc with request_repaint_after; make it an explicit rule for animation, slideshow, thumbs, tree counts.
2. Refresh-the-folder-on-window-focus + mtime revalidation as the cheap "is the list stale" trigger (sec 7) - fits blik's deferred inotify.
3. The 4x-texel antialias threshold (sec 10) plus the texture-grid split as the fallback when an image exceeds the GPU texture limit (sec 3).

## Reject / overkill for blik
- gelatin itself (custom toolkit, discontinued project) and its 50 ms load poll; forward-only prefetch; RAM/8 GPU cache; stat per cache hit.
- Blocking external commands on the UI thread; the network update checker [main.rs:525-589].
- Bottom bar, help-screen PNGs, dark/light theme chrome - blik keeps no persistent chrome.
