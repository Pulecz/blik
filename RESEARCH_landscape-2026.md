# RESEARCH: landscape-2026 (image viewers / organizers / cullers, open and closed)

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-09-01. Changelog: 2026-11-10 colour management flipped to HAVE (0.6.84,
T-052, journal 0292); 2026-09-01 sec 3 open order + measured pointers updated to the
twelve-viewer round; 2026-08-29 written; 2026-08-29 unfrozen (rule change); 2026-08-29
verified pass (unverified claims resolved, blik status refreshed, measured column added).
2026-09-01 blik memory-budget / decode-to-fit lines superseded (v0.4.2, journal 0024).
Source: local Arch wiki HTML snapshot (file mtime 2026-07-02; page footers below) + vendor
pages, GitHub / crates.io APIs, web search summaries, all accessed 2026-08-29, plus the
2026-08-29 benchmark run on this rig [BM]. Source keys [XX] resolve in the "Sources" section
at the end. License: n/a (survey; each tool's license is in the matrix, named from its
product page or repo metadata). No code read. Lang: n/a (landscape). Every "?" cell below is
a verified GAP in the sources consulted, not a guess. Identity: what exists in 2026 around
blik's claimed empty intersection (fast + light + Wayland-native + keyboard cull + open).
Verdict vocabulary is used only in section 3 commentary (blik: HAVE / PARTIAL / MISSING per
DESIGN.md sec 5 [D5]; slices per the 2026-08-28/29 rulings).

## 1. Arch wiki inventory

Snapshot: Multimedia footer "2 July 2026" [W-MM]; Documents "18 June 2026" [W-DOC].

Image viewers / Framebuffer [W-MM#Framebuffer]
- fbi - viewer for the Linux framebuffer console; fbv - very simple framebuffer viewer;
  fim - customizable, scriptable framebuffer viewer based on fbi; jfbview - framebuffer
  PDF + image viewer on Imlib2, vim keys, zoom-to-fit, threaded render.
Image viewers / Console [W-MM#Console]
- timg - terminal image and video viewer. (The only console entry; chafa and viu are NOT in
this snapshot [W-MM][W-ASCII].) Image viewers / Graphical (38 entries - recounted 2026-08-29
via pandoc over the snapshot; the earlier "43" was a miscount) [W-MM#Graphical]
- ImageViewer - simple cross-platform viewer; CoreImage - simple Qt viewer (C-Suite); Deepin
  Image Viewer - Deepin desktop; Ephoto - light EFL viewer; Eye of GNOME - GNOME viewer
  (gnome-extra); Eye of MATE - MATE viewer; feh - fast, lightweight, imlib2; GNOME Image
  Viewer - simple viewer for GNOME, part of gnome (this is Loupe: its link is
  apps.gnome.org/Loupe/ [W-MM]); GPicView - simple, fast, X, LXDE; Gwenview - fast KDE
  viewer, optional deps add formats (kde-graphics); ida - Motif X11 viewer; ImageFan
  Reloaded - broad format support, browsing + management; image-roll - simple, fast GTK
  viewer with basic manipulation (Rust [IR1]); imv - lightweight, Wayland + animated GIF;
  Koko - desktop + touch (kde-graphics); KuickShow - fast KDE viewer; LaternaMagica -
  GNUstep viewer + slideshow; LxImage-Qt - LXQt viewer; meh - small, super fast, raw XLib;
  Mirage - PyGTK, crop/resize, custom actions, thumbnail panel; mpv-gallery-view - gallery
  scripts for mpv; nomacs - Qt, feature-rich, starts fast, widgets optional; nsxiv - simple
  imlib2 viewer for tiling WMs, sxiv fork; PhotoQt - fast, highly configurable; pqiv - GTK3
  command-line viewer, minimal UI, images in archives, qiv rewrite; qimgv - fast Qt viewer,
  webm/mp4 via mpv; Quick Image Viewer (qiv) - very small, GTK + imlib2; qView - Qt,
  minimalism; Ristretto - Xfce; shufti - saves/restores zoom, rotation, window, position per
  image; sxiv - imlib2, tiling WMs; Viewnior - minimalistic GTK, flip/rotate/animation;
  Vimiv - vim keys, Python + Gtk3; Vimiv (Qt port) - Python + PyQt5; vpv - scientific
  image visualization; Xloadimage - classic X viewer; XnView MP - proprietary viewer,
  browser, converter; Xviewer - Eye of GNOME fork.
Image organizers (16 entries) [W-MM#Image_organizers]
- digiKam - KDE organizer, editing via plugins, RAW import; Fotema - local-first photo
  gallery; Frogr - GNOME Flickr client; Geeqie - browser + viewer (GQview fork), RAW
  support; GNOME Photos - access/organize/share (gnome-extra); gThumb - GNOME viewer +
  browser; Hydrus - Danbooru-like tagging/search; KPhotoAlbum - cataloging, annotation,
  search; Memories - elementary viewer + manager; Pantheon Photos - Pantheon organizer;
  PhotoPrism - Go + TensorFlow web photo management; Phototonic - fast Qt viewer + browser;
  Pix (maui) - gallery/viewer with tags, annotations; Pix (X-Apps) - gthumb-based viewer +
  browser; Rapid Photo Downloader - download from cameras/cards; Shotwell - GNOME photo
  organizer. Digital camera managers [W-MM#Digital_camera_managers] - the section is only a
  cross-reference "See gPhoto#Installation". GPhoto page "Frontend applications" (footer "17
  November 2025") [W-GPHOTO]: Darktable - organize + develop raw; digiKam; Entangle -
  tethered shooting GUI; gThumb; GTKam - GTK2 gphoto2 front-end; Pantheon Photos; Rapid
  Photo Downloader; Rawstudio - GTK raw converter with tethering; Shotwell. Text art
  [W-MM#Text_art] - only a cross-reference "See ASCII art#Software". ASCII art page (footer
  "28 June 2026") [W-ASCII] lists 26 tools; the image-to-terminal ones are: catimg - print
  images in a terminal, 256 colors; jp2a - JPG/PNG/WebP to ASCII; Letterpress - GUI over
  jp2a. No chafa, no viu, no sixel/kitty tool is in the snapshot [W-ASCII].
Comic book (Documents page) [W-DOC#Comic_book]
- Automedia - small C manga/anime downloader; HakuNeko - Electron downloader; Kindle Comic
  Converter - CBZ/CBR/CB7 to EPUB/MOBI; Komikku - GNOME manga reader; Manga Reader - local
  reader for zip/rar/tar/7z/cbz/cbr/cbt/cb7 + folders; MComix - GTK3 comic-archive viewer
  (Comix fork) with library; QComicBook - archive viewer; QuickMedia - online reader with
  waifu2x upscaling; YACReader - C++/Qt6 viewer + YACReaderLibrary. Not in the wiki snapshot
  at all (re-grepped 2026-08-29): swayimg, oculante, chafa, viu, sriv, riv [W-MM][W-ASCII].
  "Loupe" occurs only inside the apps.gnome.org/Loupe/ link of the GNOME Image Viewer entry,
  never as a name [W-MM].

## 2. Matrix

Short cells: y / n / partial / ? = gap in the sources; "gallery" cell =
has-gallery/virtualized-proven.

Measured column: open-to-pixels on this rig, warm / file-cold, ms, external screen probe,
2026-08-29 [BM]; "calibrate only" = installed for one afternoon, rows in the CSV only, not
published; "-" = not benchmarked.

| tool | license | toolkit / Wayland | keyboard cull | gallery | tree | compare | JXL/HEIF/AVIF/RAW | color mgmt | last release | measured open-to-pixels (ms, 2026-08-29) |
|---|---|---|---|---|---|---|---|---|---|---|
| feh | MIT-variant [FE2] | imlib2, X11 only (ran under Xwayland) [FE1][BM] | partial: keys 0-9 run shell --action, Ctrl+Del deletes, no undo [FE1] | y/? (-t, cache <=256px) [FE1] | n | n | n/n/n/n (imlib2 basics; RAW via external conv) [FE1] | ? | 3.12.4, 2026-08-28 [FE2] (bench ran 3.12.3) | 118 / 128 (4 warm + 1 cold runs never mapped in time) |
| nsxiv | GPL-2.0-or-later [NX1] | Imlib2, X11 only [NX1] | partial: marks + key-handler script, no undo [NX1] | y/? (cached thumbs) [NX1] | n | n | ?/?/?/n [NX1] | ? | v34, 2026-02-04 [NX1] | calibrate only: 120-122 (next key unproven) |
| imv | MIT [IM1] | Wayland + X11 native [IM1] | partial: bind + exec, no undo [IM1] | n [IM1] | n | n | y/y/?/? (libjxl, libheif deps) [IM2] | ? | 5.0.1 (Arch pkg 2026-07-09; upstream date ?) [IM2] | calibrate only: 128-138 (next key unproven) |
| swayimg | MIT [SI1] | Wayland native + DRM, no X11 [SI1] | partial: exec via Lua key bindings, no undo documented [SI1] | y/? (gallery mode) [SI1] | n | n | y/y/y/y (libjxl, libheif, libavif, libraw) [SI1] | ? [SI1] | v5.5, 2026-07-26 [SI2] | 139 / 147 |
| pqiv | GPL-3.0 [PQ1] | GTK3; upstream prefers X11 backend [PQ1] | partial: bindable commands, --actions-from-stdin [PQ1] | y/? (montage) [PQ1] | n | n | ?/?/?/? (MagickWand, libav) [PQ1] | ? | 2.13.3, 2025-11-14 [PQ2] | calibrate only: 281-554 (Xwayland; next key unproven) |
| qimgv | GPL-3.0 [QI1] | Qt5/Qt6; README silent on Wayland [QI1] | y: C or M panel then 1-9 -> 9 dirs; Del trash, Shift+Del perm; undo ? [QI1] | y/? [QI1] | n (folder view only) [QI1] | n | y/y/y/y via Qt plugins (qt-jpegxl / qt-avif / qt-heif plugins, qtraw) [QI1] | ? | v1.0.2, 2021-09-29 (stale) [QI2] | - |
| vimiv-qt | GPL-3.0 [VQ1] | Python + Qt; Wayland ? [VQ1] | partial: marks, commands [VQ1] | y/? [VQ1] | partial (ranger-like library) [VQ1] | n | ? | ? | v0.9.0 (date ?) [VQ2] | - |
| Geeqie | GPL-2.0 [GQ1] | GTK4 migration complete in 3.1 [GQ3]; Wayland y [GQ2] | y: marks 1-9/0 + sort manager click copy/move to preset folders; undo ? [GQ2] | y/? | y [GQ2] | y (split, up to 4) [GQ1] | y/y/y/y [GQ2] | y (lcms2) [GQ2] | v3.1, 2026-08-03 [GQ3] | calibrate only: opens in its browser layout, detector never matched (timeout) |
| gThumb | GPL-2.0-or-later [GT1] | GTK3 -> 4.0 GTK4/Vala rewrite [GT2]; Wayland y (3.12.8 fix) [GT2] | ? | y/? | ? | ? | y(save)/y/y/? (libheif) [GT2] | ? | 4.0.beta 2026-06-22 [GT2] | - |
| Gwenview | GPL-2.0+ [GW1] | Qt6 (qt6-base dep) [GW3]; Wayland via Qt | partial: copy/move/delete + ratings/tags; keys ? [GW2] | y/? [GW2] | ? | ? | ?/?/?/? (KImageFormats optional) [GW3] | y (lcms2 dep) [GW3] | 26.08.0, 2026-08-20 [GW1] | - |
| nomacs | GPL-3.0 [NM1] | Qt6 (Qt5 dropped 3.22.0) [NM2]; native Wayland measured (app_id org.nomacs.ImageLounge) [BM] | ? | y/? [D5] | y [D5] | y ("The same action (like panning, zooming, etc.) can be performed on multiple viewers") [NM1] | partial: RAW y [NM1]; JXL/HEIF/AVIF via KImageFormats on Windows build [NM2] | y (3.22.0) [NM2] | 3.23.3 (Arch pkg, pacman -Q 2026-08-29); the releases API listed 3.22.2 2026-08-26 [NM2] | 195 / 205 (menubar + statusbar as shipped) |
| qView | GPL-3.0 [QV1] | Qt (site says Qt5); 7.1 tested on Wayland [QV2] | ? | n [QV1] | n | n | n/n/n/n listed (bmp, gif, jpg, png, tiff, webp) [QV1] | ? | 7.1, 2025-07-26 [QV2] | calibrate only: mapped 41-54, open unreadable (window came up 1720 px wide, fit detector timed out), next 35 |
| PhotoQt | GPL-2.0-or-later [PT1] | Qt6/QML; Wayland y [PT1] | partial: file ops via shortcuts, tagging [PT1] | y/? (thumb bar) [PT1] | y [PT1] | y [PT1] | y/y/y/y (libraw) [PT1] | y (lcms2) [PT1] | v5.4, 2026-06-24 [PT2] | - |
| digiKam | open source (SPDX ?) [DK1] | Qt 6.11 / KF 6.26 [DK2]; Wayland via Qt | y: pick/color labels + ratings; keys ? [DK1] | y/? | y (albums) [DK1] | y (Light Table) [DK3] | ?/y/?/y (HEIF, LibRaw) [DK1][DK2] | ? | 9.1.0, 2026-06-07 [DK1] | - |
| Loupe | GPL-3.0-or-later [LP2] | Rust, GTK4/libadwaita, glycin [LP2]; Wayland y (measured) [BM] | partial: trash with an Undo toast, no targets (RESEARCH_Loupe sec 7) | n [LP3] | n | n | y/y/y/y (glycin loaders: libjxl, libheif, libopenraw - RESEARCH_Loupe sec 3) | y (ICC -> sRGB via moxcms, RESEARCH_Loupe sec 4) | 50.0, 2026-03-13 [LP1] | 248 / 269 (animated transitions inside the number) |
| oculante | MIT [OC1] | Rust, notan (glow/OpenGL) + egui over winit [OC1]; Wayland native in principle, but 0.9.2 ABORTS on sway 1.12 ("unknown opcode 0 for wl_shm", winit 0.28) -> benchmarked under Xwayland [BM] | partial: Delete = trash, no confirm, no undo, no targets (RESEARCH_oculante sec 8) | n (thumbs only inside the file dialog) [OC3] | partial (file manager + bookmarks) [OC1] | y (flip compare, Shift+C) [OC3] | y/opt/y/preview-only (jxl-oxide, libheif feature, quickraw embedded JPEG - RESEARCH_oculante sec 4) | n (RESEARCH_oculante sec 5) | 0.9.2, 2025-01-12; MAINTENANCE MODE pending a rewrite [OC2][GH1] | 153 / 179 (Xwayland) |
| Emulsion | MIT [EM1] | Rust, gelatin/glium; Wayland "limited, high CPU" [EM1] | ? | n | n | n | n/n/opt/n [EM1] | ? | v12.3, 2026-04-02 but DISCONTINUED [EM2][EM1] | - |
| viewskater | Apache-2.0 OR MIT [VS1] | Rust, iced + wgpu; Wayland ? [VS1] | n (none documented) [VS1] | ? (slider) | n | y (dual pane) [VS1] | n/n/n/n listed [VS1] | ? | 0.3.1, 2026-03-29 [VS2] | - |
| LightningView | GPL-2.0 [LV1] | Rust, SDL3 (moved off egui) [LV2]; Wayland ? | partial: delete only [LV1] | n | n | n | y/n/n/y [LV1] | ? | v3.0.0, 2026-07-05 [LV2] | - |
| riv | MIT [RV1] | Rust, SDL2 (sdl2_image, sdl2_ttf) [RV1] | y: m/c to ONE destination folder (`-f`, default ./keep), d trash, D permanent; undo ? [RV1] | n | n | n | ? | ? | 0.3.1, 2025-04-22 [RV2] | - |
| swiv | GPL-2.0-or-later [SW1] | C (NOT Rust), Wayland-native sxiv fork [SW1] | partial: sxiv marks + key-handler script, no trash/undo (RESEARCH_swiv sec 5) | y/? (cached thumbs, sxiv cache dir) [SW1] | n | n | Imlib2 loaders only (RESEARCH_swiv sec 7) | n | v0.1, 2023-11-12; dormant [SW1] | - |
| XnView MP | Proprietary, free private use [XN1] | Qt; Linux tgz/deb/AppImage/Flatpak; the 1.11.5 Linux build bundles Qt 5.15.19 (local /opt/xnviewmp/lib/libQt5Core.so.5.15.19) [XN4]; Qt6 only as beta [XN3]; native Wayland measured (app_id XnView) [BM] | y: Ctrl+Num 1-5 rating, Ctrl+Alt+Num labels, Alt+M move-to-folder dialog [XN3] | y/? [XN1] | y [D5] | y (up to 4) [XN1] | y/y/y/y (libheif 1.23, libavif 1.4.2, libraw 0.22.1) [XN2] | y (lcms, forum) [XN3] | 1.11.5, 2026-06-29 [XN2] | 200 / 202 (splash inside the number) |
| IrfanView | Proprietary, free non-commercial [IV1] | Windows only [IV1] | ? ("many hotkeys") [IV1] | y (thumbnails) [IV1] | ? | ? | y/y/y/y via plugins [IV3] | y (embedded JPG/TIF profiles) [IV1] | 4.75, 2026-05-15 [IV2] | - |
| FastStone | Proprietary, free personal/edu [FS1] | Windows only [FS1] | y: tag/rate; C C copy, M M move to folder [FS1] | y/? [FS1] | y [FS1] | y (up to 4) [FS1] | y/y/y/y [FS1] | y (embedded ICC) [FS1] | 8.5, 2026-06-24 [FS2] | - |
| ACDSee PS Ultimate | Proprietary, perpetual or 365 sub [AC1] | Windows (Mac separate) [AC1] | y: ratings/labels/categories, shortcuts [AC1] | y | y [AC1] | y [AC1] | ?/?/?/y (750 RAW models) [AC1] | ? | 2027, ships late Sept 2026 [AC1] | - |
| Honeyview -> BandiView | freeware, FROZEN -> paid Pro [HV1][BV1] | Windows only [HV1] | ? | ? | ? | ? | HV: n/n/n/y; BV: y/y/y/y [HV1][BV1] | BV: y (multi-monitor) [BV1] | HV 5.53 2024-06-21; BV 7.28 2026-07-15 [HV1][BV1] | - |
| ImageGlass | GPL-3.0 [IG1] | .NET + Avalonia; Win/macOS/Linux, Linux = X11 only [IG3] | y: Shift+1..0 move to 10 preset folders (third-party list) [IG4]; Shift+Del perm [IG4] | y (G key) [IG4] | ? | ? | y/y/?/y [IG1] | y [IG1] | 10.0.5.825, 2026-08-25 [IG2] | - |
| JPEGView (sylikc) | GPL-2.0 [JV1] | C++, Windows only [JV1] | ? | ? | n | n | y/y/y/y (LibRaw) [JV1] | y (ICC for WebP/JXL/HEIF/AVIF) [JV1] | v1.3.46, 2023-10-07 [JV2] | - |
| Photo Mechanic | Proprietary: $299 perpetual (1 yr updates) or $14.99/mo; Plus $399 / $24.99/mo [PM2] | Win + macOS, Apple-silicon native 2024-10-31 [PM4] | y: star ratings, color classes, tags [PM1]; speed = embedded JPEG previews [PM5] | y (contact sheet) [PM1] | ? | y (2-up, active + reference pane, G copies, L locks scrolling) [PM1][PM6] | y(read)/y/y(read)/y [PM3] | ? | build 2026.6 build 9175 named in the formats article [PM5]; no version on the marketing pages [PM2][PM3] | - |
| FastRawViewer | Proprietary $23.99 [FR1] | Win + macOS, no Linux [FR1] | y: XMP ratings/labels/reject; Ctrl+Shift+Del moves to _Rejected, _Selected unbound [FR1][FR4] | y (grid) [FR1] | ? | y (2-4 windows) [FR1] | n/HEIC-join/n/y (LibRaw, true RAW render) [FR1][FR2] | ? | 2.0.11.2088 (download page); no date on any vendor page [FR2][FR3] | - |
| Narrative Select | Proprietary sub $7-42/mo yearly, $15-79 monthly [NS2] | macOS + Win [NS1] | y: AI focus/eyes/rank; export to LR/C1 [NS1] | y | n | y (Survey mode N, up to 12 images, faces from 6; no linked zoom documented) [NS3] | n/y/n/y [NS1] | ? | local processing ("works fully offline") [NS4]; version not published [NS1] | - |
| AfterShoot | Proprietary sub; prices only on aftershoot.com, which returns 403 to every fetch [AS1] | Win + macOS; "It works locally on your device" [AS2] | y: AI cull + face grouping [AS1] | y | n | y (Survey, up to 16 duplicates, synced zoom) [AS3] | ?/?/?/y [AS1] | ? | (no version on the support pages) [AS2] | - |
| FilterPixel | Proprietary, free tier 4 projects [FP1] | macOS + Win [FP1] | y: AI Basic/DeepCull; export to LR/C1/PM [FP1] | y | n | y (Survey mode) [FP1] | n/y/n/y [FP1] | ? | (no version on page) [FP1] | - |
| Adobe Bridge | Proprietary; download is free with an Adobe ID but Adobe staff say it is "not completely free" (Camera Raw editing needs a subscription) [AB5] | Win + macOS [AB1] | y: Ctrl/Cmd+1..5 stars (modifier removable in Preferences > Labels) [AB4]; Ctrl/Cmd+B Review Mode with 1-5 / 6-9 for ratings and colors, [ ] rotate [AB3] | y | y (folder list) [AB1] | y (Review Mode carousel) [AB3] | n/y(thumbs, Win)/n/? [AB2] | ? | 16.0, 2025-10-26 [AB1] | - |
| blik (this project) | MIT [D5] | Rust, egui/eframe 0.36 fork on wgpu, native Wayland (app_id blik) [D5][BM] | y: bare 1-9 move / shift+1-9 copy to `[targets]`, Delete trash, Shift+Delete permanent, `u` single-level batch undo, marks, arm-lock [D5] | y (v0.3 virtualized grid, 40k rows at 0.0% idle) [D5] | S6 PASS, v0.5 build [D5] | n (v0.9 ruled) [D5] | n/y(feature)/y(feature)/n [D5] | n (v0.9 ruled) [D5] | 0.4.1, 2026-08-28 [D5] | 269 / 300 (slowest of the 7; 191 ms of it = wgpu/winit window map) |

Matrix commentary (verdict lines): keyboard cull to NUMBERED folder targets exists in qimgv
(9 dirs, stale since 2021) [QI1][QI2], ImageGlass (10 dirs, Windows / X11-Linux) [IG4],
FastStone (dialog after C C / M M) [FS1], Geeqie (sort manager, click) [GQ2], riv (one
destination) [RV1]. NONE of the sources read documents an UNDO of a cull move; Loupe's
metainfo has trash but no undo [LP3]. blik: HAVE (v0.2: 1-9 move, shift copy, trash +
single-level batch undo [D5]). PROPOSED: KEEP. Gallery VIRTUALIZATION is undocumented for
every tool here (all "?"); blik's measured 40k-row grid at 0.0% idle [D5] has no published
peer number to compare against. What IS now comparable is open-to-pixels, next-image, idle
CPU and RSS - see the measured column and the section below.

## 3. Who fills blik's intersection? (fast + light + Wayland-native + keyboard cull + open)

Per criterion, tools that HAVE it (sources as in the matrix; measured facts from [BM], one
16 MP JPEG, warm page cache, external probe):
- fast open: MEASURED order on this rig (2026-09-01, twelve viewers, warm): qView 122 ms,
  feh 129, nsxiv 131, imv 131, swayimg 145, oculante 156 (Xwayland), XnView MP 207, nomacs
  227, blik 241, Loupe 260, pqiv 266, Geeqie 461 (file-cold: 152 / 142 / 136 / 140 / 172 /
  177 / 210 / 210 / 263 / 272 / 289 / 463). The 2026-08-29 seven-viewer round had the same
  shape (blik last of seven at 269). blik is 9th of twelve to show pixels, and 161 ms of its
  241 is the window map (wgpu/winit init) - nine viewers map in 57-138 ms. The vendor claims
  (qView "opens practically instantly" [QV1], Photo Mechanic embedded previews [PM5], FRV
  6-15 fps [FR1]) remain unmeasured here. blik's internal S2 stamp (73 ms cold, decode only
  [D5]) is not the same quantity as the probe number; the probe adds ~24 ms for everyone and
  includes window creation.
- next image (warm, 1500 ms dwell): Loupe 37, swayimg 40, nomacs 40, blik 40, oculante 87,
  XnView 99, feh 128. blik TIES the best group.
- keyboard cull to numbered targets + undo: qimgv (targets, no undo doc) [QI1]; ImageGlass
  (targets, no undo doc) [IG4]; riv (one target) [RV1]; Geeqie marks + sort manager [GQ2];
  feh/nsxiv/swayimg/imv/pqiv only via shell exec [FE1][NX1][SI1][IM1][PQ1]. Undo: no tool.
  blik: HAVE. PROPOSED: KEEP.
- virtualized grid: unproven everywhere ("?" column). Gallery present: swayimg, nsxiv, feh
  -t, qimgv, Geeqie, gThumb, Gwenview, PhotoQt, digiKam, XnView, FastStone, ImageGlass,
  Photo Mechanic, FastRawViewer. blik: HAVE (v0.3).
- folder tree: Geeqie [GQ2], PhotoQt [PT1], nomacs + XnView MP [D5], FastStone [FS1], ACDSee
  [AC1], digiKam albums [DK1], Bridge [AB1]. No light Wayland-native C/Rust viewer has one.
  blik: PARTIAL (S6 PASS 2026-08-28, app code pending). PROPOSED: ADD v0.5 (ruled).
- compare: Geeqie 4 [GQ1], XnView 4 [XN1], FastStone 4 [FS1], FastRawViewer 2-4 [FR1],
  nomacs sync [NM1], digiKam Light Table [DK3], oculante flip [OC3], viewskater dual pane
  [VS1], PhotoQt [PT1], Photo Mechanic 2-up [PM6], Narrative / AfterShoot / FilterPixel
  Survey [NS3][AS3][FP1], Bridge Review Mode [AB3]. blik: MISSING. PROPOSED: ADD v0.9 = 2-up
  linked zoom/pan, active + reference pane (ruling 2026-08-29 from RESEARCH_culling-tools);
  N<=4 tiles post-1.0.
- Wayland-native: swayimg [SI1], imv [IM1], swiv [SW1], Loupe [LP2], PhotoQt [PT1], sriv
  [SR2]; MEASURED native on sway 1.12: swayimg, nomacs (Qt6), XnView MP (bundled Qt 5.15),
  Loupe, blik [BM]; oculante 0.9.2 aborts natively and had to run under Xwayland [BM]; Qt6
  apps via qtwayland (Gwenview, digiKam) [GW3][DK2]; GTK apps (Geeqie, gThumb, pqiv)
  [GQ2][GT2][PQ1]. X11-only: feh, nsxiv [FE1][NX1], ImageGlass on Linux [IG3]; Emulsion
  degraded [EM1]; every closed tool is Windows/macOS. blik: HAVE.
- open source: every Linux entry + ImageGlass, JPEGView. Closed: XnView, IrfanView,
  FastStone, ACDSee, Honeyview/BandiView, Photo Mechanic, FastRawViewer, Narrative,
  AfterShoot, FilterPixel, Bridge. blik: HAVE (MIT).
- light footprint: MEASURED RSS after opening one 16 MP JPEG: feh 81 MB, swayimg 179, nomacs
  268, Loupe 271, oculante 337, XnView 404, blik 498 [BM]. blik is the HEAVIEST - 7 x 63 MB
  full-res RGBA prefetch frames (radius 3 hard-coded, 512 MiB cap). Idle CPU is 0 for all
  seven. [2026-09-01 v0.4.2 SUPERSEDES the radius-3 / 512 MiB mechanism: `[perf] cache_mb`
  (default 256) caps the cache, the radius is derived 1..8 from it and the current entry's
  size, neighbours are cached at FIT size (fast_image_resize), full-res re-decoded on demand
  when zoomed past fit; headless --selftest RSS on the 16 MP folder 506 -> 150 MB, windowed
  numbers pending the next bench - journal 0024] nsxiv/imv/swiv are C with few deps
  [NX1][IM1][SW1]; riv (SDL2) [RV1]. blik: MISSING on "light" today. PROPOSED: ADD v0.8 perf
  debts (ruled): `[perf] cache_mb` default 256 with the prefetch radius derived from it, O-8
  scaled decode-to-fit for neighbours, startup cost.

Per tool, which parts of the 5-way intersection it ACTUALLY covers (blunt, now with
numbers):
- swayimg: fast (139 ms, second only to feh) + light (179 MB) + Wayland + open = 4/5
  [BM][SI1]. Cull is exec-through-Lua with no targets and no undo [SI1]. Has a gallery and
  JXL/HEIF/AVIF/RAW [SI1]. This is blik's real competitor; blik beats it only on the cull
  model and the tree, and loses to it on open (269 vs 139), RSS (498 vs 179) while tying on
  next-image (40 vs 40).
- imv: 4/5 the same way, minus any gallery [IM1]; calibrate-only 128-138 ms open [BM];
  upstream release cadence unclear (Arch ships 5.0.1) [IM2].
- qimgv: open + numbered targets + trash = the closest cull UX to blik's [QI1], but Qt +
  OpenCV + mpv (not light), Wayland unstated, last release 2021 [QI2]. 3/5 and stale. Not
  benchmarked.
- nsxiv / feh: fast (120-122 / 118 ms) + light (feh 81 MB) + open + script-cull = 4/5 on
  X11, 0 on Wayland [NX1][FE1][BM]. They are what blik replaces - and the bar blik does not
  yet reach on open-to-pixels or RSS.
- Geeqie: open + cull-ish + tree + compare + lcms2, GTK4 now [GQ2][GQ3]; heavy, click-driven
  sort manager; opens into a browser layout [BM]. 3/5.
- Loupe: Wayland + open + sandboxed decode [LP2][GL1]; 248 ms open (transitions inside), 271
  MB, 37 ms next [BM]; trash without undo, no gallery, no targets [LP3]. 2/5.
- oculante: open + Rust + fast claims [OC1]; 153 ms open but only under Xwayland - native
  Wayland aborts on this box [BM]; delete only [OC3]. 2-3/5. Good reference for
  compare-flip.
- riv: open + Rust + m/c/d keys to one folder [RV1]; SDL2, no gallery, low activity. 3/5,
  toy scale.
- ImageGlass 10: numbered targets + gallery + open [IG4][IG1]; X11-only Linux, .NET/Avalonia
  [IG3]. 2/5 on Wayland Linux.
- XnView MP / FastStone / ACDSee: full cull + tree + compare, closed, heavy (XnView 404 MB,
  200 ms open, native Wayland confirmed [BM]), Windows-first. 1-2/5. They define the FEATURE
  bar blik copies (tree, compare, ratings), not the footprint bar.
- nomacs: open + tree + compare + Qt6 native Wayland [NM1][BM]; 195 ms open, 268 MB, 40 ms
  next [BM]; no documented keyboard cull. 3/5.
- Photo Mechanic / FastRawViewer: the culling UX benchmark (embedded previews, XMP flags,
  reject/select subfolders) [PM5][FR1]; closed, no Linux. 0/5 on Linux; 2 of blik's design
  references.
- Narrative / AfterShoot / FilterPixel: AI selection SaaS, closed, no Linux [NS1][AS1][FP1].
  0/5; a different product.
- sriv: Wayland + Rust + GPU + ICC [SR2]; no cull, no release, no license file [SR3];
"mostly vibe coded" [SR2]. Not a product. Conclusion: the intersection is empty as claimed,
but thinly - swayimg is one exec-binding away from 4.5/5, and a numbered-target cull with
undo is the ONLY feature no verified source offers. Measured 2026-08-29, blik holds
"Wayland-native + keyboard cull + open" and "next-image as fast as the best", but NOT "fast
open" (slowest of 7; 9th of 12 on 2026-09-01) and NOT "light" (heaviest RSS of 7, then
of 12) - both are now v0.8 PERF DEBTS by ruling, with swayimg (145 ms / 175 MB on
2026-09-01) as the number to beat, not Geeqie or XnView; qView (122 ms) and imv (131) are
the new front of the pack on open, and pqiv (32 ms) on next. blik's remaining MISSING items
relative to this field: compare view (v0.9, ruled), on-disk thumbnail cache (v0.8 O-4,
ruled), color management (lcms2/ICC: Geeqie, PhotoQt, Loupe, Gwenview all have it; blik
v0.9 = embedded ICC -> sRGB via moxcms, ruled) [GQ2][PT1][LP3][GW3][D5].

## Measured on this rig (2026-08-29; twelve-viewer re-run 2026-09-01)
Harness bench/bench.py (commit 4315d80; 3d73728 for the 2026-09-01 round), results
bench/results/2026-08-29-desktop.md + .csv and bench/results/2026-09-01-desktop.md + .csv
(twelve viewers: imv, qView, Geeqie, pqiv, nsxiv joined); the full write-up is BENCHMARKS.md
[BM]. The numbers below are the 2026-08-29 seven-viewer round; sec 3 above carries the
2026-09-01 order. Rig: Ryzen 9 9950X3D, DP-1 3440x1440@175Hz, sway 1.12, mesa 26.2.1,
governor powersave. One 16 MP JPEG (4592x3448, 8.6 MiB) + its neighbour; warm = file read
once before spawn; cold = page cache dropped for the two files only. External screen probe
(grim 96x96 regions every ~14 ms), window-mapped = sway tree node, next-image = uinput key
tap after a 1500 ms dwell; idle CPU over 5 s; RSS = VmRSS, N=3. Probe overhead vs blik's own
first-paint stamp: +24 ms median / +30 ms p95, identical for every viewer. Fairness: private
config dirs, fit-to-window, overlays off where a flag exists, lone window tiled to
3440x1416, round-robin, run 0 excluded. Headline (warm open / cold open / next / RSS MB):
feh 118/128/128/81; swayimg 139/147/40/179; oculante 153/179/87/337 (Xwayland); nomacs
195/205/40/268; XnView MP 200/202/99/404; Loupe 248/269/37/271; blik 269/300/40/498. Idle
and occluded CPU = 0% for all seven. Blunt reading: blik is slowest to open (window map
alone = 191 ms), heaviest in memory (7 full-res RGBA frames), and ties the fastest on
next-image - i.e. the prefetch design works and the startup + memory budget do not. Both are
v0.8 by ruling. Harness limits: the fit-rect detector assumes the image fills the lone
window (fails for browser-pane layouts: Geeqie, qView's half-width window); next keys need
per-viewer proof (imv `]`, nsxiv/pqiv `space` unproven); `swayimg -v` segfaults on this box
(rc 139).

## 4. Trends 2024-2026

- Sandboxed decoding: glycin (Rust, MPL-2.0) isolates loaders per format, used by Loupe and
  integrated into GTK [GL1]; GNOME 49 notes glycin color-managed pipeline performance work
  [G49]. No Qt-side equivalent surfaced in these sources.
- JPEG XL comeback: Chrome 145 (2026-02) ships jxl-rs behind a flag, Firefox 152 (2026-06)
  behind a pref, Safari since 2023 [JXL]. Viewers are ahead of browsers: XnView 1.11.5 JXL
  animation [XN2], Loupe 45 JXL default [LP3], gThumb 4.0 save-as-JXL [GT2], IrfanView
  plugin [IV3], swayimg/imv/qimgv/LightningView/sriv [SI1][IM2][QI1][LV1][SR2]; Photo
  Mechanic 2026.6 reads JXL + AVIF [PM5]. blik: MISSING. PROPOSED: ADD v0.9 JXL via
  jxl-oxide (ruled).
- AI culling as subscription SaaS on Win/macOS only: Narrative $7-42/mo yearly [NS2],
  AfterShoot (local processing, prices unfetchable) [AS1][AS2], FilterPixel DeepCull with a
  free tier [FP1]. None ship for Linux. blik: REJECT (ruled by design scope).
- Subscription creep in classic tools: Photo Mechanic perpetual now = 1 year of updates,
  else monthly/annual [PM2]; Honeyview frozen, users pushed to paid BandiView Pro
  [HV1][BV1]; ACDSee 365 next to perpetual [AC1].
- Qt6 / GTK4 and Wayland-by-default: Plasma 6 Wayland default 2024-02-28 [KP6]; GNOME 49
  disabled the X11 session in gnome-session/shell (GDM re-enabled only for other desktops)
  [G49X]; nomacs dropped Qt5 (3.22.0) [NM2]; digiKam publishes Qt6-only bundles [DK2];
  Geeqie 3.1 finished GTK4 [GQ3]; gThumb 4.0 is a GTK4/Vala rewrite [GT2]; Gwenview on
  qt6-base [GW3]. Laggards: feh, nsxiv (X11) [FE1][NX1]; ImageGlass Linux X11-only [IG3];
  Emulsion discontinued [EM1]; XnView MP still ships Qt 5.15 on Linux [XN4].
- Config-as-code: swayimg moved key bindings and config to Lua (v5.5) [SI1][SI2]; yazi (Rust
  file manager with image previews) is Lua-pluggable [YZ2]; sriv uses bindings.toml [SR1];
  roseate TOML [RO1]; nsxiv key-handler and feh --action stay shell [NX1][FE1]. blik: HAVE
  (TOML config, `[keys]` tables, `blik init` [D5]) sits with the majority; swayimg is the
  Lua outlier. PROPOSED: KEEP; Lua stays scripting-only, config presets (vim/mc) are
  post-1.0 (ruled).
- Rust viewers multiply, few ship: oculante is the only Rust desktop viewer with six-figure
  crates.io downloads [CR1]; Loupe is a GNOME default [LP2]; viewskater, LightningView,
  roseate (alpha 25, 2026-07-30 [RO2]), riv, image-roll (2022 [IR2]), chimper (tags only
  [CH2]), pix-image-viewer (archived) [GH1]; Emulsion discontinued [EM1]; "rimv" is not on
  crates.io [CR2], "picturs" is a 0.0.0 CLI stub [CR3]. The GitHub top-10 for "image viewer
  language:Rust" is mostly TERMINAL viewers (viu, mcat, mdfried) [GH1].
- Terminal graphics protocols are the growth area the wiki snapshot misses: chafa 1.18.2
  (2026-04-29) [CF2], timg 1.6.3 (2025-09-27) [TG1], viu 1.6.1 (2025-12-15) [VU1], yazi
  previews [YZ1]; the wiki lists only timg/catimg/jp2a [W-MM][W-ASCII]. Detail in
  RESEARCH_terminal-viewers.md. blik: MISSING. PROPOSED: POST-1.0 (TUI = cull strip + one
  `--print` verb, ruled).
- HDR: Plasma 6 partial HDR + per-screen ICC [KP6]; GNOME 49 HDR wallpapers [G49]; BandiView
  HDR [BV1]; ImageGlass 10 HDR tone mapping [IG3]; LightningView HDR video [LV2]. No open
  Linux viewer in this set documents an HDR still-image path. blik: MISSING; not in any
  slice.
- Cross-platform rebuilds: ImageGlass 10 rebuilt on .NET + Avalonia for Win/macOS/Linux
  [IG3]; XnView MP Qt6 builds in beta [XN3].

## 5. Known gaps / shaky (for the reviewer's spot-check)
- Adobe Bridge: helpx.adobe.com timed out on every fetch (product page, shortcut page, two
  mirrors, two tries each). The matrix cells therefore rest on Adobe-hosted community
  threads: an Adobe employee's answer that Bridge is "not completely free" (download needs
  only an Adobe ID; Camera Raw editing needs a subscription) [AB5], a user thread listing
  Ctrl/Cmd+B Review Mode with 1-5 / 6-9 keys [AB3], and a search summary of an Adobe
  evangelist's blog for Ctrl/Cmd+1..5 ratings [AB4]. HEIC/HEIF thumbnails claim comes from a
  search summary of [AB2].
- ImageGlass Shift+1..0 targets: third-party shortcut list [IG4], not the vendor docs;
  "gallery: G" same source.
- XnView MP rating/label/Alt+M keys and lcms: forum threads via search summary [XN3].
  RESOLVED 2026-08-29: the 1.11.5 Linux stable build bundles Qt 5.15.19 (local file [XN4]);
  Qt6 remains beta-only [XN3].
- Emulsion v12.3 dated 2026-04-02 [EM2] contradicts "DISCONTINUED" [EM1]; possibly a re-tag.
  nomacs release dates from the API [NM2] (2026) contradict an earlier page summary that
  said 2024; the API is trusted here.
- JPEGView: README badge says v1.1.43 [JV1] while releases/latest says v1.3.46 (2023-10-07)
  [JV2]; treat the date as stale-ish.
- Gwenview Arch dependency summary was internally inconsistent (qt6-base + "KF5"); only
  qt6-base and lcms2 are used above [GW3].
- Photo Mechanic version number: the marketing pages state none; the formats article names
  "2026.6 build 9175" [PM5]. FastRawViewer: 2.0.11.2088 is on the download page [FR2], but
  NO vendor page carries a release date - the earlier "2026-05-04 (search)" was a
  third-party download-site date and is dropped [FR3].
- AfterShoot: aftershoot.com returns 403 to every path tried (/, /pricing/,
  /blog/aftershoot-pricing-tiers/, /culling-faq/, /selects/); only support.aftershoot.com
  answers, and it carries no prices or throughput numbers [AS2]. Price cells are therefore
  blank, not "$10/mo".
- PhotoQt: RESOLVED 2026-08-29 - v5.4 released 2026-06-24 per the GitHub releases API [PT2]
  (photoqt.org is behind Anubis).
- Wayland "via Qt6/GTK" cells are inferences from the toolkit, not tested claims, EXCEPT the
  five viewers the bench ran natively on sway (swayimg, nomacs, XnView MP, Loupe, blik) and
  oculante, which failed natively [BM]; only swayimg, imv, swiv, Loupe, PhotoQt, sriv,
  Geeqie state Wayland explicitly in their docs.
- Virtualized-grid columns are unverifiable from docs for every tool; idle-CPU and RSS are
  now measured for twelve viewers [BM] and remain unverifiable for the rest.

## Top 5 to steal (mechanism, not code)
1. swayimg's footprint as the target number: 139 ms open / 179 MB RSS with a gallery and Lua
   bindings, no toolkit [SI1][BM]. blik: MISSING. PROPOSED: ADD v0.8 perf debts (ruled) -
   the bench re-runs at v1.0.
2. qimgv's C / M panel + 1-9 to nine preset folders [QI1] - blik already has the shape with
   undo. blik: HAVE. PROPOSED: KEEP.
3. Linked compare (nomacs sync, FRV padlock, Photo Mechanic active + reference pane with G
   copy) [NM1][FR1][PM6]. blik: MISSING. PROPOSED: ADD v0.9 (ruled).
4. glycin / Loupe's ICC -> sRGB pipeline in Rust (moxcms) [LP3][GL1]. blik: HAVE (0.6.84,
   T-052, journal 0292: a profile that is not sRGB, ICC or a HEIF / AVIF colour tag, is
   converted to sRGB at decode through moxcms in the viewer and the grid; `[view]
   colour_management`).
5. shufti-style per-image view-state restore [W-MM] + qView's recent dirs [QV1]. blik:
   MISSING. PROPOSED: recent dirs + resume session v0.8, per-image restore POST-1.0 (ruled).
## Reject / overkill for blik
AI culling (Narrative / AfterShoot / FilterPixel); catalogs and DAM databases (digiKam,
Photo Mechanic Plus, ACDSee); Qt/GTK/.NET stacks as a route to "light"; XMP write-back
(rejected by design); N>4 survey grids; HDR still-image path (no open Linux peer, not in any
slice); a Lua config surface (swayimg) - blik keeps TOML config, Lua only ever as scripting.

## Sources (all web items accessed 2026-08-29)
- [W-MM] /usr/share/doc/arch-wiki/html/en/List_of_applications/Multimedia.html (mtime
  2026-07-02, footer "2 July 2026"; re-grepped and recounted 2026-08-29)
- [W-DOC] /usr/share/doc/arch-wiki/html/en/List_of_applications/Documents.html#Comic_book
  (footer "18 June 2026")
- [W-ASCII] /usr/share/doc/arch-wiki/html/en/ASCII_art.html#Software (footer "28 June 2026")
- [W-GPHOTO] /usr/share/doc/arch-wiki/html/en/GPhoto.html#Frontend_applications (footer "17
  November 2025")
- [D5] ~/playground/claude/image_viewer_organizator/DESIGN.md:118-175 (feature
  catalog; tree/nomacs/XnView at :163; S2 73 ms at :361) + blik-truth v0.4.1 table
- [BM]
  ~/playground/claude/image_viewer_organizator/bench/results/2026-08-29-desktop.md
  (+ .csv; harness bench/bench.py at commit 4315d80); BENCHMARKS.md when it lands
- [XN1] https://www.xnview.com/en/xnviewmp/ ; [XN2]
  https://newsgroup.xnview.com/viewtopic.php?t=50905 ; [XN3] search summary of
  https://newsgroup.xnview.com/viewtopic.php?t=37472 , ?t=46000 , ?t=44568 and ?p=214453
  (Qt6 beta) ; [XN4] local /opt/xnviewmp/lib/libQt5Core.so.5.15.19 (package xnviewmp
  1.11.5-1, 2026-08-29)
- [IV1] https://www.irfanview.com/main_what_is_engl.htm ; [IV2]
  https://www.irfanview.com/main_history.htm ; [IV3] https://www.irfanview.com/plugins.htm
- [FS1] https://www.faststone.org/FSViewerDetail.htm ; [FS2]
  https://www.faststone.org/FSIVDownload.htm
- [AC1] https://www.acdsee.com/en/products/photo-studio-ultimate/ ; [HV1]
  https://www.bandisoft.com/honeyview/ ; [BV1] https://www.bandisoft.com/bandiview/
- [IG1] https://imageglass.org/ ; [IG2]
  https://api.github.com/repos/d2phap/ImageGlass/releases/latest ; [IG3]
  https://imageglass.org/news/introducing-imageglass-10-rebuilt-for-speed-and-cross-platform-support-107
  ; [IG4] search summary of https://defkey.com/imageglass-9-4-shortcuts (third party)
- [JV1] https://github.com/sylikc/jpegview ; [JV2]
  https://api.github.com/repos/sylikc/jpegview/releases/latest
- [NM1] https://nomacs.org/ (re-read 2026-08-29) ; [NM2]
  https://api.github.com/repos/nomacs/nomacs/releases?per_page=6
- [PM1] https://home.camerabits.com/tour-photo-mechanic/ ; [PM2]
  https://home.camerabits.com/get-photomechanic/ (re-read 2026-08-29: Plus prices) ; [PM3]
  https://home.camerabits.com/whats-new-in-photo-mechanic/ ; [PM4]
  https://home.camerabits.com/photo-mechanic-now-apple-silicon-native/ ; [PM5]
  https://docs.camerabits.com/support/solutions/articles/48000361354-supported-file-formats-in-photo-mechanic-6
  (fetched directly 2026-08-29) ; [PM6]
  https://docs.camerabits.com/support/solutions/articles/48000340032-viewing-2-up-previews
  and .../48000207552-how-to-zoom-and-check-for-critical-focus
- [FR1] https://www.fastrawviewer.com/ ; [FR2] https://www.fastrawviewer.com/download
  (2.0.11.2088) and https://www.fastrawviewer.com/blog/FastRawViewer-2-0-11-Release ; [FR3]
  https://www.fastrawviewer.com/blog/releases/frv (version history, no dates) ; [FR4]
  https://www.fastrawviewer.com/usermanual17/keyboard-shortcuts
- [NS1] https://narrative.so/select ; [NS2] https://narrative.so/pricing ; [NS3]
  https://help.narrative.so/en/articles/7337370-survey-mode ; [NS4]
  https://help.narrative.so/en/articles/7337406-can-i-use-narrative-offline ; [FP1]
  https://www.filterpixel.com/
- [AS1] search summary of https://aftershoot.com/ and https://aftershoot.com/downloads/
  (direct fetch returned 403, again on 2026-08-29 for five paths) ; [AS2]
  https://support.aftershoot.com/en/articles/10601968-technical-answers-about-aftershoot ;
  [AS3]
  https://support.aftershoot.com/en/articles/9189985-using-grid-loupe-and-survey-mode-views
- [AB1]
  https://community.adobe.com/announcements-556/adobe-bridge-16-0-is-now-available-178340 ;
  [AB2] search summary of https://helpx.adobe.com/bridge/using/whats-new/2025.html (direct
  fetch timed out) ; [AB3]
  https://community.adobe.com/t5/bridge-discussions/bridge-2023-and-review-mode-shortcuts/td-p/13292364
  (user thread) ; [AB4] search summary of
  https://jkost.com/blog/2017/10/20-shortcuts-for-working-with-adobe-bridge.html and
  https://www.damiensymonds.net/bridge-ratings.html ; [AB5]
  https://community.adobe.com/t5/bridge-discussions/is-adobe-bridge-still-free-to-download/td-p/9354916
  (answer by an Adobe employee)
- [OC1] https://github.com/woelper/oculante ; [OC2]
  https://api.github.com/repos/woelper/oculante/releases/latest (re-read 2026-08-29: 0.9.2,
  2025-01-12) ; [OC3] https://raw.githubusercontent.com/woelper/oculante/master/README.md
- [EM1] https://github.com/ArturKovacs/emulsion ; [EM2]
  https://api.github.com/repos/ArturKovacs/emulsion/releases/latest
- [LP1] https://apps.gnome.org/Loupe/ ; [LP2] https://gitlab.gnome.org/GNOME/loupe ; [LP3]
  https://gitlab.gnome.org/GNOME/loupe/-/raw/main/data/org.gnome.Loupe.metainfo.xml.in.in
- [GL1] https://gitlab.gnome.org/GNOME/glycin ; [SW1] https://github.com/ShaqeelAhmad/swiv
- [SR1] https://daniel.lawrence.lu/blog/2025-10-22-sriv-simple-rust-image-viewer/ ; [SR2]
  https://github.com/dllu/sriv ; [SR3] https://api.github.com/repos/dllu/sriv
- [CR1] https://crates.io/api/v1/crates?q=image%20viewer&per_page=40&sort=downloads ; [CR2]
  https://crates.io/api/v1/crates/rimv (404) ; [CR3] https://crates.io/api/v1/crates/picturs
- [GH1]
  https://api.github.com/search/repositories?q=image+viewer+language:Rust&sort=stars&per_page=30
- [VS1] https://github.com/ggand0/viewskater ; [VS2]
  https://api.github.com/repos/ggand0/viewskater/releases/latest
- [LV1] https://github.com/dividebysandwich/LightningView ; [LV2]
  https://api.github.com/repos/dividebysandwich/LightningView/releases/latest
- [RO1] https://github.com/cloudy-org/roseate ; [RO2]
  https://api.github.com/repos/cloudy-org/roseate/releases?per_page=1
- [IR1] https://github.com/weclaw1/image-roll ; [IR2]
  https://api.github.com/repos/weclaw1/image-roll/releases/latest ; [CH1]
  https://github.com/pedrocr/chimper ; [CH2]
  https://api.github.com/repos/pedrocr/chimper/tags
- [RV1] https://github.com/Davejkane/riv (re-read 2026-08-29) ; [RV2]
  https://api.github.com/repos/Davejkane/riv/releases/latest
- [FE1] https://man.finalrewind.org/1/feh/ ; [FE2] https://feh.finalrewind.org/ (re-read
  2026-08-29: 3.12.4, 2026-08-28)
- [NX1] https://codeberg.org/nsxiv/nsxiv
- [IM1] https://github.com/eXeC64/imv (archived mirror of sr.ht; sr.ht returned 502) ; [IM2]
  https://archlinux.org/packages/extra/x86_64/imv/
- [SI1] https://github.com/artemsen/swayimg ; [SI2]
  https://api.github.com/repos/artemsen/swayimg/releases/latest (re-read 2026-08-29: v5.5,
  2026-07-26)
- [PQ1] https://github.com/phillipberndt/pqiv ; [PQ2]
  https://api.github.com/repos/phillipberndt/pqiv/releases/latest
- [QI1] https://github.com/easymodo/qimgv (re-read 2026-08-29) ; [QI2]
  https://api.github.com/repos/easymodo/qimgv/releases/latest
- [VQ1] https://github.com/karlch/vimiv-qt ; [VQ2]
  https://api.github.com/repos/karlch/vimiv-qt/tags?per_page=2
- [GQ1] https://www.geeqie.org/ ; [GQ2] https://github.com/BestImageViewer/geeqie ; [GQ3]
  https://api.github.com/repos/BestImageViewer/geeqie/releases/latest
- [GW1] https://apps.kde.org/gwenview/ ; [GW2] https://userbase.kde.org/Gwenview ; [GW3]
  https://archlinux.org/packages/extra/x86_64/gwenview/
- [DK1] https://www.digikam.org/ ; [DK2] search summary of
  https://www.digikam.org/news/2026-06-07-9.1.0_release_announcement/ ; [DK3]
  https://docs.digikam.org/en/light_table/lighttable_operation.html (fetched directly
  2026-08-29)
- [QV1] https://interversehq.com/qview/ (re-read 2026-08-29) ; [QV2]
  https://api.github.com/repos/jurplel/qView/releases/latest ; [GT1]
  https://gitlab.gnome.org/GNOME/gthumb ; [GT2]
  https://gitlab.gnome.org/GNOME/gthumb/-/raw/master/NEWS
- [PH1] https://github.com/oferkv/phototonic (v2.1 2018-03-11; active fork at
  github.com/luebking/phototonic) ; [PT1] https://github.com/luspi/photoqt (photoqt.org is
  behind an Anubis challenge) ; [PT2]
  https://api.github.com/repos/luspi/photoqt/releases/latest (v5.4, 2026-06-24)
- [G49] https://release.gnome.org/49/ ; [G49X] search summary of
  https://blogs.gnome.org/alatiera/2025/06/08/the-x11-session-removal/ and
  https://www.omgubuntu.co.uk/2025/09/gnome-49-reenables-x11-session-support-in-gdm
- [KP6] https://kde.org/announcements/megarelease/6/ ; [YZ1] https://yazi-rs.github.io/ ;
  [YZ2] https://yazi-rs.github.io/docs/plugins/overview
- [JXL] search summary of
  https://devclass.com/2025/11/24/googles-chromium-team-decides-it-will-add-jpeg-xl-support-reverses-obsolete-declaration/
  and https://hacks.mozilla.org/2026/08/intent-to-ship-jpeg-xl/
- [CF1] https://hpjansson.org/chafa/ ; [CF2]
  https://api.github.com/repos/hpjansson/chafa/releases/latest ; [TG1]
  https://api.github.com/repos/hzeller/timg/releases/latest ; [VU1]
  https://api.github.com/repos/atanunq/viu/releases/latest
