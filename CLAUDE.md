# CLAUDE.md - blik

Standard: llm_vibecoding_standard v2.18.0

Guidance for LLM sessions in this repo. **New session: if any `*_handoff.md` exists in the
root (`ls *_handoff.md`; `git status` hides one a whitelist `.gitignore` ignores), apply it
first, delete it, commit.** A priority the owner names for the session goes before it, the
reason written in the plan. A pending handoff never blocks a commit and is never deleted
unapplied: it carries data nothing else holds. Then `just soname-watch` (T-348):
a FAIL means the installed blik lost a library or an upgrade would remove one; rebuild first
(POSTMORTEM 2026-11-20). Then read `DESIGN.md` sections 1-3, the open
questions ledger (sec 11) and the "Decisions ledger", then `JOURNAL.md` (newest
entries), `TASKS.md` (over 50 KB: its ready rows first,
`grep -E '^[|] *T-[0-9]+ *[|] *(next|open)[^a-z]' TASKS.md`, then the rows they name) and
`TODO_human.md`, then `HANDOFF.md` (in-head knowledge + the
self-test - answer it before working). Then the docs/journal/NNNN-*.md for the area you
touch.

## Project
A fast, keyboard-driven image VIEWER + light file-operations ORGANIZER for Linux/Wayland,
for one owner and a handful of kindred users. It views, riffles, and culls (numbered-target
moves, trash, undo) next to a virtualized grid and a folder tree. It will never be a raster
editor (GIMP/Krita) or a photo-management DAM (D-003, DESIGN sec 2). App code:
crates/blik-core (toolkit-agnostic library) + crates/blik (the egui/eframe front-end on
crates.io eframe 0.37.0 since 0.6.103, T-292; the vendored fork left with T-017, D-212).

**Status (2026-10-07):** v0.6.0 TAGGED (11c7299, after the owner's package test): rotate /
flip, the lossy fallback, unbound-key feedback, crop (journals 0028-0032). Standard adopted
(1.3.0, journal 0033), upgraded to 2.1.0 (journal 0034) and 2.2.0 (journal 0036). Owner
rulings the same day (journal 0035): edit undo (D-048), open-with in v0.8 (D-046),
`--no-gpu` kept and moved into v0.8 behind spike S10 (D-047). v0.6.0 quick bench filed
(journal 0037). T-001 done (journal 0038): every HEIF/AVIF had failed since v0.4.2; fixed
and released as v0.6.1 (journal 0040, packaging per /pkgbuild, D-052). Rulings for T-020 and
v0.7 (journal 0042, D-053..D-058). T-020 edit undo (journal 0043) + T-024 companions
(journal 0044) = 0.6.2; the undo-after-Delete freeze fixed in 0.6.3 (journal 0045); both
TAGGED. Undo history + redo (D-061, journal 0047) = v0.6.4 TAGGED. Pre-v1.0 audit task T-030
runs before the full bench (D-063). Build tiers ruled (D-059, journal 0046). T-006 batch
sweep ruled (D-064..D-068, journal 0049). `blik shrink` + `blik convert` (CLI) = v0.6.5
TAGGED (journal 0050); their GUI keys alt+s / alt+x = v0.6.6 TAGGED (journal 0052). Standard
2.6.0 (journal 0051). Lossy WebP (system libwebp) = v0.6.7 TAGGED (journal 0054). Organize
commands `blik rename` / `datefolders` / `undo` = v0.6.8 TAGGED (journal 0055). T-032
strip and orient (D-075) = v0.6.9 TAGGED (journal 0056). S12 FAIL (journal 0057); `blik
check` and `blik stats` with stated limits (D-076, D-077), the MPF fix, the viewer's
damaged-JPEG line, `[edit] crop_aspect_ratios`, shift+alt+s, `?` help = v0.6.12 TAGGED
(journals 0058-0064). Eight S tasks (D-081..D-085, journals 0065-0070; T-011 blocked on
winit's missing Wayland file drop) = v0.6.13 TAGGED. T-025 measured (journal 0071), T-027
= two trims + `avif-out` (D-087, journal 0072) = 0.6.14 TAGGED. T-005 researched
(journal 0073), T-012 resume (D-088, journal 0074), T-021 open with (D-089, journal 0075) =
0.6.15 TAGGED. S11 PASS (D-090, journal 0076; the spike stays as a tool), T-046 ruled (D-091).
T-035 `blik dupes` (D-092, D-093 the
blik-dhash-v1 contract for a media library organizer, journal 0077), T-046 bulk rotate (journal 0078) = 0.6.16
TAGGED. T-038 `blik optimize` (D-094, journal 0079), T-036 `blik pack` (D-095, journal 0080) =
0.6.17 TAGGED. Owner tests are `hNN.sh` scripts (D-096). T-037 `blik sheet` (D-097, journal
0081), T-043 animated WebP (D-098, journal 0082) = 0.6.18 TAGGED. T-047 sheet themes (D-099, journal
0083), T-040 JPEG XL view + `blik recompress` (D-100, journal 0084), a media library organizer answered (D-101) =
0.6.19 TAGGED. Dark sheet default (D-102), T-018 closed (D-103), T-023 justfile (D-104,
journal 0085), S13 PASS (D-105, journal 0086), T-041 `--srgb` (journal 0087) = 0.6.20
TAGGED. S10 PASS (D-106, journal 0088), T-019 `--no-gpu` (journal 0089), T-030 audit F1-F5
(journal 0090; F2 -> T-049) = 0.6.21 TAGGED. T-049 file work
off the window thread (D-107, journal 0091) + byte-exact rotate undo (D-108, journal 0092) =
0.6.23 TAGGED (0.6.22 never tagged). T-048 renderer (D-110, journal 0093) done. T-050 JPEG
thumbs done (journal 0094: RSS 993 -> 553 MB; the grid is read-bound on sshfs). v1.0 scope
cut (D-111): O-7 + R-7 + delta audit + T-022 + bench; compare / color / RAW post-1.0 (T-051..
T-053). T-015 disk cache done, off by default (D-112, journal 0095); 0.6.24 TAGGED (H-33).
T-022 image sets done (D-114, journal 0096). Chunked bench (journal 0097), never kill by name
(journal 0098), the bench on ../bench_kit with a headless rig (D-115, journal 0099), the DP-1
calibrate (journal 0100), standard 2.8.1 (journal 0101). The overnight bench (journal 0102):
21 chunks done, repeat check FAIL (blik's toolkit start bimodal on DP-1, cause open;
neither rig was pinned), parity confounded. D-116 pins both rigs to the 96 MB CCD (+ one
unpinned blik chunk; `--cpus`, journal 0103); eframe start timers (journal 0104) and the
DP-1 placement run (journal 0105) put the ~50 ms swing in wgpu's `set_window`, on both rigs,
at every `--cpus`; the GPU's power state is ruled out too (journal 0106). Spike S14 (journal
0107, PASS): the swing is the bench's own grim probe loading sway during the launch; the
probe now waits for the map (D-117, journal 0108), confirmed on DP-1 (journal 0109: blik's
image 254 -> 152 ms, no swing); kit T-006 done (bench_kit 0.1.4). bench_kit 0.2.0 (unda's
and bag's handoffs; from 2026-10-10 the kit has its own sessions, blik sends it handoffs
only; O-1 handed over); blik pins 0.2. Compare view T-051 is a v1.0 gate again (D-119).
T-059 done (D-118, journal 0111: no X11 clipboard on Wayland, -36 ms per start) = 0.6.25
TAGGED (H-44). S15 FAIL for its lead (journal 0112): the X11 viewers' lost windows came
from the probe's load, which D-117 already removed. T-058 met headless (D-120 probe squares
hold image 2, D-121 exclusions + oculante seed, journal 0113); two DP-1 checks ride with
H-43. bench_kit's parity handoff applied (twins in a row, H-45). H-43's night ran
2026-10-11 (journal 0114): the repeat check FAILs on sway's titlebar, DP-1 only (T-060);
D-117 holds; pics2 met on DP-1; XnViewMP's 50 -> 60 square is flat in its chrome; parity
day 1 FAILs the window metrics, blik's own timers PASS (H-45 on hold for the kit).
H-46 ruled 2026-10-11: no titlebar on DP-1 batches (D-122, journal 0115); probe squares
hold inside a viewer's chrome (D-123, journal 0116). T-060's DP-1 check (journal 0117): no
titlebar, T-058 done; the repeat check FAILs A/C on the probe's own delay, which drifts 7-10
ms on DP-1 (T-061; owner ruled: cause first, DP-1 runs later). S16 (journal 0119): not the
desktop's clients; screen times fall into two groups one refresh apart and the median jumps.
Chrome modes ruled (DESIGN 13, D-124..D-126: the first GUI start writes config.toml, ds's
way). Licence GPL-3.0-or-later (D-129, journal 0120). v1.0 is the end, not gates; public
only then, history rewritten first (D-127, D-130, journal 0121); plugins = features +
presets (D-128, DESIGN 14). T-061 offline (journal 0122): the DP-1 drift is the probe's own
capture time (one `grim` run per sample, slower while viewers draw); trigger open (H-50).
Done-whens agreed (journal 0123). Owner items are self-contained (hard rule, 2026-10-11).
a media library organizer drives blik (D-135, journal 0124): the mpv JSON socket T-063 and plain http:// pictures
T-074 done (`just ipc-test`, 108 checks headless) = 0.6.26; the compare view T-051 (D-136,
journal 0125, `just compare-test` 35 checks) = 0.6.27; compare's hint above the strips (journal
0126) = 0.6.28 TAGGED (H-52 with a media library organizer: "epicly fast", journal 0127). Estimates per plan step
(D-137). a media library organizer's slideshow progress bar goes into T-065 (D-138); the WASM spike S19 is T-077,
after T-070 (D-139). https T-064 (D-134, journal 0128, `just url-test` 32 checks; PKGBUILD
`!lto` for ring, D-140) = 0.6.29 TAGGED (H-53). Collage + slideshow + progress bar T-065
(D-133, D-138, D-141, journal 0129, `just collage-test` 47 checks) = 0.6.30, the owner's H-54.
0.6.30 TAGGED (H-54). T-066 plugins + presets (journal 0130); S17 PASS for libav in a
`blik-video` helper (D-142, journal 0131; the owner's H.264 clips confirmed it, H-55; T-078
waits on its done-when); T-056 repaint causes (journal 0132); S19 PASS for wasmtime (D-143,
journal 0133; the runtime stays post-1.0, D-016). 0.6.31 TAGGED (H-55). S17 frame sheets
(journal 0131): HD colours need the stream's matrix, sparse-keyframe previews repeat; H-56
passed, then the video line CLOSED (D-142: a media library organizer routes videos to mpv; T-078 unbuilt). H-50
parked. T-067 parts 5 (IPC ms, blik vs mpv) and 2 (CLI
batch vs magick / vips / jpegoptim / oxipng / exiftool) done (journal 0134); parts 1, 3, 4 need
DP-1 or the NAS (the owner's go). T-062 chrome modes (D-144 Phosphor, journal 0135, `just
chrome-test` 27 checks) = 0.6.32 TAGGED (H-59). H-59's follow-ups (journal 0136) and file dialogs T-079 (D-145, journal
0137, `just dialog-test` 19 checks) = 0.6.33 TAGGED (H-60). Standard 2.9.0 (journal 0138). H-50
(journal 0139): the desktop is not T-061's trigger; the probe's capture time follows uptime (H-61,
a run after a reboot). H-60's notes (journal 0140, D-146 Open folder with subfolders, D-147 F10's
bar on top) = 0.6.34 TAGGED (H-62). The bench records foreign GPU load (bench_kit 0.2.10 gpuload).
Open folder's limit (H-63, D-148, journal 0141) = 0.6.35.
H-61 (journal 0142): after a reboot the probe is fast again; T-061's drift builds up with uptime.
T-076 capture per run (journal 0143); T-061 DONE, the repeat check PASSes on a fresh boot (journal 0144).
H-45 parity day 2 (journal 0145): the paths and the kit's preview are with bench_kit (O-1).
0.6.35 TAGGED (H-64). H-64's notes (journal 0146, D-149 the picker's path line ready, D-150 amber alerts on
a plate, "cannot open") = 0.6.36 TAGGED (H-65). 2026-10-13: the kit's night never started;
parity3 + baseline-public go back to bench_kit as one run (T-054); a media library organizer's mpv key profile is
T-080, waiting on H-67. The kit ran both: T-054 done (journal 0149, repeat check PASS), its O-1
closed (bench_kit:D-040: headless numbers stand in for blik's timers, never screen times).
T-080 `--keys=mpv` (D-154, journal 0150, `just ipc-test` 138 checks) = 0.6.37 TAGGED (H-68).
Rulings D-155..D-161 (Shift+Enter, strips, comics, order, code reuse, H-66 all eight, Luminary's
code). T-081 big JPEGs (D-162, journal 0151): decode 31-42 % shorter = 0.6.38 TAGGED (H-69).
Plugins I-N (D-163); videos inside blik through libmpv, spike S22 (D-164, journal 0152).
R-7 on the Toshiba Z20 (H-4, journal 0153): a 15.8 MP open paints in 228 ms, `--no-gpu`
zooms in ~0.15 s; D-106, D-110 and D-162 hold. D-166 order; T-089 slice 1 (pqiv and nomacs are
GPL-3.0-or-later); T-083 WebP through libwebp (journal 0154); S20 PASS for libjxl, 10x
(journal 0155, adoption is the owner's); T-097 the viewers' bench settings; T-090 + T-098 WASM
plugins and the histogram (D-167, journal 0156) = 0.6.39 TAGGED (H-70).
2026-10-14 rulings: libjxl adopted (D-168, T-105); the pitch "a fast culling viewer" (D-169);
a community project (D-170); a security audit critical before 1.0 (D-171, T-107), readable
Rust (T-109), community prep (T-108), the info views in detail (T-106).
Standard 2.13.0 (journal 0157; class public under Pulecz, D-172).
2026-10-16: libjxl T-105 (journal 0161) = 0.6.40 TAGGED (H-71); the strip view T-085 (D-177,
journal 0163) = 0.6.41 TAGGED (H-72); S21 PASS for tiles (D-178, journal 0164); T-115 tiles
built (journal 0165) = 0.6.42 TAGGED (H-73); S22 (journal 0167, D-179): glow PASS,
dmabuf / sw FAIL. H-74 passed; videos ruled (journal 0169): glow (D-179, T-117 checks
pictures first), mpv's keys / OSC / config in blik (D-180), pitch with videos (D-181). T-117:
bar missed on VRAM, glow the default of a `video` build (journal 0170); T-116 videos in blik
(journal 0171, `just video-test` 51 checks) = 0.6.43 for H-75; H-75's notes T-124 (D-184..D-187,
journal 0172: the end moves on, < > on pictures, Left held, grid frames) = 0.6.44 TAGGED (H-76).
CC0 videos batch 1 (D-189, journal 0173); a media library organizer's slideshow report: videos play to their end
(be9c69e) = 0.6.45 TAGGED (H-78); the fleet's video bench is blik's script, bench_kit runs it
(T-130, D-190, journal 0174); T-128 parked as H-77.
a media library organizer's slideshow items (a video the slideshow reaches draws and plays by itself; a strip walks
75 % an interval, D-191), uosc's buttons follow blik's list (T-129, D-192), the shake-risk
plugin (T-100) = 0.6.46 TAGGED (H-79, journal 0175); T-011 / T-052 / T-053 up from Later.
T-011 later; blocked T-017 (egui 0.37) / T-016. Milestone order lives in ROADMAP.md; v1.0
is D-127 (D-024, D-111, D-113 and D-119 no longer gate it).
Standard 2.16.5 (journal 0177; B-n ids in BENCHMARKS, the fast-pass hook installed, H-81).
No "Cannot load libcuda.so.1" (D-195, journal 0178; T-132 drops it after mpv 0.41) = 0.6.47 TAGGED (H-80).
Video file tools on alt+x + `blik sheet VIDEO` (T-118, T-120..T-122, D-197; the fast cut probes its
keyframe), the grid's abort on portrait phone clips fixed (D-198, shipped 0.6.43-0.6.47; journal
0179) = 0.6.48 TAGGED (H-82; its notes T-133 .. T-135).
H-82's notes (journal 0180): video tool progress on the status plate, WebP 23x faster (level 4), turned
copies `-rot-right` / `-rot-left` (T-133, T-134, D-200); video-test without `load` by default (T-135,
D-199: 3 min) = 0.6.49 TAGGED (H-83; its notes T-136, T-137).
A GIF reads only its A-B range (T-136, journal 0181: it decoded to the end of the file since 0.6.48)
= 0.6.50; T-137 (GIF colours) open. B-29 filed (B-28 repeats on testpc and z20;
laptop 48 PASS). blik's own decode ceiling `[perf] decode_max_mb` (T-140, D-202, journal 0183: the
image crate's 512 MiB default refused a 216 MP PNG) = 0.6.51 TAGGED (H-85; T-136 done, T-137 closed).
The first config write sizes decode_max_mb to a quarter of the RAM (T-141, D-203, journal 0184); the
grid's libmpv cores on 2 threads, peak 2.5 -> 1.0 GB (T-138, D-204, journal 0185); T-142 researched,
S24 PASS (journal 0186: a 216 MP PNG streamed fits the screen at 10 MiB, not 1444); options A-D the owner's.
T-123 split in four (T-145 .. T-147); its part 1, peak memory and CPU per open and next in bench.py (journal
0187), waits on bench_kit's run (B-30). A' ruled (D-205): one RGBA buffer, widened in place (T-143, journal
0188: 216 MP PNG 1868 -> 1250 MB, shown under a 1.5 GB cap; `just memcap-test`); B parked (T-144).
Standard 2.16.6 (journal 0189: split spike ids, the calibration line).
B-30 filed (journal 0190: T-123 done; an unseen next is never valid). The formats left at 2x: S25 FAIL
(journal 0191: HEIF tiles 1.37x, T-148 the owner's), S26 FAIL (journal 0192), JPEG XL under the
ceiling in one buffer (T-149, D-206, journal 0193), EXIF flips in place (T-151, journal 0194; 6 / 8
are T-154, the owner's), lossless WebP stays (T-150 closed, B-34). Owner rulings: T-148 after the public
release (D-207), T-154 strips from 100 MP (D-209, journal 0196, B-35). RealMedia and the older containers
(T-155, D-208, journal 0195; turned avi / wmv / ... copies kept no flag since 0.6.48, POSTMORTEM) = 0.6.52
TAGGED (H-86); its fleet sanity run asked of bench_kit (image_viewer_organizator:B-36).
B-36 filed (journal 0197: nothing slower; testpc's bimodal formats peak is T-156, headless next session;
desktop's headless half asked of bench_kit). Handoffs of 2026-11-02: bag's libarchive answers in T-086;
a media library organizer's asks ruled (D-210: T-157 EDL = 0.6.53, then T-158 collage property + T-159 compare pairs = 0.6.54,
then spike S27 T-160 before tiles T-161; `[video] tile_sound = "focused"` default); ffmpeg_'s artifact
test is H-87.
T-157 an mpv EDL plays as one video (`.edl` only, a URL inside refused) and T-158 `blik-collage` on the
socket = 0.6.53 TAGGED (D-211, journals 0198, 0199; H-88 passed; H-87 parked). A ds test rig's three
stalled FUSE mounts hung both real-trash tests (handoff to ds; blik's own Delete / undo on a dead mount
is T-162).
2026-11-03: eframe 0.36.2 carries the busy-loop fix (D-212); TASKS in categories, T-148 into Next (D-213);
blik on crates.io eframe, the vendored copy gone (T-017, journal 0201; `just idle-test`; vulkan's hidden
IPC stall is T-163). libmpv loaded at the first video, not linked (T-016, D-214, journal 0202): the window
maps 66 -> 30 ms headless (B-37), 33 ms on DP-1 (B-39). bench.py on bench_kit's probes, manifest v2, blik's
seeds fit strips whole (T-055, journal 0203, B-38, B-39). T-017 + D-214 ride in 0.6.54 with T-159.
A hidden blik on vulkan answers no socket line, a written limit (T-163, D-215, journal 0204); HEIF grids
tile by tile (T-148, D-216, journal 0206, B-41), compare pairs (T-159, D-217, journal 0207), Delete / undo
no longer hang on a dead mount elsewhere (T-162, D-218, journal 0208) = 0.6.54 TAGGED (H-89). B-40: testpc's
formats peak one mode, T-156 done (journal 0209). a media library organizer's videos in the collage, three layouts (D-219, T-161).
XMP sidecars, tilt / phone / colour / screenshot lines in `i` (T-099, T-095, T-103, T-102, T-096), shift+l
LUT previews (T-093, D-221, journal 0215), the read-ahead's missing wake (T-165, journal 0216, B-42) = 0.6.55
TAGGED (H-90). shift+l on a one-photo folder takes the fit copy (T-166, journal 0217), shift+f focus peaking
(T-092, journal 0218), shift+l's cost (T-167, journal 0220, B-43); CC0 videos batch 2 + tayang's variants
(T-127, T-131, journal 0219; D-222 CC0 only), the held-key riffle (T-146, journal 0221, B-44), T-110 headless
(journal 0222, B-45: no step; HEAD a sample later, T-168), T-145 / T-152 bench parts; B-46 .. B-48 asked of
bench_kit = 0.6.56 TAGGED (H-92). T-145 filed (journal 0223, B-49: the picture on screen with the page
cache dropped 187 / 248 / 235 ms for blik / swayimg / qView). T-147 `--players` (Celluloid, Haruna, VLC;
journal 0224, B-50: none drops a frame headless, Celluloid 21 % CPU, VLC no seek rows); its fleet run B-51 asked.
VLC keeps no seek rows (D-223); T-139 plays in the selected grid cell (D-224). T-168 closed (journal 0225,
B-52): HEAD's later next picture is the glow renderer of a `video` build (D-179), not a release.
T-126: blik drew every video frame twice, fixed (journal 0226, B-53); the fleet's verdict B-54 asked.
T-139: the selected video cell in the grid flips through six keyframes (D-224, journal 0227); with T-126 = 0.6.57 TAGGED (H-93).
S27 PASS (D-225, journal 0228): six 1080p tiles with sound in one window, 0 drops, 0.74x the CPU of six
bliks placed by a media library organizer. T-161 ruled (D-226: each tile an mpv with its own list; split into T-161 tiles,
T-169 a socket per tile, T-170 centre / best, T-171 a later try of the collage's cells) and built
(journal 0229: `--tiles` / shift+w, `[keys.tiles]`, `[video] tile_sound`; `PARTS=tiles just video-test`)
= 0.6.58 TAGGED (H-94). T-169 a socket per tile (D-227, journal 0230: `blik --tile-into=W
--input-ipc-server=OWN`, blik answers `focused` per tile; `PARTS=tilesock just video-test`) = 0.6.59 TAGGED
(H-95); the agent builds the package, the owner installs it (D-228). The fleet's B-54 / B-47 / B-46 / B-48
filed (journal 0231): T-126 done, T-172 .. T-175 opened, bench.py's preflight without blik fixed; B-51 waits on
H-96. T-170 the tiles' layouts centre / best, alt+l, `blik-tiles-layout` (D-229, journal 0232) = 0.6.60 TAGGED
(H-97; the layout's name on a screen is T-177).
The tiles' sound as a flag for a media library organizer (T-176, D-230) and the layout's name on the status plate (T-177),
journal 0233 = 0.6.61 TAGGED (H-98). D-231: the release's video suite stays here under 5 min. Each tile
its own HTTP header fields and duration for a media library organizer's picture tiles (T-178, D-232, journal 0234) =
0.6.62 TAGGED (H-99).
A tile or video area that changes size is cleared and drawn again at once (T-179, journal 0236: reshaped
tiles showed the GPU's leftovers since 0.6.43; `PARTS=redraw just video-test`) = 0.6.63
TAGGED (H-100). Comic archives on the command line (T-086, DESIGN 26, D-235, D-236, journal 0237:
`blik BOOK.cbz`, libarchive opened at the first book, pages view-only; the `book:` checks in `just
ipc-test`) = 0.6.64 TAGGED (H-101). Books in a folder's list (T-182, D-237, journal 0238: shown by
the cover, Enter opens, alt+Up back at the book, the cull keys move the book file; the `shelf:` checks
in `just ipc-test`) = 0.6.65 TAGGED (H-102). The fleet's runs of 2026-11-07 filed (journal 0239: T-184 ..
T-188 opened, B-59 asked). A book's icon + page count plate (T-183, D-238, journal 0240) = 0.6.66 TAGGED (H-103).
B-59 filed (journal 0241): z20's fullscreen FAIL does not repeat on 0.6.66, T-172 done; mpv fell
as much, so the box moved; the window FAIL is T-190. The way back from a book shown: the opened
book's line and Go > Leave the comic book name alt+up (T-189, D-239, journal 0242) = 0.6.67 TAGGED (H-104).
A held key waits for the picture (T-185, D-240, journal 0243); public-sizes' next is another scene
(T-186, journal 0244); a short seek's `seeking` edges reach the socket (T-188, journal 0245; B-62: T-190
closed as z20's box, T-191 opened); per-frame lines for the kit (T-187, T-184, journal 0246; B-60 / B-61
asked); two-page spreads on b and manga right to left (T-180, T-181, D-241, D-242, journals 0247, 0248)
= 0.6.68 TAGGED (H-105). T-191 placed blik's seek time (journal 0249, B-63: libmpv's vo waited 200 ms
for a render in every seek); the window thread never waits on libmpv's core (T-192, D-243, journal
0250, B-64: seek 314 -> 107 ms, mpv 104) = 0.6.69 TAGGED (H-106). The video line (D-244..D-246): the
last item's end quits as mpv's, a seek past the end no longer pauses for good (T-193, journal 0251);
the hint once per list, `?` lists mpv's keys (T-128, journal 0252); keys against `mpv --no-config`,
25 of 26 the same, f fullscreens the window (T-194, T-196, journal 0253) = 0.6.70 TAGGED (H-107; its
note: a seek past the end ends 500 ms after mpv, T-197).
The last video rows: a seek past the end acts at once, 20 ms against mpv's 51 (T-197, journal 0255);
`--keys=mpv` reaches a video (T-195, D-247, journal 0256); the release's video suite only on video
changes (D-249, journal 0257) = 0.6.71 TAGGED (H-108). Next: the image side.
B-60 / B-61 filed (journal 0258): z20 riffles to the end (T-185), the AV1 drops gone (T-184); a
held key's repeats reach blik one per three refreshes, winit's timer (T-187, D-250: upstream,
H-109); B-65 asked of the kit (T-198).
The image side again: T-091 split (D-251: the sort and mark-below to T-164, BRISQUE to T-199), the assess
plugin's line in `i` on the 512 px area copy (D-252, journal 0259). T-164 ruled (D-253): shift+o sorts by
sharpness, alt+m marks below the shown picture; the filters split to T-200.
B-65 filed (journal 0260: the frame lines ruled out, T-198 done; blik's main thread and OSC script are
T-201); a media library organizer's crashes first: D-254 thumbfast names per core (T-202 done, journal 0261; a SIGTERM leaves
its helpers, T-204), D-255 `--log-file` (T-203 done, journal 0262); with T-091 = 0.6.72 TAGGED (H-110).
Luminary took `blik-assess-v1` (luminer:D-019) and dropped its BRISQUE; blik writes no sidecar until its T-007 (D-256).
T-164 sort by sharpness (shift+o) and mark below (alt+m) done (D-257, journal 0263, B-66:
16 ms a photo on six workers) = 0.6.73 TAGGED (H-111; its note: the `i` overlay's plugins hold the
window thread 52-105 ms a picture, B-68, T-210); mpv_tweaking's guardian removes blik's per-core names, its HDR
note is T-206. One run per suite in a release (D-258: no test-package, installed-test picks suites by area).
Standard 2.17.1 (journal 0265). a media library organizer round 0342: Esc never quits the tiles window, F8 / Shift+Enter
the grid on a video (T-207, D-259, journal 0266); view tiles, a tile that is a whole blik view (T-208,
D-260, journal 0267, B-67) = 0.6.74, never tagged: its H-112 found a view tile's clip as a few
rectangles on black beside another window (fixed, POSTMORTEM 2026-11-08) = 0.6.75 TAGGED (H-113); the video
collage T-209 ruled (D-262; D-248 superseded).
POSTMORTEM forces no earlier rewrite (journal 0268); the order is the image side, all tasks, the video
side, polish of both, then a possible readability rewrite (D-261, T-109). A video's info in blik's `i`
overlay is T-211. A release step is estimated at 15 minutes or more.
The release's video suite by part, times and skips by area (T-212, D-263, journal 0269); the video
collage, up to six cells play their videos, Enter / w / Esc on a full-size cell the collage's (T-209,
D-262, journal 0270, `PARTS=collagevideo just video-test` 21 checks) = 0.6.76 TAGGED (H-114); `w` on
a video opens the collage too (D-264, T-213) = 0.6.77 TAGGED (H-115); a media library organizer's relayed tile bug was no
defect: not reproduced headless, the owner saw none, libmpv logged no error (T-214, journal 0271).
ffmpegger's clip compare jumps the order (D-265, DESIGN 27, T-215 .. T-219); spike S29 FAIL both
ways (journal 0272): the tiles carry 6 x 4K but drift on pause / step / loop, the `xstack` stack
is in step but drops frames at 4K; the tiles go on to spike S29b next session (D-266, T-220),
pixop/video-compare read from its source first. 2026-11-10: T-220 delayed (an xstack GPU arm
added); a media library organizer's tile bug again (T-221): not reproduced in 9 variants of a media library organizer's launch (`PARTS=
arustiles`), so each tile writes its render sizes and lit shares into its libmpv log (journal
0273); the `i` overlay's plugins on two worker lanes, each line when ready (T-210, D-267,
journal 0274, B-69: 3.0 ms a picture, 99 on 0.6.77) = 0.6.78 TAGGED (H-116). H-116's render
lines: a tile whose video restarts swings every tile's size, and that tile draws dark (T-222).
The tile log digest for the owner (H-117, `scripts/tile-log-digest.py`, numbers only); a tile keeps
its last shape between files (T-222, D-268, journal 0275, `PARTS=tilechurn`: 0.6.78 28 / 18 / 18 / 18
reshapes for 6 shape changes, the fix 0 / 0 / 0 / 6; the dark tile not reproduced headless) = 0.6.79
TAGGED (H-118). H-119: blik alone with a media library organizer's profile shows no dark tile (T-221 waits on a media library organizer); the
stuck-render bursts are a window out of sight (T-224 closed); a tile's own mute holds across focus
moves (T-223, D-269, journal 0276, `PARTS=mute`) = 0.6.80 TAGGED (H-120).
The open rows go in batches by size, S first, L last, rulings at each plan's start (D-270); the
owner's two later tile features T-225 (reorder) and T-226 (resize, fill with the others paused).
The image batch: Sony's HDR- / ILX- are cameras (T-205); alt+d marks every near duplicate but the
sharpest (T-101, D-271, journal 0277); `blik rename` tokens {make} {model} {lens} {n} {genre}, the
genre plugin from Luminary (T-094, D-272, journal 0278; GUI rename T-227 later) = 0.6.81
TAGGED (H-121). D-273: the video rows in one release (0.6.82), the image side next.
The video batch: SIGTERM / SIGINT / SIGHUP quit as q does (T-204, journal 0279); `i` on a video blik's
own info, shift+i mpv's stats page (T-211, D-274, journal 0280: libmpv refuses an OSD-string observe);
tile order alt+b / alt+shift+arrows (T-225, D-275, journal 0281); tile size alt+] / alt+[ and a fill
that pauses the others (T-226, D-276, journal 0282); T-201 / T-206 measured, no change (B-70, journal
0283; the fleet's B-71 asked) = 0.6.82 TAGGED (H-122).
H-122's notes: ctrl+Tab cycles the tiles (T-230, D-277, journal 0284), i on a tile is blik's panel
(T-231, D-278, journal 0285). The image batch in two releases (D-283). Release 1: an MP4 named MP4
(T-229, journal 0286), the video suite repeats each FAIL's numbers (T-228), ctrl+f filters the list
(T-200, D-279, journal 0287), shift+o's third state orders by colour (T-232, D-280, journal 0288,
B-72: the pass 163 -> 224 ms on ten photos), F2 renames from the GUI (T-227, D-281, journal 0289),
i steps short -> full -> off (T-106, D-282, journal 0290) = 0.6.83 TAGGED (H-123). Release 2 (0.6.84),
ruled D-284..D-287: rule B for the video suite (T-233), colour management (T-052), RAW previews (T-053,
spike S7 first), BRISQUE as a plugin (T-199), the strip pages spike S30 (T-113). Built: rule B
(journal 0291), colour management (journal 0292, B-73), S7 PASS for blik's own RAW walk (D-288,
journal 0293), RAW previews (journal 0294), the brisque plugin within 0.0234 of cv2 (journal 0295),
S30 PASS for a page lattice (journal 0296) = 0.6.84 TAGGED (H-124; on / off not told apart by eye
on a near-grey photo, POSTMORTEM 2026-11-11). S29b FAIL on drops alone (T-220, journal 0299): blik's barrier holds
the clip tiles on one frame through every op; 1-2 drops a tile at a resume at 4-6 x 4K, mpv refuses a GPU stack
(H-126 ruled: D-291 T-216 now and spike S29c before T-217, D-292 HDR in software). T-234 rule B by
item, T-112 the dropped values reviewed = 0.6.85 TAGGED (H-125: the colour card on / off told apart
side by side). The video suite waits on events, never a fixed sleep (T-235, D-290,
journal 0300: 340/340 twice, parts 536 -> 362 s; a bare sleep refuses the run).
D-293: blik is rewritten fresh, the whole codebase, considered only after every task and the polish.
Every suite waits on events (T-236, journal 0301); the suites on testpc while this PC is busy, a time
budget per suite and box (T-239, T-238, D-294, journal 0302); clip screens for ffmpegger (T-216,
journal 0303) = 0.6.86 TAGGED (H-128; its notes go to T-217: a screen resumes, `.` steps in step).
S29c FAIL on drops (journal 0304), built anyway with a barrier on drawn frames (D-296); the pick T-219
(journal 0305), one transport T-217 (journal 0306), the flash and one zoom T-218 (journal 0307) = 0.6.87,
never tagged: h129 saw a screen shown again run from frame 0 to its frame; drawn only once there
= 0.6.88 TAGGED (H-130). The package goes to the owner at once, the suites alongside (D-297).
The bench's sets on the NAS behind a `bench/images` symlink, set tomls in `bench/sets/` (T-246, D-298,
journal 0308). The video rows (journal 0309): clipzoom judges a zoom by the whole picture (T-247), uosc
shipped to testpc (T-244, D-299), testpc's PASS list equals here's (T-239), strip-test twice (T-242,
T-237); the collage's load alone, but the suite sits at its 150 s budget (T-243 waits on T-249, T-250).
desktop's video budget 160 s until T-241 (T-249, D-300); a media library organizer's round 0351 answered (journal 0310): a
helper killed before its tile opens leaves an empty tiles window (T-251), the header over a view
tile's socket is T-252; a reshaped tile's render logged black once in
`tilechurn` (T-253; T-221 waits on T-251, T-253).
The video batch, release 1 (journal 0311): a helper-started tiles window quits when its helper dies
before a tile came (T-251, D-301, `--tile-starter`), `http-header-fields` over a plain window's and a
view tile's socket (T-252, D-302), `arustiles` on a media library organizer's real launch (T-221 waits on H-131, T-253),
a dark tile sample names its GL state (T-253 0 of 20); a view tile's own key binds first (T-254,
journal 0312; T-255 the grid keys on a video tile waits on a ruling) = 0.6.89.
The suite on desktop (journal 0313): three runs in a row inside 160 s, 150 / 151 / 150 s (T-249, T-243);
the fleet's fetch had nothing to bring from a passing run (T-248); the grid frame's median FAILs only
beside another rig's videos, 2 of 10 (T-250, its fix the owner's ruling).
0.6.89 TAGGED (H-131, H-132: no empty window). A plain tile draws no frame before mpv reports its video's
shape (T-221, T-253, journal 0314: a media library organizer's broken tiles, 20 of 20 black on 0.6.89 in `onetile`, 20 of 20 lit)
= 0.6.90 TAGGED (H-133: 4 of 4 plays fine; 2 of 17 tiles still drew before mpv's `VO:`, most start ~200 ms
later): the mpv investigation T-256, a better way to play videos T-257.
Video lists as view tiles (T-255, D-304, journal 0315: 32 ms to the first frame against 270, CPU 1.06x),
`view-tile-videos` for a media library organizer; the grid part alone (T-250, D-303) = 0.6.91.
T-256 placed (journal 0316, D-305): the 200 ms start was mpv's core waiting for its first frame shown
while blik waited for the shape (a frame taken undrawn: 0.077 s against 0.278 s); the black tiles a
plain tile's texture resized in place before libmpv's first frame (now a new one); the rest is T-258
= 0.6.92 TAGGED (H-135: 4 of 4 plays fine).
D-306: before the public release no libmpv rewrite; T-257's targeted mpv reading (T-258 in it) and
spike S31's step back (T-259) now, the hybrid's design (T-260) now and its build after the release,
then the whole-mpv reading (T-261); mpv's protocol on every video path, `blik-*` extensions (D-307).
S31 FAIL (journal 0317): a step back only as fast as forward over frames already drawn; the caveat in DESIGN 27.
The analysis (journal 0318, B-74, B-75): blik's first video frame 503 against mpv's 137 ms, vo_libmpv waiting
for blik's render (T-264); T-258's black needs vaapi on radeonsi (T-265). D-308 the frame ring (T-266) and
T-264 before the release, T-265 after, DESIGN 32 ruled at the release (D-309).
T-264 done (D-310, journal 0319, B-76): a socket's get waited on the window thread for the core,
which waited for that thread's render; the core's answers now come from its calls thread, the first
frame 503 -> 118 ms against mpv's 142 (`PARTS=firstframe`); a close's wait T-267, a seek's T-268.
T-266 the clip compare's frame ring done (D-311, journal 0320, `PARTS=clipback`): frames named by the
barrier and counted while playing, a step back from the ring 47 ms key to screen against 87 forward;
the socket's `time-pos` on clip screens is the screen's. 0.6.93's package FAILed the release's parallel
video suite (a kept frame filed under the next number: the barrier met on a redraw, as mpv sets `time-pos`
before it queues the frame); the frame number known by construction (D-312, journal 0321) = 0.6.94; 0.6.93
never tagged, never installed.
a media library organizer's tile shows rectangles on black after next / previous (T-269): not reproduced headless
(`PARTS=codecswitch`, 270 of 270 switches lit on 0.6.94); a tile's log now samples each file and
logs render gaps (journal 0322) = 0.6.95 TAGGED (H-137: 2 plays, no break; T-269 waits on the next).
The S batch (D-270): a tile's focus follows the pointer, `[video] tile_focus` (T-271, D-313, journal
0323); a tile's long list goes to the core off the window thread (T-270, journal 0324); a close lets
the vo go before the free, quit 259 -> 55 ms (T-267, journal 0325); B-76's waits after a seek were
that close (T-268, journal 0326, B-77); the launch ledger for T-241 (journal 0327) = 0.6.96 TAGGED
(H-138: pointer focus and clicks yes; no start gap, no stuck line at a close in the owner's play).
T-241's suites faster (D-314: launches merged, the six non-video suites side by side, timing bars
alone after): plugin- and chrome-test merges (T-273, journal 0328), the overlaps read, none dropped
(T-274, journal 0329), containers 16 -> 2 launches (T-275, journal 0330), `scripts/suite-lanes.py`
(T-276, journal 0331: 152 -> 55 s), the video rigs rebalanced and tiles split (journal 0332:
323 -> 191 s on desktop, testpc's budgets set); a collage cell keeps its still until its core drew
(T-277, journal 0333) = 0.6.97 (H-139 open). The view tile check's race (T-278, journal 0332);
T-279: libmpv's vaapi GL interop draws a full-size video black with the GPU loaded by other videos
(16 FAILs in 42 runs, without the interop 0 in 28; journal 0332); its exact signature KNOWN in the
suite, T-265 next (D-315). T-241 done: three green desktop runs, its budgets set (video 150 s, D-300
ends; the release's suites 323 -> 193 s). Open from the runs: T-280, T-282 (a tile black for 1 s),
T-283 (a SIGSEGV at q under vaapi-copy), T-284 (clipzoom's Alt+BS); T-281 the check's race.
H-139 FAILed on 0.6.97 (never tagged): collage cells black after a page turn; h140 and the owner's route
placed it in libmpv's VA-API decoder (the first core started after a close; vaapi-copy too); a core that
reads black twice on a hardware decoder decodes in software (T-285, D-316, journal 0334, `PARTS=blackheal`)
= 0.6.98 TAGGED (B-78: software costs 1.4-1.5 cores for six cells); H-141 passed: run 1 reproduced
it, both cores back within 1-2 s (its logs lost to the rerun, POSTMORTEM 2026-11-14); its cause is
T-286, spike S34, next (split from T-265). S34 FAIL (journal 0335): blik's open / close order alone
blacks no core outside blik; an experiment build placed the trigger, the hidden current picture's
upload in a page turn's frames (T-286, journal 0336); D-317 skips that upload while the collage
covers the window, the heal stays as the net (journal 0337; why an upload blacks a core is T-287)
= 0.6.99 TAGGED (H-142: no black, 0 cores switched; the collage parts now follow main.rs, the
collage suite's pick is T-288). The S batch: q closes the collage's cores before the exit (T-283,
journal 0338; its SIGSEGV not reproduced in 90 runs, waits on the next), eframe's dithering off
(T-245, D-318, journal 0339), the area suites follow main.rs's items (T-288, journal 0340)
= 0.6.100 TAGGED (H-143). The hunt on testpc (journal 0341): T-280 / T-282 / T-284 0 of 10 full runs, each
waits on its next FAIL; T-254's overlay check read a stale paused frame, 4 of 10 (T-289 done).
T-287 (journal 0342): S34 with the picture's upload stays lit on testpc and desktop, so the upload
alone blacks nothing outside blik; the bisect moves into blik's experiment build (T-290, parked by
the owner); no 0.6.101. T-089 done (journal 0343): round 2 read the other sixteen viewers,
SURVEY's licence table complete, one task (T-291, the fast DCT measured); D-236 stands.
2026-11-14, the security batch (T-107 split, D-319): cargo-deny and the shipped advisories
(T-293, T-296), the unsafe inventory (T-294), one GET per https open (T-297), the decode
ceiling held at each C decoder's allocation and in GIF / WebP animations (T-298, T-299,
T-301), an SVG reads no outside file (T-300, D-320), the threat model DESIGN 34 = 0.6.102
TAGGED (H-145; 0.6.101 never installed). The fast DCT measured (B-79); the cull loop
measured (B-80). T-272's UI / UX audit (DESIGN 35, journal 0352, rows T-302 .. T-312);
eframe 0.37 ported on branch t292-egui037, held by egui-phosphor (journal 0353); T-110
closed on DP-1 (B-81, journal 0354). The fuzz crate (T-295) sits uncommitted in the tree; its split of check / image / libheif
runs next session (the owner). Rulings: the accurate DCT stays (D-321); blik carries the
Phosphor font, egui-phosphor dropped (D-322; back to the crate T-314). eframe 0.37 (T-292,
journals 0353, 0355) and a URL picture's "fetching" line (T-313, journal 0356) = 0.6.103
TAGGED (H-146); collage-test's bar check waits for the reset bar (T-315). The fuzz targets per
format (T-295, journal 0357: 26 targets, 25 of 26 planted crashes found; image_svg's is T-317,
asked of auditer with `own review`), SECURITY.md's claims and limits (T-107), a HEIF grid 0 wide
no longer panics (T-316) = 0.6.104 TAGGED (H-147). The UI audit's seven S rows (T-302, T-303,
T-304, T-306, T-308, T-311, T-312; D-323, journal 0358; a clip core that never draws is T-318) =
0.6.105, never tagged: testpc's suites found a short tree's reveal jumping a frame (T-319) = 0.6.106
TAGGED (H-148, H-149). The audit's M rows (D-324): `?` in words and the grid's cell size by + / = / -
and ctrl+wheel (T-305, T-307, journal 0359) = 0.6.107, never tested or tagged; the palette and type
scale named, then collapsed to 11 / 13 / 18 and one plate alpha (T-309), themes dark / black /
high-contrast with `[colors]` over them (T-310, journal 0360; the tree's high-contrast colours are
T-320) = 0.6.108 TAGGED (H-151). The help box opens at its size, no longer growing a line a frame
(T-321), the tree's four row states as theme roles at 7:1 in high-contrast (T-320, D-325, journal
0361) = 0.6.109 TAGGED (H-152). A tile's core that never drew hung in libmpv's pipewire audio start
with no PipeWire server; its cores leave pipewire out of `ao` there (T-318, D-326, journal 0363) = 0.6.110 TAGGED
(H-153). `just test` reads a local RAW copy, 16 min -> 20 s (T-325, D-327, journal 0364); a core stuck
inside libmpv no longer holds blik's quit, left behind after 2 s (T-323, D-328, journal 0365); the no-server
audio hang placed: PipeWire's thread-loop race, fixed upstream (issue 5581, not in 1.6.11), and mpv's ao_sdl
race behind D-326's list, openal and sdl out of it (T-324, D-329, journal 0366; H-155 the two posts, parked)
= 0.6.111 TAGGED (H-154). T-322 waited on bench_kit's B-82 (filed 0373).
Brainstorm round 1 (2026-11-15, journal 0367, docs only): the owner's nine ideas are T-326 .. T-335; the command
palette designed and ruled (DESIGN 36, D-330 .. D-333: `:` everywhere and ctrl+p except on a video, word-prefix
match, blocked rows dimmed with their reason; every part wanted, T-332 first, T-336 .. T-340 wait on it); a media library organizer's
round 0363 applied (T-255 waits on a media library organizer's H-176).
a media library organizer's round 0363 ask (H-176's notes): every tile windowed for its progress lines, mpv's f on a tile toggles the
tiles window (T-341, D-334); the focus outline outside the tile (T-342, D-335); the tile the pointer left hears
MOUSE_LEAVE (T-343); `[video] tile_outline_secs` (T-344, D-336); journal 0368, `PARTS=tilefs,tileleave` = 0.6.112
TAGGED (H-156, a media library organizer's H-177).
2026-11-20: libjxl 0.13 removed libjxl.so.0.12 and blik 0.6.112-1 did not start, so a media library organizer opened its lists in mpv
(POSTMORTEM 2026-11-20); the same source rebuilt = 0.6.112-2 (T-345, journal 0369, H-157). mpv 0.42 checked: the
right click is mpv's context menu now, a media library organizer mode (`--keys=mpv`) keeps the pause and gets the middle click as the
previous picture (D-337, T-346); T-132 next; libjxl into a module loaded at first use after spike S35, the other
four linked libraries stay, a soname watcher before upgrades (D-338, T-347 .. T-349).
The right click per D-337 (T-346, journal 0370), D-195's interop pick dropped (T-132), wasmtime 49.0.7
(T-350) and `just soname-watch` (T-348, journal 0371) = 0.6.113 TAGGED (H-158; H-157 folded into it): the
suites on testpc green after the uosc check waited for blik's neighbours (T-353); DESIGN 37 and spike S35
ready for next session (T-349). The next sessions' order (D-339): T-322, S35, the Viewer and files S rows,
its M rows and the rest of T-332, then the video rows.
2026-11-24: standard 2.18.0 (journal 0372; config.toml under rule 32 in blik's form, D-340, T-355); B-82 filed,
T-322 done (journal 0373); the next versions 0.6.114 .. 0.6.119 as batches of rows that wait on nothing, the
plan's rulings R1 .. R14 in their rows (D-341).
The batches built the same day (journals 0374 .. 0398): S35 PASS and libjxl from blik's own module
(T-349, T-347), the time order and groups, mark ranges, stars, the view per picture (T-327, T-328, T-329,
T-330, T-333), the command palette and its commands (T-332, T-336 .. T-340), the stats plate, the folder
watch, four compare panes, config.toml per rule 32 (T-339, T-326, T-331, T-355, D-340, D-351), uosc's own
next followed (T-353, D-352), the cold start measured (T-354, B-86) = 0.6.120, handed over (H-164; 0.6.114
.. 0.6.119 never installed, untagged, D-341 R13; T-359 and T-360 open from its suites). h164 on 0.6.120: 12 of 16
steps ok, two misreads, the watch lost a delete on a relative start (T-361, journal 0399), so 0.6.120 stays
untagged; owner tests are short scripts per feature from now on (D-353); a 20 GB cap on target/ before every
build (POSTMORTEM 2026-11-24); T-361 fixed = 0.6.121 TAGGED (H-165: four short scripts, all passed).
T-357 / T-358 and the changed-file reload closed by the owner; the grid's shift+click reads shift at the
press (T-360, D-355, journal 0400); `copy = "png"` hands a PNG-only editor such as satty a PNG copy of a
JPEG (T-356, D-354, journal 0401); clipsync's stray frame 1 was the check reading the screen it left
(T-359, journal 0402) = 0.6.122 TAGGED (H-166: satty on a JPEG, all checks ok, the line shown).
satty's edit comes back as `photo (edit).jpg`, the PNG deleted at the editor's close (T-362, D-356,
journal 0404); alt+enter's fill holds view tiles too (T-363, journal 0403); open / next / grid from the
NAS (T-067 part 4, D-357, B-87, journal 0405: blik loses the most there, T-371) = 0.6.123 TAGGED
(H-167; clipback's empty ring in testpc's full video suite is T-372). DESIGN 40 the tiles by mouse
(D-358 .. D-363) for 0.6.124.
auditer's floor, image_svg's hour and its review of 0.6.100 .. 0.6.104 answered (71 ids in
../auditer/image_viewer_organizator_request.md): rustix 1.1.6 (RUSTSEC-2026-0486), T-317 and T-295 done, the
review's findings T-373 .. T-379 and chrono's T-380 open; T-107 waits on them and auditer's T-100.
The security batch: T-373 .. T-379 fixed, each feature alone linted by `just clippy-features` (T-383;
D-365 .. D-367, journal 0411, B-88) with 0.6.124's tiles by mouse = 0.6.125 TAGGED (H-168; 0.6.124 never
installed; its notes T-384 the reorder's clicks reaching mpv, T-385 the close X).
The reorder mode's clicks reach no tile's mpv, a right click takes the last pick back, the plate says
so (T-384), the tile row's close an X (T-385, D-368, journal 0412), blik's loss on the NAS placed
(T-371, journal 0413, B-89) = 0.6.126 TAGGED (H-169).
The shown file read on a thread from main(), the NAS first paint 22 ms sooner (T-386, D-370, journal
0414, B-90); one progress bar, a white fill over a dark track for pictures and uosc's videos, and the
tiles line naming the drawn rects (T-370, D-369, journal 0415) = 0.6.127 TAGGED (H-170).
a media library organizer round 0369's buttons (T-368, D-371 .. D-375, journal 0416): seek and the big place in a tile's
row, close all on alt+q asked first, `tile-video` / `tile-picture` places and 12 per place, a more
menu, the bar hidden after 3 s = 0.6.128, never tagged: h171 found close all's question fading
(POSTMORTEM 2026-11-25) = 0.6.129 TAGGED (H-172: the question held 16 s).
a media library organizer's stars, the bar shrinking the tiles, a kept tile button, trash 5.4 (T-392, T-393, T-395, T-380,
D-376, D-377, D-379, journal 0417); S32 FAIL, S33 PASS (journals 0418, 0419) = 0.6.130 TAGGED (H-173).
blik's event log of daily use, on in a 0.x build, its numbers-only digest read by the session (T-399,
T-400, D-380, D-381, DESIGN 43, journal 0420); a media library organizer round 0374's `button_state` and `--tiles-bar-hidden`
(T-402, T-403, D-382, D-383, journal 0423); the video suite's costs cut, 267-282 s of 309 on testpc
(T-397, journal 0421); HDR is `vo=gpu`'s look, `tone-mapping=hable` closest to gpu-next (T-401, B-91,
journal 0424; T-404 the owner's); S32b FAIL (T-398, journal 0425; T-405 the owner's) = 0.6.131 TAGGED (H-174).
HDR videos tone-mapped with hable, the clip screens show the viewer's curve (T-404, D-384, B-92, journal
0426) = 0.6.132 TAGGED (H-176: "looked same, healthy hdr"; its socat curve read FAILed: T-408).
A socket client that closes its sending side gets its reply (T-408), PWD follows the cwd (T-407,
D-385), a tile's row fits by its faces' width (T-406), journal 0427 = 0.6.133 TAGGED (H-177: y twice;
blik's HDR screenshot overblown is T-409).

## Self-test (before the first edit of a session)
Answer from the docs, not from memory; a miss means re-read, not edit.
- What is blik never going to be, and which ledger row says so? (DESIGN sec 2, D-003)
- What did the newest journal entry assume, and what would break it? (its ledger)
- Which TASKS row is `next`, and what is its `done when`? (TASKS.md)
- Which items wait on the owner right now? (TODO_human.md, DESIGN sec 11 open O-n)

## Hard rules (each with its reason)
- Change-size ladder: tier 1 trivial = commit with Reasoning only; tier 2 feature = `done
  when` agreed first, then code + journal entry; tier 3 risky = PASS spike first. The LLM
  proposes the tier, the owner rules, the commit body names it.
- SPIKE GATE: no tier 2 code without a DESIGN section; no tier 3 code without a PASS spike
  in spikes/<name>/ (own crate, RUN.md + RESULTS.md with `Verdict: PASS|FAIL`). Spike code
  is NEVER promoted - lift numbers and patterns, write app code fresh. Reason: S9 found the
  turbojpeg crop doc states the opposite of the real behaviour (journal 0031); code built
  on the doc would have cut the wrong region of every rotated photo.
- Before the first spike or tier 2/3 work in a new area: DESIGN section 1's `Searches:` line
  lists the searches (query, date; the web, the platform's package repository, code hosts),
  every tool they name is a row (SURVEY.md), (R) until read, never dropped, and the closest
  tool is read from its own repository (standard rule 31); many unrelated hits become
  cluster rows with their filter, and where nothing comparable can exist the line reads
  `Searches: none run (<reason>)`. Reason: a closest tool named by the first search was
  dropped, and five spikes ran before the owner found it (2026-10-21).
- Every decision is a `D-nnn` row in the DESIGN "Decisions ledger"; cite ids, not section
  numbers; another repo's decision is cited `<repo>:D-nnn`. A new dependency, network call,
  credential or file outside the repo needs its `D-nnn` before code. Prefer proven crates;
  minimize and pin dependencies.
- Every recorded benchmark is a `B-n`, a row in the table under "Benchmarks by id" in
  BENCHMARKS.md (id, date, builds compared, machines, result, journal), cited
  `image_viewer_organizator:B-n` elsewhere and in the title of the handoff that asks for it;
  another document's look-alike ids carry its prefix (`review:B-6`). Spikes keep their S-n
  (owner 2026-10-24). Reason: bench asks cited by ordinal drifted apart (standard rule 16).
- Plans and audits are grounded: every file, function, API or command a plan names is
  verified to exist or marked NEW; every recorded defect cites evidence or is marked
  UNVERIFIED. A plan with more than a few commits is written as `- [ ] step (~N min)` lines
  in the plan file when it is approved, the estimate on the step's first line and alone in
  its parentheses (a note goes after them), ticked `- [x]` as steps are done, with `done N of M, now:
  <step> (~X min, Y in)` in chat every few commits; the plan-progress mod draws its band
  from those lines.
  The session-close block is not a plan step (the checklist covers the work, the block
  reports it). Tick with the Edit tool, never a shell edit the harness's file tracking
  cannot see; the plan-approval call goes after a confirmed successful plan write, never in
  the same parallel batch.
- Estimates (D-137, standard rule 26): every plan step and every task the owner calls small
  gets a minutes estimate before it starts, in its plan line (`- [ ] 3. ... (~10 min)`). It
  estimates the session's own work; the owner's wait is reported apart (the plan-progress
  mod measures both). Calibrate against the last close block's `Estimates:` line, and divide
  the raw guess by 2.5 (owner 2026-10-12: "17m45s not 44 minutes"); the fleet's calibration
  (standard 2.18.0, 2026-11-23, 5202 steps): a step takes a median 0.15 of its estimate, a step dominated
  by host commands 0.3. A release step (bump, `just build`, installed-test, the hNN.sh and its
  replay) is estimated at 15 minutes or more (owner 2026-11-08: "the release tasks clearly takes
  at least 15+ minutes, never estimate less"; 0.6.74's took 15.6 against ~12). A bench run's
  minutes are its measured duration. A step off by more
  than twice its estimate, either way, or 15 minutes over, is one clause of the progress
  line (over: what grew and the new estimate; under: the ratio, the rest re-estimated) and
  the work goes on: the owner stops a plan, the session does not, and a complaint about time
  asks for estimates and reports, never a stop; a ruling on cost, size, cadence or measurement
  says what to record, never when to stop: work the owner asked for is never pushed to "a fresh
  session", and "continue" means in this session. Approval covers the steps written: a step
  that yields more steps or a question sitting states their count and time on its line, hands
  the list back when it runs, and none of them runs before the owner's yes; scope that grows
  (a check that turns into a fix and a release) is never added by the session: it is noted
  and asked at the plan's end, at once when nothing else can run; a defect a step's own test
  finds is that step's work (standard rule 26). The progress
  line reads `done N of M, now: <step> (~X min, Y in)`. Reason: 2026-10-11, the IPC plan
  said "about 4 h" and took 33 minutes; the owner: "you said it's going to take hours, you
  took 33m 24s"; unda's session ran 2 h unestimated the same day (its handoff to the
  standard).
- EXECUTION MODEL (standard rule 4): real-device work is a conversation. What the session
  can reach on this machine it runs itself (bench chunks on DP-1, headless tests, sandbox
  selftests), dry-run first where the tool allows, and reads the logs; the owner's part is
  an `H-n` item of numbered steps with each command inline, printed in chat when created and
  continued with "step N of M": only what the owner's hands or judgement must do (a GUI
  check, root, a reboot, closing windows), never a pointer to RUN.md. A system action
  (suspend, reboot, unplug, install) is named and agreed alone before it enters a step. Each
  step carries literal values, never a variable, alias or function from an earlier step or
  session, and restates what the owner already gave; a secret is restated in chat only,
  never in a tracked file. The owner's REAL photo folders stay the owner's: code goes to the
  data, counts come back (global rule). Every display-taking bench run needs the owner's
  explicit go for THAT run - never a plan's last step.
- OWNER TESTS ARE SCRIPTS (D-096): a package test is `hNN.sh` in the repo root (gitignored
  with its `hNN.log`): `#!/bin/sh`, `set -e`, works only in `~/tmp/blik_test/hNN`, echoes each
  step, waits for Enter at GUI steps, tees everything to `hNN.log`, which the agent reads; real
  photos give counts only. Reason: copy-pasting commands from chat cost the owner six items a day.
  One short script per feature (D-353): `hNN-<feature>.sh`, one blik start, at most 8 numbered
  actions (one key or one click per line), the CHECKs printed as soon as blik quits; a FAIL shows
  blik's last own lines and offers "run this step again? [y/n]" in a new run folder; a y/n
  question only where a count cannot see; a CHECK counts the step's outcome, never the exact
  keys typed (h165-palette FAILed on "swap" where "swap the panes" was asked); the replay runs
  each script's exact blik command line (relative paths and cwd included). Reason: h164 held
  16 steps; the owner redid it twice over misreads ("let's never do this again!"), and the
  replay's absolute paths hid T-361.
  A script that compares a look (blik against mpv or another player) opens both at once, side by
  side, paused on the same frame, never one after the other (D-386); the replay sends every socket
  line the way the script sends it, read with the script's own parse. Reason: h177 made the owner
  quit blik before mpv opened (2026-11-27: "I wanted to compare blik's window next to mpv side by
  side"); h176's replay read the curve another way and passed where the owner's run FAILed
  (POSTMORTEM 2026-11-27).
  An hNN.sh holds only the version check and the owner's GUI steps (D-188): the headless suites
  are `just installed-test` (chrome, dialog, video on video changes, D-249; once per
  version), which the AGENT runs on the packaged binary it built, alongside the owner's test
  (D-297: the package and the hNN.sh go to the owner at once; the suites gate only the tag),
  never the owner (owner 2026-10-17: "I don't want to wait 300s when I have to
  verify the funcionalit").
  Every key route is replayed headless before handing over; a count the owner may repeat is
  checked with `>=`. A count is per feature, never per tile or per step, and checks `>= 1`;
  before handover the scripted route AND a minimal route (each feature's key once, in another
  order) are both replayed on the package and both print CHECK ok; an answer that is neither
  y nor n is asked again. Reason: h110, h111 and h113 printed false CHECK FAILs on one day
  (POSTMORTEM 2026-11-08); the owner: "Just do the test properly, at least next round".
  A version mismatch stops the script (exit 1) with the `sudo pacman -U`
  line to run first. Reason: h97 went on past its failed check, and the GUI step on the old
  binary read as "h97 broken" (POSTMORTEM 2026-11-06).
  A rerun of an hNN.sh never deletes an earlier run: each run writes
  `~/tmp/blik_test/hNN/run-N/`, and hNN.log is appended under a run header. Reason: h141's
  rerun deleted the only logs of the run that reproduced T-285 (POSTMORTEM 2026-11-14).
  The log filter passes whole lines only, so a question ends with a newline. A helper that
  forks into the background (wl-copy) gets `> /dev/null 2>&1`, or it holds the log pipe and
  `tee` waits. The redaction hides from a path to the end of its line: `(^| )/.*`. Reason: h34
  hid its y / n question until Enter, and ran ~20 s after "done" until the clipboard changed
  (journal 0111). A free-text question says "no file names" and asks again when the answer
  holds a `/`; it asks for numbers and words, never "which one" in a form a path answers.
  Reason: h116's `(^| )/[^ ]+` stopped at the first space of a typed path, and three private
  video titles reached the session (POSTMORTEM 2026-11-10).
- `TASKS.md` is the LLM's work, `TODO_human.md` the owner's queue. A done `H-n` is deleted
  in the commit that folds its result into the journal or DESIGN; an `H-n` the owner puts off
  moves to `## Parked` unchanged. Reason: ds's 512-line
  TODO_human turned into a log nobody could scan (standard rule 21).
- A TASKS row is one measured result or one feature, sized in session time (S under an
  hour, M up to half a working day, L up to one working day, nothing bigger). A done when
  that lists several independent results is split when written, the split shown to the
  owner; a FAIL found while measuring gets its own row, and the measuring row's status becomes
  `waits on T-nnn`; a row opened mid-flight is announced with its size. A row past a working
  day, or at its third journal entry, pauses the work, never the session: report its real size,
  split the rest, go on (standard rule 30). Reason: a row sized L grew to 54 commits and
  19 journal entries before the owner asked its size (2026-10-23).
- Owner items are self-contained: an `H-n`, a chat question or a final report carries in
  its own text everything the owner needs to run or decide - commands in full, and for a
  decision the proposal, each option and the done-when written out. Never "see DESIGN N /
  TASKS / TODO_human" in place of content. Reason: 2026-10-11, H-51 asked to agree T-063's
  done-when while its command table was only in DESIGN 15: "I never want to open multiple
  terminals for project just to read what you already wrote, that is EXTREMELY INEFFECTIVE".
- NEVER chmod / chown anything - the owner's files or the harness's copies. Sandboxes are
  disposable copies with an integrity check (bench/README.md). Reason: 0444/0555 bench
  copies broke the owner's own `--calibrate` (2026-09-01, D-033).
- GUI proofs: fullscreen on DP-1, a focus guard (focused app_id + fullscreen) before EVERY
  synthetic key or pointer action, scratch config/state dirs (never the owner's real
  configs), screenshots deleted after reading. Reason: a stray synthetic key lands in
  whatever window has focus.
- RESEARCH docs carry findings, DESIGN carries verdicts. RESEARCH_*.md are LIVING
  inventories (D-028): keep `Last verified:` + `Changelog:` current; a code change that
  flips a `blik: HAVE/PARTIAL/MISSING` line updates that file in the same commit.
- External reviews (LLM chats, human critiques) are folded into a journal entry (taken /
  not taken, each with a reason, attribution, date) plus DESIGN edits; the raw transcript
  is then deleted. Reason: transcripts rot and get re-read instead of DESIGN.
- Fail loudly: strict config, no silent fallbacks, no swallowed errors.
- A human-edited config file (config.toml, TOML by D-011; standard rule 32): comments, strict
  parsing, a seeded template with every setting at its default commented out (`##` prose,
  `# ` setting, said in its first lines) and a test that turns them all on and gets the
  defaults; records as `[x.NAME]` in file order, read order-keeping (toml's `preserve_order`).
  blik's form (D-340, T-355): a never-known key, a wrong type or a duplicate stops the start
  with the file, the line and the key; a key an older blik knew warns and is ignored, so an
  upgrade never stops a working config (a media library organizer's fallback, POSTMORTEM 2026-11-20). Built
  (T-355, DESIGN 39; a window start shows the errors in a window too, D-351).
  File ops never overwrite an existing file (D-019) - encoded in `fileops`, unit-tested.
- MEASURE RELEASE: judge performance only on `--release` builds (an egui/wgpu debug build
  is ~5x slower per frame; D-009, from music_player docs/EGUI_CPU.md).
- The target/ cap: builds go through the justfile, whose building recipes run
  scripts/target-cap.sh first (target/, fuzz/target or dist/src at 20 GB or more is cleaned);
  a raw cargo build skips it, so `du -s target` before one. Reason: target/ filled the root
  filesystem three times (43 GB, 51 GB, 38 GB; POSTMORTEM 2026-11-24); the owner: "when cargo
  runs over 20gb you have to run cargo clean allready".
- `just docs-check` (from `standard.just`) passes before a commit that touches docs. It
  reads docs only; never chain tests or lint into it - code checks are `just check` /
  `just test` / clippy / `just fmt-check`. A commit the pre-commit fast pass blocks (exit 1)
  is fixed, or its hit accepted after a look with `own fast accept ... --reason` (the
  standard's README, rule 17; D-193); exit 2 is reported, never bypassed with `--no-verify`.
- justfile default recipe is `help`; bare `just` never builds or runs (D-104; `make X` in
  older journals and ledger rows is `just X` now).
- ASCII only in code, docs and output (hyphen-minus, `->`, no smart quotes; `just
  ascii-check`; config files and their `.example` templates count as code); only test-data
  strings are exempt. Stricter than the standard (which
  allows unicode in docs): blik's own rule, kept (D-045). No invented abbreviations; "land"
  never means a change arrives, is merged or ships ("is done", "goes into", "ships in"); a
  physical landing stays.
  Prose width: docs-check enforces the standard's 128; blik docs are wrapped at 92.
- Shell scripts are `#!/bin/sh` or `#!/bin/bash`; no zsh-only syntax; quote globs that
  must not expand (`--include='*.rs'`); loops go in a script file, not a one-liner. A
  command left running unattended (background, `nohup`, a long test suite) gets `</dev/null`,
  so a prompt fails at once instead of waiting forever.
- Work for a sibling repo goes into `<sibling>/image_viewer_organizator_handoff.md` (shape:
  `../llm_vibecoding_standard/templates/handoff.md`); never edit a sibling's other files.
  A pending handoff from this repo already there is rewritten: state the replacement,
  carry still-standing content forward (`## Still standing`), never stack or silently
  drop an unapplied ask.
- Ask before launching subagents; do not propose them either.
- A choice offered to the owner: every option states its case against, the recommended one
  included; the premises are verified first or marked UNVERIFIED; check for an option that
  combines the others before asking (standard rule 29). More than two question modals in a
  row are labelled "modal N of M"; before more than three modals or twelve questions, one line
  gives the counts and the owner's time and offers the bulk path first (the list with a
  recommendation and case against each, accepted whole, only the argued items to modals).
  Reason: the owner had to question two recommendations in one session to find they did not
  hold (2026-10-18); 26 modals in one sitting with no warning (2026-11-22, the standard).
- An owner's question or correction is answered in the turn's first message, before any tool
  call; a lookup it needs is said, done alone, answered, and the turn ends. While the owner
  clarifies, no plan write and no work on an unconfirmed reading; what the owner must read is
  in the first or last message, never only between tool calls (standard rule 33). Reason:
  owner questions went unanswered behind tool calls and a plan was written on an unconfirmed
  reading (2026-11-22, the standard).
- A failure that reached a person or did damage gets a short POSTMORTEM entry in the commit
  that fixes it; a failed direction a full one; normal work (a test failing before done, a
  typo, a rerun) none (standard rule 28). Reason: failures were mentioned in sessions and
  never written down.
- A generated `STATUS.md` (a dashboard's summary, written by a local model) is a hint, never
  the project's record; never commit it, it sits in `.gitignore`. Reason: its text can claim
  more than the repo backs, and a tracked copy keeps the tree dirty.
- No first-person authorship for the owner in any file, commit or text for others (standard
  rule 27): the owner had blik written by the models in the `Co-Authored-By` trailers, never
  "wrote it" or "built it" themselves. Reason: owner, 2026-10-11, people taking credit for
  the models' work "are infuriating me"; the release precheck refuses it.
- Never kill a process by name or pattern (`pkill`, `killall`, `kill $(pgrep ...)`); kill only
  a pid recorded at start, or its process group. Reason: 2026-10-08, `pkill -x foot` closed
  every terminal of the owner and the session with them (journal 0098); `docs-check` fails on
  these forms.
- Sharing the box (bench_kit:D-022): before any check that loads the machine (a build, a test
  suite, a selftest, a rig check, a batch) run `python -I ../bench_kit/tools/marker.py` (0
  free, 3 a timed run is live: start nothing heavy, wait or ask the owner, 4 busy checks
  only, 5 a bench plan is on: start nothing heavy); builds and tests run under `python -I
  ../bench_kit/tools/busy.py -- CMD` (e.g. `-- just test`), which refuses while another
  session's timed run or plan mark holds the box. A session running several benchmarks in a
  row holds `marker.py plan --start "<what>"` ... `plan --end` over them (bench_kit 0.2.12,
  bench_kit:D-034). A multi-run DP-1 benchmark goes to bench_kit whole, by handoff, never split
  between a blik session and a kit session (owner 2026-10-13: "Simply handoff the plan to do
  45+40 minutes run in bench_kit"). Reason: owner 2026-10-11, "bench_kit needs to know about
  this if two sessions are running any kind of checks at the same time"; a build at 10:40 that
  day could have run inside a timed run.

## Rust experience KB
Before writing Rust that handles external input, async/tokio lifecycles,
counters/acks, config parsing, or tests, grep the index in
~/playground/claude/rust_lesson_learned/README.md and follow the matching
lesson. Copy the [lints] block from its lints.md into Cargo.toml.
After fixing a bug here that shipped, cost real debugging time or was
caught just before it shipped, or after the owner corrects how Rust is
written, run or tested here, add a KB lesson per that README's "Adding
lessons" and commit it in the KB repo, separately from this repo's commits.
Do not ask first: a lesson that meets the bar needs no separate yes, and
more stories make stronger lessons. Anything else for the KB (a fix to a
story it lists as `tracked`, a correction) goes into a `## Rust KB feedback` section of this repo's journal
entry, or, with no journal here, a paragraph starting `Rust KB feedback:` in
a commit message; never a handoff file in the KB's root: the KB pulls it
with `make intake`.

## Python experience KB
Before writing Python, shebangs, Makefile recipes or command lines that run
Python, grep the index in ~/playground/claude/python_lesson_learned/README.md
and follow the matching lesson. The interpreter is `python`, never the
3-suffixed name (`git grep -n 'python[3]'` prints nothing).
After fixing a Python bug here that shipped or cost real debugging time, or
after the owner corrects how Python is written, run, packaged or tested here,
add a KB lesson per that README's "Adding lessons" and commit it in the KB
repo, separately from this repo's commits; a lesson that meets the bar needs no
separate yes. Anything else for the KB (a status change, a correction) goes
into a `## Python KB feedback` section of this repo's journal entry, or, with
no journal here, a paragraph starting `Python KB feedback:` in a commit
message; never a handoff file in the KB's root: the KB pulls it with `make
intake`.

## GUI experience KB
Before writing code that builds or styles widgets, paints custom pixels or video, opens,
closes or tears down a window, follows the desktop theme or scaling, uses the clipboard or
drag and drop, or tests any of it, grep the index in
~/playground/claude/gui_lessons_learned/README.md and follow the matching lesson.
Before changing how the GUI looks or behaves (keys, layout, colours, dialogs, errors, saving),
read ~/playground/claude/gui_lessons_learned/house-style.md: its lines hold here unless this
repo's DESIGN has a decision row that departs from one.
After fixing a GUI bug here that shipped or cost real debugging time, or after the owner
corrects how the GUI looks or behaves, add a KB lesson per that README's "Adding lessons" and
commit it in the KB repo, separately from this repo's commits; a lesson that meets the bar
needs no separate yes. Anything else for the KB (a status change, a correction, a house-style
point) goes into a `## GUI KB feedback` section of this repo's journal entry, never a handoff
file in the KB's root: the KB pulls it with `make intake`.

## Git
- Commit each self-contained change unasked; Conventional Commits (feat / fix / docs /
  refactor / perf / test / chore, `spike:` for prototypes); one logical change per commit.
- Body has a `Reasoning:` section with the labels `What was wrong:`, `Evidence:`, `Ruled
  out:` and a `Tier: 1|2|3` line; ends with the Co-Authored-By trailer of the model.
- `git add` explicit paths, never `-A`. Push only when asked.
- Release (D-032, D-052, /pkgbuild skill + make-dist.md): a shipped-bug fix or finished
  milestone gets its `chore(release)` bump unasked (Cargo.toml + Cargo.lock + dist/PKGBUILD
  pkgver, pkgrel=1; packaging-only change = pkgrel + 1; `just deny`, `just unsafe-check` and
  `just clippy-features` pass first, since 0.6.40 .. 0.6.100 shipped known rustls / wasmtime
  advisories, journal 0344, 0345's inventory is read at each new site, and a `video` build
  without `ipc` did not compile from T-332 to T-383, D-366) -> the agent runs `namcap
  dist/PKGBUILD`, then `just build` (D-228: `just dist`, then `makepkg -f -C -c` in dist/, no
  root; only the agent runs makepkg there, since two runs in one dist/ clobbered each other on
  2026-09-01; its check() is the package's test gate, no `just test-package` before it, D-258),
  namcap on the built package -> at once the `sudo pacman -U` line, the hNN.sh and the
  handoffs; the OWNER runs only `sudo pacman -U` on the named package and tests it while the
  agent runs `just installed-test` on its binary and the hNN routes' replay (D-297) -> the agent
  checks /usr/bin/blik is that binary (sha256) -> tag vX.Y.Z on the owner's confirm and green
  suites. Never tag on `cargo run` alone
  (v0.4.2 was tagged before its package existed). Reason for 'unasked': the T-001 fix sat
  behind a 0.6.0 `make dist` (journal 0040; now `just dist`). Risky directions branch from a tag.

## Journal
- Every tier 2 / 3 change and every spike result gets `docs/journal/NNNN-slug.md` from
  `docs/journal/TEMPLATE.md`, committed WITH the code; add the `JOURNAL.md` index row.
- Plain-English teaching for an owner who does not read Rust fluently; cite commits and
  D-nnn, never restate the diff; each entry carries the assumptions + risks ledger.

## Tests
- New logic ships with tests (blik-core unit tests; `--selftest*` on generated sandboxes).
- Code commits: `just test` (the package's feature set, heif + libwebp + wasm included),
  `just test-minimal` (the `--no-default-features` build, D-087), `just clippy` (`cargo clippy
  --workspace --all-targets` with `--features blik/heif,blik/libwebp,blik/wasm` and with
  `--no-default-features`, zero warnings), `just fmt-check`; a commit that adds or moves a feature
  gate also `just clippy-features` (each feature alone, 38 s, D-366). Docs-only and justfile-only
  commits skip them; `just docs-check` + `just ascii-check` cover those.
- One run per suite (D-258): the headless suites (plugin, ipc, compare, collage, video, chrome,
  dialog) run once per release, on the packaged binary through `just installed-test`, which
  picks the suites whose area changed since the last tag (`DRY=1` prints the pick); not also on
  the dev build. A suite run while a feature is built (its own new cases) is part of the build,
  not a release check. Reason: the owner, 2026-11-08: "every release, 20 minutes of tests,
  this is getting crazy" (0.6.73 measured 14 min; the same 546 tests ran three times, plugin-test
  four).
- Videos (D-199): every build and `just test` keep the package's features (`video` adds no
  crate, and glow is the default renderer only with it). `just video-test` runs for changes to
  video code (crates/blik/src/video.rs, blik-core `videotools`, main.rs's video parts,
  scripts/video-test.py), `PARTS=...` for the parts touched; its `load` part (4K60 / 1080p60
  playback against mpv, about half the suite) only by name, `PARTS=load just video-test`, when
  how a video plays changes (video.rs's render path, the repaint over a video, eframe / glow).
  Reason: the owner, 2026-10-24: "8 minutes for video test, that's rough".
- The release's video suite (`just installed-test`'s video part) runs on this PC while it takes
  under 5 minutes (D-231; 0.6.61: 247 s); past that, trim it or ask the owner. Reason: the
  owner, 2026-11-06: "keep running video tests for next releases here, as long as it takes less
  than 5 minutes it's fine". It runs only for a release that changes video code (D-249):
  `VIDEO=auto` (default) checks the video files since the last tag, `VIDEO=1` forces it for
  main.rs's video parts or an eframe / glow / libmpv bump, a skip is printed. Reason: the
  owner, 2026-11-07: "skipping the lenghty video tests for each release".
  Inside the suite each part runs only when its own files changed since the last tag (D-263,
  `PART_AREAS` in scripts/video-test.py; `VIDEO=all` runs every part, `DRY=1` prints the pick)
  and its seconds print, the slowest first. Reason: 0.6.75's suite took 312 s; the owner,
  2026-11-08: "Time parts, skip by area".
  In main.rs, config.rs, prefetch.rs, thumbs.rs and scan.rs only a changed item (arm, closure,
  field, statement) that names video counts; comments and tests count nothing (D-289, rule B).
  Reason: 0.6.84's image-only changes ran 22 parts for 329 s (the owner, 2026-11-11: "Item level,
  all files").
- A decoder behind a cargo feature ships with fixture tests that `just test` runs (D-051).
  Reason: v0.4.2-v0.6.0 refused every HEIF/AVIF; the guard was only compile-checked
  (POSTMORTEM 2026-10-06).

## Docs-sync
A change that affects DESIGN, README, ROADMAP, TASKS, TODO_human, spikes/README or the
journal updates them in the same commit; contradicted older text is marked superseded in
that commit, pointing to the new place.

## Session close
The plan checklist (rule above) is ticked through before this block. An `H-n` added or
continued this session has its remaining steps printed in the final message, "step N of M".
Every session ends with this block, verbatim headings:
```
OPEN questions: Q-n ..., O-n ...   (or: none)
TASKS delta: opened T-nnn ..., done T-nnn -> NNNN ...
TODO_human delta: added H-n ..., parked H-n ..., removed H-n ... (or: none)
Docs touched: DESIGN X.Y (D-nnn), ...
Next blocking spike: Sn <name> / none
Commits: <hash> tier N <subject> ...
Failures: <POSTMORTEM entries written this session> (or: none)
Estimates: step N ~E min, work W, wait V; ...   (one per plan step, the mod's numbers)
```

# Compact instructions
When the conversation is compacted, keep: the plan file path (~/.claude/plans/), its
checklist state and its Checkpoint block verbatim; the current step; the D-nnn ids and files
touched this session; the open Q-n, O-n and H-n; the last session-close block. Drop: tool
outputs, file contents, exploration and dead ends. After a compaction, re-read the plan file
first, then only the DESIGN sections the current step names.

## Commands
- `just` / `just help` - list recipes. `just docs-check` - docs consistency (the standard).
- `just check` / `just test` / `just fmt` / `just fmt-check` - cargo over the workspace;
  `just test-minimal` the minimal build, `just test-features` each feature alone (scripts/test-features.sh),
  `just clippy-features` clippy on each feature alone, every release (D-366).
- `just test-sets` - the unit tests' local copy of the CC0 RAW set, bench/local/public-raw (D-327);
  `just test` fails without it.
- `just hook` - pre-commit (docs-check) + commit-msg (tier 1 bound) hooks; the OWNER's to
  run (it chmods, TODO_human).
- `just ascii-check` - non-ASCII in tracked *.rs / *.md / *.toml fails.
- `just installed-test [BLIK]` - the headless suites against /usr/bin/blik (or BLIK), once per
  version; the agent's, on the packaged binary, alongside the owner's test (D-188, D-297). It
  reads the rig's load check first (`scripts/rig-preflight.py`: foreign busy cores, not load1).
  The video part only on video changes (`VIDEO=auto|1|all|0`, D-249, D-263), the plugin / ipc / compare /
  collage parts by their areas (D-258; `SUITES="..."` forces a list, `DRY=1` prints it).
- `just clean` - the workspace, every spike's own target/ (nested ones too) and bench/scratch.
- `just dist` - the committed tree into dist/blik-<ver>.tar.gz (refuses dirty / drifted;
  `ALLOW_DIRTY=1 just dist`); `just build` (dist + `makepkg -f -C -c`) and `just install` (build +
  PRINT the `sudo pacman -U` line) are the agent's (D-228); the install is the owner's.
- `just bench` - PRINTS the benchmark commands (owner's go per run).

## Layout
- `DESIGN.md`, `POSTMORTEM.md`, `JOURNAL.md` + `docs/journal/`, `TASKS.md`, `TODO_human.md`,
  `spikes/`, `RESEARCH_*.md` + `SURVEY.md`, `BENCHMARKS.md` + `bench/`, `ROADMAP.md`
  (milestone order), `HANDOFF.md` (in-head knowledge + self-test), `justfile` + `standard.just` +
  `scripts/check-standard.sh` + `scripts/commit-msg.sh`, then `crates/`, `dist/` (PKGBUILD).
- Naming: tool, workspace and binary are `blik` (Czech "flash of light"), core crate
  `blik-core` (D-008, DESIGN sec 9).
