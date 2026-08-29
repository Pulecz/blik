# RESEARCH: landscape-2026 (image viewers / organizers / cullers, open and closed)

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last verified: 2026-08-29. Changelog: 2026-08-29 written; 2026-08-29 unfrozen (rule change).
Source: local Arch wiki HTML snapshot (file mtime 2026-07-02; page footers below) + vendor pages, GitHub / crates.io APIs,
web search summaries, all accessed 2026-08-29. Source keys [XX] resolve in the "Sources" section at the end.
License: n/a (survey; each tool's license is in the matrix, named from its product page or repo metadata). No code read.
Lang: n/a (landscape). Every "?" cell below is a verified GAP in the sources consulted, not a guess.
Identity: what exists in 2026 around blik's claimed empty intersection (fast + light + Wayland-native + keyboard cull + open).
Verdict vocabulary is used only in section 3 commentary (blik: HAVE / PARTIAL / MISSING per DESIGN.md sec 5 [D5]).

## 1. Arch wiki inventory (snapshot: Multimedia footer "2 July 2026" [W-MM]; Documents "18 June 2026" [W-DOC])

Image viewers / Framebuffer [W-MM#Framebuffer]
- fbi - viewer for the Linux framebuffer console; fbv - very simple framebuffer viewer; fim - customizable, scriptable
  framebuffer viewer based on fbi; jfbview - framebuffer PDF + image viewer on Imlib2, vim keys, zoom-to-fit, threaded render.
Image viewers / Console [W-MM#Console]
- timg - terminal image and video viewer. (The only console entry; chafa and viu are NOT in this snapshot [W-MM][W-ASCII].)
Image viewers / Graphical (43 entries) [W-MM#Graphical]
- ImageViewer - simple cross-platform viewer; CoreImage - simple Qt viewer (C-Suite); Deepin Image Viewer - Deepin desktop;
  Ephoto - light EFL viewer; Eye of GNOME - GNOME viewer (gnome-extra); Eye of MATE - MATE viewer; feh - fast, lightweight, imlib2;
  GNOME Image Viewer - simple viewer for GNOME, part of gnome (this is Loupe [LP2]); GPicView - simple, fast, X, LXDE;
  Gwenview - fast KDE viewer, optional deps add formats (kde-graphics); ida - Motif X11 viewer; ImageFan Reloaded - broad
  format support, browsing + management; image-roll - simple, fast GTK viewer with basic manipulation (Rust [IR1]);
  imv - lightweight, Wayland + animated GIF; Koko - desktop + touch (kde-graphics); KuickShow - fast KDE viewer;
  LaternaMagica - GNUstep viewer + slideshow; LxImage-Qt - LXQt viewer; meh - small, super fast, raw XLib;
  Mirage - PyGTK, crop/resize, custom actions, thumbnail panel; mpv-gallery-view - gallery scripts for mpv;
  nomacs - Qt, feature-rich, starts fast, widgets optional; nsxiv - simple imlib2 viewer for tiling WMs, sxiv fork;
  PhotoQt - fast, highly configurable; pqiv - GTK3 command-line viewer, minimal UI, images in archives, qiv rewrite;
  qimgv - fast Qt viewer, webm/mp4 via mpv; Quick Image Viewer (qiv) - very small, GTK + imlib2; qView - Qt, minimalism;
  Ristretto - Xfce; shufti - saves/restores zoom, rotation, window, position per image; sxiv - imlib2, tiling WMs;
  Viewnior - minimalistic GTK, flip/rotate/animation; Vimiv - vim keys, python3 + Gtk3; Vimiv (Qt port) - python3 + PyQt5;
  vpv - scientific image visualization; Xloadimage - classic X viewer; XnView MP - proprietary viewer, browser, converter;
  Xviewer - Eye of GNOME fork.
Image organizers (16 entries) [W-MM#Image_organizers]
- digiKam - KDE organizer, editing via plugins, RAW import; Fotema - local-first photo gallery; Frogr - GNOME Flickr client;
  Geeqie - browser + viewer (GQview fork), RAW support; GNOME Photos - access/organize/share (gnome-extra); gThumb - GNOME
  viewer + browser; Hydrus - Danbooru-like tagging/search; KPhotoAlbum - cataloging, annotation, search; Memories - elementary
  viewer + manager; Pantheon Photos - Pantheon organizer; PhotoPrism - Go + TensorFlow web photo management; Phototonic - fast
  Qt viewer + browser; Pix (maui) - gallery/viewer with tags, annotations; Pix (X-Apps) - gthumb-based viewer + browser;
  Rapid Photo Downloader - download from cameras/cards; Shotwell - GNOME photo organizer.
Digital camera managers [W-MM#Digital_camera_managers] - the section is only a cross-reference "See gPhoto#Installation".
  GPhoto page "Frontend applications" (footer "17 November 2025") [W-GPHOTO]: Darktable - organize + develop raw; digiKam;
  Entangle - tethered shooting GUI; gThumb; GTKam - GTK2 gphoto2 front-end; Pantheon Photos; Rapid Photo Downloader;
  Rawstudio - GTK raw converter with tethering; Shotwell.
Text art [W-MM#Text_art] - only a cross-reference "See ASCII art#Software". ASCII art page (footer "28 June 2026")
  [W-ASCII] lists 26 tools; the image-to-terminal ones are: catimg - print images in a terminal, 256 colors; jp2a - JPG/PNG/WebP
  to ASCII; Letterpress - GUI over jp2a. No chafa, no viu, no sixel/kitty tool is in the snapshot [W-ASCII].
Comic book (Documents page) [W-DOC#Comic_book]
- Automedia - small C manga/anime downloader; HakuNeko - Electron downloader; Kindle Comic Converter - CBZ/CBR/CB7 to
  EPUB/MOBI; Komikku - GNOME manga reader; Manga Reader - local reader for zip/rar/tar/7z/cbz/cbr/cbt/cb7 + folders;
  MComix - GTK3 comic-archive viewer (Comix fork) with library; QComicBook - archive viewer; QuickMedia - online reader with
  waifu2x upscaling; YACReader - C++/Qt6 viewer + YACReaderLibrary.
Not in the wiki snapshot at all (checked by grep): swayimg, oculante, Loupe by name, chafa, viu, sriv, riv [W-MM][W-ASCII].

## 2. Matrix (short cells: y / n / partial / ? = gap in the sources; "gallery" cell = has-gallery/virtualized-proven)

| tool | license | toolkit / Wayland | keyboard cull | gallery | tree | compare | JXL/HEIF/AVIF/RAW | color mgmt | last release |
|---|---|---|---|---|---|---|---|---|---|
| feh | MIT-variant [FE2] | imlib2, X11 only [FE1] | partial: keys 0-9 run shell --action, Ctrl+Del deletes, no undo [FE1] | y/? (-t, cache <=256px) [FE1] | n | n | n/n/n/n (imlib2 basics; RAW via external conv) [FE1] | ? | 3.12.4, 2026-08-28 [FE2] |
| nsxiv | GPL-2.0-or-later [NX1] | Imlib2, X11 only [NX1] | partial: marks + key-handler script, no undo [NX1] | y/? (cached thumbs) [NX1] | n | n | ?/?/?/n [NX1] | ? | v34, 2026-02-04 [NX1] |
| imv | MIT [IM1] | Wayland + X11 native [IM1] | partial: bind + exec, no undo [IM1] | n [IM1] | n | n | y/y/?/? (libjxl, libheif deps) [IM2] | ? | 5.0.1 (Arch pkg 2026-07-09; upstream date ?) [IM2] |
| swayimg | MIT [SI1] | Wayland native + DRM, no X11 [SI1] | partial: exec via Lua key bindings, no undo documented [SI1] | y/? (gallery mode) [SI1] | n | n | y/y/y/y (libjxl, libheif, libavif, libraw) [SI1] | ? [SI1] | v5.5, 2026-07-26 [SI2] |
| pqiv | GPL-3.0 [PQ1] | GTK3; upstream prefers X11 backend [PQ1] | partial: bindable commands, --actions-from-stdin [PQ1] | y/? (montage) [PQ1] | n | n | ?/?/?/? (MagickWand, libav) [PQ1] | ? | 2.13.3, 2025-11-14 [PQ2] |
| qimgv | GPL-3.0 [QI1] | Qt5/Qt6; Wayland ? [QI1] | y: C or M then 1-9 -> 9 dirs; Del trash, Shift+Del perm; undo ? [QI1] | y/? [QI1] | n (folder view only) [QI1] | n | y/y/y/y via Qt plugins [QI1] | ? | v1.0.2, 2021-09-29 (stale) [QI2] |
| vimiv-qt | GPL-3.0 [VQ1] | Python + Qt; Wayland ? [VQ1] | partial: marks, commands [VQ1] | y/? [VQ1] | partial (ranger-like library) [VQ1] | n | ? | ? | v0.9.0 (date ?) [VQ2] |
| Geeqie | GPL-2.0 [GQ1] | GTK4 migration complete in 3.1 [GQ3]; Wayland y [GQ2] | y: marks 1-9/0 + sort manager click copy/move to preset folders; undo ? [GQ2] | y/? | y [GQ2] | y (split, up to 4) [GQ1] | y/y/y/y [GQ2] | y (lcms2) [GQ2] | v3.1, 2026-08-03 [GQ3] |
| gThumb | GPL-2.0-or-later [GT1] | GTK3 -> 4.0 GTK4/Vala rewrite [GT2]; Wayland y (3.12.8 fix) [GT2] | ? | y/? | ? | ? | y(save)/y/y/? (libheif) [GT2] | ? | 4.0.beta 2026-06-22 [GT2] |
| Gwenview | GPL-2.0+ [GW1] | Qt6 (qt6-base dep) [GW3]; Wayland via Qt | partial: copy/move/delete + ratings/tags; keys ? [GW2] | y/? [GW2] | ? | ? | ?/?/?/? (KImageFormats optional) [GW3] | y (lcms2 dep) [GW3] | 26.08.0, 2026-08-20 [GW1] |
| nomacs | GPL-3.0 [NM1] | Qt6 (Qt5 dropped 3.22.0) [NM2]; Wayland native (app_id org.nomacs.ImageLounge seen on sway) | ? | y/? [D5] | y [D5] | y (synced instances) [NM1] | partial: RAW y [NM1]; JXL/HEIF/AVIF via KImageFormats on Windows build [NM2] | y (3.22.0) [NM2] | 3.23.3 (Arch pkg, pacman -Q 2026-08-29); the releases API listed 3.22.2 2026-08-26 [NM2] |
| qView | GPL-3.0 [QV1] | Qt (site says Qt5); 7.1 tested on Wayland [QV2] | ? | n [QV1] | n | n | n/n/n/n listed [QV1] | ? | 7.1, 2025-07-26 [QV2] |
| PhotoQt | GPL-2.0-or-later [PT1] | Qt6/QML; Wayland y [PT1] | partial: file ops via shortcuts, tagging [PT1] | y/? (thumb bar) [PT1] | y [PT1] | y [PT1] | y/y/y/y (libraw) [PT1] | y (lcms2) [PT1] | UNVERIFIED (site behind Anubis) |
| digiKam | open source (SPDX ?) [DK1] | Qt 6.11 / KF 6.26 [DK2]; Wayland via Qt | y: pick/color labels + ratings; keys ? [DK1] | y/? | y (albums) [DK1] | y (Light Table) [DK3] | ?/y/?/y (HEIF, LibRaw) [DK1][DK2] | ? | 9.1.0, 2026-06-07 [DK1] |
| Loupe | GPL-3.0-or-later [LP2] | Rust, GTK4/libadwaita, glycin [LP2]; Wayland y | partial: trash with an Undo toast, no targets (RESEARCH_Loupe sec 7) | n [LP3] | n | n | y/y/y/y (glycin loaders: libjxl, libheif, libopenraw - RESEARCH_Loupe sec 3) | y (ICC -> sRGB via moxcms, RESEARCH_Loupe sec 4) | 50.0, 2026-03-13 [LP1] |
| oculante | MIT [OC1] | Rust, notan (glow/OpenGL) + egui over winit [OC1]; Wayland native, but the 0.9.2 Arch build aborts on sway 1.12 (winit 0.28 rot, RESEARCH_oculante sec 2) | partial: Delete = trash, no confirm, no undo, no targets (RESEARCH_oculante sec 8) | n (thumbs only inside the file dialog) [OC3] | partial (file manager + bookmarks) [OC1] | y (flip compare, Shift+C) [OC3] | y/opt/y/preview-only (jxl-oxide, libheif feature, quickraw embedded JPEG - RESEARCH_oculante sec 4) | n (RESEARCH_oculante sec 5) | 0.9.2, 2025-01-12; MAINTENANCE MODE pending a rewrite [OC2][GH1] |
| Emulsion | MIT [EM1] | Rust, gelatin/glium; Wayland "limited, high CPU" [EM1] | ? | n | n | n | n/n/opt/n [EM1] | ? | v12.3, 2026-04-02 but DISCONTINUED [EM2][EM1] |
| viewskater | Apache-2.0 OR MIT [VS1] | Rust, iced + wgpu; Wayland ? [VS1] | n (none documented) [VS1] | ? (slider) | n | y (dual pane) [VS1] | n/n/n/n listed [VS1] | ? | 0.3.1, 2026-03-29 [VS2] |
| LightningView | GPL-2.0 [LV1] | Rust, SDL3 (moved off egui) [LV2]; Wayland ? | partial: delete only [LV1] | n | n | n | y/n/n/y [LV1] | ? | v3.0.0, 2026-07-05 [LV2] |
| riv | MIT [RV1] | Rust, SDL2 [RV1] | y: m/c/d to ONE destination folder; undo ? [RV1] | n | n | n | ? | ? | 0.3.1, 2025-04-22 [RV2] |
| swiv | GPL-2.0-or-later [SW1] | C (NOT Rust), Wayland-native sxiv fork [SW1] | partial: sxiv marks + key-handler script, no trash/undo (RESEARCH_swiv sec 5) | y/? (cached thumbs, sxiv cache dir) [SW1] | n | n | Imlib2 loaders only (RESEARCH_swiv sec 7) | n | v0.1, 2023-11-12; dormant [SW1] |
| XnView MP | Proprietary, free private use [XN1] | Qt; Linux tgz/deb/AppImage/Flatpak; Qt6 only as beta [XN2][XN3]; Wayland ? | y: Ctrl+Num 1-5 rating, Ctrl+Alt+Num labels, Alt+M move-to-folder dialog [XN3] | y/? [XN1] | y [D5] | y (up to 4) [XN1] | y/y/y/y (libheif 1.23, libavif 1.4.2, libraw 0.22.1) [XN2] | y (lcms, forum) [XN3] | 1.11.5, 2026-06-29 [XN2] |
| IrfanView | Proprietary, free non-commercial [IV1] | Windows only [IV1] | ? ("many hotkeys") [IV1] | y (thumbnails) [IV1] | ? | ? | y/y/y/y via plugins [IV3] | y (embedded JPG/TIF profiles) [IV1] | 4.75, 2026-05-15 [IV2] |
| FastStone | Proprietary, free personal/edu [FS1] | Windows only [FS1] | y: tag/rate; C C copy, M M move to folder [FS1] | y/? [FS1] | y [FS1] | y (up to 4) [FS1] | y/y/y/y [FS1] | y (embedded ICC) [FS1] | 8.5, 2026-06-24 [FS2] |
| ACDSee PS Ultimate | Proprietary, perpetual or 365 sub [AC1] | Windows (Mac separate) [AC1] | y: ratings/labels/categories, shortcuts [AC1] | y | y [AC1] | y [AC1] | ?/?/?/y (750 RAW models) [AC1] | ? | 2027, ships late Sept 2026 [AC1] |
| Honeyview -> BandiView | freeware, FROZEN -> paid Pro [HV1][BV1] | Windows only [HV1] | ? | ? | ? | ? | HV: n/n/n/y; BV: y/y/y/y [HV1][BV1] | BV: y (multi-monitor) [BV1] | HV 5.53 2024-06-21; BV 7.28 2026-07-15 [HV1][BV1] |
| ImageGlass | GPL-3.0 [IG1] | .NET + Avalonia; Win/macOS/Linux, Linux = X11 only [IG3] | y: Shift+1..0 move to 10 preset folders (third-party list) [IG4]; Shift+Del perm [IG4] | y (G key) [IG4] | ? | ? | y/y/?/y [IG1] | y [IG1] | 10.0.5.825, 2026-08-25 [IG2] |
| JPEGView (sylikc) | GPL-2.0 [JV1] | C++, Windows only [JV1] | ? | ? | n | n | y/y/y/y (LibRaw) [JV1] | y (ICC for WebP/JXL/HEIF/AVIF) [JV1] | v1.3.46, 2023-10-07 [JV2] |
| Photo Mechanic | Proprietary: $299 perpetual (1 yr updates) or $14.99/mo [PM2] | Win + macOS, Apple-silicon native 2024-10-31 [PM4] | y: star ratings, color classes, tags [PM1]; speed = embedded JPEG previews [PM5] | y (contact sheet) [PM1] | ? | y (side by side) [PM1] | y(read)/y/y(read)/y [PM3] | ? | rolling; version number not published on pages read [PM2][PM3] |
| FastRawViewer | Proprietary $23.99 [FR1] | Win + macOS, no Linux [FR1] | y: XMP ratings/labels/reject; keys move to _Rejected/_Selected subfolders [FR1] | y (grid) [FR1] | ? | y (2-4 windows) [FR1] | n/HEIC-join/n/y (LibRaw, true RAW render) [FR1][FR2] | ? | 2.0.11.2088, 2026-05-04 (search) [FR2] |
| Narrative Select | Proprietary sub $10-60/mo [NS2] | macOS + Win [NS1] | y: AI focus/eyes/rank; export to LR/C1 [NS1] | y | n | ? | n/y/n/y [NS1] | ? | local vs cloud ? [NS2] |
| AfterShoot | Proprietary sub, culling from $10/mo [AS1] | Win + macOS; local processing, offline [AS1] | y: AI cull + face grouping [AS1] | y | n | ? | ?/?/?/y [AS1] | ? | (search summary only) [AS1] |
| FilterPixel | Proprietary, free tier 4 projects [FP1] | macOS + Win [FP1] | y: AI Basic/DeepCull; export to LR/C1/PM [FP1] | y | n | y (Survey mode) [FP1] | n/y/n/y [FP1] | ? | (no version on page) [FP1] |
| Adobe Bridge | Proprietary (Creative Cloud) [AB1] | Win + macOS [AB1] | y: ratings/labels (key list UNVERIFIED) | y | y (folder list) [AB1] | ? | n/y(thumbs, Win)/n/? [AB2] | ? | 16.0, 2025-10-26 [AB1] |

Matrix commentary (verdict lines): keyboard cull to NUMBERED folder targets exists in qimgv (9 dirs, stale since 2021) [QI1][QI2],
ImageGlass (10 dirs, Windows / X11-Linux) [IG4], FastStone (dialog after C C / M M) [FS1], Geeqie (sort manager, click) [GQ2],
riv (one destination) [RV1]. NONE of the sources read documents an UNDO of a cull move; Loupe's metainfo has trash but no undo [LP3].
blik: HAVE (1-9 move, shift copy, trash + single-level batch undo [D5]). Gallery VIRTUALIZATION is undocumented for every tool
here (all "?"); blik's measured 40k-row grid at 0.0% idle [D5] has no published peer number to compare against.

## 3. Who fills blik's intersection? (fast + light + Wayland-native + keyboard cull + open)

Per criterion, tools that HAVE it (sources as in the matrix):
- fast open: qView ("opens practically instantly") [QV1]; Photo Mechanic via embedded JPEG previews [PM5]; FastRawViewer 6-15 fps
  RAW render [FR1]; swayimg / imv / nsxiv / feh (C, minimal deps) [SI1][IM1][NX1][FE1]; oculante threaded loading [OC1]; sriv GPU
  + parallel thumbs, no release [SR2]. Nobody publishes an open-to-pixels ms number; blik's 73 ms cold 16MP [D5] is unmatched
  only because it is unmeasured elsewhere.
- keyboard cull to numbered targets + undo: qimgv (targets, no undo doc) [QI1]; ImageGlass (targets, no undo doc) [IG4]; riv (one
  target) [RV1]; Geeqie marks + sort manager [GQ2]; feh/nsxiv/swayimg/imv/pqiv only via shell exec [FE1][NX1][SI1][IM1][PQ1].
  Undo: no tool. blik HAVE.
- virtualized grid: unproven everywhere ("?" column). Gallery present: swayimg, nsxiv, feh -t, qimgv, Geeqie, gThumb, Gwenview,
  PhotoQt, digiKam, XnView, FastStone, ImageGlass, Photo Mechanic, FastRawViewer.
- folder tree: Geeqie [GQ2], PhotoQt [PT1], nomacs + XnView MP [D5], FastStone [FS1], ACDSee [AC1], digiKam albums [DK1],
  Bridge [AB1]. No light Wayland-native C/Rust viewer has one. blik: DE-RISKED (S6) [D5].
- compare: Geeqie 4 [GQ1], XnView 4 [XN1], FastStone 4 [FS1], FastRawViewer 2-4 [FR1], nomacs sync [NM1], digiKam Light Table
  [DK3], oculante flip [OC3], viewskater dual pane [VS1], PhotoQt [PT1], Photo Mechanic [PM1], FilterPixel Survey [FP1].
  blik: MISSING (not in the DESIGN catalog) [D5].
- Wayland-native: swayimg [SI1], imv [IM1], swiv [SW1], Loupe [LP2], PhotoQt [PT1], sriv [SR2]; Qt6 apps via qtwayland (nomacs,
  Gwenview, digiKam) [NM2][GW3][DK2]; GTK apps (Geeqie, gThumb, pqiv) [GQ2][GT2][PQ1]. X11-only: feh, nsxiv [FE1][NX1],
  ImageGlass on Linux [IG3]; Emulsion degraded [EM1]; every closed tool is Windows/macOS.
- open source: every Linux entry + ImageGlass, JPEGView. Closed: XnView, IrfanView, FastStone, ACDSee, Honeyview/BandiView,
  Photo Mechanic, FastRawViewer, Narrative, AfterShoot, FilterPixel, Bridge.
- light footprint: nsxiv, feh, imv, swayimg, swiv (C, few deps) [NX1][FE1][IM1][SI1][SW1]; riv (SDL2) [RV1]. Qt/GTK/.NET
  stacks are not light by construction; no RSS numbers published by anyone.

Per tool, which parts of the 5-way intersection it ACTUALLY covers (blunt):
- swayimg: fast + light + Wayland + open = 4/5. Cull is exec-through-Lua with no targets and no undo [SI1]. Has a gallery and
  JXL/HEIF/AVIF/RAW [SI1]. This is blik's real competitor; blik beats it only on the cull model and the tree.
- imv: 4/5 the same way, minus any gallery [IM1]; upstream release cadence unclear (Arch ships 5.0.1) [IM2].
- qimgv: open + numbered targets + trash = the closest cull UX to blik's [QI1], but Qt + OpenCV + mpv (not light), Wayland
  unstated, last release 2021 [QI2]. 3/5 and stale.
- nsxiv / feh: fast + light + open + script-cull = 4/5 on X11, 0 on Wayland [NX1][FE1]. They are what blik replaces.
- Geeqie: open + cull-ish + tree + compare + lcms2, GTK4 now [GQ2][GQ3]; heavy, click-driven sort manager. 3/5.
- Loupe: Wayland + open + sandboxed decode [LP2][GL1]; trash without undo, no gallery, no targets [LP3]. 2/5.
- oculante: open + Rust + fast claims [OC1]; delete only, Wayland unstated [OC3]. 2-3/5. Good reference for compare-flip.
- riv: open + Rust + m/c/d keys to one folder [RV1]; SDL2, no gallery, low activity. 3/5, toy scale.
- ImageGlass 10: numbered targets + gallery + open [IG4][IG1]; X11-only Linux, .NET/Avalonia [IG3]. 2/5 on Wayland Linux.
- XnView MP / FastStone / ACDSee: full cull + tree + compare, closed, heavy, Windows-first; XnView has Linux builds, Wayland
  unverified [XN2]. 1-2/5. They define the FEATURE bar blik copies (tree, compare, ratings), not the footprint bar.
- Photo Mechanic / FastRawViewer: the culling UX benchmark (embedded previews, XMP flags, reject/select subfolders) [PM5][FR1];
  closed, no Linux. 0/5 on Linux; 2 of blik's design references.
- Narrative / AfterShoot / FilterPixel: AI selection SaaS, closed, no Linux [NS1][AS1][FP1]. 0/5; a different product.
- sriv: Wayland + Rust + GPU + ICC [SR2]; no cull, no release, no license file [SR3]; "mostly vibe coded" [SR2]. Not a product.
Conclusion: the intersection is empty as claimed, but thinly - swayimg is one exec-binding away from 4.5/5, and a numbered-target
cull with undo is the ONLY feature no verified source offers. blik's "fast" and "light" claims must be measured against
swayimg and imv, not against Geeqie or XnView. blik's remaining MISSING items relative to this field: compare view, on-disk
thumbnail cache, color management (lcms2/ICC: Geeqie, PhotoQt, Loupe, Gwenview all have it) [GQ2][PT1][LP3][GW3][D5].

## 4. Trends 2024-2026

- Sandboxed decoding: glycin (Rust, MPL-2.0) isolates loaders per format, used by Loupe and integrated into GTK [GL1]; GNOME 49
  notes glycin color-managed pipeline performance work [G49]. No Qt-side equivalent surfaced in these sources.
- JPEG XL comeback: Chrome 145 (2026-02) ships jxl-rs behind a flag, Firefox 152 (2026-06) behind a pref, Safari since 2023
  [JXL]. Viewers are ahead of browsers: XnView 1.11.5 JXL animation [XN2], Loupe 45 JXL default [LP3], gThumb 4.0 save-as-JXL
  [GT2], IrfanView plugin [IV3], swayimg/imv/qimgv/LightningView/sriv [SI1][IM2][QI1][LV1][SR2].
- AI culling as subscription SaaS on Win/macOS only: Narrative $10-60/mo [NS2], AfterShoot from $10/mo with local processing
  [AS1], FilterPixel DeepCull with a free tier [FP1]. None ship for Linux.
- Subscription creep in classic tools: Photo Mechanic perpetual now = 1 year of updates, else monthly/annual [PM2]; Honeyview
  frozen, users pushed to paid BandiView Pro [HV1][BV1]; ACDSee 365 next to perpetual [AC1].
- Qt6 / GTK4 and Wayland-by-default: Plasma 6 Wayland default 2024-02-28 [KP6]; GNOME 49 disabled the X11 session in
  gnome-session/shell (GDM re-enabled only for other desktops) [G49X]; nomacs dropped Qt5 (3.22.0) [NM2]; digiKam publishes
  Qt6-only bundles [DK2]; Geeqie 3.1 finished GTK4 [GQ3]; gThumb 4.0 is a GTK4/Vala rewrite [GT2]; Gwenview on qt6-base [GW3].
  Laggards: feh, nsxiv (X11) [FE1][NX1]; ImageGlass Linux X11-only [IG3]; Emulsion discontinued [EM1].
- Config-as-code: swayimg moved key bindings and config to Lua (v5.5) [SI1][SI2]; yazi (Rust file manager with image
  previews) is Lua-pluggable [YZ2]; sriv uses bindings.toml [SR1]; roseate TOML [RO1]; nsxiv key-handler and feh --action stay
  shell [NX1][FE1]. blik's TOML config + keymap [D5] sits with the majority; swayimg is the Lua outlier.
- Rust viewers multiply, few ship: oculante is the only Rust desktop viewer with six-figure crates.io downloads [CR1]; Loupe is a
  GNOME default [LP2]; viewskater, LightningView, roseate (alpha 25, 2026-07-30 [RO2]), riv, image-roll (2022 [IR2]), chimper
  (tags only [CH2]), pix-image-viewer (archived) [GH1]; Emulsion discontinued [EM1]; "rimv" is not on crates.io [CR2], "picturs"
  is a 0.0.0 CLI stub [CR3]. The GitHub top-10 for "image viewer language:Rust" is mostly TERMINAL viewers (viu, mcat, mdfried) [GH1].
- Terminal graphics protocols are the growth area the wiki snapshot misses: chafa 1.18.2 (2026-04-29) [CF2], timg 1.6.3
  (2025-09-27) [TG1], viu 1.6.1 (2025-12-15) [VU1], yazi previews [YZ1]; the wiki lists only timg/catimg/jp2a [W-MM][W-ASCII].
- HDR: Plasma 6 partial HDR + per-screen ICC [KP6]; GNOME 49 HDR wallpapers [G49]; BandiView HDR [BV1]; ImageGlass 10 HDR tone
  mapping [IG3]; LightningView HDR video [LV2]. No open Linux viewer in this set documents an HDR still-image path.
- Cross-platform rebuilds: ImageGlass 10 rebuilt on .NET + Avalonia for Win/macOS/Linux [IG3]; XnView MP Qt6 builds in beta [XN3].

## 5. Known gaps / shaky (for the reviewer's spot-check)
- Adobe Bridge: product page and shortcut page timed out twice; "free with Adobe ID", Ctrl+1-5 ratings and Review mode are
  UNVERIFIED and omitted from the matrix cells; HEIC/HEIF thumbnails claim comes from a search summary of [AB2].
- ImageGlass Shift+1..0 targets: third-party shortcut list [IG4], not the vendor docs; "gallery: G" same source.
- XnView MP rating/label/Alt+M keys and lcms: forum threads via search summary [XN3]; Qt version of the 1.11.5 stable build inferred
  from "1.11.4 beta 2 for Qt6" threads - UNVERIFIED that stable is Qt5.
- Emulsion v12.3 dated 2026-04-02 [EM2] contradicts "DISCONTINUED" [EM1]; possibly a re-tag. nomacs release dates from the API [NM2]
  (2026) contradict an earlier page summary that said 2024; the API is trusted here.
- JPEGView: README badge says v1.1.43 [JV1] while releases/latest says v1.3.46 (2023-10-07) [JV2]; treat the date as stale-ish.
- Gwenview Arch dependency summary was internally inconsistent (qt6-base + "KF5"); only qt6-base and lcms2 are used above [GW3].
- Photo Mechanic version number: none of the vendor pages read state one; "Photo Mechanic 6" is the legacy name [PM1][PM2].
  FastRawViewer 2.0.11 date (2026-05-04) is from a search summary of [FR2]; the page itself shows no date.
- Wayland "via Qt6/GTK" cells are inferences from the toolkit, not tested claims; only swayimg, imv, swiv, Loupe, PhotoQt, sriv,
  Geeqie state Wayland explicitly.
- Virtualized-grid and idle-CPU columns are unverifiable from docs for every tool; they need measurement, not reading.

## Sources (all web items accessed 2026-08-29)
- [W-MM] /usr/share/doc/arch-wiki/html/en/List_of_applications/Multimedia.html (mtime 2026-07-02, footer "2 July 2026")
- [W-DOC] /usr/share/doc/arch-wiki/html/en/List_of_applications/Documents.html#Comic_book (footer "18 June 2026")
- [W-ASCII] /usr/share/doc/arch-wiki/html/en/ASCII_art.html#Software (footer "28 June 2026")
- [W-GPHOTO] /usr/share/doc/arch-wiki/html/en/GPhoto.html#Frontend_applications (footer "17 November 2025")
- [D5] ~/playground/claude/image_viewer_organizator/DESIGN.md:118-175 (feature catalog; tree/nomacs/XnView at :163)
- [XN1] https://www.xnview.com/en/xnviewmp/ ; [XN2] https://newsgroup.xnview.com/viewtopic.php?t=50905 ; [XN3] search summary of
  https://newsgroup.xnview.com/viewtopic.php?t=37472 , ?t=46000 , ?t=44568 and ?p=214453 (Qt6 beta)
- [IV1] https://www.irfanview.com/main_what_is_engl.htm ; [IV2] https://www.irfanview.com/main_history.htm ; [IV3] https://www.irfanview.com/plugins.htm
- [FS1] https://www.faststone.org/FSViewerDetail.htm ; [FS2] https://www.faststone.org/FSIVDownload.htm
- [AC1] https://www.acdsee.com/en/products/photo-studio-ultimate/ ; [HV1] https://www.bandisoft.com/honeyview/ ; [BV1] https://www.bandisoft.com/bandiview/
- [IG1] https://imageglass.org/ ; [IG2] https://api.github.com/repos/d2phap/ImageGlass/releases/latest ;
  [IG3] https://imageglass.org/news/introducing-imageglass-10-rebuilt-for-speed-and-cross-platform-support-107 ;
  [IG4] search summary of https://defkey.com/imageglass-9-4-shortcuts (third party)
- [JV1] https://github.com/sylikc/jpegview ; [JV2] https://api.github.com/repos/sylikc/jpegview/releases/latest
- [NM1] https://nomacs.org/ ; [NM2] https://api.github.com/repos/nomacs/nomacs/releases?per_page=6
- [PM1] https://home.camerabits.com/tour-photo-mechanic/ ; [PM2] https://home.camerabits.com/get-photomechanic/ ;
  [PM3] https://home.camerabits.com/whats-new-in-photo-mechanic/ ; [PM4] https://home.camerabits.com/photo-mechanic-now-apple-silicon-native/ ;
  [PM5] search summary of https://camerabits.freshdesk.com/support/solutions/articles/48000361354-supported-file-formats-in-photo-mechanic-6
- [FR1] https://www.fastrawviewer.com/ ; [FR2] https://www.fastrawviewer.com/blog/FastRawViewer-2-0-11-Release (+ search summary for the date)
- [NS1] https://narrative.so/select ; [NS2] https://narrative.so/pricing ; [FP1] https://www.filterpixel.com/
- [AS1] search summary of https://aftershoot.com/ and https://aftershoot.com/downloads/ (direct fetch returned 403)
- [AB1] https://community.adobe.com/announcements-556/adobe-bridge-16-0-is-now-available-178340 ;
  [AB2] search summary of https://helpx.adobe.com/bridge/using/whats-new/2025.html (direct fetch timed out)
- [OC1] https://github.com/woelper/oculante ; [OC2] https://api.github.com/repos/woelper/oculante/releases/latest ;
  [OC3] https://raw.githubusercontent.com/woelper/oculante/master/README.md
- [EM1] https://github.com/ArturKovacs/emulsion ; [EM2] https://api.github.com/repos/ArturKovacs/emulsion/releases/latest
- [LP1] https://apps.gnome.org/Loupe/ ; [LP2] https://gitlab.gnome.org/GNOME/loupe ;
  [LP3] https://gitlab.gnome.org/GNOME/loupe/-/raw/main/data/org.gnome.Loupe.metainfo.xml.in.in
- [GL1] https://gitlab.gnome.org/GNOME/glycin ; [SW1] https://github.com/ShaqeelAhmad/swiv
- [SR1] https://daniel.lawrence.lu/blog/2025-10-22-sriv-simple-rust-image-viewer/ ; [SR2] https://github.com/dllu/sriv ; [SR3] https://api.github.com/repos/dllu/sriv
- [CR1] https://crates.io/api/v1/crates?q=image%20viewer&per_page=40&sort=downloads ; [CR2] https://crates.io/api/v1/crates/rimv (404) ;
  [CR3] https://crates.io/api/v1/crates/picturs
- [GH1] https://api.github.com/search/repositories?q=image+viewer+language:Rust&sort=stars&per_page=30
- [VS1] https://github.com/ggand0/viewskater ; [VS2] https://api.github.com/repos/ggand0/viewskater/releases/latest
- [LV1] https://github.com/dividebysandwich/LightningView ; [LV2] https://api.github.com/repos/dividebysandwich/LightningView/releases/latest
- [RO1] https://github.com/cloudy-org/roseate ; [RO2] https://api.github.com/repos/cloudy-org/roseate/releases?per_page=1
- [IR1] https://github.com/weclaw1/image-roll ; [IR2] https://api.github.com/repos/weclaw1/image-roll/releases/latest ; [CH1] https://github.com/pedrocr/chimper ; [CH2] https://api.github.com/repos/pedrocr/chimper/tags
- [RV1] https://github.com/Davejkane/riv ; [RV2] https://api.github.com/repos/Davejkane/riv/releases/latest
- [FE1] https://man.finalrewind.org/1/feh/ ; [FE2] https://feh.finalrewind.org/
- [NX1] https://codeberg.org/nsxiv/nsxiv
- [IM1] https://github.com/eXeC64/imv (archived mirror of sr.ht; sr.ht returned 502) ; [IM2] https://archlinux.org/packages/extra/x86_64/imv/
- [SI1] https://github.com/artemsen/swayimg ; [SI2] https://api.github.com/repos/artemsen/swayimg/releases/latest
- [PQ1] https://github.com/phillipberndt/pqiv ; [PQ2] https://api.github.com/repos/phillipberndt/pqiv/releases/latest
- [QI1] https://github.com/easymodo/qimgv ; [QI2] https://api.github.com/repos/easymodo/qimgv/releases/latest
- [VQ1] https://github.com/karlch/vimiv-qt ; [VQ2] https://api.github.com/repos/karlch/vimiv-qt/tags?per_page=2
- [GQ1] https://www.geeqie.org/ ; [GQ2] https://github.com/BestImageViewer/geeqie ; [GQ3] https://api.github.com/repos/BestImageViewer/geeqie/releases/latest
- [GW1] https://apps.kde.org/gwenview/ ; [GW2] https://userbase.kde.org/Gwenview ; [GW3] https://archlinux.org/packages/extra/x86_64/gwenview/
- [DK1] https://www.digikam.org/ ; [DK2] search summary of https://www.digikam.org/news/2026-06-07-9.1.0_release_announcement/ ;
  [DK3] search summary of https://docs.digikam.org/en/light_table/lighttable_overview.html
- [QV1] https://interversehq.com/qview/ ; [QV2] https://api.github.com/repos/jurplel/qView/releases/latest ; [GT1] https://gitlab.gnome.org/GNOME/gthumb ; [GT2] https://gitlab.gnome.org/GNOME/gthumb/-/raw/master/NEWS
- [PH1] https://github.com/oferkv/phototonic (v2.1 2018-03-11; active fork at github.com/luebking/phototonic) ; [PT1] https://github.com/luspi/photoqt (photoqt.org is behind an Anubis challenge)
- [G49] https://release.gnome.org/49/ ; [G49X] search summary of https://blogs.gnome.org/alatiera/2025/06/08/the-x11-session-removal/
  and https://www.omgubuntu.co.uk/2025/09/gnome-49-reenables-x11-session-support-in-gdm
- [KP6] https://kde.org/announcements/megarelease/6/ ; [YZ1] https://yazi-rs.github.io/ ; [YZ2] https://yazi-rs.github.io/docs/plugins/overview
- [JXL] search summary of https://devclass.com/2025/11/24/googles-chromium-team-decides-it-will-add-jpeg-xl-support-reverses-obsolete-declaration/
  and https://hacks.mozilla.org/2026/08/intent-to-ship-jpeg-xl/
- [CF1] https://hpjansson.org/chafa/ ; [CF2] https://api.github.com/repos/hpjansson/chafa/releases/latest ; [TG1] https://api.github.com/repos/hzeller/timg/releases/latest ; [VU1] https://api.github.com/repos/atanunq/viu/releases/latest
