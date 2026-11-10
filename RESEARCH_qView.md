# RESEARCH: qView

> D-159 (2026-10-13): blik is GPL-3.0-or-later (D-129), so this file's "behavior + ideas
> only" guard is superseded where the licence named below allows code reuse: MIT, BSD,
> Apache-2.0, MPL-2.0, LGPL and GPL-2.0-or-later / GPL-3.0-or-later code may be copied with
> its notices; GPL-3.0-only code only per case with the owner. T-089 re-reads the code.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-10-13. Changelog: 2026-11-11 RAW previews flipped to HAVE (0.6.84, T-053,
journal 0294); 2026-10-13 round 2 (T-089): WebP and JPEG XL behind qView on this rig (Qt's
plugins), licence statement checked; 2026-10-13 round 2 (T-081, D-159): how qView opens a
big JPEG, code read; 2026-09-01 measured section replaced by the published
2026-09-01 numbers (windowresizemode=0 confirmed); 2026-08-27 written; 2026-08-29 unfrozen
(rule change); 2026-08-29 refreshed (blik status vs v0.4.1 + rulings, citations re-checked,
measured section added, deepened). 2026-09-01 blik memory-budget / decode-to-fit lines
superseded (v0.4.2, journal 0024). Source: reference/qView/ (full clone, HEAD c5eca1c
2026-04-04 "Fix build" = tag 7.1 + 109 commits; behavior + ideas only). All file:line below
are relative to that clone and were re-read 2026-08-29. Not installed on this rig (AUR only;
installed for one bench afternoon, then removed). License: GPL-3.0 (confirmed). Lang: C++14
/ Qt Widgets; CMake prefers Qt6 and FALLS BACK to Qt5 (Core Gui Network Widgets Svg, +
X11Extras on Qt5) [CMakeLists.txt:31-46,142]; CI builds Qt 5.15.2 on Linux and 6.8.3 on
macOS/Windows [.github/workflows/build.yml:22-45]. Identity: "an image viewer designed with
minimalism and usability in mind" [README.md:3]. Upstream: github.com/jurplel/qView.
Maintenance state (GitHub API + clone, 2026-08-29): SLOWING - tags 3.0 2020-01, 4.0 2020-10,
5.0 2022-01, 6.0/6.1 2023-08, 7.0 (GitHub release page 2025-03-10; the tag commit is dated
2025-06-22, so the tag was moved) and 7.1 2025-07-26 (trackpad scroll/zoom handling,
QNativeGesture); a moving `nightly` tag last cut 2025-10-11; HEAD 2026-04-04; last push
2026-04-04; 124 open issues + 19 open PRs, 3490 stars; not archived. `project(qView VERSION
7.0)` is stale against the 7.1 tag, so the binary self-reports 7.0 [CMakeLists.txt:3].
Packaging: AUR `qview` 7.1-2 (depends qt6-base; optdepends qt6-imageformats, kimageformats,
qt6-svg), CI AppImage, Debian/RPM metadata under dist/linux, Flathub/Homebrew.

## Verdict legend
`blik: HAVE / PARTIAL / MISSING (evidence). PROPOSED: ADD <slice> | REJECT why | POST-1.0 |
KEEP.` Slices = the 2026-08-28/29 rulings (v0.5 ... v1.0, post-1.0).

## 1. Architecture
QVApplication owns, in a declaration order the code itself calls "very important",
SettingsManager -> ActionManager -> ShortcutManager, then the menubar, dock menu, dialog
pointers, UpdateChecker and the list of windows [src/qvapplication.h:94-118];
`qvGetSettingBool/Int/...` macros read settings by enum [src/qvapplication.h:20-30].
MainWindow owns the QVGraphicsView, context menu, a hidden "virtual menu", slideshow timer,
an undo stack of deleted paths and a QNetworkAccessManager [src/mainwindow.h:159-183; ctor
wiring src/mainwindow.cpp:53-162]. QVGraphicsView owns ONE QVImageCore by value (one core
per window) [src/qvgraphicsview.h:132]; the core holds the loaded pixmap, QMovie, file
details, the load future, a STATIC shared QCache, folder info and preload bookkeeping
[src/qvimagecore.h:134-154] and signals up animatedFrameChanged / updateLoadedPixmapItem /
fileChanged [src/qvimagecore.h:122-127; src/qvgraphicsview.cpp:46-50]. main() parses one
positional path and calls newWindow() [src/main.cpp:12-37]. Opening several files from the
dialog spawns one WINDOW per file [src/qvapplication.cpp:114-135]. blik: comparable split
HAVE (blik-core library vs egui front-end). PROPOSED: KEEP.

## 2. Render path (pure raster, no GPU)
- A plain QGraphicsView with a single QGraphicsPixmapItem, scrollbars off, ScrollHandDrag,
  no frame [src/qvgraphicsview.cpp:19-24,58-59]; zero QOpenGLWidget / setViewport hits in
  src or CMake (grep)
  - QPainter raster only. Issue 816 "qView doesn't utilize gpu" is open (2025-12). Scene
  rect is a 2,000,000 px square so panning never hits an edge [src/qvgraphicsview.cpp:30].
- Two-tier zoom: tier 1 = an immediate QTransform scale per zoom step
  [src/qvgraphicsview.cpp:384-386]; tier 2 = a single-shot 50 ms timer that re-runs
  `scaleExpensively()` = QPixmap::scaled(..., Qt::SmoothTransformation) of the SOURCE to
  exact device pixels (devicePixelRatio-aware), restarted after every zoom and resetScale
  [src/qvgraphicsview.cpp:53-56,402-404,428-444,527-528; src/qvimagecore.cpp:709-714].
  Budget: above 3x (MAX_EXPENSIVE_SCALING_SIZE) it gives up and shows the unscaled pixmap
  through the transform [src/qvgraphicsview.h:116; src/qvgraphicsview.cpp:419-424]. Hard
  zoom clamp 0.01..500 [src/qvgraphicsview.cpp:370-374].
- Cursor-anchored zoom (`cursorzoom`, only when scale > 1 and the cursor is inside):
  scrollbars nudged by `mapFromScene(anchor) - cursor`; `lastZoomRoundingError` carries the
  sub-pixel remainder across events and resets when the anchor moves; a twin
  `lastScrollRoundingError` for wheel scrolling
  [src/qvgraphicsview.cpp:269-275,378-382,390-400].
- CORRECTED: the "nearest vs smooth filter by zoom level" does NOT exist.
  `updateFilteringMode()` flips Smooth/Fast from the on/off setting `filteringenabled`
  against MAX_FILTERING_SIZE = 5000 whose header comment says "Set to too high a value to
  activate for now..." [src/qvgraphicsview.cpp:489-496; src/qvgraphicsview.h:118-119]. The
  2026-08-27 draft stole a feature that is inert.
- Mirror/flip = `scale(-1,1)` / `scale(1,-1)` on the view, read back from m11/m22 and
  re-applied around every rescale [src/mainwindow.cpp:1019-1029;
  src/qvgraphicsview.cpp:409-416,458-486]; rotation, by contrast, rewrites the IMAGE
  (QImage::transformed) [src/qvimagecore.cpp:644-665].
- Animation: QMovie opened on the same file after the still decode, with an APNG workaround
  (re-set format "apng" if Qt said "png"), started only if frameCount != 1
  [src/qvimagecore.cpp:211-228]. Every frame calls `scaleExpensively()` SYNCHRONOUSLY with
  no debounce when scaling is on [src/qvgraphicsview.cpp:498-507] - a big GIF costs a full
  smooth resample per frame.
- SVG is rasterised once via QIcon at the largest screen dimension seen at construction (no
  re-render on zoom or a bigger monitor) [src/qvimagecore.cpp:34-47,121-131]. Fit modes
  honour `cropmode` (whole / height / width) and `pastactualsizeenabled`
  [src/qvgraphicsview.cpp:641-728]. Wheel = `scalefactor` percent per notch,
  `fractionalzoom`, touchpad auto-detect (Qt6 only), pinch via QNativeGesture
  [src/qvgraphicsview.cpp:197-298]. blik: GPU sampling on wgpu HAVE, zoom-to-cursor HAVE,
  view rotate HAVE, animated GIF/WebP with frame step HAVE, SVG HAVE; nearest/linear toggle
  MISSING (v0.8 ruled - blik will ship what qView only stubbed); view flip MISSING (v0.6
  flip write-back ruled; a view-only flip is not ruled). PROPOSED: KEEP; REJECT the CPU
  resample tier and per-frame resample (the GPU sampler is the whole point of D-009); ADD
  the rounding-error carry to blik's cursor zoom IF drift is observed (cheap, but only on
  evidence); rasterise SVG at the OUTPUT size on zoom change, not qView's one-shot screen
  size (blik rasterises at the SVG's intrinsic size capped at 4096 px on the long side,
  blik-core decode.rs:157-180 `MAX_SIDE` - a one-shot too, so a zoomed-in SVG goes soft
  above that; ADD re-rasterise at the output size with the v0.8 O-8 scaled-decode work).

## 3. Image cache + preload (the part worth reading twice)
- `static QCache<QString, ReadData> imageCache` shared by ALL windows
  [src/qvimagecore.cpp:18; src/qvimagecore.h:144]; key = absolute path + "\n" + file size +
  "\n" + md5(target ICC profile) [src/qvimagecore.cpp:523-534]; cost in KiB =
  w*h*depth/8/1024 [src/qvimagecore.cpp:516-520]; maxCost by `preloadingmode`: 0 = off, 1
  "Adjacent" = 256000 KiB, 2 "Extended" = 2048000 KiB [src/qvimagecore.cpp:722-739;
  src/qvoptionsdialog.ui:797-807]; preload distance 1, or 4 in Extended
  [src/qvimagecore.cpp:437-440]; refuses any file whose size on disk exceeds half the cache
  [src/qvimagecore.cpp:481-482].
- IN-FLIGHT HANDOFF: if the user lands on a file the preloader is mid-decode on,
  `waitingOnPreloadFile` is set and the preload future's completion calls loadPixmap
  directly instead of addToCache [src/qvimagecore.cpp:99-100,489-496]. Decode runs via
  QtConcurrent::run for both the foreground load and each preload (one heap QFutureWatcher
  each, deleteLater) [src/qvimagecore.cpp:102-109,486-506]; a `waitingOnLoad` flag drops a
  second loadFile until the first lands [src/qvimagecore.cpp:59-61,86,188].
- Cache hit uses `take()` (removes the entry) and re-inserts after loadPixmap - a fast
  double visit can miss [src/qvimagecore.cpp:92-97,208]. Disabling preload from any window
  clears the shared cache for every window [src/qvimagecore.cpp:430-433].
- LAZY FOLDER RESCAN: `goToFile` re-reads the directory only if > 3000 ms since the last
  load, and only if the current file still exists (else flags a retry)
  [src/qvgraphicsview.cpp:556-567,630-636].
- Reader: QImageReader with setAutoTransform(true) for EXIF orientation; Qt6 allocation
  limit raised to 8192 MB (decompression-bomb guard effectively off)
  [src/qvimagecore.cpp:23-25,116]. Pixels converted to ARGB32_Premultiplied; untagged =
  sRGB; convertToColorSpace(target) when a target is set [src/qvimagecore.cpp:133-157].
  Target = `colorspaceconversion` 1 auto-detect display / 2 sRGB / 3 Display P3
  [src/qvimagecore.cpp:536-546]; display detection dispatches to Win32 / Cocoa / X11 helpers
  [src/qvimagecore.cpp:548-575]; a workaround strips ICC tags < 12 bytes for QTBUG-125241 on
  Qt < 6.7.2 [src/qvimagecore.cpp:140-147,577-618]. blik: prefetch window radius 3 +
  byte-bounded 512 MiB cache + in-flight handoff HAVE (v0.4.1 - the [2026-09-01 v0.4.2
  SUPERSEDES the radius-3 / 512 MiB mechanism: `[perf] cache_mb` (default 256) caps the
  cache, the radius is derived 1..8 from it and the current entry's size, neighbours are
  cached at FIT size (fast_image_resize), full-res re-decoded on demand when zoomed past
  fit; headless --selftest RSS on the 16 MP folder 506 -> 150 MB, windowed numbers pending
  the next bench - journal 0024] 2026-08-27 "TOP PRIORITY ADD" is done); v0.8 perf debt
  ruled: `[perf] cache_mb` default 256 with the radius DERIVED from it (qView derives
  distance from a mode, blik will derive it from bytes - better); lazy rescan MISSING (not
  ruled); color management MISSING (v0.9 ruled: embedded ICC -> sRGB via moxcms, untagged =
  sRGB). PROPOSED: KEEP; ADD the refuse-if-larger-than-half-the-budget rule when `[perf]
  cache_mb` lands (prevents one 200 MB EXR-sized frame from evicting the whole window -
  slice v0.8 with the cache_mb work); blik reads the directory ONCE at open (`scan_dir` in
  crates/blik/src/main.rs:1385-1391) and never per nav, so qView's lazy rescan is already
  the shape; what blik lacks is any refresh at all (refresh-on-focus proposed in
  RESEARCH_XnViewMP.md / RESEARCH_oculante.md for v0.8); note for v0.9 color: qView's
  per-display detection is X11-only and silently degrades to "no conversion" on Wayland
  (sec 10) - blik's embedded->sRGB ruling sidesteps that trap, and a display-profile step is
  post-1.0 (Wayland color-management protocol).

## 4. Keyboard model
- Actions are a string-keyed QHash (~35 keys: "open", "zoomin", "nextfile" ...) built in
  initializeActionLibrary() [src/actionmanager.h:148; src/actionmanager.cpp:629-854]; each
  carries an enable-class in QAction::data ("disable" = needs image, "gifdisable",
  "undodisable", "folderdisable", "windowdisable") [src/actionmanager.cpp:843-853; consumed
  src/mainwindow.cpp:407-439]; dispatch is one big if/else on the key string
  [src/actionmanager.cpp:509-627].
- EVERY action is keyboard-live with no visible menu: MainWindow clones the whole library
  into a hidden `virtualMenu` and `addActions()` them to the window ("so keyboard shortcuts
  are always triggered") [src/mainwindow.cpp:119-129]; nested menubar actions are demoted to
  Qt::WidgetShortcut so they cannot double-fire [src/mainwindow.cpp:110-114].
- Shortcuts: QSettings group `shortcuts`, key = action key, value = list of key sequences,
  defaults from ShortcutManager; applied to the library action AND every clone
  [src/shortcutmanager.cpp:16-34]. Defaults [src/shortcutmanager.cpp]: open Ctrl+O :43;
  openurl Ctrl+Shift+O :44-47; reload F5 :48-51; showfileinfo I :59-62; undo-delete Ctrl+Z
  :63-64; copy/paste Ctrl+C/V :68-70; rename F2 (+Ctrl+R, +Ctrl+Return) :71-79; delete Del
  (+Ctrl+Backspace) :81-85; deletepermanent Shift+Del :89-97; firstfile Home :98-101;
  previousfile LEFT :102-105; nextfile RIGHT :106-109; lastfile End :110-111; zoomin Ctrl++
  / Ctrl+= :112-117; zoomout Ctrl+- :119-120; resetzoom Ctrl+0 :121-124; originalsize O
  :125-128; rotateright/left UP/DOWN :129-136; mirror F / flip Ctrl+F :137-140; saveframeas
  Ctrl+S :153-156; pause P / nextframe N :157-160; speed [ \ ] :161-172; slideshow NONE
  :173; opencontainingfolder NONE :52.
- BUG (present at HEAD): fullscreen has NO default shortcut on Linux. The patch block that
  means to add F11 / Alt+Enter operates on `shortcutsList.last()`, which at that point is
  "flip" [src/shortcutmanager.cpp:142-152]; the action itself exists
  [src/actionmanager.cpp:747-751]. Fullscreen enters by double-click only; Esc leaves it
  through a separate QShortcut that is disabled if any action binds Esc
  [src/mainwindow.cpp:66-70,372-384]. Also: "toggletitlebar" is registered but has no
  handler [src/actionmanager.cpp:743-745]; `else if (key == "open")` appears twice, second
  unreachable [src/actionmanager.cpp:524-527]. blik: named actions rebound from `[keys]`
  tables HAVE, everything keyboard-live with zero chrome HAVE, key-guarded enable classes
  N/A (egui immediate mode). PROPOSED: KEEP; the one idea to lift is the per-action ENABLE
  CLASS ("needs image", "needs undo", "needs folder") as a declarative property so the v0.5
  context menu and the overlay HUD grey out the same way without per-site checks (slice v0.5
  with the context menu).

## 5. Settings
QSettings (INI on Linux), group `options`, an enum-indexed cache of 33 definitions {enum,
default, key} [src/settingsmanager.cpp:21-60,115-140,263-277]; `settingsUpdated()` fires
only when a value actually changed [src/settingsmanager.h:92-93]; settings are re-read on
ApplicationStateChange so a second window's options dialog propagates
[src/qvapplication.cpp:86-90]. Defaults worth knowing [src/settingsmanager.cpp:23-59]:
bgcolor #212121, titlebarmode 1 (Basic/Minimal/Practical/Verbose), windowresizemode 1 ("When
launching"), min/max window resize 20/70 % of screen, MENUBARENABLED FALSE, scalefactor 25,
cursorzoom true, colorspaceconversion 1 (auto), sortmode 0 (Name), preloadingmode 1,
loopfoldersenabled true, slideshowtimer 5, afterdelete 2 (Move Forward), askdelete true,
allowmimecontentdetection FALSE, saverecents true, updatenotifications false, skiphidden
true. Recents: max 10, existence-audited + deduplicated on load, written by a 500 ms
single-shot timer, stored as [name, path] pairs in group `recents`
[src/actionmanager.cpp:13-14,23-26,332-361,364-395]. GAP confirmed: the complete set of
QSettings writes is updatenotifications, lastFileDialogDir, recentFiles, firstlaunch,
configversion, ONE global `geometry` (last window to close wins), askdelete,
lastupdatecheck, optionsgeometry, optionstab - no last image, no zoom, no rotation
[src/mainwindow.cpp:154-160,221-222,815; src/qvapplication.cpp:134;
src/qvoptionsdialog.cpp:119-147]. blik: TOML + `blik init` HAVE; recent dirs MISSING (v0.8
ruled); resume last session MISSING (v0.8 ruled - beats qView's gap); per-image view-state
restore post-1.0 ruled. PROPOSED: KEEP; ADD qView's two recents details to the v0.8 item:
audit existence on read, debounce the write. REJECT the options dialog and the global
change-signal (egui re-reads config state each frame; a signal bus is Qt's problem).

## 6. Minimal chrome + the context menu
No menubar by default [src/settingsmanager.cpp:32; src/mainwindow.cpp:341-346]; title =
filename / "i/N - filename" / "i/N - filename - WxH - size - qView" by titlebarmode, and the
same string feeds the fullscreen label [src/mainwindow.cpp:489-524,318-321]; load errors are
PAINTED on the viewport in the background colour's contrast pen, no dialog
[src/mainwindow.cpp:263-305]; first-launch welcome dialog with four tips (right-click for
the menu, drag, scroll, arrow keys) [src/mainwindow.cpp:157-162;
src/qvwelcomedialog.cpp:39-66]. ONE right-click context menu: open, open URL, Recents, Open
With, open containing folder, file info | rename, delete | next, previous | View / Tools /
Help submenus [src/mainwindow.cpp:87-102]. Window auto-resize to the image only for
windowresizemode 2, or 1 on the launch image, clamped to 20-70 % of the screen and kept
on-screen [src/mainwindow.cpp:536-620]. `hidetitlebar` is macOS-only (vibrancy), no
FramelessWindowHint anywhere - Linux has no borderless mode [src/mainwindow.cpp:348-352;
src/qvoptionsdialog.cpp:73-76]; Ctrl+drag moves the window via startSystemMove
[src/qvgraphicsview.cpp:114-187]. blik: zero chrome HAVE, info overlay `i` with `[info]
fields` HAVE (name/index/path/dims/format/size/mtime/zoom/rotation/frame = a superset of
qView's Verbose title); context menu MISSING (v0.5 de-risked, lands with the tree); window
title template MISSING (not ruled); a failed decode is drawn on the canvas as text next to
the "decoding N/M" placeholder (crates/blik/src/main.rs:632-640) - HAVE. PROPOSED: KEEP; ADD
a `[info] title` template reusing the `fields` vocabulary (tiny; the XnViewMP file proposes
the same - DESIGN to place, v0.8 fits); REJECT auto-resize-to-image (tiling Wayland decides
window size, and it is why qView's bench window came up at 1720 px - sec 12); REJECT the
welcome dialog (`blik --help` + the config template is the onboarding).

## 7. File operations
Trash = QFile::moveToTrash, the trash path read back from the QFile
[src/mainwindow.cpp:837-841]; Linux FALLBACK shells to `gio trash PATH`, then `gio trash
--list` grepped for the path, `gio trash --restore` for undo [src/mainwindow.cpp:878-901];
on old Qt a startup probe hides delete/undo entirely if gio is absent
[src/qvapplication.cpp:291-318]. Permanent delete = QFile::remove verified by exists()
[src/mainwindow.cpp:835,860-864]. UNDO = a QStack of {pathInTrash, previousPath} restored by
QFile::rename [src/mainwindow.h:23-27; src/mainwindow.cpp:872-873,903-940]. afterdelete:
back / stay / forward [src/mainwindow.cpp:866-870]. askdelete: confirm with "do not ask
again"; permanent delete ALWAYS confirms; read-only files are refused up front
[src/mainwindow.cpp:774-822]. Rename via a dialog that closes the QMovie device first
[src/mainwindow.cpp:971-985]. Copy puts BOTH the file URL and the image data on the
clipboard [src/qvgraphicsview.cpp:302-312; src/mainwindow.cpp:942-951]; paste opens a URL
list or downloads an http(s) URL [src/mainwindow.cpp:953-969,658-736]. Open With = a
hand-rolled .desktop parser (Name/Icon/Exec with %-codes
stripped/MimeType/NoDisplay/Hidden) + `xdg-mime query default`, populated asynchronously 250
ms after load [src/openwith.cpp:53-140; src/mainwindow.cpp:143-151,441-447]. Open containing
folder on Linux just opens the directory, no file selection [src/mainwindow.cpp:748-765].
blik: XDG trash HAVE (native, no gio), permanent Shift+Delete HAVE, undo HAVE (single-level
whole batch with exact positions, refuses to overwrite an occupied original - stricter than
qView's rename-back), advance-after-cull HAVE, cull ARM-LOCK `c` HAVE; clipboard copy
(path + image) MISSING (v0.8 ruled - qView's both-flavours-at-once is the shape); drag-in /
paste to open MISSING (v0.8 ruled); rename MISSING (post-1.0 pattern rename); open-with
MISSING (not ruled). PROPOSED: KEEP; REJECT confirm dialogs (arm-lock + undo is blik's
safety model, and qView's "always confirm permanent delete" is covered by Shift+Delete being
the only non-undoable key); open-with -> POST-1.0 (xdg-open of the current file is one line;
a .desktop parser is not).

## 8. Sort + folder scan
sortmode 0 Name = QCollator numeric (natural) [src/qvimagecore.cpp:346-358]; 1/2 date
modified/created [src/qvimagecore.cpp:360-381]; 3 size [382-392]; 4 type = collated MIME
name [393-405]; 5 random = std::shuffle seeded from the clock [406-412]. CORRECTED: there is
no per-folder seed; the order is stable only because sorting re-runs when {dirPath,
fileCount, sortMode, sortDescending} changes - add or delete one file and the whole folder
reshuffles [src/qvimagecore.cpp:60-72,337-341,419-421]. Scan: extension match first; MIME
lookup only for unmatched names, and content sniffing only when `allowmimecontentdetection`
is on (default off) [src/qvimagecore.cpp:276-302]; `skiphidden` default on, `._` files
always skipped [src/qvimagecore.cpp:281-286,304-307]; navigation walks past files that no
longer exist [src/qvgraphicsview.cpp:615-628]; loop or cancel-slideshow at the ends
[src/qvgraphicsview.cpp:586-612]. blik: name (byte order) / mtime / size + reverse HAVE;
natural MISSING (v0.8 ruled `[view] sort = "natural"`); random MISSING (PLANNED navigation);
magic-byte sniff MISSING (v0.8 ruled - blik goes the opposite way from qView's default and
sniffs; keep it cheap: header bytes only, no full MIME database); EXIF-date sort post-1.0.
PROPOSED: KEEP; for the PLANNED random, store the seed per session so cull+advance does not
reshuffle (qView's failure mode); REJECT sort-by-type.

## 9. Formats via Qt plugins (JXL / HEIF / AVIF availability) qView never names a decoder:
the extension and MIME lists are whatever QImageReader::supportedImageFormats() /
supportedMimeTypes() report at startup, PDF explicitly removed ("super broken"), plus
hand-added aliases .jpe/.jfi/.jfif, .heics, .heifs/.hif
[src/qvapplication.cpp:29,320-373,341-353]. The only jxl/heif/avif mentions in src are those
alias lines. The .desktop file CLAIMS image/jxl, image/avif, image/heic, image/heif, EXR,
PSD, XCF, Krita, OpenRaster [dist/linux/com.interversehq.qView.desktop:16], the Debian
control only SUGGESTS qt-heif-image-plugin and kimageformats [dist/linux/debian/control:13],
and the Linux CI AppImage bundles NO format plugins at all (extra-plugins = qt5ct
style/platformtheme only; built on Qt 5.15.2) while the Windows script downloads
kimageformats + qtapng [dist/scripts/linuxdeployqt.sh:21-36;
dist/scripts/download-plugins.ps1:3-5; .github/workflows/build.yml:22-26,94]. Net: on Arch,
JXL/HEIF/AVIF work iff `kimageformats` (+ libjxl, libheif) is installed; from the AppImage
they do not. Issue 810 "jpeg xl support" (2025-10) was closed on that basis. blik:
JPEG/PNG/GIF/WebP/AVIF/HEIF (libheif feature)/SVG HAVE; JXL MISSING (v0.9 jxl-oxide ruled);
RAW HAVE by its embedded preview (0.6.84, T-053, journal 0294). PROPOSED: KEEP; the lesson
is negative - a viewer that outsources formats to whatever plugins exist ships a .desktop
file that lies. blik's per-format cargo features must be reflected in the `--version` output
and the .desktop MimeType list at build time (small chore, slice v0.9 with JXL).

## 10. Wayland status
Zero occurrences of "wayland" in src, CMake, README, dist (grep). The single X11-specific
unit reads the `_ICC_PROFILE` atom off the root window; on Wayland the QX11Application
native interface is absent, getDisplay() returns null and the profile comes back empty, so
the DEFAULT `colorspaceconversion = 1` silently does nothing
[src/qvlinuxx11functions.cpp:9-47; src/qvimagecore.cpp:548-575,155-156]; a NO_X11 CMake
option exists [CMakeLists.txt:121-125,200-204]. Issue 772 (open, 2026-05) "color-space is
wrongly guessed with a calibrated screen" is this. Window moving uses startSystemMove with a
manual-move fallback that cannot work on Wayland [src/qvgraphicsview.cpp:120-133,181-183].
Issue 854 (open, 2026-06): the AppImage ships without the Qt wayland platform plugin
("Available platform plugins are: xcb") - Xwayland only; earlier Wayland crashes 371/394/611
are closed. Trash is display-agnostic. blik: native Wayland (app_id `blik`) on wgpu HAVE, 0
% idle HAVE. PROPOSED: KEEP; for v0.9 color management note that no display-profile source
exists on wlroots without the color-management protocol - embedded->sRGB is the right v0.9
scope.

## 11. No cull, no marks, no multi-select
Confirmed: grep for mark / rating / tag / multi-select in src yields only false positives
(an Open With comment, ICC tag parsing); the action library [src/actionmanager.cpp:629-854]
has no move-to-folder key; the scene holds exactly one item [src/qvgraphicsview.cpp:58-59];
selecting several files in the open dialog opens one window each. qView is a viewer, full
stop. blik: cull slots 1-9 / marks / grid HAVE - the differentiator. PROPOSED: KEEP.

## 12. Slideshow, fullscreen, drag-in, recents menu
Slideshow timer = slideshowtimer x 1000 ms, reversible, auto-cancelled on open/paste/drop
and at a folder end with looping off [src/mainwindow.cpp:79-80,358-360,1110-1141,326,390;
src/qvgraphicsview.cpp:328,591,601]. Fullscreen stores/restores the window state and does
the real work on WindowStateChange so WM-initiated changes are handled too
[src/mainwindow.cpp:232-242,307-321,1167-1186]. Double-click = fullscreen, middle = reset
zoom, mouse back/forward = prev/next [src/mainwindow.cpp:244-261]. Drag-in accepts any URL
list: first opens here, the rest open new windows [src/qvgraphicsview.cpp:78-102,314-334].
Recents menu = 10 pre-created hidden actions, rebuilt on aboutToShow, MIME theme icons on
Linux [src/actionmanager.cpp:41-51,300-328,403-442]. blik: slideshow `s` HAVE; middle-click
fit + left/right click nav HAVE; fullscreen MISSING (v0.8 ruled); drag-in MISSING (v0.8
ruled). PROPOSED: KEEP; for v0.8 fullscreen copy the ONE good detail: react to the
compositor's state change, not only to the key.

## Measured on this rig (2026-09-01; the 2026-08-29 calibrate rows are superseded)
PUBLISHED in BENCHMARKS.md (twelve viewers, N=20 warm / N=10 file-cold): qView 7.1 (AUR, Qt6
native Wayland) is the FASTEST of the twelve to pixels: 122 ms warm / 152 file-cold, window
mapped 57 / 54 (the fastest mapper: imv 64, oculante 69, nomacs 75, blik 161), next-image 36
ms with Right (2nd after pqiv's 32; blik 42), idle 0%, RSS 409 MB (2nd heaviest after blik's
469 - its cache keeps neighbours at full size too). The 2026-08-29 half-width window was two
things, both confirmed live: the default `windowresizemode = 1` ("When launching") resizes
the window to the image [src/mainwindow.cpp:536-551] and under sway the image is then
painted at that surface size top-left of the tiled window until a resize event; and the
first-launch welcome dialog is a second toplevel that tiles beside the image. The harness
seeds `windowresizemode=0` and `firstlaunch=true` (qView's flag means "already shown";
`false` opens the dialog). Read for blik: a Qt6 app maps in 57 ms on this rig; blik's 161 ms
map is not a toolkit tax, it is wgpu/winit init (O-13).

## Top 5 to steal (mechanism, not code)
1. Refuse-to-cache-if-larger-than-half-the-budget + the shared-cache key including the
   target colour space (sec 3) -> the v0.8 `[perf] cache_mb` work and the v0.9 colour work
   share one key shape.
2. Enable-class as a declarative per-action property (sec 4) -> greys the v0.5 context menu
   and the HUD consistently.
3. Recents with existence audit + debounced write, and "resume where you left off" as the
   thing qView never shipped (sec 5) -> v0.8.
4. Clipboard copy carrying BOTH the URL and the pixels (sec 7) -> v0.8 clipboard.
5. Fullscreen driven by the compositor's state-change event, not the key (sec 12) -> v0.8
   fullscreen. Plus the negative lessons: the "by zoom level" filter toggle is a stub,
   random sort reshuffles on any folder change, the AppImage ships neither Wayland nor
   format plugins.

## Reject / overkill for blik
CPU smooth-resample tier and per-frame GIF resample (GPU sampler instead); QCache
take-on-hit; the Qt options dialog + settings signal bus; confirm dialogs (arm-lock + undo);
window auto-resize to image; .desktop Open With parser; gio subprocess trash; X11
display-ICC probing; sort-by-type; process-per-file windows;
formats-by-whatever-plugin-is-installed with a .desktop file that promises more than the
binary decodes.

## Round 2 (2026-10-13, T-081, T-089): how qView opens a big JPEG
Code read under D-159. The licence is GPL-3 [LICENSE:1-2]; the source does not say "only" or
"or later" here, and Arch packages it as "GPL3": copying any of it waits on the owner
(D-159), so nothing below is copied.
- **Full size, no scaled decode.** `readFile` makes a `QImageReader` with
  `setAutoTransform(true)` and calls `read()`; it never calls `setScaledSize`
  [src/qvimagecore.cpp:113-131]. The decoded frame is converted to
  `Format_ARGB32_Premultiplied` [src/qvimagecore.cpp:133-137], then to the target colour
  space [src/qvimagecore.cpp:142-156].
- **On a worker thread.** The read runs in `QtConcurrent::run`
  [src/qvimagecore.cpp:103-108].
- **Memory cap.** `QImageReader::setAllocationLimit(8192)`, in MB [src/qvimagecore.cpp:24].
- **The decoder underneath** is Qt's JPEG plugin. On this machine that is libjpeg-turbo:
  `qt6-base` depends on `libjpeg-turbo`, and `libqjpeg.so` links `libjpeg.so.8` (ldd,
  2026-10-13).
- **So qView's lead on the 50 MP JPEG** (375 ms against blik's 508, BENCHMARKS 2026-10-13)
  is the decoder, not a smaller decode. blik's viewer decodes full JPEGs with the image
  crate's zune-jpeg. libjpeg-turbo serves blik only for scaled decodes (thumbnails, collage
  cells; D-031), and the decode_crates spike measured it 30 % faster than zune-jpeg on a
  full decode (spikes/decode_crates/RESULTS.md).
- **blik: MISSING** a full JPEG decode through libjpeg-turbo in the viewer (T-081).

## Round 2 (2026-10-13, T-089): WebP and JPEG XL behind qView, and its licence
- **Licence: GPL-3.0, with no "or later" grant.** LICENSE holds the GPL-3 text; neither src/
  nor the README carries a header or a statement allowing a later version. Under D-159
  its code is copied only per case with the owner (blik would become GPL-3.0-only).
- **qView decodes nothing itself:** it reads through QImageReader and Qt's image plugins
  (section 9).
- **On this rig** (qt6-imageformats 6.12.0-1; `ldd` on the plugins):
  - WebP: `libqwebp.so` links libwebp.so.7, libwebpdemux.so.2 and libwebpmux.so.3;
  - JPEG: `libqjpeg.so` links libjpeg.so.8 (libjpeg-turbo on Arch);
  - JPEG XL: `kimageformats` is not installed, so qView opens no JPEG XL here.
  - qt6-imageformats is GPL-3.0-only / LGPL-3.0-only (`pacman -Qi`); its LGPL code may be
    copied under D-159. Its WebP handler's source is not cloned: how it calls libwebp
    (threads, the still path) is UNVERIFIED.
- For T-083: qView's 167 ms against blik's 216 ms on lossless WebP (journal 0149) is libwebp
  against the image crate's pure-Rust decoder.

