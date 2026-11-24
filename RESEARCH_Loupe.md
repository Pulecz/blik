# RESEARCH: Loupe

> D-159 (2026-10-13): blik is GPL-3.0-or-later (D-129), so this file's "behavior + ideas
> only" guard is superseded where the licence named below allows code reuse: MIT, BSD,
> Apache-2.0, MPL-2.0, LGPL and GPL-2.0-or-later / GPL-3.0-or-later code may be copied with
> its notices; GPL-3.0-only code only per case with the owner. T-089 re-reads the code.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-10-13. Changelog: 2026-11-24 the folder watch flipped to HAVE (T-326);
2026-11-11 RAW previews flipped to HAVE (0.6.84, T-053, journal 0294); 2026-11-10 colour
management flipped to HAVE (0.6.84, T-052, journal 0292); 2026-10-13 round 2 (T-081, T-085,
D-159): tiles and the JPEG decoder, code read; 2026-09-16 rotate/flip write-back flipped
(v0.6, journal 0029); 2026-09-01 natural sort flipped to HAVE (v0.5 default); 2026-08-29
written; 2026-08-29 unfrozen (rule change); 2026-08-29 verified pass (unverified claims
resolved, blik status refreshed, measured section added). 2026-09-01 blik memory-budget /
decode-to-fit lines superseded (v0.4.2, journal 0024). Source: reference/loupe/ (GNOME Image
Viewer) + reference/glycin/ (its sandboxed decoder library, sec 10) (behavior + ideas only);
GitLab API for issue counts, accessed 2026-08-29. Clone HEADs: loupe 6f7ef1c (2026-08-28,
tree = 51.0.0-beta [reference/loupe/Cargo.toml:3]); glycin 9f567d2 (2026-08-21, workspace
2.2.0-beta.1 [reference/glycin/Cargo.toml:2]). License: Loupe GPL-3.0-or-later (confirmed at
reference/loupe/Cargo.toml:6, reference/loupe/COPYING.md:1-3); glycin MPL-2.0 OR
LGPL-2.1-or-later (reference/glycin/Cargo.toml:5) - described behavior only, no code copied.
Lang: Rust 2024 / rust 1.93 [reference/loupe/Cargo.toml:4-5], GTK4 >= 4.16 + libadwaita >=
1.8 + libseccomp [reference/loupe/meson.build:14-18]; Wayland-native via GTK4 (ashpd
gtk4_wayland default [reference/loupe/Cargo.toml:22-26]); X11 is an opt-in meson/cargo
feature [reference/loupe/meson.build:21, src/meson.build:8-10, Cargo.toml:13]. Identity:
GNOME's default single-image viewer (app id org.gnome.Loupe
[reference/loupe/src/config.rs:18]) for the GNOME desktop user; no organizer ambitions.
Latest stable 50.0 (2026-03-13), 51.beta 2026-07-31 [reference/loupe/NEWS:1,18]; last commit
2026-08-28 (git log in clone); cadence = a GNOME alpha/beta/rc/stable every ~4 weeks (49.0
2025-09-12 -> 50.0 2026-03-13 -> 51.beta 2026-07-31 [reference/loupe/NEWS:1-80]). Issues: 82
open / 522 closed [https://gitlab.gnome.org/api/v4/projects/GNOME%2Floupe/issues_statistics,
accessed 2026-08-29]. Actively maintained, single lead author (Sophie Herold, copyright
headers). Arch ships loupe 50.0-1 (the version benchmarked below).

## 1. Render path
Custom widget LpImage; snapshot() builds a gsk node tree: background rect, translate by
scroll adjustments, rotate/mirror transform, then the frame buffer appends tiles as scaled
textures [reference/loupe/src/widgets/image/rendering.rs:61-149,
src/decoder/tiling.rs:95-118]. Filter: Nearest when zoom >= 1 ("show pixels"), Trilinear
(mipmaps, anti-moire) when zoom < 1, Linear for SVG
[reference/loupe/src/widgets/image/rendering.rs:76-85]. No direct GL/Vulkan: whatever gsk
renderer GTK picks. Raster images are ONE tile at zoom level 1
[reference/loupe/src/decoder/formats/glycin_proxy.rs:120-127]; the tiling machinery
(MIN_TILE_SIZE 500, tile = max(500, viewport))
[reference/loupe/src/decoder/tiling.rs:40,284-285] is exercised only by SVG re-render at
zoom [reference/loupe/src/decoder/formats/svg.rs:107-153]. Zoom and rotation are 200 ms
libadwaita animations, max zoom 20x [reference/loupe/src/widgets/image.rs:86,88,113].
Pixel-snapping of the image origin to physical pixels, skipped during animation
[reference/loupe/src/widgets/image/rendering.rs:305-325, 358-375]. blik: HAVE (v0.4.1
once-uploaded texture + view transform; the nearest/linear filter toggle by zoom is ruled
v0.8). PROPOSED: ADD v0.8 - ship the v0.8 filter toggle with Loupe's rule as its default
(nearest at >= 100%, linear/mipmapped below), manual override on top.

## 2. Open-to-pixels
Window is presented on activate/open before any decode
[reference/loupe/src/application.rs:85-93]; the previous image's textures stay on screen
until the new frame arrives [reference/loupe/src/widgets/image/loading.rs:340-347,
src/widgets/image/rendering.rs:286-295]. Decode = glycin Loader with
apply_transformations(false) (Loupe applies EXIF orientation in the gsk transform itself)
[reference/loupe/src/decoder.rs:159-160]; metadata/dimensions arrive first, then one
full-size frame [reference/loupe/src/decoder/formats/glycin_proxy.rs:64-77,120-127]. NO
scaled-to-fit decode for raster, NO embedded-preview or progressive path: FrameRequest.scale
is used only by the SVG driver [reference/loupe/src/decoder/formats/svg.rs:128-129,195-196].
Neighbors: BUFFER = 2 pages each side kept alive in the carousel
[reference/loupe/src/widgets/image_view.rs:52,611]. Initial window size = image scaled to
occupy 40% of monitor area (80% on <= 1280x1024), never upscaled
[reference/loupe/src/widgets/image/rendering.rs:168-207, src/widgets/image.rs:122-128].
blik: HAVE (v0.4.1 prefetch radius 3 + in-flight handoff; measured 2026-08-29 open warm 269
ms vs Loupe 248, next 40 vs 37 - see Measured). PROPOSED: KEEP - the v0.8 perf debts
(startup 191 ms map, O-8 scaled decode-to-fit, `[perf] cache_mb`) already cover the gap;
note that Loupe reaches 248 ms with a FULL-SIZE out-of-process decode and 2-per-side
buffering, so blik's 21 ms deficit is not the decoder and its 498 MB vs 271 MB RSS is the
radius-3 full-res prefetch the v0.8 cache_mb ruling addresses. ADD v0.8 (test only):
"previous frame stays visible until the next decode lands" as an explicit assertion if blik
ever shows a blank between images. [2026-09-01 v0.4.2 SUPERSEDES the radius-3 / 512 MiB
mechanism: `[perf] cache_mb` (default 256) caps the cache, the radius is derived 1..8 from
it and the current entry's size, neighbours are cached at FIT size (fast_image_resize),
full-res re-decoded on demand when zoomed past fit; headless --selftest RSS on the 16 MP
folder 506 -> 150 MB, windowed numbers pending the next bench - journal 0024]

## 3. Formats (via glycin loaders, all out-of-process) image-rs loader: image 0.25.10 with
bmp, dds, exr, farbfeld, gif, hdr, ico, jpeg (zune-jpeg 0.5.11 forced newer, lock 0.5.15),
png, pnm, qoi, tga, tiff, webp + JPEG 2000 via hayro-jpeg2000 0.3.2 (lock 0.3.5) + xbm/xpm
via image-extras 0.1.1 [reference/glycin/glycin-loaders/glycin-image-rs/Cargo.toml:27-51,
reference/glycin/Cargo.toml:106-108,
reference/glycin/Cargo.lock:1476-1477,1541-1542,3383-3384]. HEIF/AVIF: libheif-rs 2.7.0
(feature v1_20) over libheif-sys 5.3.0+1.23.0
[reference/glycin/glycin-loaders/glycin-heif/Cargo.toml:20-22,
reference/glycin/Cargo.lock:1778-1779,1791-1792]. JXL: jpegxl-rs 0.14.0 = libjxl bindings
(lock 0.14.0+libjxl-0.11.2, jpegxl-sys 0.12.1+libjxl-0.11.2), NOT jxl-oxide - jxl-oxide
appears nowhere in either Cargo.lock
[reference/glycin/glycin-loaders/glycin-jxl/Cargo.toml:21-22,
reference/glycin/Cargo.lock:1657-1658,1670-1671; grep of both lock files empty]. RAW:
libopenraw 0.4.0-alpha.12 (pinned exact)
[reference/glycin/glycin-loaders/glycin-raw/Cargo.toml:20,
reference/glycin/Cargo.lock:1820-1821]. SVG: librsvg-rebind 0.3.0
[reference/glycin/glycin-loaders/glycin-svg/Cargo.toml:22, Cargo.lock:1846-1847]. Mime sniff
on the client via gio content_type_guess over head bytes, extension fallback for
tiff/xml/gzip/text ambiguity [reference/glycin/glycin-core/src/api/common.rs:430-472];
loader chosen by conf-file magic-byte Identifiers
[reference/glycin/glycin-loaders/glycin-image-rs/glycin-image-rs.conf:1-4]. Loupe itself
pins glycin 4.0.0-beta (lock 4.0.0-beta.1) with the gdk4 feature
[reference/loupe/Cargo.toml:34, reference/loupe/Cargo.lock:948-949]. blik: PARTIAL (v0.4.1
JPEG/PNG/GIF/WebP/AVIF-HEIF via libheif feature/SVG; JXL HAVE since 0.6.19 (T-040); RAW HAVE
by its embedded preview (0.6.84, T-053, journal 0294)). PROPOSED: KEEP the v0.9 rulings (JXL
via jxl-oxide; RAW = embedded preview first, spike S7). Data point for S7 and the JXL work:
glycin chose libjxl bindings over jxl-oxide, so there is no in-tree evidence either way on
jxl-oxide speed - measure it in the v0.9 slice; libopenraw is a second RAW crate candidate
(with rawloader/quickraw) for the POST-1.0 full decode behind the decoder trait.

## 4. Color management glycin client converts ICC-tagged frames to sRGB with moxcms 0.8.1
(workspace dep, `in_place` feature) in a blocking task, multi-threaded over
available_parallelism [reference/glycin/Cargo.toml:116,
reference/glycin/glycin-core/Cargo.toml:83, reference/glycin/Cargo.lock:1978-1979,
reference/glycin/glycin-core/src/api/loader.rs:803-817, glycin-core/src/icc.rs:46-58,83-88].
Transform shape: source profile parsed from the embedded bytes, target = moxcms sRGB for >2
channels or gray with gamma 2.2 for 1-2 channels, a separate in-place transform per channel
type (u8 / u16 / f32; f16 unreachable) [reference/glycin/glycin-core/src/icc.rs:46-82]. CICP
(HDR/wide-gamut tags) is passed through as a gdk ColorState instead of being converted, and
CICP wins over ICC when the loader marks that preference or no ICC is present
[reference/glycin/glycin-core/src/api/loader.rs:794-802,754-768]; conversion can be disabled
per Loader (`color_convert_icc_srgb`, default true; added 2.2.beta)
[reference/glycin/glycin-core/src/api/loader.rs:129-134, reference/glycin/NEWS:58]. Loupe
itself depends on moxcms 0.8.1 only to parse and DISPLAY the ICC description / a generated
CICP description in properties [reference/loupe/Cargo.toml:44,
reference/loupe/Cargo.lock:1729-1730, reference/loupe/src/metadata.rs:92-102,458-494,
src/widgets/properties_view.rs:101-103]. No display-profile / lcms2 anywhere in either tree
(grep lcms empty). blik: HAVE (0.6.84, T-052, journal 0292: a profile that is not sRGB, ICC
or a HEIF / AVIF colour tag, is converted to sRGB at decode through moxcms in the viewer and
the grid; `[view] colour_management`). [2026-11-10: built as ruled, DESIGN 30; the proposal
below was its reference] PROPOSED: ADD v0.9 exactly as ruled, using glycin's shape as the
reference: moxcms 0.8.x with `in_place`, one transform per channel type, gray target for 1-2
channel images, run off the paint thread; treat CICP-only images as "untagged = sRGB" for
v0.9 (glycin passes them through, blik has no color-state-aware renderer). A display profile
is not ruled and not proposed here.

## 5. Idle behavior
Event-driven GTK; the only frame-clock tick callback is installed for animated images and
self-suspends when unmapped [reference/loupe/src/widgets/image/loading.rs:130-143,158-190];
overlay controls auto-hide via a one-shot timeout
[reference/loupe/src/widgets/image_window/controls.rs:92]. Frame timing subtracts
accumulated delay to avoid drift [reference/loupe/src/widgets/image/loading.rs:175-186,
NEWS:14]. Measured 2026-08-29: 0% idle CPU, same as blik (see Measured). blik: HAVE (v0.4.1
reactive repaint, 0% idle + 0% occluded, confirmed by the 2026-08-29 bench). PROPOSED: ADD
v0.8 (perf-debt class) - the drift correction for GIF/WebP frame scheduling, only after a
measurement shows blik's Frames model accumulates delay; no slice claims it today.

## 6. Keyboard model + config
Bindings are hard-coded per action
[reference/loupe/src/widgets/image_window/actions.rs:300-376]: Home/End first/last, Ctrl+R /
Ctrl+Shift+R rotate, minus/plus zoom, 0 best-fit, 1/2/3 = 100/200/300%, Ctrl+O open, Ctrl+P
print, F11 fullscreen, Esc leave, Delete trash, Shift+Delete permanent, F9 or Alt+Return
properties, F5 reload, e edit; Left/Right and PageUp/PageDown navigate, Ctrl+arrows pan
[reference/loupe/src/widgets/window.rs:342-350,373,388]. No user keymap, no config file: the
only gsetting is show-properties [reference/loupe/data/org.gnome.Loupe.gschema.xml.in:4].
blik: HAVE (v0.4.1 TOML `[keys]` tables rebind everything, applied in file order). PROPOSED:
KEEP - nothing to take; note Loupe's digit keys mean zoom presets, blik's bare 1-9 are cull
slots (documented divergence).

## 7. Cull / file ops
Delete = gio trash with an Undo toast that restores via untrash
[reference/loupe/src/widgets/image_window.rs:620-659]; Shift+Delete = permanent, AlertDialog
confirm [reference/loupe/src/widgets/image_window.rs:674-717]; trash falls back to
permanent-with-confirm when the backend says NotSupported
[reference/loupe/src/widgets/image_window.rs:661-663]. No marks, ratings, move/copy,
targets, batch. File list: gio enumerate_children (name, fast-content-type, is-hidden,
display-name), keep content types starting image/ and not hidden
[reference/loupe/src/file_model.rs:198-250]; sort by glib FilenameCollationKey per path
segment with a per-segment cache (1 ms/query on SMB)
[reference/loupe/src/file_model.rs:36-102]; directory monitor with WATCH_MOVES
[reference/loupe/src/file_model.rs:178-189]; per-file monitor reloads on edit/rename/replace
and flags deletion [reference/loupe/src/widgets/image/loading.rs:57-75,215-277]. blik: HAVE
(v0.2 trash + single-level undo + move/copy to `[targets]` + marks + batch; v0.4.1).
PROPOSED: KEEP (blik is a superset); the modal confirm on Shift+Delete is the opposite of
blik's locked no-modal decision. The directory monitor = HAVE (0.6.118, T-326, `[files]
watch`); the per-file reload on an edit MISSING. Natural sort = HAVE (v0.5 default `[view]
sort = "natural"`, ASCII-folding
comparator, no collation).

## 8. Edit stack
Operations = Clip (crop), MirrorHorizontally, MirrorVertically, Rotate 90/270
[reference/loupe/src/widgets/edit/crop.rs:235-264,
reference/glycin/glycin-common/src/operations.rs:12-16]. Preview is applied as gsk
render-node transforms on the live texture (clip, mirror by scale -1, rotate around center),
so the preview costs no re-decode [reference/loupe/src/editing/preview.rs:73-172].
Write-back via glycin Editor apply_sparse: the editor process returns either Sparse byte
changes (e.g. orientation tag) applied in place, or a Complete rewrite
[reference/loupe/src/editing.rs:60-79,
reference/glycin/glycin-core/src/api/editor.rs:233-243,398-407,421]. Editability gated on
the loader conf advertising Clip+MirrorHorizontally+Rotate
[reference/loupe/src/widgets/edit_window.rs:484-488, src/widgets/image/loading.rs:296-310];
jpeg and png editors advertise all four
[reference/glycin/glycin-loaders/glycin-image-rs/glycin-image-rs.conf:6-8,29-31]. Save-as or
trash-and-replace original [reference/loupe/NEWS:74]. blik: PARTIAL (2026-09-16: rotate/flip
write-back BUILT v0.6 - turbojpeg lossless transform + in-place EXIF Orientation reset, PNG
re-encode, spike S8 + journal 0029; crop / resize / convert still MISSING, later v0.6.x
slices). PROPOSED: ADD v0.6 the two ideas: preview = view transform only (no pixel work
until save; blik's view rotate is already that), and a "sparse vs complete" split so
orientation-only edits are a tag rewrite (lossless) while crop/resize rewrite the file -
blik's rotate went the other way (always a physical lossless transform + tag reset, never
tag-only: tag-only rotation shows wrong in EXIF-blind tools).

## 9. Gallery / thumbnails / metadata
None: no grid, no strip; the "sliding view" is a swipe carousel of 5 pages
[reference/loupe/src/widgets/sliding_view.rs:124-190, src/widgets/image_view.rs:52];
THUMBNAIL_SIZE 128 exists only for the drag-and-drop icon
[reference/loupe/src/widgets/image.rs:117-118]. Properties sidebar rows: folder, uri,
dimensions, physical size, density, format, file size, created/modified, GPS location
(libgweather), originally created, creator, rights, comment, aperture, exposure, ISO, focal
length, maker/model, lens, software, ICC, CICP
[reference/loupe/src/widgets/properties_view.rs:50-103]. blik: HAVE grid (v0.3 virtualized
grid + Thumbnailer pool); info overlay PARTIAL (v0.4.1 `[info] fields` =
name/index/path/dims/format/size/mtime/zoom/rotation/frame, no EXIF camera fields).
PROPOSED: POST-1.0 - camera-field tokens (aperture/exposure/ISO/focal/maker/model/lens) for
`[info] fields`; not ruled by any slice, cheap, listed here so DESIGN can place it.

## 10. glycin sandbox (the reason Loupe exists in this form)
Mechanism: each loader is a separate binary spawned under bubblewrap: --unshare-all,
--die-with-parent, chdir /, /usr read-only, /dev tmpfs, --clearenv with fake HOME and
XDG_RUNTIME_DIR tmpfs [reference/glycin/glycin-core/src/sandbox.rs:262-300]; only
RUST_BACKTRACE/RUST_LOG/XDG_RUNTIME_DIR inherited
[reference/glycin/glycin-core/src/sandbox.rs:144]; the image's own directory is ro-bound
only when a loader needs it (SVG hrefs) [reference/glycin/glycin-core/src/dbus.rs:84-87].
Seccomp: default-allow with Flatpak's deny list (syslog, mount family, clone with
CLONE_NEWUSER, clone3 -> ENOSYS, TIOCSTI/TIOCLINUX ioctls, perf_event_open, personality,
keyring, NUMA ops) exported as BPF into a memfd handed to bwrap
[reference/glycin/glycin-core/src/sandbox.rs:31-142,618-649,455-456]. Memory: RLIMIT_AS =
80% of (min(MemAvailable+SwapFree, 20 GB) - 200 MB), fallback 1 GB
[reference/glycin/glycin-core/src/sandbox.rs:543-616]. Inside Flatpak: flatpak-spawn
--sandbox + prlimit --as [reference/glycin/glycin-core/src/sandbox.rs:472-509]. Escape hatch
GLYCIN_DISABLE_SANDBOX=i-know-the-risks; auto-degrades to unsandboxed when bwrap's syscalls
are blocked (e.g. nested sandboxes) [reference/glycin/glycin-core/src/util.rs:150-172]. IPC:
one socketpair, one end passed as --dbus-fd; zbus peer-to-peer server with anonymous auth,
no session bus [reference/glycin/glycin-core/src/dbus.rs:77-83,178-185]; spawn runs on a
dedicated thread because PR_SET_PDEATHSIG is per-thread
[reference/glycin/glycin-core/src/dbus.rs:98-101]; the image is handed to the loader as a
read fd, never a path [reference/glycin/glycin-core/src/dbus.rs:241-257]. Processes are
POOLED: one per (loader binary, base dir, sandbox mode), reused for any number of parallel
loads (max_parallel_operations = usize::MAX), killed 30 s after last use
[reference/glycin/glycin-core/src/pool.rs:82-93,201-221,262-289] - NOT one process per
image. Frame transfer: the loader allocates a sealable memfd ("glycin-frame"), ftruncates
and mmaps it [reference/glycin/glycin-utils/src/memory/shared.rs:181-193]; the D-Bus reply
carries the fd (zvariant Fd) [reference/glycin/glycin-utils/src/memory/shared.rs:44-55]; the
client seals grow/shrink, then write+seal (spins up to 10 s until the loader unmaps)
[reference/glycin/glycin-utils/src/memory/shared.rs:114-142,213-237], wraps the mapping as
glib::Bytes via g_mapped_file_new_from_fd = ZERO COPY
[reference/glycin/glycin-utils/src/memory/shared.rs:144-177], and builds a gdk MemoryTexture
over those Bytes [reference/glycin/glycin-core/src/api/loader.rs:754-768]. Copies/passes
that DO happen on the client: EXIF orientation apply, ICC->sRGB transform, memory-format
conversion [reference/glycin/glycin-core/src/api/loader.rs:779-783,803-817,828-839]. Frame
size cap 8 GB; the 2048x2048 cap is only an icon preset
[reference/glycin/glycin-core/src/lib.rs:66, glycin-core/src/api/limits.rs:9-13].
Discovery: <data-dir>/share/glycin-loaders/<compat>+/conf.d/*.conf from XDG_DATA_HOME then
XDG_DATA_DIRS (GLYCIN_DATA_DIR overrides)
[reference/glycin/glycin-core/src/config.rs:1-10,349-350,626-632]; keyfile sections
loader:<mime> with Exec + magic-byte Identifiers + Extension, editor:<mime> with Operations
and Creator flags
[reference/glycin/glycin-loaders/glycin-image-rs/glycin-image-rs.conf:1-16]. On this Arch
box: gdk-pixbuf2 2.44.7 DEPENDS on glycin 2.1.5 and /usr/share/glycin-loaders/2+/conf.d/
holds glycin-heif, glycin-image-rs, glycin-jxl, glycin-svg (no glycin-raw) [pacman -Qi
gdk-pixbuf2; ls, 2026-08-29] - every GdkPixbuf consumer on this system already decodes
through these sandboxes. Scaled decode: FrameRequest carries scale + clip
[reference/glycin/glycin-utils/src/api/loader.rs:69-81], and only the SVG loader reads them
[reference/glycin/glycin-loaders/glycin-svg/src/bin/glycin-svg.rs:204-206]. VERIFIED that
every raster loader decodes full size: the image-rs and heif loaders read frame_request only
for `loop_animation` [reference/glycin/glycin-loaders/glycin-image-rs/src/lib.rs:171-201,
glycin-loaders/glycin-heif/src/main.rs:282-293]; the jxl and raw loaders name the parameter
`_frame_request` and never touch it
[reference/glycin/glycin-loaders/glycin-jxl/src/main.rs:61,
glycin-loaders/glycin-raw/src/bin/glycin-raw.rs:82]. Performance, MEASURED 2026-08-29 (sec
Measured): Loupe 50.0 opens the 16 MP JPEG to pixels in 248 ms warm / 269 ms file-cold and
steps to the next image in 37 ms - the fastest next-image of the 7 viewers and 21 ms ahead
of blik on open, WITH bwrap + seccomp + a D-Bus round trip + full-size decode in the child.
Process pooling is what makes the next-image number possible; the first-open price
(bwrap+seccomp+exec) is inside the 248 ms but the probe cannot separate it from GTK4 init
(window mapped at 189 ms). Conclusion: the sandbox is NOT a riffle-budget problem at this
image size; the remaining objection is dependency weight (bwrap, libseccomp, GLib main
context, loader conf discovery), not speed. glycin also has a built-in (in-process) loader
mode behind a `builtin` feature (Linux builds default to `external`)
[reference/glycin/glycin-core/src/api/loader.rs:579-603,
reference/glycin/glycin/Cargo.toml:16-24, glycin-loaders/glycin-image-rs/Cargo.toml:12-15].
blik: MISSING (v0.4.1 decodes in-process via image/resvg/libheif; sandboxing is not ruled by
any slice). PROPOSED: REJECT glycin itself for v1.0 (GLib + bwrap + D-Bus dependency stack,
and blik's decoder trait is in-process by design); POST-1.0 - a decode-worker subprocess
with sealed-memfd handoff as crash isolation for libheif/libjxl/RAW, now that the bench
shows the pattern costs nothing measurable per image. RULING CHALLENGE (mild): the truth
table places full RAW decode "post-1.0 behind the decoder trait"; if that decode is a C
library (libraw/libopenraw), the worker-subprocess isolation should be designed together
with it rather than after.

## Measured on this rig (2026-08-29)
Row from bench/results/2026-08-29-desktop.md (harness bench/bench.py at 4315d80; AMD Ryzen 9
9950X3D, DP-1 3440x1440@175Hz, sway 1.12, mesa 26.2.1; one 16 MP JPEG 4592x3448 8.6 MiB +
its neighbour; external grim screen probe, +24 ms median probe overhead identical for every
viewer; warm N=20, cold N=10, idle/RSS N=3; units ms unless noted):

| viewer | version | mapped warm | open warm | open cold | next warm | idle CPU | RSS MB |
|---|---|---|---|---|---|---|---|
| Loupe | 50.0 | 189 | 248 | 269 | 37 | 0 | 271 |
| blik | 0.4.1 | 191 | 269 | 300 | 40 | 0 | 498 |

Loupe ranks 6th of 7 on open warm (feh 118, swayimg 139, oculante 153, nomacs 195, XnViewMP
200, Loupe 248, blik 269) and 1st on next-image (37; swayimg/nomacs/blik 40). Caveats:
Loupe's 200 ms zoom/rotate and carousel transitions are INSIDE the open and next numbers
(the probe waits for stable content, so animated frames delay the match); the NCC score for
Loupe was 0.50, meaning the probe matched on layout rather than a pixel-exact region - the
open number is an upper bound, not a precise decode time. Same image set, private config
dirs, fit-to-window, lone window tiled to 3440x1416, round-robin, run 0 excluded. Full
method + fairness notes: BENCHMARKS.md.

## Architecture notes (mechanism only)
- Decoder -> renderer contract is a channel of five messages (Dimensions, Metadata, Redraw,
  Animated, Error) over an unbounded async channel, and a shared ArcSwap tile store the
  decoder writes into [reference/loupe/src/decoder.rs:39-63,144-182,
  src/decoder/tiling.rs:33]. The widget only ever reads the store during snapshot; there is
  no lock on the paint path.
- Animation frames are pulled, not pushed: the decoder decodes ahead into a 10-frame buffer
  and waits for a bounded(2) "need more" signal from the tick callback
  [reference/loupe/src/decoder/formats/glycin_proxy.rs:31,53,94-118,
  src/widgets/image/loading.rs:176-186].
- Tile store keeps layers per quantized zoom level (6 significant digits) and cleans up
  tiles outside the preload area (viewport inset by -1/3) on every Redraw
  [reference/loupe/src/decoder/tiling.rs:39,176-178,
  src/widgets/image/loading.rs:109-113,192-195]; tiles are not requested while a zoom
  animation is playing and never smaller than 1000 px
  [reference/loupe/src/widgets/image/loading.rs:197-212].
- Editing preview is pure render-graph composition; only Save touches pixels, and then
  out-of-process [reference/loupe/src/editing/preview.rs, src/editing.rs:60-79].
- glycin trust boundary: everything that parses untrusted bytes runs under
  bwrap+seccomp+RLIMIT_AS with the file as an fd; the parent parses only D-Bus dict replies
  and mmaps a sealed memfd [reference/glycin/glycin-core/src/sandbox.rs,
  glycin-utils/src/memory/shared.rs].

## Top 3 to steal (mechanism, not code)
1. Sealed-memfd frame handoff: allocate the decoded frame in a memfd, pass the fd, seal it,
   mmap read-only in the consumer - zero-copy across a process (or thread) boundary and
   immune to writer races
   [reference/glycin/glycin-utils/src/memory/shared.rs:114-142,181-193]. This is the exact
   primitive a POST-1.0 blik decode-worker subprocess (crash isolation for
   libheif/libjxl/RAW) would need; also reusable in-process as the shape of a "frozen frame"
   buffer. The 2026-08-29 bench removes the speed objection.
2. Preview-as-transform editing: crop/rotate/mirror preview applied to the render node,
   pixels untouched until save; sparse-vs-complete write-back so orientation-only edits
   rewrite a tag [reference/loupe/src/editing/preview.rs:73-172,
   reference/glycin/glycin-core/src/api/editor.rs:398-407]. Maps 1:1 onto blik's v0.6
   structural-edit slice (view rotate is already a view transform).
3. Zoom-dependent sampling rule (Nearest at >= 100%, mipmapped below) plus pixel-snapped
image origin outside animations
[reference/loupe/src/widgets/image/rendering.rs:76-85,305-325]. Cheap; the default for
blik's v0.8 filter toggle. Also for v0.9: the moxcms transform shape in sec 4
(per-channel-type in-place transforms, gray target with gamma 2.2, off-thread) is the
reference implementation for blik's ruled ICC -> sRGB path.

## Reject / overkill for blik
- glycin as a dependency (bwrap, seccomp, D-Bus, loader conf discovery, GLib main-context):
  GNOME-platform plumbing; keep the worker-subprocess + memfd PATTERN as a post-1.0 option,
  not the library.
- GTK4/libadwaita carousel UI, 200 ms zoom/rotate animations, rubber-banding, swipe
  gestures: touchscreen polish blik's keyboard ethos does not need (and they inflate Loupe's
  own open-to-pixels number).
- Modal confirm on permanent delete: contradicts blik's locked no-modal Shift+Delete
  decision.
- No gallery, no marks, no targets, no keymap, no config: Loupe is a viewer for one image at
  a time; nothing to import on the organizer side.
- Per-path-segment collation sorting through gio (async, network-friendly) is the wrong
  trade for blik's readdir-fast local scan (153k in 1-2 s); the v0.5 natural sort is a plain
  in-memory comparator.

## Round 2 (2026-10-13, T-081, T-085, T-089): tiles and the JPEG decoder
Code read under D-159. Loupe's `src/decoder/tiling.rs` is GPL-3.0-or-later [loupe
src/decoder/tiling.rs:1-17]; glycin is MPL-2.0 OR LGPL-2.1-or-later. Both may be copied with
their notices (D-159).
- **A tiled renderer.** `TiledImage` composes the part of the picture in view out of smaller
  tiles, so the whole decoded picture need not sit in the GPU's memory. It is used for SVG
  (re-rendered per zoom) and for "large JPEGs etc where the complete decoded image would not
  even fit in the VRAM" [loupe src/decoder/tiling.rs:19-27].
- **Tile size:** a tile is at least 500 px a side (`MIN_TILE_SIZE`) and as large as the
  viewport [loupe src/decoder/tiling.rs:40, 284-285]. Each tile has a zoom level and a bleed
  border, cut away to avoid scaling artefacts at its edges [loupe
  src/decoder/tiling.rs:42-52].
- **The JPEG decoder** is zune-jpeg 0.5.11, through glycin's image-rs loader [glycin
  glycin-loaders/glycin-image-rs/Cargo.toml:46]. That is the same decoder blik's viewer uses
  today, and slower than libjpeg-turbo (RESEARCH_qView round 2).
- **For blik:**
  - T-085's strips over the GPU texture limit (8192 px) need exactly this: tiles of the
    visible part, not a shrunk whole. Spike S21 starts from this design.
  - T-081 can draw a big picture's tiles at the zoom in use instead of one downscaled
    texture.
- **blik: MISSING** tiles (T-085, spike S21).
