# RESEARCH: nomacs

> D-159 (2026-10-13): blik is GPL-3.0-or-later (D-129), so this file's "behavior + ideas
> only" guard is superseded where the licence named below allows code reuse: MIT, BSD,
> Apache-2.0, MPL-2.0, LGPL and GPL-2.0-or-later / GPL-3.0-or-later code may be copied with
> its notices; GPL-3.0-only code only per case with the owner. T-089 re-reads the code.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-11-14 (round 2 section, reference/nomacs 4c881488). Changelog: 2026-11-24
the mark range and invert flipped to HAVE (T-329); 2026-11-14
round 2 (T-089): the decoders, big pictures, archives and the first paint read from the
clone, the licence from its source; 2026-10-07 JXL flipped to HAVE (D-100); 2026-09-16
rotate/flip write-back flipped (v0.6, journal 0029); 2026-08-27 written; 2026-08-29 unfrozen
(rule change); 2026-08-29 refreshed (blik status vs v0.4.1 + rulings, citations re-checked,
measured section added). 2026-09-01 blik memory-budget / decode-to-fit lines superseded
(v0.4.2, journal 0024). Source: reference/nomacs/ImageLounge/src (behavior + ideas only;
full clone, HEAD 7633e737 2026-08-26 = tag 3.23.3 + 32). All file:line below are relative to
ImageLounge/src unless prefixed and were re-read 2026-08-29. Installed here: nomacs
1:3.23.3-1 (Arch), NOT launched for this pass (it opens a window on most flags). License:
GPL-3.0-or-later (T-089, 2026-10-13, from the source headers: "either version 3 of the
License, or (at your option) any later version" [DkCore/DkActionManager.cpp:14-16]; the
bundled 3rdparty/libqpsd is LGPL-2.1-or-later), so its code may be copied under D-159. Lang:
C++ / Qt6 ONLY - the build refuses anything else ("only Qt6 is supported")
[../CMakeLists.txt:79-80]. The 2026-08-27 header's "Qt5-6" is superseded. Upstream:
github.com/nomacs/nomacs. Maintenance state (GitHub API, 2026-08-29): ACTIVE - last push
2026-08-26; two release lines run in parallel: stable 3.22.x (3.22.0 2025-12-28, 3.22.1
2026-04-17, 3.22.2 2026-08-26 = "security updates in libraries", arm64 AppImage) and a beta
3.23.x (3.23.1 2026-06-21, 3.23.2 2026-07-15, 3.23.3 2026-07-21 = "identical to 3.23.2 but
fixes/upgrades in bundled libraries in Windows build", marked pre-release). Arch ships the
BETA (3.23.3). 326 open issues + 5 open PRs, 3138 stars. The in-tree changelog.txt stops at
3.16 and carries no dates - useless as a release source [changelog.txt:1-3]; default.ini is
a 0-byte placeholder, all defaults are hard-coded in DkCore/DkSettings.cpp. The owner
flagged nomacs as the ORGANIZER study; this seeds blik's organizer half. Discipline: blik is
NOT a DAM and NOT an editor - reject scope creep. Zero occurrences of "wayland" in the whole
source tree (grep) - it runs as a native Wayland client only because Qt6 does.

## Verdict legend
`blik: HAVE / PARTIAL / MISSING (evidence). PROPOSED: ADD <slice> | REJECT why | POST-1.0 |
KEEP.` Slices = the 2026-08-28/29 rulings (v0.5 ... v1.0, post-1.0).

## 1. Organizer / browse surface (the important half)
- Filmstrip (DkFilePreview): a virtual thumb strip [DkGui/DkThumbsWidgets.h:56,127]
  positionable west/north/east/south or docked horizontally/vertically
  [DkGui/DkThumbsWidgets.h:61-67; DkGui/DkNoMacs.cpp:1133]; plain wheel scrubs files,
  Ctrl+wheel resizes thumbs [DkGui/DkThumbsWidgets.cpp:731-770]; thumbs load through
  DkThumbLoader on a thread pool with QFutureWatchers [DkCore/DkThumbs.h:46,113,130-131];
  the fast path pulls the EXIF-embedded thumbnail via Exiv2::ExifThumb / Exiv2::PreviewImage
  [DkCore/DkThumbs.cpp:138; DkCore/DkMetaData.cpp:735,793].
- Grid browser (DkThumbScrollWidget / DkThumbScene) is what makes nomacs an ORGANIZER: real
  range multi-select with a selection cursor (arrows, Shift-range, Ctrl-extend, keyboard and
  mouse) [DkGui/DkThumbsWidgets.cpp:1453,1704,1893]; delete -> DkMessageBox confirm ->
  DkUtils::moveToTrash [DkGui/DkThumbsWidgets.cpp:1829-1848; DkCore/DkUtils.h:179];
  copy/paste [DkGui/DkThumbsWidgets.h:287-288]; rename [DkGui/DkThumbsWidgets.cpp:1826];
  drag-and-drop offering Copy/Move/Link, where Move is literally QFile::rename (so
  cross-filesystem moves fail into an "ask user" dialog)
  [DkGui/DkThumbsWidgets.cpp:1795-1820,2206]; a LIVE FILTER BOX ("Filter Files (Ctrl + F)",
  textChanged -> filterChangedSignal) [DkGui/DkThumbsWidgets.cpp:2363-2364,2532]; thumb size
  +/- and a label toggle [DkGui/DkThumbsWidgets.h:278-281].
- FS tree dock: QTreeView over a QFileSystemModel subclass with a sort proxy
  [DkGui/DkWidgets.h:242,264,300]; inline rename = the model toggled read-only/editable,
  default read-only [DkGui/DkWidgets.cpp:548-550,599]; a scroll-to-current button
  [DkGui/DkWidgets.cpp:311,339]. A folder-position scrollbar (DkFolderScrollBar, a QSlider
  over the file index) lives in the control widget [DkGui/DkWidgets.h:191;
  DkGui/DkControlWidget.cpp:66]. Recent dirs with PINNING exist, but in the start-page
  thumbs UI (DkRecentDirWidget / DkRecentDirManager, persisted as global().pinnedFiles), not
  in the tree dock [DkGui/DkThumbsWidgets.cpp:2780-2786,2973-2974]. Sort (filename / size /
  date created / date modified / RANDOM, asc/desc) applies to the loader's list, not the
  tree [DkCore/DkSettings.h:121-131; DkCore/DkActionManager.cpp:447-454].
- Pattern rename primitive DkFileNameConverter - CORRECTED: `<old>` is the EXTENSION token,
  the old base name is `<c:N>` where N = case mode 0/1/2 (keep/lower/upper); `<d:3>` =
  zero-padded index [DkCore/DkUtils.cpp:1340-1345,1373-1380,1407-1408,1430-1442]. The same
  class serves single rename (`name.<old>`), multi-rename (`name<d:3>.<old>`) and the batch
  pipeline [DkGui/DkThumbsWidgets.cpp:1871-1873; DkGui/DkBatch.cpp:1052;
  DkCore/DkProcess.cpp:1137]. Anyone porting the token syntax from memory gets `<old>`
  backwards.
- There is NO cull-to-folder-by-key anywhere: grep for move-to / copy-to finds only comments
  and OpenCV copyTo; files move only by drag-and-drop with Qt::MoveAction. Keys: Left/Right
  prev/next, Home/End, PageUp/PageDown skip, Delete = trash, Shift+Delete = silent
  [DkCore/DkActionManager.h:364-369,448; DkCore/DkActionManager.cpp:1207]. blik: grid HAVE
  (v0.3 virtualized, worker pool, click/double-click/right-click mark, cull from grid);
  marks HAVE (toggle/clear/count, anchor/range/invert since T-329); trash + undo HAVE;
  keystroke move/copy to slots 1-9 HAVE (nomacs has nothing like it - differentiator
  confirmed); tree PARTIAL (S6 PASS -> v0.5 BUILD incl. drag images onto folders + new
  folder); recent dirs MISSING (v0.8 ruled); pattern rename MISSING (post-1.0 ruled); live
  filter MISSING (post-1.0 ruled); random MISSING (PLANNED navigation). PROPOSED: KEEP the
  rulings; ADD pinning to the v0.8 recent-dirs list (one bool per entry, the only part of
  nomacs's recents worth having); the filmstrip is now REJECT (the 2026-08-27 draft said
  ADD - superseded: blik's grid + Enter toggle is the riffle surface, a strip would be a
  second thumb widget to keep in sync for no cull gain); REJECT the folder-position
  scrollbar; for v0.5 drag-to-folder, do NOT copy nomacs's rename-as-move
  - blik's cull path already handles EXDEV, reuse it.

## 2. Metadata + the rate-to-cull loop
- Exiv2 read of EXIF/XMP/IPTC [DkCore/DkMetaData.h:103-116] AND write-back: setRating /
  setDescription / setExifValue / saveMetaData [DkCore/DkMetaData.h:81-82,124-128]; a
  metadata dock with a tag model [DkGui/DkMetaDataWidgets.h:48,89]; an info HUD whose keys
  the user picks in a selection dialog, persisted as "keyValues"
  [DkGui/DkMetaDataWidgets.h:118,148,198; DkGui/DkMetaDataWidgets.cpp:812,1102-1118]. STAR
  RATING 0-5 on the bare number keys [DkCore/DkActionManager.h:380-385;
  DkCore/DkActionManager.cpp:1654-1676] writes Exif.Image.Rating, Exif.Image.RatingPercent,
  Xmp.xmp.Rating and Xmp.MicrosoftPhoto.Rating into the FILE
  [DkCore/DkMetaData.cpp:1241,1281-1284]. CORRECTED: the comment/description goes to
  Exif.Image.ImageDescription only, not XMP [DkCore/DkMetaData.cpp:1236-1239]. blik: EXIF
  orientation HAVE; info overlay HAVE (`[info] fields` = user-picked keys, same idea);
  ratings MISSING (post-1.0 ruled: persistent marks / flags with filter-by-flag,
  flag-buckets, ratings); XMP write-back REJECTED by design. PROPOSED: KEEP. Note for the
  post-1.0 ratings design: nomacs binds bare 1-5 to ratings; blik binds bare 1-9 to cull
  targets - that is the right call for a culler and must not be traded away for star
  ratings. REJECT the metadata tree dock and arbitrary EXIF/XMP writes (DAM + the
  file-mutation blast radius).

## 3. Single-instance / sync (informs O-3 and the v0.9 compare view)
- DkRunGuard (shared-memory single-instance) is fully implemented but its only call site is
  commented out: "uncomment this for the single instance feature" [../src/main.cpp:92-94;
  DkCore/DkUtils.h:494]. New window = QProcess::startDetached of the same binary
  [DkGui/DkNoMacs.cpp:1561]; frameless mode RESTARTS the process the same way
  [DkGui/DkNoMacs.cpp:1769]. DkSyncManager is a QTcpServer-based peer mesh: sendNewFile,
  sendTransform(worldMatrix, imgMatrix, canvasSize), sendPosition(QRect, overlaid), plus
  DkNoMacs::lockWindow to group windows for pixel comparison
  [DkGui/DkNetwork.h:34,159-162,245; DkGui/DkNoMacs.h:147]. blik: single instance MISSING
  (post-1.0 IPC/hooks O-3); compare MISSING (v0.9 ruled: 2-up linked zoom/pan in ONE window,
  N<=4 tiles post-1.0). PROPOSED: KEEP - the sync mesh's only real use (linked zoom/pan
  across two views of two files) is exactly what the v0.9 in-window compare delivers without
  TCP; REJECT the mesh and the process-per-window model; REJECT the shared-memory guard
  (they built it and turned it off).

## 4. Format breadth, loader, caches
- Loader: QImageReader for the general path (walks jumpToNextImage for multi-image files)
  [DkCore/DkBasicLoader.h:216; DkCore/DkBasicLoader.cpp:580]; LibRaw behind WITH_LIBRAW
  [DkCore/DkBasicLoader.cpp:354,2053,2194]; PSD [DkCore/DkBasicLoader.cpp:665]; multi-page
  TIFF (mNumPages / loadPageAt / setPageIdx) [DkCore/DkBasicLoader.cpp:1236-1238,1265,1339].
  FAST-PREVIEW-FIRST is a real flag set: DkLoadOption { fast = "allow speedups that may
  reduce quality such as RAW preview", metadata, untransformed, source }, `normal = fast |
  metadata` [DkCore/DkBasicLoader.h:153-158]; loadPreviewRaw(LibRaw&) decodes the embedded
  JPEG [DkCore/DkBasicLoader.h:118]. Plugins: interface_basic / batch / viewport loaded with
  QPluginLoader [DkCore/DkPluginInterface.h:50-52,105,161; DkCore/DkPluginManager.cpp:162].
  CORRECTED: the online plugin DOWNLOAD is gone - only a dangling `class
  DkPluginDownloader;` forward declaration remains [DkCore/DkPluginManager.h:58]; the
  manager installs/uninstalls locally.
- Image cache: `resources().cacheMemory` (float MB) + historyMemory + maxImagesCached
  [DkCore/DkSettings.h:328-329; DkCore/DkImageLoader.cpp:1640,1673]. Preload is
  FORWARD-ONLY: only cIdx+1 is fully decoded, cIdx+2..maxImagesCached-2 are merely read into
  RAM (fetchFile), anything farther than 1 behind is cleared - stepping backwards always
  re-decodes [DkCore/DkImageLoader.cpp:1688-1696].
- Thumbnail cache: an in-memory QCache (thumbCacheMemory, MiB) PLUS a real freedesktop
  on-disk cache under ~/.cache/thumbnails with normal/large/x-large/xx-large bins, gated by
  resources().thumbDiskCache, optional cleanup at startup [DkCore/DkThumbs.h:129;
  DkCore/DkCachedThumb.h:11-58; DkCore/DkThumbs.cpp:106-111; DkCore/DkSettings.h:342,347].
  The 2026-08-27 draft did not know about the disk cache. blik: formats HAVE
  JPEG/PNG/GIF/WebP/AVIF/HEIF/SVG; JXL HAVE (jxl-oxide, 0.6.19, journal 0084); RAW
  MISSING (v0.9 = EMBEDDED PREVIEW FIRST behind spike S7 - nomacs's `fast` flag +
  loadPreviewRaw IS that recipe; full decode post-1.0 behind the decoder trait); PSD / multi-page TIFF NOT
  (rejected format list); plugins MISSING (WASM post-1.0); viewer cache HAVE (byte-bounded
  512 MiB, radius 3 BOTH directions - better than nomacs's forward-only) but the v0.8 perf
  debt is a `[perf] cache_mb` default 256 with the radius derived (498 MB RSS today);
  on-disk thumbs MISSING (O-4 v0.8 = [2026-09-01 v0.4.2 SUPERSEDES the radius-3 / 512 MiB
  mechanism: `[perf] cache_mb` (default 256) caps the cache, the radius is derived 1..8 from
  it and the current entry's size, neighbours are cached at FIT size (fast_image_resize),
  full-res re-decoded on demand when zoomed past fit; headless --selftest RSS on the 16 MP
  folder 506 -> 150 MB, windowed numbers pending the next bench - journal 0024] freedesktop
  cache, which nomacs confirms as the interoperable choice - its thumbs would be readable by
  blik and vice versa). PROPOSED: KEEP all rulings; for O-4 read nomacs's DkCachedThumb
  size-bin mapping before designing blik's (normal 128 / large 256 / x-large 512 / xx-large
  1024 is the spec, and blik's grid thumb size must snap to one of them or the shared cache
  is useless). REJECT PSD, scientific formats, compiled plugins.

## 5. Light editing (scope boundary)
- Manipulators: threshold / hue / exposure / tiny planet / blur
  [DkCore/DkManipulators.h:116-121]; crop widget + toolbar [DkGui/DkWidgets.h:549;
  DkGui/DkToolbars.h:237]; batch pipeline with saved profiles (save / update / delete /
  export / load default) [DkGui/DkBatch.h:370,398]. CORRECTED: set-as-wallpaper only works
  on Windows - the Unix branch is a literal "TODO: add functionality for unix based systems"
  after writing a temp JPG [DkGui/DkViewPort.cpp:702,722-729]. blik: rotate / flip
  write-back BUILT v0.6 (2026-09-16, lossless JPEG + PNG re-encode, journal 0029); crop /
  resize write-back still MISSING (later v0.6.x slices); batch MISSING (v0.7 CLI batch
  ruled); color/tone REJECTED (raster editing). PROPOSED: KEEP; nomacs's DkCropWidget stays
  the UI reference for the v0.6 crop (rubber-band with handles over the viewport); REJECT
  saved batch profiles + wallpaper (dead on Linux anyway).

## 6. Chrome, fullscreen, keys
- Menubar and statusbar are settings (showMenuBar / showStatusBar) and BOTH are on by
  default; "Show Menu" hides the bar and brings it back on Alt; statusbar toggles on Ctrl+I
  [DkCore/DkSettings.h:171-172; DkGui/DkNoMacs.h:129; DkCore/DkActionManager.cpp:1236-1238;
  DkCore/DkActionManager.h:391]. Fullscreen F11, frameless F10 (process restart), app modes
  mode_frameless / mode_frameless_fullscreen / mode_fullscreen_offset
  [DkCore/DkSettings.h:92-95; DkCore/DkActionManager.h:401-402;
  DkCore/DkActionManager.cpp:1366]. blik: chrome-free HAVE; fullscreen MISSING (v0.8 ruled,
  own default fit). PROPOSED: KEEP; REJECT restart-the-process frameless.

## Measured on this rig (2026-08-29)
Published row (bench/results/2026-08-29-desktop.md, harness 4315d80; Ryzen 9 9950X3D, sway
1.12, 3440x1440, 16 MP JPEG; warm N=20, cold N=10; ms): nomacs 3.23.3 window mapped 71 (2nd
fastest of 7, after oculante 63), open-to-pixels warm 195 / file-cold 205 (4th, behind feh
118, swayimg 139, oculante 153), next-image 40 (tied with swayimg and blik), idle CPU 0%,
RSS 268 MB. Run AS SHIPPED: menubar + statusbar visible, so the image rect is offset from
the window rect (the harness reported NCC 0.40 for the fit-rect match on the calibration
shot - a layout artefact, not blur); a seeded private config skipped the first-run dialog
and the update check. blik 0.4.1 on the same rig: mapped 191 / open 269 / cold 300 / next 40
/ idle 0 / RSS 498. Reading: a Qt6 widget app maps its window 120 ms before blik's
wgpu/winit init finishes, and decodes a 16 MP JPEG to screen 74 ms sooner; blik's remaining
edge is memory discipline only if the v0.8 `[perf] cache_mb` debt is paid (nomacs holds one
image ahead, blik holds seven full-res frames).

## Top 3 organizer ideas to steal (mechanism, not code)
1. Fast-preview-first as a LOAD OPTION BITSET (`fast | metadata | untransformed | source`,
   sec 4): the shape for blik's v0.9 RAW embedded-preview spike S7 and for O-8 scaled
   decode - one enum, every loader honours it.
2. Freedesktop on-disk thumbnail cache with spec size bins (sec 4) -> O-4 v0.8;
   interoperable with nomacs, Loupe, GNOME Files.
3. The grid as a real file surface: range multi-select + trash-with-undo + drag-to-folder +
   recents with pinning (sec 1) - blik has the cull half; the PLANNED range marks and v0.5
   drag-to-tree close the rest. Not stolen: nomacs's rename-as-move and its
   bare-number-keys-for-ratings.

## Reject / overkill for blik
Filmstrip (superseded by grid + Enter), folder-position scrollbar, XMP/EXIF write-back +
metadata dock, TCP sync mesh + process-per-window + shared-memory guard, compiled C++
plugins, PSD / multi-page TIFF / scientific formats, color-tone manipulators, saved batch
profiles, Windows-only wallpaper, restart-to-go-frameless, menubar/statusbar chrome.

## Round 2 (2026-11-14, T-089): the decoders, big pictures, archives and the first paint
Source: reference/nomacs/ (HEAD 4c881488, 2026-11-09). Licence GPL-3.0-or-later:
ImageLounge/src/DkCore/DkActionManager.cpp:14-16 (as SURVEY.md has it). Under D-159 the code may
be copied with its notice. Paths below are under ImageLounge/src/.
- **Every raster format through Qt's QImageReader, full size** [DkCore/DkBasicLoader.cpp:553-557:
  `QImageReader` with auto transform off, no `setScaledSize`]. JPEG, WebP and JPEG XL come from
  Qt's and KDE's image plugins (:259 `supportedImageFormats`; :437 jxl, heic, avif among the
  formats nomacs turns itself). RAW through LibRaw [:2077-2139].
- **An allocation limit for big pictures** [DkCore/DkSettings.cpp:572
  `QImageReader::setAllocationLimit(maxImageAlloc)`], a setting, as blik's `[perf] decode_max_mb`
  (D-202, D-203).
- **A downsampled copy for the screen** [DkCore/DkImageStorage.cpp:2768 `downsampled`, :2844 only
  ever smaller]: the drawn picture is a scaled copy, as blik's fit copy; no tiles.
- **Zip files as folders** [DkCore/DkFileInfo.cpp:36 QuaZip, :67-75 `ZipData`: a member is shown
  as a file inside the zip; :188 the container filter `*.zip *.cbz *.docx`], so a .cbz opens
  as a zip. No rar or 7z.
- **The first paint:** the load runs threaded [DkCore/DkImageLoader.cpp:751
  `loadImageThreaded`], and the next picture is loaded ahead while it fits the cache's memory
  setting [:1651-1653].
- Findings for blik: none new.
