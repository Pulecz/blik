# RESEARCH: YACReader

> D-159 (2026-10-13): blik is GPL-3.0-or-later (D-129), so this file's "behavior + ideas
> only" guard is superseded where the licence named below allows code reuse: MIT, BSD,
> Apache-2.0, MPL-2.0, LGPL and GPL-2.0-or-later / GPL-3.0-or-later code may be copied with
> its notices; GPL-3.0-only code only per case with the owner. T-089 re-reads the code.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-11-14 (round 2 section, reference/yacreader 05dfbd0). Changelog: 2026-11-14
round 2 (T-089): archives, the decoders and the first paint read from the clone; 2026-11-07
books in a folder's list, Enter opens, alt+Up back (T-182, journal 0238); 2026-11-06 archive
viewing flipped to PARTIAL (T-086, journal 0237); 2026-11-05 sec 3: the pairing rule re-read
at 552c196 (visited groupings replayed, per-comic manga from the library type and
ComicInfo.xml); 2026-08-29 written; 2026-08-29 unfrozen (rule change); 2026-08-29 verified
pass (unverified claims resolved, blik status refreshed, deepened). 2026-09-01 blik
memory-budget / decode-to-fit lines superseded (v0.4.2, journal 0024). Source:
reference/yacreader/ (behavior + ideas only) - shallow clone (depth 1, no tags) of
github.com/YACReader/yacreader, default branch `develop` at aa3ff2d (2026-08-28); the tree
is 10.3.0 in development [VERSION:1; CHANGELOG.md:5-8]; the last tagged release is 10.2.0
published 2026-08-08 [api.github.com/repos/YACReader/yacreader/releases, accessed
2026-08-29]. License: GPL-3.0-only (COPYING.txt:1-2 is the GPLv3 text; README.md:14-16
"under GPL v3 license"; GitHub spdx GPL-3.0 [api.github.com/repos/YACReader/yacreader,
accessed 2026-08-29]) - described behavior only, no code copied. Bundled third parties:
QtWebApp 1.9.1 LGPL-3, QsLog 2.1 BSD-3, QR-Code-generator 1.8.0 MIT
[third_party/README.md:6-10]; the LANCIR resizer is MIT [image_processing/lancir.h:21-30].
Lang: C++20 / Qt >= 6.9 for the GUI apps (Core5Compat, GuiPrivate, Multimedia, Network,
OpenGLWidgets, Quick, QuickControls2, QuickWidgets, Qml, ShaderTools, Sql, Svg, Test,
TextToSpeech, Widgets) [README.md:58; CMakeLists.txt:129-147]; a server-only build needs Qt
6.4 (Core, Core5Compat, Gui, Network, Sql) [CMakeLists.txt:118-126]; ~68k lines across the
app dirs [wc]. Wayland: VERIFIED it runs as a native Wayland client. The tree has no
wayland/xcb/QT_QPA code (grep 2026-08-29 empty), so Qt's default QPA applies ("wayland" is
the default plugin on Wayland desktops [https://doc.qt.io/qt-6/wayland-and-qt.html, accessed
2026-08-29]); the evidence that it actually does: open issue #527 (2026-03-18) reports
YACReaderLibrary showing the compositor's fallback icon on KDE Plasma because it advertises
the wrong Wayland app_id, and #297 (2022-03-31) reports a transparent fullscreen window
under GNOME Wayland
[https://api.github.com/search/issues?q=repo:YACReader/yacreader+is:issue+is:open+wayland,
accessed 2026-08-29]. Identity: three binaries - YACReader (the reader), YACReaderLibrary
(catalog GUI with an embedded HTTP server), YACReaderLibraryServer (headless server)
[YACReaderLibraryServer/main.cpp:83-89; README.md:9-11]; the point of the project is a comic
library that phones/tablets read from over HTTP (the iOS/Android clients are separate
products, not in this repository). One maintainer, active: pushed 2026-08-29, HEAD
2026-08-28 [GitHub API pushed_at; git log], 10.2.0 2026-08-08 [GitHub API]; AUR yacreader
10.2.0-1 updated 2026-08-14 [aur rpc v5, accessed 2026-08-29], not in the Arch official
repos [pacman -Ss empty]. The README bans AI-generated PRs from non-engineers
[README.md:54-55] while the tree ships AGENTS.md and CLAUDE.md [ls]. Flathub listing exists
[README.md:24]. GitHub: 1359 stars, 118 forks, 147 open issues [api.github.com, accessed
2026-08-29]. Settings live in Qt's AppLocalDataLocation as YACReader.ini /
YACReaderLibrary.ini [common/yacreader_global.cpp:10-13;
shortcuts_management/shortcuts_manager.cpp:97-107].

## 1. Reader - archives and PDF, which libraries
- Decompression backend is a BUILD-time choice (mutually exclusive CMake option
  DECOMPRESSION_BACKEND = unarr | 7zip | libarchive) [CMakeLists.txt:53-81;
  INSTALL.md:43-82].
- `7zip`: the 7-Zip source is fetched by CMake at configure time and loaded at runtime as a
  7z shared library through QLibrary + a COM-style IInArchive interface; default on
  Windows/macOS; "not 100% GPL compatible (unrar license restriction)"
  [compressed_archive/compressed_archive.cpp:12,18-25,68-74,182-189; INSTALL.md:55-65]. The
  container is sniffed by magic bytes (rar, rar5, zip, 7z, tar "ustar", arj) before asking
  7z for a handler [compressed_archive/compressed_archive.cpp:44-49,90-100].
- `libarchive`: default on Linux, "recommended for packaging ... where GPL compatibility is
  required", RAR5 "with some limitations" [INSTALL.md:67-73]. Their own README: stream-only,
  "does not (currently) offer random access ... you can only seek forward and would have to
  re-open an archive to read an entry before the current position"; the implementation
  re-opens and skips headers forward on any backwards seek; "7z decompression is slow (but
  seems to be slightly faster than unarr)" [compressed_archive/libarchive/README.md:17-22;
  compressed_archive/libarchive/compressed_archive.cpp:70-100].
- `unarr`: legacy, no RAR5, "packagers switch to the libarchive backend" [INSTALL.md:75-82].
- PDF backend likewise: poppler (Linux default, poppler-qt6), pdfium (Windows default,
  "about 10x faster on some pdf files ... not ... prepackaged for Linux"), pdfkit (macOS),
  or no_pdf [CMakeLists.txt:54-65,90-104; INSTALL.md:87-105; common/pdf_comic.h:49].
- Page files are picked by EXTENSION: jpg/jpeg/png/gif/tiff/tif/bmp/webp
  [common/comic.cpp:62-69]; the bytes are decoded by QImage::loadFromData, i.e. whatever Qt
  imageformats plugins are installed, plus user-installed plugins from a
  `plugins/imageformats` dir in the settings directory since 10.0.0
  [YACReader/render.cpp:349; CHANGELOG.md:122]. No AVIF/HEIF/JXL/RAW of its own.
- Image-only EPUBs are opened as comics; an EPUB that is a book is refused with "Format not
  supported" [common/comic.cpp:458-464,620-636; common/comic.h:83-84].
- Page order = a natural-sort heuristic over member names ("string based universal number",
  unified in 10.2.0) [common/comic.cpp:636-639; CHANGELOG.md:65]. A comic's identity is SHA1
  of its first 512 KB plus the byte size [YACReaderLibrary/db/data_base_management.cpp:500;
  YACReaderLibrary/library_creator.cpp:397-401].
- blik: PARTIAL (0.6.65, T-086, T-182, DESIGN 26): `blik BOOK.cbz|cbr|cbt|cb7` through the system
  libarchive, one page at a time, view-only; a folder's list shows books by their cover (Enter
  opens, alt+Up back); no library, no reading progress, no PDF.
  Earlier: PROPOSED: POST-1.0 per the ruling, zip/tar first; REJECT the runtime-loaded 7-Zip route
  and any PDF backend; NOTE the libarchive no-random-access trap is documented by them too
  (pqiv had the same) - blik's archive reader must be a random-access zip crate, not
  libarchive.

## 2. Page cache / read-ahead
- Whole archive to RAM: on open every page's COMPRESSED bytes are extracted into a per-page
  byte array (`_pages` QVector<QByteArray> + `_loadedPages`); extraction runs on a worker
  object and emits imageLoaded(page, bytes) one by one [common/comic.h:29-30,102-104;
  common/comic.cpp:649-690].
- Order = "sections" of contiguous archive indexes, starting at the section that holds the
  first (or last-read) page and WRAPPING around to the earlier sections last
  [common/comic.cpp:508-560,668-688]. The first page is the bookmark store's last page
  unless a start page was given [common/comic.cpp:660-666]. The viewer shows a loading
  message until the current page's bytes have arrived [YACReader/viewer.h:100-101].
- Decoded window: a ring of 4 left + current + 4 right QImages (9 slots); each decode is its
  OWN QThread (PageRender) that also applies rotation and brightness/contrast/gamma
  ImageFilters; go-to shifts the ring and frees the far side; only pages whose raw bytes are
  ready are decoded [YACReader/render.cpp:369-374,958-1003,1009-1035;
  YACReader/render.h:22,84-105,208-216].
- Fit: ToWidth / ToHeight / FullRes / FullPage (default FullPage), zoom 10..500 % in steps
  of 10, an "enlarge images" toggle (default on; when off, fit never upscales)
  [YACReader/configuration.h:22-27,75,97; YACReader/viewer.cpp:500-534].
- The page pixmap is CPU-rescaled to physical pixels at the devicePixelRatio, scaling method
  Nearest / Bilinear / Lanczos (LANCIR, the default) [YACReader/configuration.h:134;
  YACReader/viewer.cpp:536-545; image_processing/resize_image.cpp:33-57]. The viewer is a
  QScrollArea over a QLabel - no GPU [YACReader/viewer.h:43].
- blik: HAVE (v0.4.1 prefetch radius 3 + in-flight handoff + 512 MiB byte cap; measured
  2026-08-29 next-image 40 ms warm) / PARTIAL (fit modes yes; blik zooms on a GPU texture,
  not CPU Lanczos). PROPOSED: REJECT whole-archive-to-RAM (a 500 MB cbz means 500 MB
  resident before decode) and thread-per-page decode; POST-1.0 - the wrap-around "sections
  from the cursor" order when archives land (same idea as mcomix's priority queue).
  [2026-09-01 v0.4.2 SUPERSEDES the radius-3 / 512 MiB mechanism: `[perf] cache_mb`
  (default 256) caps the cache, the radius is derived 1..8 from it and the current entry's
  size, neighbours are cached at FIT size (fast_image_resize), full-res re-decoded on demand
  when zoomed past fit; headless --selftest RSS on the 16 MP folder 506 -> 150 MB, windowed
  numbers pending the next bench - journal 0024]

## 3. Reading modes (single / double / manga / continuous)
- Single page is the base. Double page `d` and double manga `j` (right-to-left) are stored
  settings [shortcuts_management/shortcuts_manager.cpp:47-48;
  YACReader/configuration.h:91-94].
- The pair rule is AUTOMATIC: two pages are shown together only when BOTH are portrait
  (height > width, axes swapped at 90/270 rotation); a landscape page in either slot breaks
  the pair and is shown alone [YACReader/render.cpp:577-598].
- The cover stands alone by default: page index 0 (and the "previous pair" ending at
  index 2) is single while the `COVER_IS_SP` setting is true, which it is unless the user
  unticks "cover is single page" in options [YACReader/render.cpp:579,621;
  YACReader/options_dialog.cpp:248,431; common/yacreader_global_gui.h:32].
- A manual one-page offset (Ctrl+Shift+Left/Right) shifts the pairing when the auto rule
  gets it wrong [shortcuts_manager.cpp:75-76; YACReader/viewer.h:117-118]. Open issue #10
  (2018, 13 comments) still asks for "start the pair on the right side" [GitHub search,
  accessed 2026-08-29].
- Continuous vertical scroll (10.0.0) is a separate widget/model pair
  (ContinuousPageWidget + ContinuousPageProvider + ContinuousViewModel), not the QLabel path
  [YACReader/configuration.h:95; YACReader/viewer.h:161-167; CHANGELOG.md:105; ls
  YACReader/continuous_*].
- Space / B = auto-scroll forward / back; arrows scroll; scroll is a QPropertyAnimation pair
  [shortcuts_manager.cpp:69-72; YACReader/viewer.h:139-141].
- Mouse modes: Normal, LeftRightNavigation (click halves flip pages), HotAreas
  [YACReader/configuration.h:29-33]. Pinch and Ctrl+wheel zoom since 10.2.0
  [CHANGELOG.md:35].
- Magnifying glass `z` with `[` `]` size, `*` `_` zoom, `/` reset; circular option + edge
  easing since 10.2.0 [shortcuts_manager.cpp:52,78-82; CHANGELOG.md:29-33]. Go-to-flow cover
  strip `s`; go-to-page dialog `g` [shortcuts_manager.cpp:49,59].
- Rotation `l`/`r` is per session; per-comic bookmarks (Ctrl+M set, `m` list) and last-page
  resume live in the library DB / bookmark store [shortcuts_manager.cpp:45-46,53-54;
  common/comic.h:51,90-94; common/comic.cpp:660-666].
- Re-read 2026-11-05 at 552c196 (2026-11-04; T-087, T-088):
  - The pair rule [YACReader/render.cpp:598-623 `currentPageIsDoublePage`]: page 0 alone while
    `COVER_IS_SP` (default true); a page pairs with the next only when both are portrait
    (both landscape at 90 / 270 rotation); a page not loaded yet never pairs.
  - NEW since aa3ff2d: the groupings already visited are replayed, so going back and forth
    keeps the same pairs [render.cpp:985-1026, `doublePageViewHistory`]; the step forward is
    2 for a pair, 1 for a single page; the manual one-page offset is still
    Ctrl+Shift+Left / Right [shortcuts_manager.cpp:75-76; render.cpp:876].
  - Keys: `d` double page, `j` double manga page [shortcuts_manager.cpp:47-48].
  - Manga per comic: the library's type (Comic, Manga, WesternManga, WebComic, Yonkoma
    [common/yacreader_global.h:83-89]) sets the mode when a comic opens from the library:
    Manga turns right-to-left on, WebComic continuous scroll, the rest leave it off, without
    storing the setting [YACReader/main_window_viewer.cpp:134-157]; a comic opened on its own
    takes the last stored mode [main_window_viewer.cpp:123-131]. The type comes from
    ComicInfo.xml's `Manga` (`Yes` or `YesAndRightToLeft` -> Manga, read so because old files
    meant manga by `Yes`; `No` -> Comic) [YACReaderLibrary/xml_info_parser.cpp:148-158] or is
    set by hand on a comic or a folder [library_window_actions.cpp:149,295].
  - Right-to-left swaps what Left and Right mean (Left = next) and the scroll zigzag; the
    next / previous actions keep their direction [YACReader/viewer.cpp:400-424, 670-700].
- blik: MISSING (the v0.9 compare view is a 2-up of two chosen images with linked zoom/pan,
  active + reference pane - not a page pair; page pairing is POST-1.0 with archives;
  per-image view-state restore is POST-1.0). PROPOSED: POST-1.0 - lift the "both portrait ->
  pair, cover alone by default, manual offset to fix" trio when archives land; REJECT manga
  RTL, continuous scroll, mouse hot areas, magnifier (not ruled, no photo-cull use).

## 4. Keyboard model
- Defaults per named action in one table, user overrides in the INI `[shortcuts]` group of
  YACReader.ini / YACReaderLibrary.ini, a shortcuts editor dialog; resetToDefaults is a TODO
  stub [shortcuts_management/shortcuts_manager.cpp:19-113;
  shortcuts_management/edit_shortcuts_dialog.*].
- Reader: Left/Right page, Ctrl+Left/Right previous/next comic, Space / B auto-scroll,
  Home/End, `g` go-to, `a` cycles fit, `w` full size, +/- zoom, Ctrl+0 reset, `l`/`r`
  rotate, `d`/`j` double / manga, `m` bookmarks, Ctrl+M set bookmark, `i` info, `t`
  dictionary, `f` fullscreen, `h` toolbars, `c` options, `o` open, Ctrl+O open folder,
  Ctrl+R open latest [shortcuts_manager.cpp:38-76].
- Esc closes - or, by a 10.2.0 setting, cancels the topmost mode (glass, dictionary, flow,
  fullscreen) first [shortcuts_manager.cpp:56; YACReader/configuration.h:35-38,131;
  CHANGELOG.md:34].
- Library: `a` create, `o` open, `u` update, `r` rename library, Return open comic, `m`
  show/hide marks, `f` fullscreen, `0` root, +/- expand/collapse tree, `v` toggle comics
  view, Ctrl+F search, Ctrl+Q quit [shortcuts_manager.cpp:19-34]. Open issue #112: the
  arrow-key move actions are not remappable [GitHub search, accessed 2026-08-29].
- blik: HAVE (v0.4.1 TOML `[keys]` rebind everything). PROPOSED: ADD v0.8 (table-stakes
  class, not ruled) - "Escape cancels the topmost mode before quitting" as blik's Esc rule
  once overlays/compare exist; cheap and matches the no-modal ethos.

## 5. Library (YACReaderLibrary)
- Per-library SQLite at <root>/.yacreaderlibrary/library.ydb; covers at
  .yacreaderlibrary/covers/<hash>.jpg; automatic backups under .yacreaderlibrary/backups and
  a recovery dir [common/yacreader_global.h:134-139;
  YACReaderLibrary/library_creator.cpp:182-186,306-323; CHANGELOG.md:38-41]. So the catalog
  lives in a dot-dir NEXT TO the comics.
- Covers are JPEG q75: 640 wide for landscape, 480 wide for portrait, 960 tall when the
  aspect is below 0.5 (webtoons) [common/cover_utils.cpp:6-20]. Import/scan is a QThread
  (LibraryCreator::run) [YACReaderLibrary/library_creator.h:19,45; library_creator.cpp:136].
- Tables: `folder` (finished / completed flags, type comic / manga / manga-LTR / webcomic /
  4koma, numChildren, firstChildHash, customImage, added, updated), `comic` (parentId,
  comicInfoId, fileName, path), `comic_info`, `label` / `comic_label`, `reading_list` /
  `comic_reading_list`, `default_reading_list`, `db_info`
  [YACReaderLibrary/db/data_base_management.cpp:496-545,718-790].
- `comic_info` has 62 columns: title, coverPage, numPages, number, isBis, count, volume,
  storyArc, arcNumber, arcCount, genere, writer, penciller, inker, colorist, letterer,
  coverArtist, date, publisher, format, color, ageRating, synopsis, characters, notes, hash
  UNIQUE, edited, read, hasBeenOpened, rating, currentPage, brightness / contrast / gamma,
  comicVineID, lastTimeOpened, coverSizeRatio, originalCoverSize, manga, added, type,
  editor, imprint, teams, locations, series, alternateSeries, alternateNumber,
  alternateCount, languageISO, seriesGroup, mainCharacterOrTeam, review, tags,
  imageFiltersJson, lastTimeImageFiltersSet, lastTimeCoverSet, usesExternalCover,
  lastTimeMetadataSet [data_base_management.cpp:553-640]; foreign_keys ON, 2 s busy timeout,
  PRAGMA quick_check on open [data_base_management.cpp:54,425,450,460].
- Split of identity: file rows (`comic`) vs content rows (`comic_info` keyed by the 512 KB
  hash) so a moved or renamed file keeps its metadata [data_base_management.cpp:500,529].
- Grid view in QML/Qt Quick, plus a cover-flow view migrated from OpenGL to QRhi in 10.0.0;
  10.3.0 unified folder + comic browsing in the grid with navigation-history state restore;
  folder rename inside the app preserves folder state; drop an image on a folder/comic to
  set its cover [CMakeLists.txt:138-141; YACReaderLibrary/qml/; CHANGELOG.md:8-20,113].
- "Organize files" = rename/move by metadata with a journal, "highly experimental"
  [CHANGELOG.md:17; YACReaderLibrary/organize_files/]. Library repair + corruption detection
  with backup restore (10.2.0) [CHANGELOG.md:38-44].
- Library and reader talk over a QLocalServer named by a GUID so the library can launch the
  reader and receive reading progress [YACReaderLibrary/yacreader_local_server.cpp:19-22;
  YACReader/yacreader_local_client.*]; issue #362 (14 comments) is the "Unable to connect to
  YACReaderLibrary" failure of that socket.
- blik: MISSING and OUT of scope (catalog DAM and blik-written sidecars are REJECTED by
  design). PROPOSED: REJECT the library and the dot-dir; POST-1.0 (ruled: persistent
  marks/flags, flag-buckets, ratings, collections on the opt-in O-5 SQLite in blik's own
  state dir) - the per-folder `finished` / `completed` pair is what a "this cull bin is
  done" flag-bucket would look like; content-hash keying is Top 3 item 2.

## 6. YACReaderLibraryServer + the mobile-client protocol
- Headless Qt console app; commands: start, create-library, update-library, repair-library,
  backup-library, list-backups, restore-library, repair-library-db, add-library,
  remove-library, list-libraries, set-port, rescan-xml-info; options `--port`, `--loglevel`,
  `--system-info`; a systemd unit ships [YACReaderLibraryServer/main.cpp:89-146;
  YACReaderLibraryServer/yacreaderlibraryserver.service].
- Settings in the same INI as the GUI (`[libraryConfig]`: import ComicInfo.xml, update at
  startup / periodically with a 30 min..daily interval / at a fixed time); the WebUI edits
  them too [YACReaderLibraryServer/SETTINGS_README.md:1-40]. Default port 8080, falls back
  to an ephemeral port if taken [YACReaderLibrary/server/yacreader_http_server.cpp:82,105].
- HTTP via the bundled QtWebApp [third_party/README.md:8;
  YACReaderLibrary/server/yacreader_http_server.cpp:10]. Routing: `/v2/...` -> the v2
  controllers, `/` and `/webui` -> the web UI (a "very basic web reader" since 10.2.0,
  per-library search + continue-reading in 10.3.0), anything else -> static files
  [YACReaderLibrary/server/requestmapper.cpp:65-80; CHANGELOG.md:22-26,59].
- REST v2 (regex-matched): /v2/version; /v2/library/<id>/folder/N/{info,content,metadata},
  comic/N/{,info,fullinfo,update,close,remote}, comic/N/page/P[/remote],
  reading_list/N/comic/N/remote, cover/<hash>, favs, reading, tags, tag/N/{content,info},
  reading_lists, reading_list/N/{content,info}, search; /v2/sync;
  /v2/libraries/update[/status|/cancel], /v2/library/N/update, /v2/library/N/rescan-xml
  [YACReaderLibrary/server/requestmapper.cpp:88-119]. Folder content is JSON
  [server/controllers/v2/foldercontentcontroller_v2.cpp:23,51-69]; the version endpoint
  returns a bare string [server/controllers/versioncontroller.cpp:12].
- Client protocol at a high level: the phone/tablet app sends an `x-request-id` header; the
  server keeps one YACReaderHttpSession per token (device type, display type, the set of
  comics already on the device, the currently open comic for download and the one for remote
  reading) [requestmapper.cpp:45-62; server/yacreader_http_session.h:20-40].
- Discovery: the library's server dialog renders a QR code from the chosen interface
  address + port for the phone to scan (that is what the bundled QR-Code-generator is for)
  [YACReaderLibrary/server_config_dialog.cpp:4,131,155-190].
- Reading = open comic N (the `/remote` variants keep the server-side extraction alive for
  streaming), then fetch pages one by one. Sync = POST to /v2/sync with one tab-separated
  line per comic: Android lines start with "u" and carry library UUID, comic id, hash,
  currentPage, rating, lastTimeOpened, hasBeenOpened, read, optional image filters; iOS
  lines start with the library id; the server writes them back into comic_info
  [server/controllers/v2/synccontroller_v2.cpp:31-125].
- Page serving: ONE open comic per HTTP session; a page request returns the stored member
  bytes as image/jpeg (whatever the archive held - no transcoding) or 412 "opening file" /
  412 "loading page" while the background extraction has not reached it yet; a request for a
  different comic id dismisses the open one
  [server/controllers/v2/pagecontroller_v2.cpp:30-100;
  server/yacreader_http_session.h:26-34]. The server reuses the desktop reader's Comic
  classes to do it [pagecontroller_v2.cpp:36-45; common/comic.h:23]. Open issue #478: broken
  behind an nginx reverse proxy ("invalid chunked response") [GitHub search, accessed
  2026-08-29].
- blik: MISSING. PROPOSED: REJECT (no server in blik). The one transferable piece - a
  decoder Source that speaks HTTP with headers - is already DESIGN sec 4 (L90) and not this
  server's shape.

## 7. ComicInfo metadata
- ComicInfo.xml (ComicRack / ComicTagger convention) is read from inside the archive at
  import when IMPORT_COMIC_INFO_XML_METADATA is on (default false on the server) and on
  demand via rescan-xml-info [YACReaderLibrary/initial_comic_info_extractor.cpp:99-110;
  SETTINGS_README.md:14-15].
- Parsed elements: Number, Title, Volume, StoryArc, Genre, Publisher, Format, AgeRating,
  Summary, Notes, Editor, Imprint, Series, AlternateSeries, AlternateNumber, LanguageISO,
  SeriesGroup, MainCharacterOrTeam, Review, Count, AlternateCount, Day, Month, Year, Writer,
  Penciller, Inker, Colorist, Letterer, CoverArtist, Characters, Teams, Locations, plus
  BlackAndWhite (Yes/No), Manga (Yes / YesAndRightToLeft / No - with a code comment that
  ComicInfo 2.0 changed the meaning of Yes) and Web
  [YACReaderLibrary/xml_info_parser.cpp:70-108,129-156].
- A Comic Vine scraper fills the same columns [YACReaderLibrary/comic_vine/]. The cover is
  the coverPage-th member extracted at import, or a user-dropped image (10.3.0)
  [initial_comic_info_extractor.cpp:138-175; CHANGELOG.md:21]. Open issue #96 asks for other
  XML metadata formats [GitHub search, accessed 2026-08-29].
- blik: MISSING and out of scope (XMP write-back and catalog DAM are REJECTED by design;
  blik reads EXIF orientation only). PROPOSED: REJECT; nothing to lift.

## 8. Formats / color / idle
- Formats = Qt plugins over an 8-extension list; no HEIF / AVIF / JXL / RAW
  [common/comic.cpp:62-69].
- Color management: VERIFIED absent - grep for lcms / QColorSpace / icc over YACReader,
  common, image_processing, YACReaderLibrary is empty (2026-08-29); embedded ICC is ignored.
- Idle CPU: not measured (not installed here; the agent does not install AUR packages).
  Code-level there is no periodic tick in the reader - QTimers exist only for cursor hide,
  zoom-HUD hide and zoom-preview finish [YACReader/viewer.h:154,213-214], and the flow strip
  / scroll use QPropertyAnimation [YACReader/viewer.h:139-144], which only ticks while
  animating.
- blik: HAVE (v0.4.1 AVIF/HEIF/SVG; reactive repaint measured 0% idle 2026-08-29; ICC ->
  sRGB via moxcms ruled v0.9). Nothing to add.

## 9. Release cadence + open issues that matter
- Releases (GitHub, accessed 2026-08-29): 10.2.0 2026-08-08, 10.1.0 2026-07-03, 10.0.0
  2026-05-01, 9.16.3 2026-01-03, 9.16.2 2025-12-16, 9.16.1 2025-12-08, 9.16.0 2025-12-07
  [api.github.com/repos/YACReader/yacreader/releases]. Cadence in 2026 = a feature release
  every 5-8 weeks; 10.x is the Qt 6.9 / QRhi / continuous-scroll line, 10.3.0 (in tree) is
  the unified library grid [CHANGELOG.md:5-70].
- 147 open issues [api.github.com search is:issue is:open, accessed 2026-08-29]. The ones
  relevant to blik's decisions: #588 (2026-08-16) segfault opening any cbz/cbr with a
  Qt6DBus/Qt6Core backtrace on Linux - the Qt-module-count risk made concrete; #527 wrong
  Wayland app_id (KDE) and #297 transparent fullscreen (GNOME Wayland) - Qt-on-Wayland
  integration debts; #124 (16 comments, 2020) library and reader windows want one window
  class; #362 (14 comments) local-socket connect failures between library and reader; #478
  reverse-proxy chunked responses; #10 (13 comments) right-side pair start; #112 arrow keys
  not remappable; #179 no compile-time switch for the GitHub version check [api.github.com
  search, accessed 2026-08-29].
- blik: not applicable. PROPOSED: KEEP - the #588 / #527 / #297 cluster is the argument for
  blik's own single-binary, single-app_id, native-Wayland stance (app_id `blik`, HAVE
  v0.4.1).

## Architecture notes (mechanism only)
- Reader pipeline: FactoryComic -> FileComic / FolderComic / PDFComic (a QObject moved to a
  worker thread; emits imageLoaded(index, bytes)) -> Render (9-slot ring + one PageRender
  thread per decode) -> Viewer (QScrollArea + QLabel pixmap) or ContinuousPageWidget
  [common/comic.h:117-200; YACReader/render.h:84-105,131-216;
  YACReader/viewer.h:43,161-167].
- Library and reader talk over a local socket so the library can launch the reader and
  receive reading progress [YACReader/yacreader_local_client.*;
  YACReaderLibrary/yacreader_local_server.cpp:19-22].
- Split of "identity": file rows (comic) vs content rows (comic_info keyed by the 512 KB
  hash) so a moved or renamed file keeps its metadata [data_base_management.cpp:500,529].
- The server is the desktop reader's Comic class behind QtWebApp with a per-device session;
  no separate page pipeline, no transcoding, so a client on a slow link gets the raw member
  bytes.
- Every decompression backend hides behind one CompressedArchive class with getFileNames /
  getRawDataAtIndex / getAllData(indexes, delegate); the libarchive variant emulates random
  access by re-opening [compressed_archive/libarchive/compressed_archive.cpp:70-110].

## Top 3 to steal (mechanism, not code)
1. Extract from the cursor outward in contiguous sections, wrap around to the start last
   [common/comic.cpp:508-560,672-688] - order archive I/O by viewing order (POST-1.0 archive
   slice).
2. Content identity = SHA1(first 512 KB) + size [data_base_management.cpp:500;
   library_creator.cpp:397-401] - a cheap stable key for blik's opt-in DB (DESIGN O-5, L100,
   already says "realpath + optional content-hash"; prefix hashing is the pragmatic form) -
   POST-1.0 persistent marks/flags/ratings.
3. Portrait-pair / landscape-alone auto double page with cover-alone default and a manual
   offset [YACReader/render.cpp:577-598,621; viewer.h:117-118] - mcomix converged on the
   same rule independently (POST-1.0 archive slice).

## Reject / overkill for blik
- Whole-archive-in-RAM; thread-per-page decode; the 62-column comic_info schema; a catalog
  dot-dir beside the files; HTTP server + sync + WebUI + QR discovery; Comic Vine scraping;
  ComicInfo.xml; QML grid + QRhi cover flow; Qt 6.9 with fifteen modules for a viewer (see
  issue #588); runtime-loaded 7-Zip; libarchive as an archive reader (no random access);
  continuous scroll; magnifier; manga RTL.

## Round 2 (2026-11-14, T-089): archives first, then the decoders and the first paint
Source: reference/yacreader/ (HEAD 05dfbd0, 2026-11-13). Licence GPL-3.0-only: README.md:14-16
"under GPL v3 license", COPYING.txt the GPL-3.0 text, no "or later" in the project's own files
(2026-11-14). Under D-159 its code is copied only per case with the owner; behaviour may be used.
- **libarchive on Linux** [CMakeLists.txt:54-66: the backends unarr, 7zip and libarchive; Linux
  defaults to libarchive, macOS and Windows to 7zip].
- **One reader per book, read forward, reopened on a jump back**
  [compressed_archive/libarchive/compressed_archive.cpp:70-104 `archive_seek`: an index before the
  current one closes and reopens the archive, then skips headers forward with
  `archive_read_data_skip`]. This is the reader D-236 did not take (it serializes the workers).
- **The whole book read into memory at open** [common/comic.cpp:676-694: the archive indexes cut
  into ascending runs (`getSections`, :521), the run holding the first page read first, then the
  rest; :483-490 `fileExtracted` keeps every page's bytes in `_pages`]. A solid book is decoded
  once, but every page's file stays in RAM for the book's life. blik keeps only the pages around
  the shown one (its read-ahead).
- **Pages decode at full size** [YACReader/render.cpp:378 `QImage::loadFromData`], with Qt's
  allocation limit off [YACReader/main.cpp:97 `setAllocationLimit(0)`]; only the flow view's
  covers decode scaled [YACReader/goto_flow_widget.cpp:463-467 `setScaledSize`]. Formats: jpg,
  png, gif, tiff, bmp, webp [common/comic.cpp:53-69], through Qt's plugins; no JPEG XL in the
  list.
- **Four pages buffered each side** [YACReader/render.cpp:398 `numLeftPages(4)`,
  `numRightPages(4)`].
- **Tiles:** none.
- Findings for blik: none new; D-236 stands (its cost note is the one solid LZMA1 case).
