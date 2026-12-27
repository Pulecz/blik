# blik - ROADMAP

Ordered plan, NOT commitments - a wish-list with an order. The source of truth for scope is
DESIGN.md; this file is only about ORDER + milestone grouping. Scope discipline lives in
DESIGN sections 2 (IS/IS NOT) and 8 (risks) - resist drift toward an editor or a DAM.

## Status
Live status: CLAUDE.md "Status". Actionable rows: TASKS.md (LLM) and TODO_human.md (owner).
The dated status log this section held until 2026-10-06 is in the journal (0009-0032). The
milestones below keep their DONE markers; v1.0 is D-024 in the DESIGN decisions ledger.

Order for the open rows (D-270, 2026-11-10): batches by size, S first, then S and M, L last,
each batch's rulings at the start of its plan; amends D-261's side order below.
Then D-273 (2026-11-10): the video rows first, all in one release (0.6.82), the image side
batch next; timed steps only while the owner has ffmpegger paused.
Then D-283 (2026-11-10): the image batch in two releases, 0.6.83 = T-200, T-232, T-227,
T-106 (+ T-228, T-229, T-230, T-231), 0.6.84 = T-052, T-053, T-199 and the T-113 spike.
0.6.83 TAGGED (H-123). 0.6.84's rulings (2026-11-10): D-284 rule B for the video suite (T-233),
D-285 colour management, D-286 RAW previews, D-287 BRISQUE as its own plugin; S first (D-270).
Order (D-261, 2026-11-08): the image side's tasks -> all tasks -> the video side -> polish of
both -> then a readability rewrite (T-109), if one happens, before the public release.
Jumped by D-265 (2026-11-10): ffmpegger's clip compare (T-215 .. T-220, DESIGN 27), spike S29
first; S29 FAILed both ways, the tiles go on to spike S29b (T-220, D-266).
D-306 (2026-11-13): before the public release the video side gets no libmpv rewrite, only
T-257's targeted mpv reading (T-258 in it) and spike S31's step back (T-259); after the release
the hybrid (T-260's design: blik's own libav + libplacebo path for the compare, the grid's flips
and the sheets; libmpv keeps the view, the tiles and the media library organizer), then the
whole-mpv reading (T-261). Every video path speaks mpv's protocol (D-307).
D-308 / D-309 (2026-11-13): before the release also T-264 (the first video frame) and T-266 (the
clip compare's frame ring, 512 MiB by default); T-265 (a Mesa report) after it; DESIGN 32 ruled at
the release.
Then D-339 (2026-11-20): T-322 -> spike S35 (T-349, then T-347 on PASS) -> the Viewer and files
S rows (T-327, T-329, T-330, T-333, T-334, T-335) -> the M rows over several sessions (T-326,
T-328, T-331, T-332, then T-336 .. T-340) -> the video rows; a video row the viewer work needs
goes along.
Then D-341 (2026-11-24), as versions of rows that wait on nothing: 0.6.114 S35 + the S rows ->
0.6.115 T-347 + T-328 -> 0.6.116 the palette T-332 -> 0.6.117 T-336 .. T-340 -> 0.6.118 T-339,
T-326, T-331, T-355 -> 0.6.119 the video S rows T-352, T-353, T-354. T-322 is done (B-82,
journal 0373); T-334 is parked after the public release with T-011.

Next (D-158, 2026-10-13): T-081 big-JPEG first paint -> T-082 JPEG XL decoder spike + T-083
WebP through libwebp -> spike S22, libmpv inside blik (T-104, D-164) -> the plugin line
T-090..T-096, T-098..T-103 (D-160, D-163; its own TASKS section since 2026-10-24, D-196) ->
the comics line (T-084 strip file, T-085 strip view, T-086 cbz / cbr, T-087 / T-088
explored); T-089 redoes every viewer's research (D-159; done 0343).

## v1.0 definition
AMENDED 2026-12-23 (D-449, D-508): the first public release is 0.8, an alpha, not 1.0: Linux by packages for
Arch, Nix, Debian and rpm systems, and a Windows version to try. What 1.0 means did not change.
AMENDED 2026-10-11 (D-127): v1.0 is an end, not a set of gates. 1.0.0 is tagged only when
the owner runs out of ideas, and ships with plugins that turn on / off plus a PKGBUILD that
builds minimal, all or in between (D-128, DESIGN 14). blik goes public only at 1.0, with a
prepared presentation and convincing benchmark numbers on a public picture set (T-068,
T-069; privacy D-130). The gates below (D-024, D-111, D-113, D-119) stay as wanted pre-1.0
work, no longer gates. The order of the next work is D-131 ("### Next" below).
AMENDED 2026-10-12 (D-151): no task waits for after 1.0. Color management (T-052), RAW preview
(T-053) and WASM plugins (D-143, RESEARCH_plugins.md) come before it; every "post-1.0" and
"post-v1" below means "later, still before 1.0". Benchmarks until the release measure blik with
swayimg and qView as unpublished controls; the comparison with every viewer runs once, overnight,
before the public release (D-152, T-069), on CC0 / public-domain pictures (D-153, T-068).
AMENDED 2026-10-09 (D-119): compare view (T-051) is a v1.0 gate again, before the full bench;
color management (T-052) and RAW preview (T-053) stay post-1.0 (SUPERSEDED 2026-10-12, D-151:
before 1.0).
AMENDED 2026-10-08 (D-111): v1.0 = O-7 (egui 0.37) + R-7 + a delta audit + T-022 + the full
bench; blik goes public only after O-7. Compare view (T-051), viewer color management (T-052)
and RAW embedded preview (T-053) stay wanted but are no longer v1.0 gates. The paragraph below
is the older definition.

Owner, 2026-08-28; amended 2026-08-29 after the research re-check + BENCHMARKS.md. v1.0 =
v0.5 + v0.6 + v0.7 + v0.8 + v0.9 below: the three feature milestones, then TABLE STAKES +
the two PERF DEBTS the benchmark measured (viewer memory budget, startup cost) + O-4 / O-8
in v0.8, then the research-driven v0.9 (COMPARE view, COLOR MANAGEMENT, JXL, RAW as embedded
preview after spike S7), and finally O-7 + R-7 + a BENCHMARKS re-run as the v1.0 gate.
EVERYTHING ELSE (collections, persistent marks / flags / buckets, ratings, the palette, IPC
/ hooks, follow-mode, live filter, archives, presets, full RAW decode, ...) is post-1.0. The
2026-08-28 version of this paragraph (v0.8 as the last pre-1.0 slice, compare + color
management post-1.0, RAW post-v1) is SUPERSEDED by the owner's 2026-08-29 rulings (and
`--no-gpu` moved INTO v0.8 on 2026-10-06, D-047): the research showed compare + color
management are the widest gaps against every culler, and 3 of 4 pro cullers open a RAW by
its embedded JPEG, which is cheap.

## Product milestones (curated from DESIGN section 5)
Each milestone is a shippable slice; earlier ones validate the core bets before the rest is
built. The numbering was re-cut on 2026-08-28: what shipped as v0.3/v0.4 was narrower than
first planned (grid only; viewer polish instead of structural edit), so the unshipped
contents moved forward.

### v0.1 - minimal viewer (the mpv-replacement bet)  [DONE, v0.1 + v0.1.x]
Open one image FAST; riffle (next/prev with lazy prefetch + in-flight handoff); zoom / pan /
rotate; fixed- scale + fit modes; EXIF orientation; JPEG/PNG/GIF/WebP/SVG (+ optional
HEIF/AVIF); reactive GPU render (egui); arrows + hjkl; the O-1 command keymap + TOML config;
animated GIF/WebP.

### v0.2 - cull (the differentiator)  [DONE]
Marks + batch (marked-if-any-else-current); config `[targets]` bins; move/copy/trash +
AUTO-ADVANCE + single-level UNDO; Delete = trash, Shift+Delete = permanent; native file ops
(argv, no shell).

### v0.3 - grid overview  [DONE]
Virtualized thumbnail grid (`blik .`) on a blik-core worker-pool with a byte-budget cache;
Enter toggles viewer<->grid; keyboard cursor nav; cull from the grid; `[perf]
thumb_workers`.

### v0.4 - viewer polish + cull safety  [DONE]
Zoom-to-cursor; cull arm-lock (`c`, locked by default); folder sort (name/mtime/size);
slideshow; gif frame-step; field-configurable info overlay.

### v0.4.1 - mouse + review hardening  [DONE]
Grid click / double-click / right-click, viewer click nav + middle-click fit (`[mouse]`),
key auto-repeat for movement; cull undo never overwrites / never desyncs; config typo
warnings + file-order keymap; CLI usage errors + `--help`; overlay correctness (journal
0021).

### v0.4.2 - perf core  [DONE]
Tagged 2026-09-01 on the quick numbers: next 32, RSS 253 = floor + budget, idle 0.0, open
245; full bench skipped by owner ruling.
Pulled forward from v0.8 on 2026-09-01 (owner's ruling after the twelve-viewer round,
journal 0024): the ARCHITECTURAL half of the perf debts, because v0.5 (cache resets on
`Playlist::replace`), v0.9 (compare view = two frames live) and RAW preview (decoder trait)
all build on the cache shape and the decode path. Contents: O-13 INSTRUMENTATION ONLY
(`--verbose` stamps `t_app_new` / `t_first_frame` / `decode_ms` / `scale_ms` / `upload_ms`,
`--selftest` prints decode + RSS, bench.py records them - DONE); O-14 `[perf] cache_mb`
(default 256) with the prefetch radius derived from it; O-8 decode-to-fit (neighbours cached
at fit size, full-res on demand when zoomed past fit; the max_tex downscale leaves the UI
thread); a three-minute `bench.py --quick` regression preset (blik + swayimg + qView) to run
before a feature is committed; a headless decode-crate spike (png vs zune-png, image-jpeg vs
turbojpeg DCT scaling) whose verdict feeds v0.8. STATE: all of it was done the same day
(c50e37d, 8579eec, 8c7f720, 7a09190 + the decode-to-fit commit; journal 0024) - headless
`--selftest` RSS on the 16 MP folder 506 -> 150 MB with radius 8, scale 6-8 ms per
neighbour. Windowed `--quick` (blik only, same day, BENCHMARKS.md "Regression preset"): next
43 ms PASS, idle 0.0% PASS, open 246 vs 241 inconclusive at N=10 (bimodal runs), RSS 469 ->
290 MB against the 179 gate. The smaps diagnostic (owner's go, same day) split the 290: 155
MB toolkit floor (107 = Mesa RADV's libLLVM + libgallium), 2 x 60 MB full frames the first
window decoded before the first frame's fit bound, 50-60 MB glibc arena slack. The last two
are fixed (fit bound appearing -> `shrink_to_fit` from the cached frame; `mallopt` mmap
threshold pinned at 1 MiB): RSS = floor + budget, 178 MB at open, 251 MB flat after
navigation with the 256 default, 188 flat at `cache_mb = 32`. Gate RESTATED: floor + budget
with zero slack; owner ruled the 256 default stays (low-RAM users lower `cache_mb`, caveats
in the config template). Second `--quick` on 48dd5ec: RSS 253 MB flat, next 32 ms (-24%: the
first neighbour is a fit copy now), open 245, idle 0.0. OWNER RULING (2026-09-01, later):
tagged v0.4.2 on those numbers; NO full `make bench` for 0.4.2 - the other viewers' rows are
known and unchanged, so BENCHMARKS.md's twelve-viewer tables stay at 0.4.1 until the next
release-time batch (`make bench` returns at a later release, not this one). Micro-tuning of
wgpu init (PipelineCache, lazy font atlas) STAYS in v0.8: O-7 replaces the vendored eframe
and would discard it. Gates: RSS under swayimg's 179 MB on the 16 MP folder, next-image <=
45 ms, open not worse than 241 ms, idle 0%. Every display-taking bench run needs the owner's
explicit go for that run.

### v0.5 - folder tree + runtime targets  [DONE]
DONE 2026-09-01, tagged v0.5.0 after the owner's package test (journals 0025 / 0026);
`--quick` with the panel open still unmeasured.
The XnViewMP-style folder-tree side panel, exactly as the owner chose it (DESIGN sec 5
"Folder TREE"): lazy whole-filesystem tree revealed to the opened folder, a toggle in both
viewer and grid, own `[keys.tree]` table, click / Enter loads a folder into grid + viewer,
digits / context menu SET TARGET N at runtime (state file
`$XDG_STATE_HOME/blik/targets.toml` over config, save-or-forget prompt on exit), "New
folder..." from the tree, drag-and-drop of marked / current images onto a folder (shift =
copy) with spring-load, lazy per-folder image counts (`[tree] counts`), natural sort of
folder names. Build shape: spikes/tree_panel/RESULTS.md "Decision" (blik-core `tree`
module + counts pool; bin `tree.rs`; `Playlist:: replace` + cache resets; `[tree]` config;
targets state-file writer). Also here: recent-dirs, the LocationSource seam if it falls out
naturally. BUILT 2026-09-01 by Fable 5 (owner's call): everything above plus the owner's
three extras - natural sort as the default `[view] sort`, companion files travelling with
cull ops, recent folders (`recent.toml` + picker). The LocationSource seam did NOT fall out
(a folder load is `Playlist::replace` over `scan_dir`; the trait waits for a second location
kind). Not built: off-thread reveal on a slow mount (synchronous on panel open, 2 ms local /
39 ms sshfs).

### v0.5.1 - recursive open + `[colors]`  [DONE]
DONE 2026-09-01, tagged v0.5.1 after the owner's package test + a fullscreen GUI proof of
the colors / -r order / grid marks; journal 0027.
Owner's asks after v0.5.0: (1) `-r` / `--recursive` and `[view] recursive` - a directory
loads its subfolders (own images first, then each subfolder; dot-folders pruned; one
filesystem); a directory among several arguments expands in place (they used to be dropped);
the tree's shift+Enter / "Open recursively" per folder (pulled from post-1.0). (2)
`[colors]`: background, grid_background, panel_background, accent, mark as `"#rrggbb"` -
full theming stays later; chessboard stays v0.8.

### v0.6 - structural edit  [TAGGED v0.6.0 2026-10-06]
v0.6.1 tagged 2026-10-06 (HEIF/AVIF fix, journal 0040). v0.6 CLOSES with 0.6.2: edit undo
(D-048, D-053, T-020) + configurable companions (D-056, T-024). Resize / convert moved to
v0.7 (D-054) - the text below saying "later v0.6.x slices" is superseded. [Spike S8
edit_writeback PASSED 2026-09-16 (journal 0028); slice A rotate/flip write-back BUILT the
same day (journal 0029: alt+r / alt+shift+r / alt+h / alt+v in viewer + grid, JPEG lossless
via turbojpeg + EXIF reset, PNG re-encode, lossy formats refused, atomic overwrite, `[edit]
rotate_keeps_mtime`), GUI proof PASSED 2026-09-22; non-MCU-aligned JPEGs warn-then-re-encode
on a confirming second press since 2026-09-22 (journal 0030, `[edit] jpeg_lossy_fallback` +
`jpeg_fallback_quality`; the owner superseded the REFUSE-only ruling), plus satty-style
unbound-key feedback in the status line. CROP BUILT 2026-10-01 (spike S9 + journal 0032:
alt+c rubber-band with handles + satty modifiers, lossless MCU-snap JPEG + exact PNG, mtime
always updates); the owner's package test pending; resize / format-convert are later v0.6.x
slices per owner ruling 2026-09-16.] Crop / rotate / flip / resize / format-convert
WRITE-BACK (lossless JPEG where possible, O-6; oculante does the JPEG rotate through
turbojpeg's lossless transform - the same recipe). O-8 and O-4 moved to v0.8 on 2026-08-29:
they are perf debts the benchmark measured, not edit features.

### v0.7 - CLI batch + core ops
CLI batch convert/resize/compress (engine per O-2, after the processing/compression sweep)
as a thin front-end over blik-core's native structural ops + encoders (the same code as the
GUI edits). Ruled 2026-10-06 (D-054..D-058, journal 0042): resize (T-002) and convert
(T-003) are built here once in blik-core, with a GUI key and a CLI subcommand on top; `blik
<subcommand>` in the same binary, `-o DIR` required; the crop aspect list (T-004) and bulk
rotate over marks (T-005) move here. First the batch-use research sweep (T-006) ends in a
ranked cut list the owner rules - only the truly useful ships in v0.7.0, the rest is later,
an on/off extra (O-15, T-025) or out. Spike S11 (burst grouping, T-026) runs in v0.7; the
feature is built only on PASS. Ruled 2026-10-07 (D-064..D-068, journal 0049): v0.7.0 =
shrink + convert, rename by date + date folders, strip + auto-orient, `blik check` + stats;
nothing cut - the rest of the list follows as v0.7.x slices (T-034..T-041), sRGB with the
v0.9 colour work. Organize commands move in place behind a dry run and an undo log (D-066).
Order ruled 2026-10-07 (D-073): v0.7.0 = that set + lossy WebP (T-039) + build tiers
(T-027) + the `?` help (T-028); then v0.8; the v0.7.x slices (T-034..T-040, animated WebP
T-043) interleave with v0.8 when the owner asks.

### v0.8 - table stakes + perf debts  [re-sliced 2026-08-29]
Added 2026-10-06: OPEN WITH / external editors (D-046, T-021) and the `--no-gpu` low-VRAM
fallback (D-047, spike S10 first, T-019) - BUILT for 0.6.21 (S10 PASS, D-106, journal 0089).
TABLE STAKES, what every daily-driver viewer has and blik still lacks (2026-08-28 audit):
fullscreen toggle with its own default fit [XnViewMP]; chessboard background for
transparency; (NATURAL sort as the default `[view] sort = "natural"` mode and recent dirs
moved to v0.5 on 2026-09-01 - built there); copy image / path to the clipboard;
drag-and-drop a file INTO the window to open it; resume last session (folder + cursor,
O-5-lite without the DB); nearest/linear filter toggle when pixel-peeping; magic-byte format
sniffing [Loupe/glycin]. PERF DEBTS from BENCHMARKS.md (2026-08-29): a VIEWER MEMORY BUDGET
(`[perf] cache_mb`, default 256, prefetch radius derived from it; today a hard-coded radius
3 holds 7 full-res frames = 498 MB on a 16 MP folder, worst of seven viewers) with O-8
scaled-decode-to-fit so neighbours are cached at fit size + embedded-thumbnail-first;
STARTUP COST (window mapped at 191 ms, last of seven: split and cut the wgpu adapter /
surface / pipeline init - PipelineCache, lazy font atlas, measure each with the `--verbose`
stamps; O-13); the on-disk freedesktop thumbnail cache (O-4) - the real fix for the
transient full-size-decode peak RSS in the grid.

### v0.9 - compare + color + formats  [new 2026-08-29, from the research re-check]
AMENDED 2026-10-08 (D-111): JXL shipped (T-040); compare (T-051), color management in the viewer
(T-052) and RAW preview (T-053) move to post-1.0, wanted. AMENDED 2026-10-09 (D-119): compare
(T-051) is back in v1.0; color and RAW preview stay post-1.0.
COMPARE VIEW: 2-up, linked zoom / pan, one active + one reference pane, cull keys live
inside it (the Photo Mechanic / FastRawViewer / darktable / digiKam consensus; XnViewMP's
N<=4 tiles post-1.0). COLOR MANAGEMENT: embedded ICC -> sRGB on decode via moxcms (the
glycin recipe; untagged = sRGB; monitor profiles post-1.0). JPEG XL decode (jxl-oxide, pure
Rust; NOTE glycin/Loupe use jpegxl-rs over libjxl 0.11, XnViewMP libjxl - the S3 spike
compares jxl-oxide against libjxl before the choice is final). RAW = EMBEDDED PREVIEW FIRST:
open a RAW by its embedded JPEG (what 3 of 4 pro cullers do by default; size gate +
orientation), behind the decoder trait; spike S7 picks the crate and gates it; full decode
stays post-1.0. JXL + RAW preview are also the first S3 format spikes.

### Next (D-131, owner 2026-10-11)
1. T-061: the probe's refresh groups, offline over the existing results.
2. IPC for the media library organizer: the control socket (T-063) and plain http://
   pictures (T-074) DONE 2026-10-11 (journal 0124, D-135); https (T-064) DONE 2026-10-11
   (journal 0128).
3. Collage and slideshow (T-065): several layouts a key cycles; collage pages, a rolling
   collage, transitions, order and timing control; from the folder or marks, a set over IPC,
   or an image set; the media library organizer's slideshow progress bar (D-138). DONE
   2026-10-11 (journal 0129).
4. Spike S17 (T-070): a video's first frame as a plugin; an animated preview if cheap.
5. Spike S19 (T-077, D-139): a WASM pixel filter and its cost; new rows come after the old
   ones (the owner, 2026-10-11).
6. Then unordered, the owner picks: chrome modes (T-062, DONE 2026-10-12, journal 0135), compare (T-051, DONE 2026-10-11,
   journal 0125, D-136), plugins + presets
   (T-066, DONE 2026-10-11, journal 0130), new measurements (T-067), the public picture set (T-068), a Windows try-build
   (T-071, S18). The public 1.0 prep (T-069) comes last.

### v1.0
SUPERSEDED 2026-10-11 as gates (D-127): the items below are wanted pre-1.0 work; 1.0 itself
is "out of ideas" plus plugins and presets, public only then.
AMENDED 2026-10-08 (D-113): T-011 drag-and-drop is post-1.0; the long bench runs after T-022 as a
0.6.x baseline, and v1.0 reruns only the rows the eframe swap and the delta audit change.
Gate order (D-063, D-111, D-119): the deep audit (T-030, done) first, then O-7 (egui 0.37), R-7,
compare view (T-051), a delta audit of the code since 0.6.21, and the full bench last - the bench
must measure the code that ships.
= the above shipped + packaged; O-7 (drop the vendored eframe once a release carries
PR #8398; re-measure occluded CPU; DONE 2026-11-03 as T-017 on eframe 0.36.2, D-212); R-7
(open-to-pixels + grid on a slow CPU, owner-run); BENCHMARKS.md RE-RUN with the same harness
so the v1.0 numbers replace the 0.4.1 ones, plus a many-thousand-file folder set (the metric
blik is expected to win) and a decode-isolating metric. Tag on the owner's confirm.

### post-1.0 - polish + extend
AMENDED 2026-10-11 (D-127, D-131): the IPC remote-control protocol and the media library organizer's
integration moved up to "### Next"; "post-1.0" in this file now means later and unordered, since 1.0 is
the end (D-127). AMENDED 2026-10-12 (D-151): later, and still before 1.0.
AMENDED 2026-11-15 (the owner's brainstorm round 1): rows now exist for the folder watch (T-326), sort by
capture time (T-327), time-gap groups (T-328), mark range / invert (T-329), the rating threshold (T-330),
compare with 3-4 panes (T-331), the command palette (T-332, DESIGN 36), per-image view state (T-333), drag
out (T-334) and the satty example on a copy (T-335); the palette's later parts are T-336 .. T-340 (D-331);
the live filter is done (T-200), EXIF-date folders are
`blik datefolders` (T-031).
Live filter box; collections (central opt-in DB, cross-folder, become the nav set; O-5
SQLite); flag- buckets; mark range/invert (done 2026-11-24, T-329); ratings (0-5, separate
from marks); per-image
view state (O-5; for one session `[view] remember`, T-333, 2026-11-24); info-overlay
`{token}` templates; the ':' + Ctrl+P command palette; Tier-1
external-process hooks + the bidirectional IPC remote-control protocol (O-3; also the home
of the "second instance inheriting memory" idea); the organizer's image-backend integration;
follow-mode (vimium thumb labels); archive/cbz viewing; config presets (vim/mc); sort by
EXIF date; adjacent folder loads (recursive shipped in v0.5.1); inotify watch (built
2026-11-24, T-326); persistent
marks / flags with filter-by-flag (Geeqie's 10 marks) and collections (.gqv-style
cross-folder lists) - not before 1.0 because blik's target folders ARE the persistent state;
compare view with per-tile offsets (2-up is v0.9; up to four panes built 2026-11-24, T-331);
monitor ICC profiles; a
pane-aware benchmark detector + the five calibrate-only viewers published; the gallery-open
metric on the 150k folder (owner-run).

### post-v1 - the big/aspirational
AMENDED 2026-10-12 (D-151): before 1.0 too, when the owner orders it; WASM plugins first
(three proposals in RESEARCH_plugins.md).
WASM plugins (Tier-2 runtime, DESIGN section 12) + the web build; perceptual near-duplicate
grouping (burst culling); TUI re-scoped 2026-08-29 to a cull STRIP + one `--print` /
thumb-to-file CLI verb (kitty graphics protocol, sixel only where foot is the terminal - S4
gates it); full RAW decode backend (LibRaw or rawler behind the trait; the embedded preview
ships in v0.9); light color adjustments (D-003 "maybe", only if it stays disciplined). Color
management moved to v0.9 on 2026-08-29. Annotation (owner-added 2026-09-22, PROPOSED not
ruled): never in-app tools - delegate to satty via an O-3 hook / opener on a COPY, reload on
save [RESEARCH_satty.md; DESIGN sec 5 "Annotation"]; the pulled- forward pieces live earlier
(clipboard copy-command = v1.0 table stake, crop modifier grammar = v0.6.x crop, unbound-key
feedback = BUILT v0.6 2026-09-22, journal 0030).

## Environment notes
- Target: Linux/Wayland (developed on Arch, foot terminal, sway/wlroots; owner's box is a
  Ryzen 9950X3D - validated on a slow CPU too, R-7: a Core m5 laptop, journal 0153).
- Rust 1.98 (Arch package).
- Heavy measurements + windowed runs on the owner's real folders are the owner's; Claude
  runs bounded, self-exiting benchmarks and fullscreen GUI captures on sandboxes itself when
  a display is available (see the memory + CLAUDE.md execution model;
  spikes/tree_panel/RUN.md "Rig gotchas" for the focus guard).
