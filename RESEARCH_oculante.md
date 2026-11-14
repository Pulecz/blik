# RESEARCH: oculante

> D-159 (2026-10-13): blik is GPL-3.0-or-later (D-129), so this file's "behavior + ideas
> only" guard is superseded where the licence named below allows code reuse: MIT, BSD,
> Apache-2.0, MPL-2.0, LGPL and GPL-2.0-or-later / GPL-3.0-or-later code may be copied with
> its notices; GPL-3.0-only code only per case with the owner. T-089 re-reads the code.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-11-14 (round 2 section, reference/oculante fdc05eb). Changelog: 2026-11-14
round 2 (T-089): turbojpeg, jxl-oxide, WebP, the texture grid and the first paint read from
the clone, licence MIT confirmed; 2026-11-10 colour management flipped to HAVE (0.6.84,
T-052, journal 0292); 2026-10-01 rotate/flip + crop flipped to BUILT (v0.6, journals
0029/0032); 2026-09-01 natural sort flipped to HAVE (v0.5 default); 2026-08-29 written;
2026-08-29 unfrozen (rule change); 2026-08-29 verified pass (unverified claims resolved,
blik status refreshed, measured section added). 2026-09-01 blik memory-budget /
decode-to-fit lines superseded (v0.4.2, journal 0024). Source: reference/oculante/ (behavior
+ ideas only), git master HEAD 9bf06c3 dated 2026-04-06 [git log -1 in the clone]; release
facts from GitHub, accessed 2026-08-29. License: MIT (confirmed at
reference/oculante/LICENSE:1 and reference/oculante/Cargo.toml:19) - described behavior
only, no code copied. Lang: Rust; notan 0.14 framework (glow 0.16 OpenGL draw backend + egui
UI) over glutin + winit 0.30.13 [reference/oculante/Cargo.toml:32-44; Cargo.lock:2989-2991
(glow), 5089-5091 (notan_glow), 5216-5218 (notan_winit), 9668-9669 (winit)]; Wayland-native
through winit's smithay-client-toolkit 0.19.2 / wayland-client 0.31.14 path, X11 also
compiled in [reference/oculante/Cargo.lock:7645-7646, 8894-8895, 9700-9716]. Identity:
"no-nonsense hardware-accelerated image viewer" with analysis + non-destructive editing
tools, Win/Mac/Linux/BSD [reference/oculante/README.md:8-14]. Last release 0.9.2 on
2025-01-12 [https://github.com/woelper/oculante/releases, accessed 2026-08-29]; the
CHANGELOG top entry is 0.9.2 with no later release [reference/oculante/CHANGELOG.md:1-34].
MAINTENANCE MODE: "only accepting bug fixes and minor improvements ... until we complete our
rewrite" on an oculante-next branch [reference/oculante/README.md:1]; the rewrite is a
migration off notan ("practically deprecated", breaks builds on Ubuntu 24.04+/Debian
13/Arch/NetBSD, "fails on GNOME Wayland >=46") toward Bevy
[https://api.github.com/repos/woelper/oculante/issues/746 (opened 2025-11-13, open),
accessed 2026-08-29]. 189 open issues, 1659 stars, pushed_at 2026-08-20
[https://api.github.com/repos/woelper/oculante, accessed 2026-08-29]. ~13.6k lines in src/
[wc -l over reference/oculante/src/*.rs src/ui/*.rs].

## 1. Toolkit + render path
notan draws through its glow (OpenGL) backend; the window comes from notan_winit = glutin +
winit [reference/oculante/Cargo.lock:5089-5091,5216-5218]. The image is uploaded as an
sRGBA8 texture [reference/oculante/src/main.rs:386] and split into a grid of tiles when it
exceeds the GPU max texture size (col/row counts from the limit)
[reference/oculante/src/texture_wrapper.rs:604-625]; mipmaps and linear/nearest min+mag
filters are user settings [reference/oculante/src/settings.rs:72-74;
src/texture_wrapper.rs:249-256]. Window is forced always-on-top at creation and released on
the first update tick (a raise-on-start hack) [reference/oculante/src/main.rs:146,704-706].
blik: HAVE (v0.4.1 egui/eframe 0.36 on wgpu, native Wayland); PARTIAL on huge images - blik
DOWNSCALES anything over max_texture_dimension_2d before upload
[crates/blik/src/main.rs:138-142,574-578], oculante tiles and keeps full resolution.
PROPOSED: REJECT tiling - v0.8 O-8 scaled decode-to-fit covers the viewing case and 1:1
pixel-peeping >8k-pixel images is not a culling need; KEEP the v0.8 nearest/linear filter
toggle by zoom (already ruled) as the only filter control.

## 2. Wayland: the sway 1.12 abort (cause now verified)
The Arch package oculante 0.9.2-1 (built 2025-01-14) aborts on this machine's sway 1.12 with
`[wayland-client error] Attempted to dispatch unknown opcode 0 for wl_shm` (owner-observed;
reproduced by the 2026-08-29 bench harness, see "Measured" below; package data from
[https://archlinux.org/packages/extra/x86_64/oculante/, accessed 2026-08-29] and `pacman -Qi
oculante`). Dependency chain of the 0.9.2 RELEASE: notan 0.12.1 -> notan_winit 0.12.1 ->
winit 0.28.7 -> smithay-client-toolkit 0.16.1 -> wayland-client 0.29.5
[https://raw.githubusercontent.com/woelper/oculante/0.9.2/Cargo.lock lines
4471-4472,4696-4697,6644-6645,7801-7818,8576-8577, accessed 2026-08-29; the installed
/usr/bin/oculante embeds exactly those crate-version path strings (`strings` check)].
Mechanism, read from the wayland-client 0.29.5 crate source (tarball from static.crates.io,
unpacked in the scratchpad, accessed 2026-08-29): the message is printed by the
libwayland-backed dispatcher (`native_lib/proxy.rs:453-458`, compiled under the
`use_system_lib` feature that sctk enables) whenever the generated `from_raw_c` argument
parser returns an error for an event of a KNOWN opcode (`native_lib/proxy.rs:409`, the
`?`) - the wording "unknown opcode" is a misnomer. For `wl_shm.format` (opcode 0, its only
event) the parser converts the uint into the `Format` enum with `from_raw(..).ok_or(())?`
[wayland-scanner-0.29.5/src/c_code_gen.rs:198-204], and the enum comes from the wayland.xml
VENDORED in the crate, which lists 108 shm formats; the system wayland 1.26 lists 148
[wayland-client-0.29.5/wayland.xml vs /usr/share/wayland/wayland.xml, entry counts of `<enum
name="format">`]. A compositor that advertises any format added after that vendored copy
(sway/wlroots advertises every format its renderer supports) makes the first `wl_shm.format`
event unparseable and the client aborts before a window exists. That is why every upstream
thread on this string closes with "update winit/glutin" and no bugfix release: winit #1942
[https://api.github.com/repos/rust-windowing/winit/issues/1942, accessed 2026-08-29],
wayland-rs #357 (kchibisov: needs a breaking release, upgrade winit/glutin)
[https://api.github.com/repos/Smithay/wayland-rs/issues/357/comments, accessed 2026-08-29],
neovide #1776 [https://api.github.com/repos/neovide/neovide/issues/1776/comments, accessed
2026-08-29], alacritty #6622
[https://api.github.com/repos/alacritty/alacritty/issues/6622/comments, accessed
2026-08-29]. No oculante issue names wl_shm or "unknown opcode"; the closest are #649
"doesn't open on Ubuntu 24.04" (closed, a Wayland buffer-scaling error) and #746
[https://api.github.com/search/issues?q=repo:woelper/oculante+wayland, 45 hits, accessed
2026-08-29]. Git master has moved to notan 0.14 -> winit 0.30.13 / sctk 0.19.2 /
wayland-client 0.31.14 [reference/oculante/Cargo.toml:32;
Cargo.lock:7645-7646,8894-8895,9668-9669], so an unreleased git build is expected to start;
the RELEASED binary is 19 months behind that lock. Workaround used by the bench:
`WINIT_UNIX_BACKEND=x11` under Xwayland (measured below). blik: HAVE (v0.4.1 native Wayland,
app_id `blik`, on the eframe 0.36 vendored fork / winit 0.30-era stack). PROPOSED: ADD a
DESIGN risk row "Wayland stack rot" (doc only, no feature slice): a protocol enum the
client's generated code does not know is a hard abort before the window exists, so track
winit/sctk/wayland-client majors and never sit on an old lock; the natural checkpoint is
v1.0 O-7 (drop the egui fork) + the BENCHMARKS re-run.

## 3. Open-to-pixels
The window is created by notan before any image is opened (init runs inside the framework)
[reference/oculante/src/main.rs:150-160,225-241]. Each load spawns a fresh std::thread that
calls the decoder and streams `Frame`s over an mpsc channel; a stop channel cancels a
superseded load (checked between frames) [reference/oculante/src/utils.rs:319-347,365-390];
the UI drains the channel in draw, keeping only the latest frame
[reference/oculante/src/main.rs:812-814]. No neighbor prefetch: the cache is only filled
AFTER an image has been displayed [reference/oculante/src/main.rs:868-872]; cache =
HashMap<path, full DynamicImage> bounded by COUNT (default 30), oldest-inserted eviction
[reference/oculante/src/cache.rs:11-57; src/settings.rs:53,96]; a cache hit clones the whole
image [reference/oculante/src/cache.rs:23-25]. No progressive decode, no embedded-preview
path; EXIF orientation is applied on the loader thread
[reference/oculante/src/utils.rs:409-411; src/image_loader.rs:1047]. A per-file mtime
watcher reloads on change, polled in update [reference/oculante/src/utils.rs:300-316;
src/main.rs:708-714]. Format is sniffed from magic bytes (file-format crate) and overrides a
mismatching extension with a toast [reference/oculante/src/image_loader.rs:57-79]. blik:
HAVE (v0.4.1 open-to-pixels fast path: prefetch radius 3, byte-bounded 512 MiB cache,
in-flight handoff); measured 2026-08-29 at 269 ms open warm vs oculante's 153 (below) - the
gap is the 191 ms wgpu/winit window map, not the decode. PROPOSED: REJECT the count-bounded
whole-image cache (30 x full-res frames is the same unbounded-bytes mistake blik is fixing);
KEEP the v0.8 perf debts as ruled (`[perf] cache_mb` default 256 with derived prefetch
radius, startup cost); ADD v0.8 magic-byte format sniff (ruled) WITH oculante's
extension-mismatch notice - its own 0.9.2 changelog shows the DNG-as-TIFF bug the sniff
prevents [reference/oculante/CHANGELOG.md:6]. [2026-09-01 v0.4.2 SUPERSEDES the radius-3 /
512 MiB mechanism: `[perf] cache_mb` (default 256) caps the cache, the radius is derived
1..8 from it and the current entry's size, neighbours are cached at FIT size
(fast_image_resize), full-res re-decoded on demand when zoomed past fit; headless --selftest
RSS on the 16 MP folder 506 -> 150 MB, windowed numbers pending the next bench - journal
0024]

## 4. Formats and decoders
Extension -> decoder dispatch in one match [reference/oculante/src/image_loader.rs:84-727]:
JPEG via turbojpeg with fallback to image-rs [:684-697]; JXL via jxl-oxide 0.8 (own thread,
animation aware) [:400-407,938-960; Cargo.toml:52]; HEIF/HEIC via libheif-rs behind an
off-by-default `heif` feature with user-tunable libheif security limits [:159-176;
Cargo.toml:58,139; src/settings.rs:213-232]; AVIF via avif-decode (default `avif_native`) or
libavif (`dav1d` feature) [Cargo.toml:47,75,141-142; image_loader.rs:120,210]; SVG via
resvg/usvg/tiny-skia with a user svg_scale [Cargo.toml:55-57; image_loader.rs:273;
settings.rs:69]; RAW (nef/cr2/dng/arw/raf/...) via quickraw - but ONLY the embedded
thumbnail JPEG is exported and shown, the demosaic path is commented out
[reference/oculante/src/image_loader.rs:391-399,784-789]; EXR, DDS, KTX2 (with
basis-universal + wgpu for transcoding), PSD, Krita .kra, DICOM, ICNS, TIFF, animated
GIF/WebP/APNG/JXL, JPEG2000 (`j2k`) [Cargo.toml:47-76;
image_loader.rs:84-118,323,436,446,484,644,704,727]. Folder scan whitelist is a static
extension list [reference/oculante/src/utils.rs:33,644-654]. blik: PARTIAL (v0.4.1:
JPEG/PNG/GIF/WebP/AVIF+HEIF behind the libheif feature/SVG; NOT JXL, RAW,
TIFF-beyond-image-crate, PSD, EXR). PROPOSED: ADD v0.9 JXL via jxl-oxide (ruled; oculante
proves jxl-oxide handles stills + animation without a C dep); ADD v0.9 RAW = embedded
preview first (ruled, spike S7 gates crate/size gate/orientation) - oculante's "RAW support"
IS that tier, quickraw thumbnail only, demosaic never shipped; REJECT
EXR/DDS/KTX2/DICOM/PSD/KRA (not a culling audience).

## 5. Color management None. JXL is asked to render to sRGB perceptual (jxl-oxide, lcms2 via
the `jxlcms` feature) [reference/oculante/src/image_loader.rs:941-944; Cargo.toml:137,146];
HEIF is decoded straight to RGBA [image_loader.rs:176]; nothing reads ICC profiles elsewhere
(grep icc/lcms in src: only the JXL line). Open issue #771 asks for the Wayland
color-management protocol [search API above]. blik: HAVE (0.6.84, T-052, journal 0292: a
profile that is not sRGB, ICC or a HEIF / AVIF colour tag, is converted to sRGB at decode
through moxcms in the viewer and the grid; `[view] colour_management`); nothing to steal
here.

## 6. Idle behavior
Lazy loop on every platform: update+draw run only on winit events or an explicit
request_frame; `force_redraw` in config flips it to continuous
[reference/oculante/src/main.rs:75-98,124; src/settings.rs:47,93]. notan_winit implements
lazy as ControlFlow::Wait and request_frame as window.request_redraw; no timer wake
[https://docs.rs/crate/notan_winit/0.14.0/source/src/backend.rs lines ~243-298, accessed
2026-08-29]. Frames are re-requested while an animation plays (`redraw` flag), while the
info panel waits for metadata, after a view reset, and CONTINUOUSLY in `-l` network mode
[reference/oculante/src/main.rs:759-762,953-958,1040-1043,1179,1296-1298]. Consequences: the
0.8 s mtime poll and the every-5 s settings autosave sit inside update, so they only tick
while events flow [reference/oculante/src/main.rs:708-729]; the top-bar spinner is what
keeps frames coming during a decode [reference/oculante/src/ui/top_bar.rs:264-266] -
verified wake path: notan_egui sets `needs_repaint` when any egui viewport output has a zero
`repaint_delay` (which egui's Spinner requests) and then calls `request_frame` in
`post_frame` when the window is in lazy mode
[https://docs.rs/crate/notan_egui/0.14.0/source/src/plugin.rs lines ~53-74 and ~356-360,
accessed 2026-08-29]. blik: HAVE (v0.4.1 reactive repaint; decode threads wake the UI via
request_repaint [crates/blik/src/main.rs:136-147]; measured 0% idle + 0% occluded CPU
2026-08-29, oculante also 0% idle under Xwayland). PROPOSED: REJECT timers-in-update and the
5 s autosave (a write every 5 s of mouse motion is a smell); KEEP blik's explicit wake
callbacks.

## 7. Keyboard model + config
Config = JSON: `config.json` under dirs::data_local_dir()/oculante (~/.local/share/oculante
on Linux) with legacy migration, plus `config_volatile.json` for favourites, recents (cap
12), window geometry, last dir, folder bookmarks, encoder options
[reference/oculante/src/settings.rs:20-24,126-154,159-166,197-219]. Shortcuts = map from an
action enum (44 actions) to a SET of key-name strings, serialized into the same JSON and
editable in the settings UI [reference/oculante/src/shortcuts.rs:9-50,102-141]. Matching
rules: exact count of keys down must equal the binding size, modifiers checked by name, an
explicit allowlist of REPEATING actions (next/prev/pan/zoom) reads the held-keys set while
everything else fires on press only, and all bindings are suppressed while an egui text
field has focus [reference/oculante/src/shortcuts.rs:166-257; src/main.rs:1155]. Defaults:
arrows next/prev, Home/End, 1-5 fixed zoom, [ ] lossless JPEG rotate, I info, E edit,
R/G/B/A/U/C channel solo, Shift+C compare-next, Delete trash, Shift+Delete clear, Z zen
[reference/oculante/src/shortcuts.rs:105-141]. Ctrl+wheel = next/prev, wheel =
cursor-anchored zoom [reference/oculante/src/main.rs:626-656]. Bench note: the 0.9.2 binary
ignores synthetic `wtype` key events and only reacts to uinput keys (winit 0.28 under
Xwayland) - see "Measured". blik: HAVE (v0.4.1 TOML at $XDG_CONFIG_HOME/blik/config.toml,
`[keys]` tables rebind everything, typos warned; auto-repeat for movement keys only, never
for cull). PROPOSED: REJECT JSON + set-of-key-names and the in-app shortcut editor; KEEP -
the repeat allowlist idea is already blik's rule. Recents / last dir / folder bookmarks are
v0.8 table stakes (recent dirs, resume last session) as ruled, but from TOML state, not a
volatile JSON.

## 8. Cull features
Delete key = move to trash via the `trash` crate with NO confirmation (comment says "needs
confirmation"), then the scrubber drops the entry and advances in the last travel direction
[reference/oculante/src/main.rs:551-553; src/utils.rs:572-592; src/scrubber.rs:70-85].
Shift+Delete only unloads the view [reference/oculante/src/shortcuts.rs:133]. No
move/copy-to-folder, no marks, no undo, no ratings. Favourite images + folder bookmarks are
plain sets in volatile settings [reference/oculante/src/settings.rs:160,164]. COMPARE: a
sorted list of paths each carrying its own ImageGeometry; Shift+C cycles and restores that
geometry, so zoom/pan is preserved per compared image; items are added from the info panel
[reference/oculante/src/comparelist.rs:8-56; src/main.rs:1336-1348;
src/ui/info_ui.rs:199-238]. `keep_view` config = do not reset zoom/pan on image change
[reference/oculante/src/settings.rs:50-51; src/main.rs:865-866]. blik: HAVE for cull (v0.2+
superset: bare 1-9 move / shift+1-9 copy to `[targets]`, marks, batch, single-level
exact-position undo, XDG trash, arm-lock `c`); COMPARE: MISSING (v0.9 compare view ruled:
2-up linked zoom/pan, active + reference pane; N<=4 tiles post-1.0). PROPOSED: ADD with v0.9
compare view a `keep` scale mode (hold zoom/pan across images = oculante's `keep_view`, one
flag on the view state) as the zero-chrome riffle-compare; the geometry-carrying compare
item is the ingredient for the v0.9 "reference pane keeps its own geometry" half; REJECT
oculante's info-panel compare list UI. Favourites/flags = POST-1.0 persistent marks (ruled).

## 9. Edit stack
EditState holds two ordered stacks: image ops (whole-image: Blur, Resize, Crop,
CropPerspective, Rotate, ColorConverter, Flip, ChromaticAberration, LUT, Filter3x3,
ScaleImageMinMax) and pixel ops (everything else: Brightness, Exposure, Contrast, HSV,
Desaturate, Posterize, GradientMap, Invert, ChannelSwap, Mult/Add/Fill, Expression, Noise,
...) [reference/oculante/src/image_editing.rs:33-51,166-213,284-300]. Apply order: image ops
are re-run over the source only when they change (cached as result_image_op), then ALL
active pixel ops run in a single rayon pass per pixel in f32 (result_pixel_op)
[reference/oculante/src/ui/edit_ui.rs:537-570; src/image_editing.rs:1699-1730]. Each stack
item has an active toggle [reference/oculante/src/ui/edit_ui.rs:569]. Persistence: JSON
sidecar `<image>.oculante`, or a folder-wide `.oculante` applied to every image in the
folder, auto-loaded with a toast; `keep_edits` carries the stack to the next image (flipbook
grading) [reference/oculante/src/main.rs:879-945; src/settings.rs:58-59]. Export = encode
result_pixel_op with per-format encoder options (jpg q75, webp, png level, bmp) and EXIF
carried by img-parts [reference/oculante/src/ui/edit_ui.rs:463-482; src/settings.rs:176-183;
Cargo.toml:104]. Paint strokes with brushes live in the same struct
[reference/oculante/src/image_editing.rs:40-47]. LOSSLESS JPEG rotate/flip: turbojpeg
transform written back in place, crop snapped to MCU bounds, then cache cleared and the file
reloaded [reference/oculante/src/image_editing.rs:1824-1856; src/main.rs:483-495;
src/ui/edit_ui.rs:870-897]. blik: PARTIAL (2026-10-01: rotate/flip write-back BUILT v0.6
journal 0029, MCU-snapped lossless crop BUILT v0.6 journal 0032 - both exactly the turbojpeg
path proposed here, with evict-then-reload; resize / single convert still MISSING, later
v0.6.x; v0.7 CLI batch). PROPOSED: ADD v0.6 the turbojpeg lossless transform path for
rotate/flip and MCU-aligned crop [DONE v0.6] (it is the "lossless for JPEG where possible"
line, proven here, including the evict-then-reload step); REJECT the filter/pixel stacks,
LUTs, painting, expression ops (raster editing is REJECTED by design) and the `.oculante`
sidecars (per-file sidecars written by blik are REJECTED by design); light color adjustments
are POST-1.0 as ruled.

## 10. Gallery / thumbnails / navigation
No standalone gallery: thumbnails exist only inside the file-browser modal, laid out by rows
in an egui ScrollArea::show_rows (visible rows only), 120x90 center-cropped, list view
optional [reference/oculante/src/filebrowser.rs:477-500; src/thumbnails.rs:1-2,110-140].
On-disk cache: PNGs in dirs::cache_dir()/oculante/thumbnails named hash(path)_filesize - NOT
the freedesktop spec, no mtime check [reference/oculante/src/thumbnails.rs:69-89].
Generation spawns one thread PER request that sleep-polls a mutex counter until fewer than 4
are running, and decodes the FULL image through the normal loader
[reference/oculante/src/thumbnails.rs:3,46-61,98-99]. Navigation: Scrubber = sorted Vec of
the folder (natural sort, wrap on by default), rebuilt from read_dir; multiple CLI paths or
dropped files become a fixed collection [reference/oculante/src/scrubber.rs:14-33,110-145;
src/main.rs:242-258; src/settings.rs:57,99]. `-s` reads an image from stdin; `-l PORT` runs
a TCP listener that displays pushed image bytes [reference/oculante/src/main.rs:172-184;
src/net.rs:33-40]. blik: HAVE grid (v0.3 virtualized, Thumbnailer worker pool `[perf]
thumb_workers` 6, in-memory 256 MiB thumb cache); on-disk cache = O-4 v0.8; natural sort
HAVE (v0.5 `[view] sort = "natural"`, the default, as oculante's). PROPOSED: REJECT the
private hash-keyed cache (O-4 is freedesktop) and the thread-per-request sleep-poll pool;
REJECT `-s` stdin image and `-l` TCP push (no culling use; list-from-stdin, if ever, belongs
with the POST-1.0 recursive/adjacent loads); dropped files = v0.8 drag-in to open (ruled),
fixed collections beyond that: REJECT.

## 11. Analysis panel (context only)
Info mode computes histograms, transparent-pixel and unique-color counts on a thread, offers
a pixel picker and channel-solo views (unpremultiplied alpha inspection is a README selling
point) [reference/oculante/src/utils.rs:113-117,724-731; src/shortcuts.rs:111-116;
README.md:52-56]. blik: MISSING (v0.4.1 `i` overlay =
name/index/path/dims/format/size/mtime/zoom/rotation/frame). PROPOSED: REJECT (not a culling
tool; the `i` overlay covers the metadata half, histograms are raster-editor territory).

## Measured on this rig (2026-08-29)
Source: bench/results/2026-08-29-desktop.md, harness bench/bench.py at 4315d80; full method
in BENCHMARKS.md (being written). Rig: Ryzen 9 9950X3D, DP-1 3440x1440@175Hz, sway 1.12,
mesa 26.2.1, kernel 7.1.11, governor powersave. Image: one 16 MP JPEG (4592x3448, 8.6 MiB) +
its name-order neighbour; warm = file read once before spawn, file-cold = page cache dropped
for the two files only. Method: external screen probe (grim 96x96 region every ~14 ms);
window-mapped = sway tree node; open-to-pixels = image content in two regions for two
samples; next-image = uinput key tap -> content change after a 1500 ms dwell; idle CPU =
/proc/pid/stat over 5 s; RSS = VmRSS (N=3). Fairness: private config dir, fit-to-window,
overlays off where a flag exists, lone window tiled to 3440x1416, round-robin, run 0 (first
run) excluded.

| viewer | version | mapped warm | open warm | open cold | next warm | idle CPU | RSS MB |
|---|---|---|---|---|---|---|---|
| oculante | 0.9.2 | 63 | 153 | 179 | 87 | 0 | 337 |
| blik | 0.4.1 | 191 | 269 | 300 | 40 | 0 | 498 |

Units ms; warm N=20, cold N=10; idle/RSS N=3. Oculante facts from the run: (1) it ABORTS on
native Wayland (`unknown opcode 0 for wl_shm`, winit 0.28 - cause in sec 2), so the row was
taken under Xwayland with `WINIT_UNIX_BACKEND=x11`; an X11-client number on a Wayland
desktop is not the same thing as the other rows' native paths. (2) It ignores `wtype`
synthetic keys and only takes uinput (python-evdev) key events - the harness's uinput path
was proven on it. (3) Fastest window map of the seven viewers measured (63 ms) and
third-fastest open-to-pixels (after feh 118 and swayimg 139), despite no prefetch:
single-image open is decode-bound, and turbojpeg + a GL context beat blik's wgpu init by 116
ms on the map alone. (4) Next-image 87 ms is the cost of NO neighbour prefetch (blik 40,
swayimg 40, nomacs 40, Loupe 37). (5) RSS 337 MB with one image shown = count-bounded
full-res cache + GL. Caveats: probe overhead is +24 ms median / +30 ms p95 against blik's
own first-paint stamp and is identical for every viewer, so subtract nothing; N=20 warm /
N=10 cold; all rows sorted by open warm in the results file. See BENCHMARKS.md for the
seven-viewer table and the calibrate-only rows (imv, qView, Geeqie, pqiv, nsxiv).

## Architecture notes (mechanism only)
- One process, one UI thread (notan lazy loop) + short-lived decode threads; ALL
  cross-thread traffic is four mpsc channels (frames, messages/toasts, load requests,
  extended info) polled in update/draw [reference/oculante/src/appstate.rs:65-69;
  src/main.rs:764-794,801-814]. Cancellation = a stop channel the loader polls between
  frames [reference/oculante/src/utils.rs:386-389].
- A `Frame` enum tags what arrived (Still / Animation(delay) / AnimationStart / EditResult /
  CompareResult(geometry) / ImageCollectionMember) and the receiver decides reset-view vs
  keep-geometry per tag [reference/oculante/src/utils.rs:463-478; src/main.rs:860-970].
  Animation timing = the loader thread sleeping per frame delay, then looping the cached
  frames up to 500 times [reference/oculante/src/utils.rs:392-434].
- Edits are a pure function of (source image, two op stacks); the two-tier cache means a
  slider on a pixel op never re-runs a blur/resize
  [reference/oculante/src/ui/edit_ui.rs:537-570].
- Config is loaded TWICE: once before window creation (vsync, lazy, decorations, min size,
  libheif limits must precede the context) and again into state
  [reference/oculante/src/main.rs:107-145].

## Top 3 to steal (mechanism, not code)
1. Lossless JPEG rotate/flip via turbojpeg transform-in-place with MCU-snapped crop, then
   evict + reload [reference/oculante/src/image_editing.rs:1824-1856] - fills the v0.6
   "rotate/flip write-back, lossless for JPEG" slice.
2. Magic-byte format sniff that overrides a wrong extension and tells the user
   [reference/oculante/src/image_loader.rs:57-79] - one crate, the v0.8 sniff as ruled,
   kills a class of "won't open" reports.
3. `keep_view` + geometry-carrying compare items [reference/oculante/src/settings.rs:50-51;
   src/comparelist.rs:8-56] - the cheapest side-by-side substitute for a keyboard culler
   (flip candidates at identical zoom/pan) and the per-pane geometry the v0.9 compare view
   needs.

## Reject / overkill for blik
- notan/glow stack and the whole 0.9.2 dependency vintage: maintenance mode, Bevy rewrite
  pending, Arch binary aborts on current sway because its vendored protocol enum is five
  years stale [identity block, sec 2].
- Filter/paint edit stack, JSON sidecars, LUTs, expression ops, KTX2/DDS/EXR/DICOM/PSD
  decoders, TCP push mode, histogram panel [sections 4, 9, 10, 11].
- Count-bounded whole-image cache with no prefetch (87 ms next vs 40 measured);
  thread-per-thumbnail sleep-poll pool; private hash-keyed thumbnail cache [sections 3, 10,
  Measured].
- JSON config with key-name sets; always-on-top startup hack; 5 s autosave inside the frame
  loop [sections 1, 6, 7].

## Round 2 (2026-11-14, T-089): the decoders, big pictures and the first paint
Source: reference/oculante/ (HEAD fdc05eb, 2026-10-29). Licence MIT: LICENSE, Cargo.toml:19.
Under D-159 the code may be copied with its notice.
- **JPEG through libturbojpeg, full size, image crate as the fallback** [src/image_loader.rs:684-698;
  `load_jpeg_turbojpeg` :1077-1092: `read_header`, then `decompress` into RGB at the full width and
  height]. turbojpeg is a default feature (`turbo`, Cargo.toml:133-134). No scaling factor is passed,
  so no scaled first paint and no progressive display.
- **JPEG XL through jxl-oxide 0.8, pure Rust** [Cargo.toml:52; image_loader.rs:400-406 on its own
  thread, `load_jxl` :938-963]: `request_color_encoding(srgb)` before the render (:943-944), so the
  picture comes out sRGB; animation from the header's ticks (:947-957). blik took libjxl instead
  (S20: 10x, D-168).
- **WebP two ways** [image_loader.rs:446-470]: a still picture through the image crate's pure-Rust
  decoder (`WebPDecoder::has_animation` false); an animated one through `webp-animation` 0.9 with
  libwebp linked statically (Cargo.toml:74, `features = ["static"]`).
- **Big pictures as a grid of textures** [src/texture_wrapper.rs:604-609]: columns and rows of at
  most the GPU's `max_texture_size`; mipmaps only under 8192 x 8192 pixels (`MAX_PIXEL_COUNT`,
  :579, :593-601). The full-size pixels stay on the GPU, as in Emulsion.
- **SVG at twice its size** [image_loader.rs:274-308, `render_scale = 2.`, resvg 0.46].
- **Archives:** zip only to read a Krita file's merged picture [image_loader.rs:1066-1073
  `load_kra`, zip 8.5]; no comic books.
- **The first paint:** each loader sends frames over a channel from its own thread (`Frame::new_still`,
  :396, :455); RAW files show their embedded thumbnail (`quickraw` `export_thumbnail_data`, :786-788),
  which blik does too (T-053).
- Findings for blik: none new. jxl-oxide's `request_color_encoding` is the pure-Rust route if
  libjxl ever goes (D-168 keeps libjxl).
