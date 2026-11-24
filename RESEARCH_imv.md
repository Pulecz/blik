# RESEARCH: imv

> D-159 (2026-10-13): blik is GPL-3.0-or-later (D-129), so this file's "behavior + ideas
> only" guard is superseded where the licence named below allows code reuse: MIT, BSD,
> Apache-2.0, MPL-2.0, LGPL and GPL-2.0-or-later / GPL-3.0-or-later code may be copied with
> its notices; GPL-3.0-only code only per case with the owner. T-089 re-reads the code.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-11-14 (round 2 section, reference/imv 7832b8c). Changelog: 2026-11-24 the
folder watch flipped to HAVE (T-326); 2026-11-14 round 2 (T-089): the decoders, big
pictures, archives and the first paint read from the clone, the licence from its source;
2026-11-11 RAW previews flipped to HAVE (0.6.84, T-053, journal 0294); 2026-09-01 measured
section replaced by the published 2026-09-01 numbers; 2026-08-27 written; 2026-08-29
unfrozen (rule change); 2026-08-29 refreshed (blik status vs v0.4.1 + rulings, citations
re-checked, measured section added). Source: reference/imv/ (read behavior + ideas only).
License: MIT (confirmed). Lang: C, X11+Wayland, GL-rendered, keyboard-driven.

- Source read: `reference/imv/` at 7832b8c (2025-08-06). WARNING found on re-check: the
  clone's remote is github.com/diniamo/imv, a self-described SOFT-FORK ("the original author
  stopped maintaining the project"), 16 commits past upstream v4.5.0 (Harry Jeffery,
  2024-02-20 = last CHANGELOG entry), all dated 2025-08-05/06 (build refactor, top-level
  `include` config key, Wayland cursor/touch, libnsgif 1.0, compiler warnings). Upstream =
  sr.ht/~exec64/imv (the GitHub eXeC64/imv repo was archived 2021-12-01 and points there).
  The core mechanisms below are unchanged since 4.5.0; the one fork-only item is marked.
  Every `file:line` was re-checked against this clone on 2026-08-29.
- Upstream state: ALIVE. Arch packages `imv 5.0.1-2` (last updated 2026-07-09, upstream URL
  https://sr.ht/~exec64/imv/ [https://archlinux.org/packages/extra/x86_64/imv/, accessed
  2026-08-29]); repology's history dates 4.5.0 at 2024-02-21, 5.0.0 at 2025-11-13 and 5.0.1
  at 2025-11-27 [https://repology.org/project/imv/history, accessed 2026-08-29] - so
  upstream cut a 5.x line after the fork's "unmaintained" claim. git.sr.ht answered HTTP 502
  on every fetch on 2026-08-29, so the 5.0.x CHANGES are not inventoried here (the clone is
  the diniamo fork at 4.5.0+16); re-clone from sr.ht before citing 5.x behaviour. Installed
  here: 5.0.1 (imv-wayland).
- Identity: a lightweight GL viewer for tiling WMs; INI config + trie-based bind/command
  engine + socket IPC. No native file ops (everything shells out via `exec` = `system()`).

## Verdict legend
`blik: HAVE / PARTIAL / MISSING (evidence). PROPOSED: ADD <slice> | REJECT why | POST-1.0 |
KEEP` (slices per blik-truth.md).

---

## 1. Backend seam (window + event)
- `window.h` = an opaque `struct imv_window` [src/window.h:6], a tagged-union `struct
  imv_event` whose variants include an injected `IMV_EVENT_CUSTOM` [src/window.h:21-24], and
  ~15 free functions
  (create/free/clear/get_size/framebuffer_size/set_title/fullscreen/mouse/present/wait_for_event/
  push_event/pump_events) [src/window.h:66-110]. TWO implementations `wl_window.c` /
  `x11_window.c` selected at COMPILE time into two binaries `imv-wayland` / `imv-x11`
  [meson.build:59,71,111,118]. A shared xkb layer (`keyboard.c`) turns scancodes into
  `Ctrl+Meta+Shift+Key` descriptors independent of the display backend
  [src/keyboard.h:10-32; src/keyboard.c:70-82]. blik: HAVE (winit/egui already give a
  runtime Wayland seam; native Wayland app_id `blik`). PROPOSED: REJECT the two-binary
  link-time swap. KEEP the idea of one CUSTOM/injected event variant as the entry point for
  O-3 IPC/hooks (POST-1.0). `--no-gpu` softbuffer is the ruled POST-1.0 backend alternative.

## 2. Config + binds
- INI via inih [src/imv.c:1702] with sections `[options]`, `[aliases]`, `[binds]`
  [src/imv.c:1555-1564]; a top-level `include` key exists only in the fork [src/imv.c:1547].
  Binds: keys are literal chars or `<Mod+Key>` descriptors in the fixed order
  Ctrl+Meta+Shift [src/keyboard.c:70-82]; MULTI-KEY SEQUENCES by concatenation (`gg`,
  `<Ctrl-a>p`) stored in a TRIE [src/binds.c:7-14,73-121] whose lookup is PARTIAL / MATCH /
  INVALID [src/binds.c:159-170]; adding a bind that is a prefix of, or prefixed by, an
  existing one returns `BIND_CONFLICTS` [src/binds.h:13; src/binds.c:101,115] - imv DOES
  reject conflicting sequences; a DOUBLE Escape backs out of a pending sequence
  [src/binds.c:198-200]. Commands are a flat name -> handler registry [src/commands.c:39];
  `bind` is itself a command (live rebinding) [src/imv.c:638]; aliases resolve through the
  same table [src/imv.c:640-652]; a `:` console runs the same commands [src/imv.c:411-426].
  Config VALUES are `wordexp`-expanded with `WRDE_NOCMD` (no command substitution)
  [src/imv.c:1548-1549]. blik: HAVE (TOML `[keys]` tables bind keys to named ops, typos
  warned). Multi-key sequences / chords: MISSING; console/palette: MISSING; live rebinding:
  MISSING. PROPOSED: KEEP TOML; POST-1.0 for sequences + double-Escape (belongs with config
  presets vim/mc, ruled POST-1.0); REJECT the `:` console and live `bind` (a config file is
  the interface); ADD to v0.8 a load-time duplicate-key warning: blik HAS one (config.rs
  apply_keys: the later line wins and warns "same key"); prefix conflicts cannot arise
  because blik has no key sequences.

## 3. `exec` = the whole file-ops story
- `command_exec` exports the state then calls `system(argstr)` [src/imv.c:1936-1942]. The
  exported surface is 11 `imv_*` env vars: pid, current_file, scaling_mode, loading,
  current_index, file_count, width, height, scale, slideshow_duration, slideshow_elapsed
  [src/imv.c:2082-2115]. Delete/tag/rotate are all user shell snippets (the shipped default
  binds `p` to `exec echo $imv_current_file` [src/imv.c:668]). blik: HAVE the native
  alternative (v0.2 cull); hooks MISSING (O-3 ruled POST-1.0). PROPOSED: REJECT
  `system()`+env for anything core; KEEP the env-var list as the SPEC of "what a script
  needs" for O-3 (blik's `[info] fields` vocabulary already covers
  name/index/path/dims/format/size/mtime/zoom/ rotation/frame - add count, scale mode,
  marks).

## 4. Decoder abstraction (the cleanest thing here)
- Two levels. `struct imv_backend` = name + description + `open_path` / `open_memory`
  returning a tri-state `BACKEND_SUCCESS / BACKEND_BAD_PATH / BACKEND_UNSUPPORTED`
  [src/backend.h:11-48]; backends installed in a fixed fallback order freeimage, libtiff,
  libpng, libjpeg, librsvg, libnsgif, libheif, libjxl [src/main.c:23-51] and tried in that
  order until one succeeds [src/imv.c:1141-1170]; each self-sniffs (libpng checks the 8-byte
  signature [src/backend_libpng.c:138-146]). `imv_source` = a vtable `load_first_frame` /
  `load_next_frame` returning the image + `frametime` ms (0 = still)
  [src/source_private.h:16-24]; loads run on a detached pthread per call and report via
  callback [src/source.c:19-24,55-70]; output normalized to `IMV_ABGR` bitmaps or a vector
  image [src/bitmap.h:4-12]. blik: PARTIAL (JPEG/PNG/GIF/WebP/AVIF-HEIF/SVG through fixed
  crates; animated playback + frame step HAVE; async decode on a pool with a radius-3
  prefetch HAVE; magic-byte sniff MISSING -> v0.8; JXL and RAW-embedded-preview -> v0.9
  "behind the decoder trait" [2026-11-11: both HAVE, JXL 0.6.19, the RAW preview 0.6.84,
  T-053, journal 0294]; full RAW decode POST-1.0). PROPOSED: ADD v0.8 the tri-state probe
  with ordered fallback + magic sniff (ruled); ADD v0.9 the `Source`-style first/next-frame
  trait so JXL/RAW plug in without touching the viewer; KEEP.

## 5. Navigator (playlist)
- Ordered paths + cursor + `last_move_direction` + a `changed` flag [src/navigator.c:30-31];
  `imv_navigator_remove` lands the cursor by the last move direction
  [src/navigator.c:187-220]; `poll_changed` re-stats the current file and reloads when
  `st_mtim` advanced = LIVE RELOAD [src/navigator.c:290-315]; the main loop drains it every
  frame [src/imv.c:1133]. blik: HAVE (list + cursor; cull advances after move). Live reload
  of the shown file: MISSING; the folder watch (inotify) HAVE since 0.6.118 (T-326).
  PROPOSED: KEEP; POST-1.0 the mtime watch (a cheap poll of the CURRENT file only is a fine
  first step there, no inotify needed).

## 6. Title + overlay templates
- Default title `imv - [${imv_current_index}/${imv_file_count}] [${imv_width}x${imv_height}]
  [${imv_scale}%] $imv_current_file [$imv_scaling_mode]` and the same for the overlay
  [src/imv.c:597-604], expanded by `generate_env_text` over the env-var surface
  [src/imv.c:233,1431,1469]. blik: overlay HAVE (`[info] fields`); templated TITLE: MISSING
  (truth table lists no title template). PROPOSED: ADD v0.8 (table stakes, trivially cheap):
  reuse `[info] fields` for the window title. REJECT `$var`/wordexp expansion - blik
  interpolates its own tokens, no shell.

## 7. IPC + slideshow
- `imv-msg <pid> <cmd>` over a per-pid UNIX socket [src/ipc.c:72-80; src/imv_msg.c:17] -> a
  CUSTOM event [src/imv.c:878]. Slideshow: `slideshow` command / `t` / `T` adjust the delay
  [src/imv.c:636,682-683], timed in the main loop [src/imv.c:1243-1249]. blik: slideshow
  HAVE (`s`, `slideshow_secs`, `slideshow_loop`); IPC MISSING (O-3 POST-1.0). PROPOSED: KEEP
  slideshow; POST-1.0 IPC.

## Measured on this rig (2026-09-01; the 2026-08-29 calibrate rows are superseded)
PUBLISHED in BENCHMARKS.md (twelve viewers, N=20 warm / N=10 file-cold): imv 5.0.1 opens the
16 MP JPEG to pixels in 131 ms warm / 140 file-cold (window mapped 64 / 76 - second-fastest
map after qView), next-image 78 ms with `]`, idle 0%, RSS 287 MB. blik: 241 / 263, map 161,
next 42, RSS 469. The 2026-08-29 "next_key NOT VALIDATED" was the harness's fault, not the
key's: `imv FILE` is a ONE-image list, so `]` had nowhere to go; the driver now runs `imv -s
shrink -n FILE DIR` (what `imv-dir` does) and the key was proven in every run. Read: imv is
the no-toolkit reference blik's startup (O-13) has to approach - 67 ms from map to pixels on
both, the 100 ms difference is all before the window.

## Top 3 to steal
1. The two-level decoder abstraction (tri-state probe + ordered fallback + self-sniffed
   magic bytes; a Source vtable for first/next frame + frametime; async decode) -> the v0.8
   sniff + v0.9 decoder trait, near-direct as a Rust trait pair.
2. `BIND_CONFLICTS` at bind time + the `<Ctrl+Meta+Shift+Key>` descriptor grammar (fixed
   modifier order, one canonical spelling) -> blik's key-name grammar and loader validation.
3. One STATE SURFACE driving title, overlay and any future hook (the 11 `imv_*` vars are the
   spec) -> define blik's token vocabulary once; safe `{token}` interpolation, never a
   shell.

## Reject / overkill for blik
Compile-time two-binary backend swap; INI + `$var` wordexp config; `system()`+env as the
file-ops model; the `:` console, live `bind`, and aliases; per-pid socket IPC (until O-3);
GL immediate-mode rendering without a toolkit (blik is on egui/wgpu); the fork/upstream
split itself - do not cite imv as a "maintained" reference until the sr.ht 5.x release is
verified.

## Round 2 (2026-11-14, T-089): the decoders, big pictures and the first paint
Source: reference/imv/ (HEAD 7832b8c, 2025-08-06; no newer commit on 2026-11-14). Licence
MIT-style: LICENSE:1-3. Under D-159 the code may be copied with its notice.
- **JPEG through libturbojpeg's TurboJPEG API, full size, fast DCT** [src/backend_libjpeg.c:93-100
  `tjInitDecompress`, `tjDecompressHeader`; :49-50 `tjDecompress2(..., TJPF_RGBA,
  TJFLAG_FASTDCT)`]. No scaling factor. `TJFLAG_FASTDCT` trades a little accuracy for speed in
  the full-size IDCT; blik passes no such flag (crates/blik-core uses turbojpeg's scaling factor
  for thumbs, jpeg_thumb.rs:266-267, and the default DCT). That is one finding below.
- **JPEG XL through libjxl, one thread** [src/backend_libjxl.c:87-88 `JxlDecoderCreate`,
  events basic info and full image only]: no parallel runner is set, so one core decodes (blik
  uses libjxl with its thread pool, D-168).
- **WebP and the rest through FreeImage** [src/backend_freeimage.c:154-156 `FreeImage_Load`].
- **Big pictures: one texture at full size** [src/canvas.c:306 `glTexImage2D(GL_TEXTURE_RECTANGLE,
  ...)` with the bitmap's width and height]: no tiles, so a picture over the GPU's texture limit
  cannot show.
- **Archives:** none.
- **The first paint:** the source sends its decoded picture as a message [src/imv.c:353
  `source_callback`; src/source.c:45 its own threads], and the canvas uploads the whole bitmap once
  it arrives; no scaled preview first.
- Findings for blik: `TJFLAG_FASTDCT` on blik's full-size JPEG decode, measured before any
  change (T-291).
