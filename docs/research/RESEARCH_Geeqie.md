# RESEARCH: Geeqie

> D-159 (2026-10-13): blik is GPL-3.0-or-later (D-129), so this file's "behavior + ideas
> only" guard is superseded where the licence named below allows code reuse: MIT, BSD,
> Apache-2.0, MPL-2.0, LGPL and GPL-2.0-or-later / GPL-3.0-or-later code may be copied with
> its notices; GPL-3.0-only code only per case with the owner. T-089 re-reads the code.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-11-14 (round 2 section, reference/geeqie 284c855). Changelog: 2026-11-24
the mark range and invert flipped to HAVE (T-329); 2026-11-14
round 2 (T-089): the decoders, big pictures, archives and the first paint read from the
clone, the licence from its source; 2026-09-01 natural sort flipped to HAVE (v0.5 default);
2026-09-01 measured section superseded by the published 2026-09-01 numbers (geeqie -f);
2026-08-27 written; 2026-08-29 unfrozen (rule change); 2026-08-29 refreshed (blik status vs
v0.4.1 + rulings, citations re-checked, measured section added, deepened). Source:
reference/geeqie/src (C++ on GTK4 >= 4.18 [meson.build:66]; read-only clone at f754c55,
2026-08-26, only the `continuous` tag is present). License: GPL-2.0-or-later (COPYING) -
behavior + ideas only, no code copied. Identity + maintenance: John Ellis's GQview fork, the
CLOSEST open tool to blik's "fast keyboard culler with light organizing". ACTIVE: 3.1
released 2026-08-03 ("Completed GTK3 to GTK4 migration" [NEWS:1-4;
github.com/BestImageViewer/geeqie/releases, accessed 2026-08-29]), 3.0 pre-release
2026-07-13, 2.9 2026-06-27 [same]; last commit 2026-08-26 "Fix #2523: Auto next folder" [git
log]; a `continuous` pre-release is rebuilt on every push (2026-08-29) [releases page]. All
line numbers below are against the f754c55 checkout.

## 1. Marks (numbered flags) - exact
- TEN marks, hard-coded: `FILEDATA_MARKS_SIZE 10` [src/main-defines.h:79]; the file list has
  a compile-time `#error this needs to be updated` guard if that number changes
  [src/view-file/view-file-list.cc:776-778].
- Storage in RAM: one `guint marks` bitmask + one `guint valid_marks` per FileData; a zero
  valid bit means "reread this mark from its provider" [src/filedata.h:228-229].
  `file_data_get_mark` consults a per-mark registered getter when the bit is not valid
  [src/filedata/filedata.cc:1232-1258]; `file_data_set_mark` XORs the bit, holds a ref on
  the FileData while ANY mark is set ("keep files with non-zero marks in memory"), bumps the
  version and sends NOTIFY_MARKS [src/filedata/filedata.cc:1267-1292].
- FILTER BY MARK: `file_data_filter_marks` = `(marks & filter) == filter` - checking several
  marks is an AND, not an OR [src/filedata/filedata.cc:1294-1298]; list filter drops
  non-matching entries [1301-1320]. The filter mask comes from ten toggle buttons in the
  file pane's marks bar [src/view-file/view-file.cc:1524-1536, 2212-2226]; `filter-mark-N`
  actions toggle those buttons and force the marks bar on [src/layout-util.cc:2006-2013].
- UI surface: ALL TEN everywhere, not 1-6 (the 2026-08-27 file was wrong): ten mark columns
  in list view [src/view-file/view-file-list.cc:63-64, 766-775], 16 px per mark reserved
  under every icon-view thumbnail [src/view-file/view-file-icon.cc:53, 204], ten "Mark N"
  submenus each with Toggle / Set / Clear / Select / Add / Intersect / Deselect / Filter
  [data/ui/menu-main.ui:212-250 for Mark 1; ten submenus counted], marks shown in the
  collection window too [src/collect-table.cc:1972], marks appended to the fullscreen OSD
  [src/image-overlay.cc:356-375], per-mark tooltip text is a preference [src/options.h:142;
  src/rcfile.cc:1151-1163]. Show/hide the whole marks UI = `show-marks`
  [src/layout-util.cc:1977-1985, 3184-3188].
- SET ALGEBRA between a mark and the selection, both directions: mark -> selection with
  MTS_MODE_MINUS / SET / OR / AND; selection -> mark with STM_MODE_RESET / SET / TOGGLE
  [src/filedata.h:98-109]; entry points [src/layout.cc:1312-1325] -> per-view
  implementations [src/view-file/view-file.cc:337-352;
  src/view-file/view-file-list.cc:1440-1470]; the menu callbacks are templates over (mode,
  mark) and map mark "0" to mark 10 [src/layout-util.cc:1988-2004].
- DEFAULT KEYS (the 2026-08-27 "no default keys" claim was HALF wrong): the shipped accel
  map [data/accels.ini, loaded by accel_map_load_merged, src/main.cc:775; an older `accels`
  file is converted on upgrade, src/main.cc:725-772] binds `toggle-mark-N` to the bare digit
  N and KP_N (1..9, and 0 = mark 10) [data/accels.ini:1008-1036], `select-mark-N` to Ctrl+N
  [data/accels.ini:876-877], `show-marks` to `m` [data/accels.ini:942-943]. UNBOUND by
  default: set / clear / add / intersect / deselect / filter-mark-N and clear-marks
  [data/accels.ini:396-397, 432-433, 459-460, 552-553, 597-598, 714-715, 909-910]. Ratings
  ARE bound: Alt+KP_0..5, rejected = Alt+KP_Subtract [data/accels.ini:816-835]. Every action
  is also reachable from the CLI via `--action <name>` / `--action-list`
  [src/main.cc:132-133; data/completions/geeqie:5 lists mark-0..9, set-mark-0..9,
  filter-mark-0..9, ...].
- PERSISTENCE (1) - the central `marks` file: `$XDG_CONFIG_HOME/geeqie/marks`
  [src/main.cc:354, 375-385; src/ui-fileops.cc:200-222 for get_rc_dir]. Format: first line
  `#Marks lists`, then one `path,<decimal bitmask>` line per file, then `#end`
  [src/filedata/filedata.cc:2845-2853, 2899-2910]. Loaded at start [src/main.cc:850], saved
  at exit when `marks_save` is on - and it is ON BY DEFAULT ("save marks on exit", default
  TRUE) [src/main.cc:894; src/options.cc:111; src/options.h:141; src/preferences.cc:3095],
  so this is not opt-in as the 2026-08-27 file said. Loading skips paths that no longer
  exist [src/filedata/filedata.cc:2878] and leaks a FileData per row (own TODO) [2882-2884].
  No per-file sidecar is ever written for marks.
- PERSISTENCE (2) - a mark bound to a KEYWORD: `meta_data_connect_mark_with_keyword`
  registers get/set functions for mark N so it mirrors one keyword of the keyword tree;
  setting the mark rewrites the keyword list through `metadata_write_list`
  [src/metadata.cc:1120-1135, 1142-1180], i.e. through the deferred write queue of sec 5 - a
  keyword-bound mark ends up in the XMP sidecar / the original / the central metadata dir
  per the metadata settings. The keyword tree shows "1".."9","0" next to bound keywords
  [src/metadata.cc:1174-1177].
- Search can match on marks [src/search.cc:2450, 3329]; `--get-file-info` prints them [NEWS,
  2.6].
- WHAT MARKS ARE GOOD FOR (from the code, not the manual): a keep/reject pass that never
  touches files - riffle with `1` = keep, `2` = maybe; then Filter mark 1 shows only the
  keeps, or Ctrl+1 turns mark 1 into the selection and the next Move/Copy/Delete acts on it;
  Intersect/Deselect give "keep AND NOT maybe" without a dialog; ten independent bins
  overlap freely (one image can carry several); the bitmask survives restarts through the
  `marks` file; a keyword-bound mark is a one-key tagger for people who do want keywords.
- blik: PARTIAL (v0.2 marks: `m` toggle / shift+m clear / count, cull acts on
  current-or-marked; anchor/range/invert since T-329; paint/jump + named bins + `%m`
  token PLANNED).
  PROPOSED: KEEP one mark bit through v1.0; persistent marks, filter-by-flag and
  flag-buckets are POST-1.0 by ruling - file Geeqie's AND-filter semantics, the
  mark<->selection algebra and the central `path,bitmask` file (central state, no sidecars,
  survives restarts) as the reference design for that slice. REJECT keyword-bound marks (XMP
  write-back is rejected by design).

## 2. Collections (.gqv) - exact
- WHAT: a saved, ORDERED, CROSS-FOLDER list of absolute paths; bytes never move. On disk:
  plain text, header `#Geeqie collection` + `#created with Geeqie version X`, optional
  `#geometry: x y w h` (the collection window), then per entry an optional `#i <note>` line
  and the path in double quotes, then `#end` [src/collect-io.cc:65, 571-588]. Loader:
  anything inside double quotes is a filename; the official header switches OFF the
  invalid-entry limit so MISSING files are kept in the list ("needed for the collection
  manager to work"); the GQview 2.1.5 header is accepted unchanged
  [src/collect-io.cc:247-300].
- WHERE: `$XDG_DATA_HOME/geeqie/collections/*.gqv` [src/ui-fileops.cc:223-229;
  src/main-defines.h:33, 48]; `geeqie NAME` resolves a bare name against that dir
  [src/collect.cc:322-327].
- IN RAM: CollectionData {path, name, list, sort_method, changed, collection_path, ...}
  [src/collect.h:59-82]; CollectInfo {fd, pixbuf, flag_mask, infotext} per item
  [src/collect.h:38-44]; per-item "information text" is the `#i` line (added 2.7) [NEWS].
- THE COLLECT MANAGER: every file move / rename / delete / add in Geeqie queues a
  CollectManagerAction {oldpath, newpath} and the manager rewrites EVERY .gqv in the
  collections dir so on-disk collections FOLLOW the file - even for collections whose window
  is closed [src/collect-io.cc:626-660, 1031-1050]. This is why the loader must tolerate
  missing paths.
- THE NAV SET: opening an image from a collection makes the COLLECTION the navigation set.
  `layout_image_set_collection_real` switches the image, then READ-AHEAD decodes the next
  (or previous, when moving backwards) COLLECTION entry when `image.enable_read_ahead` is on
  (default TRUE) [src/layout-image.cc:1489-1512; src/options.cc:130]; next / prev / first /
  last consult `collection_next_by_info` / `collection_prev_by_info` /
  `collection_get_first` / `collection_get_last` [src/layout-image.cc:1764-1775, 1854-1861,
  1916-1924, 1943-1948]; slideshow can start from the collection
  [src/layout-image.cc:224-228]; `--tell` prints "filename [and Collection]"
  [src/main.cc:190]. Collections keep their OWN sort [src/collect.h:62].
- HOW THEY GET FILLED: append from the main window / selection / drag-drop; the sort bar in
  collection mode appends the current-or-selected image to a bookmarked collection with
  single-level undo (undo = remove from the .gqv) [src/bar-sort.cc:238-252, 320-325,
  359-361]; `collect_manager_add` adds through the journal when the window is closed
  [src/collect-io.cc:1052-1062].
- WHAT COLLECTIONS ARE GOOD FOR: "gather, then act" across folders - pick from ten
  directories into one ordered list, view/cull THAT list with read-ahead, slideshow it, come
  back next week and it is still valid because the manager followed your moves. They are not
  albums with metadata: no tags, no ratings, just paths + a note + a window geometry.
- blik: MISSING. PROPOSED: POST-1.0 (collections are post-1.0 by ruling). When that slice
  opens, the .gqv facts to lift are: plain-text ordered path list, tolerate-missing on load,
  and a move/rename journal that keeps saved lists valid - NOT a DB. The pre-1.0 equivalent
  of "gather then cull" is marks + `[targets]` inside one folder.

## 3. Sort bar = the cull-to-folders engine (blik's cull, near-verbatim)
- A user-curated bookmark list of destination folders (or collections: `MODE_FOLDER` /
  `MODE_COLLECTION`) with one ACTION: `COPY` / `MOVE` / `FILTER` (run an external command)
  [src/bar-sort.h:33-41]. Selecting a bookmark applies the action to the current-or-selected
  files, records undo, and AUTO-ADVANCES: COPY and FILTER call `layout_image_next`
  explicitly; MOVE advances implicitly because the file leaves the list
  [src/bar-sort.cc:268-296].
- SINGLE-LEVEL UNDO: the last src list + dest list + action; undo MOVE moves the files back,
  undo COPY deletes the copies, undo collection-add removes the entries
  [src/bar-sort.cc:158-236, 238-266]. A new action overwrites the undo slot.
- Trash: `file_ops.use_system_trash` default TRUE, with Geeqie's own
  `$XDG_DATA_HOME/geeqie/trash` as the fallback [src/options.cc:97; src/main-defines.h:34;
  src/ui-fileops.cc:237]. Keys: Delete = delete (to trash) [data/accels.ini:540-541], Move
  dialog = Ctrl+Shift+M [762-763], Copy dialog unbound [510-511]. The sort bar's bookmarks
  are CLICK targets - there is no key-per-target.
- blik: HAVE (v0.2 cull: bare 1-9 MOVE current-or-marked to `[targets]` slot N + advance;
  shift+1-9 COPY; Delete = XDG trash; Shift+Delete permanent; `u` = single-level undo of the
  whole batch at exact positions, refusing to overwrite an occupied original; ARM-LOCK `c`;
  collision + EXDEV handled). blik's differentiator over Geeqie is exactly the DIRECT KEY
  per target. PROPOSED: KEEP; runtime set-target lands with the v0.5 tree; FILTER (run a
  command on the file) = POST-1.0 hooks (O-3).

## 4. Layout / navigation / keys / OSD
- Layout: folder pane (tree or list) + file pane (LIST or ICONS with thumbnails, `t` toggles
  thumbnails [data/accels.ini:1005-1006]) + image pane; dockable sidebar with comment / EXIF
  / histogram / keywords / GPS / rating panes; split view up to quad (`split-*` actions)
  [data/completions/geeqie:5]. The 2026-08-27 file's "thumbnail STRIP beside the image" does
  not exist in the source (no such widget); the nearest thing is the file pane in icon mode.
  Fullscreen = F11 or `f` [data/accels.ini:645-646]; next = space / PgDn [774-775];
  find-duplicates `d` [624-625]; search-and-run command palette = `/` [864-865;
  src/layout-util.cc:1428].
- Keys are a GAction table [src/layout-util-main-actions.inc] + an editable per-user
  `accels.ini` (408 entries in the shipped default) [data/accels.ini; src/main.cc:740-775].
  Shipped defaults DO exist for most things (sec 1 lists the mark/rating ones).
- OSD: a template string with tokens `%name% %number% %total% %zoom% %res% %date% %size%
  %formatted.Aperture% ... %formatted.star_rating%` and a `%collection:...%` prefix
  [src/main-defines.h:55-60; src/options.cc:326-330]; four OSD profiles (`osd-1..4`) [NEWS
  2.6]; marks appended [src/image-overlay.cc:356-375].
- blik: HAVE keyboard-first viewer + grid (Enter toggles), TOML `[keys]` rebind for
  everything, info overlay `i` with `[info] fields`, slideshow `s`; fullscreen MISSING
  (v0.8). PROPOSED: KEEP; ADD v0.8 fullscreen (own default fit); the OSD `%marks%`-style
  token = blik's PLANNED `%m`. REJECT the metadata sidebar panes (DAM), split/quad view is
  the v0.9 compare view (2-up; N<=4 post-1.0).

## 5. Metadata storage + the deferred write queue

Validates "central state, originals untouched".

- Three targets, and the DEFAULT is the CENTRAL DIR, not a sidecar (the 2026-08-27 file had
  this wrong): with `save_in_image_file` FALSE (default) the write destination is a
  `.gq.xmp` mirror under `$XDG_DATA_HOME/geeqie/metadata/` (or a local `.metadata/` dir next
  to the images when `enable_metadata_dirs` is TRUE, default FALSE); only with
  `save_in_image_file` TRUE does Geeqie write INTO the original when exiv2 can, else an XMP
  sidecar beside it; `save_legacy_format` (.meta) FALSE [src/options.cc:172-176;
  src/filedata/filedata.cc:2103-2135; src/exif-common.cc:869-878; src/cache.cc:60-96;
  src/cache.h:38, 41, 45-46]. The central dir is deliberately DATA not CACHE ("irreplaceable
  and cannot be auto-generated" - Omari Stephens, quoted in the code)
  [src/cache.cc:569-578].
- DEFERRED, BATCHED WRITES: edits go to a `metadata_write_queue`; with `confirm_write`
  (default TRUE) the user confirms, and with `confirm_after_timeout` a
  `g_timeout_add(confirm_timeout * 1000)` (default 10 s) auto-commits;
  `confirm_on_image_change` FALSE [src/metadata.cc:343-361, 366-425;
  src/options.cc:178-181]. Ratings = XMP Rating 0-5 + rejected, separate from marks
  [data/accels.ini:816-835]. `write_orientation` TRUE writes the EXIF orientation tag on
  rotate [src/options.cc:184].
- blik: N/A by design (per-file sidecars written by blik and XMP write-back are REJECTED;
  blik writes no metadata). PROPOSED: REJECT the write-back paths; the central-dir
  precedent + the timeout-batched queue are the reference for POST-1.0 persistent marks
  (batch the state writes, keep originals untouched). Companion files that ALREADY exist
  travel with move/trash = PLANNED v0.5-v0.8, separate topic.

## 6. Sort / filter / duplicates / search
- Sort types: NONE, NAME, SIZE, TIME (mtime), CTIME, PATH, NUMBER (natural), EXIFTIME,
  EXIFTIMEDIGITIZED, RATING, CLASS [src/sort-type.h:10-22]. File filter: by mark (sec 1), by
  file class, by filename regex (`vf_file_filter_get_filter`)
  [src/view-file/view-file.cc:2228]; hidden files off by default [src/options.cc:81-82].
- Duplicate finder: match flags NAME, SIZE, DATE, DIM, SUM (MD5), PATH, SIM_HIGH / MED / LOW
  / CUSTOM (perceptual similarity on a 32x32 RGB fingerprint), NAME_CI, NAME_CONTENT
  [src/dupe.h:48-61; src/cache.cc:54-60]; CLI `--dupes`, `--dupes-recurse`, `--dupes-export`
  [NEWS 2.6].
- Search window + the `/` search-and-run palette over every action
  [src/layout-util.cc:1428].
- blik: HAVE (`[view] sort` = natural (default, v0.5) | name | mtime | size +
  `sort_reverse`). PROPOSED: KEEP; EXIF-date sort and the live filter box are POST-1.0;
  REJECT the duplicate finder (not in any slice; a perceptual-hash burst grouper would be a
  post-1.0 idea, not a request), REJECT the command palette (blik's key set is small and the
  README lists it).

## 7. Remote control (the comparison point for the media library organizer's IPC)
- Geeqie's remote control is CLI-flag based on a running instance: `--file <FILE|URL>` (open
  and raise), `--next` / `-n`, `--slideshow` / `-s`, `--tell` (print current file [and
  collection]), `--action <ACTION>`, `--action-list` [src/main.cc:132-133, 154, 179,
  189-190] - commands in, one-shot text out; no event stream.
- blik: MISSING (IPC/hooks = O-3, POST-1.0). PROPOSED: POST-1.0; when it lands,
  `--action <name>` over blik's Command vocabulary is the cheap half; the event stream the
  media library organizer needs (a private note) is the other half.

## Measured on this rig (2026-08-29)
Calibrate-only row from bench/results/2026-08-29-desktop.md (harness bench/bench.py 4315d80;
rig = Ryzen 9 9950X3D, DP-1 3440x1440@175, sway 1.12; one 16 MP JPEG; external grim screen
probe): Geeqie 3.1 (GTK4) was installed for one afternoon, then removed - the row is in the
CSV and NOT published. It opens in its BROWSER layout (539x542 initial rect, image in the
right pane), so the fit-rect detector that assumes the image fills the lone window never
matched. SUPERSEDED 2026-09-01: the driver now starts it with `geeqie -f FILE` (fullscreen,
image only) and it is PUBLISHED in BENCHMARKS.md (twelve viewers, N=20 / N=10):
open-to-pixels 461 ms warm / 463 file-cold (slowest of twelve; window mapped 371 - the GTK4
organizer builds its whole layout before the fullscreen window), next-image 126 ms with
Page_Down, idle 0%, RSS 365 MB. blik: 241 / 263, map 161, next 42, RSS 469. Geeqie's
browser-layout start (what a user sees) is NOT timed; it is slower than the fullscreen
number, not faster.

## Top 5 to steal (mechanism, not code)
1. Mark <-> selection SET ALGEBRA (OR / AND / MINUS / SET one way, SET / RESET / TOGGLE the
   other) plus AND-filter-by-mark (sec 1) -> the post-1.0 flag-filter design, and the
   pre-1.0 PLANNED invert/range mark ops.
2. The central `path,bitmask` marks file saved at exit, loaded at start, missing paths
   dropped (sec 1) -> post-1.0 persistent marks in `$XDG_STATE_HOME/blik`, no sidecars.
3. Sort bar = one gesture -> copy/move/run + AUTO-ADVANCE + single-level reversible undo
   (sec 3) -> already blik's cull; the "undo collection-add" symmetry is the model if
   collections ever come.
4. Collections that FOLLOW file moves through a journal, tolerate missing entries, and
   become the nav set with read-ahead (sec 2) -> the post-1.0 collections slice.
5. Timeout-batched deferred write queue for state that must persist without blocking the
   loop (sec 5) -> post-1.0 persistent marks.

## Reject / overkill for blik
Keyword-bound marks and every metadata write path (XMP sidecar / embedded / legacy dir), the
sidebar metadata panes, the duplicate finder and its similarity cache, the search window +
search-and-run palette, split/quad/stereo views beyond the v0.9 2-up compare, the collection
WINDOW (a second grid), a private trash dir, GTK4 (blik is egui/wgpu), CLI-only remote
control without events.

## Round 2 (2026-11-14, T-089): the decoders, big pictures, archives and the first paint
Source: reference/geeqie/ (HEAD 284c855, 2026-11-13). Licence GPL-2.0-or-later: an SPDX line in
60 files of src/ (2026-11-14). Under D-159 the code may be copied with its notice.
- **JPEG through libjpeg, scaled to the asked size** [src/image-load-jpeg.cc:340-352]: the loader
  reports the size (`size_prepared_cb`), then picks the largest `scale_denom` of 2, 4, 8 whose
  output is still at least the requested width and height (`jpeg_calc_output_dimensions` in a
  loop). Only thumbnails and the pan view ask a size [src/thumb.cc:269,
  src/thumb-standard.cc:649-653, src/pan-view/pan-view.cc:253]; the main view asks none, so
  the shown picture decodes at full size. blik's first paint is scaled (D-162).
- **Rows as they decode** [image-load-jpeg.cc:424, :429 `area_updated_cb` per scanline batch]:
  the picture draws top to bottom while it decodes. A progressive JPEG gets a buffer of the full
  picture for its passes (:360-361 `progressive_working_bytes`), but no pass-by-pass display.
- **JPEG XL through libjxl, no parallel runner** [src/image-load-jpegxl.cc:96-101: basic info and
  full image only; :238 a second decoder for the colour encoding].
- **WebP through libwebp** [src/image-load-webp.cc:80-86 `WebPAnimDecoder` for an animation;
  :103-107 `WebPDecodeRGBA` / `WebPDecodeRGB` for a still].
- **Big pictures through tiles** [src/renderer-tiles.cc:150-153 tile width / height and a tile
  cache, :2178 `options->image.tile_size`; src/pixbuf-renderer.cc:308-310 `cache_tiles`]: the
  shown part is cut into tiles and only those are rendered and kept.
- **Archives extracted to a temporary folder** [src/archives.cc:170-200 `open_archive`: a folder
  under the temp dir per instance and path, libarchive's `archive_write_disk`, :94-101 every
  filter and format], then browsed as a folder. blik reads pages straight from the book (D-236).
- **The first paint:** the loader's area callbacks draw as rows come; thumbnails through a cache
  loader (src/cache-loader.cc).
- Findings for blik: none new; the row-by-row draw is a first-paint idea blik's scaled decode
  already beats (the whole picture at a fraction of the size, D-162).
