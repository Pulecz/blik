# RESEARCH: XnViewMP

> D-159 (2026-10-13): proprietary, so this file stays behaviour only; no code may be
> copied. T-089 re-checks the behaviour.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-11-14 (round 2 section, the change log to 1.12.3). Changelog: 2026-11-14
round 2 (T-089): the five techniques from the change log (behaviour only); 2026-11-11 RAW
previews flipped to HAVE (0.6.84, T-053, journal 0294); 2026-11-10 colour management flipped
to HAVE (0.6.84, T-052, journal 0292); 2026-09-01 tree flipped to HAVE (v0.5 built);
2026-09-01 natural sort flipped to HAVE (v0.5 default); 2026-09-01 blik RSS/map line updated
to the twelve-viewer round; 2026-08-29 written; 2026-08-29 unfrozen (rule change);
2026-09-01 live checks (tree lazy + compare model verified); 2026-08-29 verified pass (6 of
8 open labels resolved from files + forum without launching; two items - lazy tree
expansion, sec 1, and the 1.11.5 compare model, sec 4 - left for the driving session;
blik/PROPOSED lines re-based on the 2026-08-29 rulings; measured section added). 2026-09-01
blik memory-budget / decode-to-fit lines superseded (v0.4.2, journal 0024). Source: no
source code exists. Vendor pages https://www.xnview.com/en/xnviewmp/ ,
https://www.xnview.com/en/faq/ , https://www.xnview.com/mantisbt/changelog_page.php ,
http://www.xnview.com/xnviewmp_update.txt , forum threads on https://newsgroup.xnview.com/
(the "wiki" URL 301-redirects there), all accessed 2026-08-29; plus READ-ONLY inspection of
the local install /opt/xnviewmp (1.11.5: license.txt, WhatsNew.txt, lib/, Plugins/, AddOn/,
UI/, xnview.sh, `strings -n 6 /opt/xnviewmp/XnView` - quoted strings below are cited as
"strings: <text>") and the owner's
~/.config/xnviewmp/{default.keys,xnview.ini,bookmark.ini,*.db headers} (a git repo; `git
diff HEAD` was read, nothing written). The app was never launched by the research session;
the "Measured" section is the benchmark harness's run. License: Proprietary (XnSoft) -
"SOFTWARE is provided as freeware for private (non commercial), or educational use,
including non-profit organization. Company must purchase licenses"
[/opt/xnviewmp/license.txt:15-16]; "FREEWARE (NO Adware, NO Spyware) for private or
educational use" [https://www.xnview.com/en/xnviewmp/#license, accessed 2026-08-29].
Described behavior only, no code (none available). Lang: C++ on a BUNDLED Qt 5.15.19
(lib/libQt5Core.so.5.15.19) [/opt/xnviewmp/lib]; ships both xcb and wayland platform plugins
(libqxcb.so, libqwayland-egl.so, libqwayland-generic.so) [/opt/xnviewmp/lib/plugins] but the
binary still links libQt5X11Extras + libX11 [strings]; Wayland-native only when
QT_QPA_PLATFORM selects it (sec 7). 19.9 MB binary + ~100 bundled .so [ls /opt/xnviewmp].
Identity: closed-source browser + viewer + light editor + SQLite catalog (a DAM-lite) by
Pierre-e Gougelet / XnSoft, first changelog 0.1 dated 2008-10-17
[/opt/xnviewmp/WhatsNew.txt:4000]; latest 1.11.5 dated 2026-06-29
[/opt/xnviewmp/WhatsNew.txt:1; http://www.xnview.com/xnviewmp_update.txt, accessed
2026-08-29] (mantis says "Released 2026-06-26" [changelog_page.php, accessed 2026-08-29] -
3-day discrepancy), 1.11.6 "Not Yet Released" [same]. Active: ten releases
2026-01-12..2026-06-29 [/opt/xnviewmp/WhatsNew.txt:1-224]. Owner's stated tree + cull
reference (memory).

## 1. Browser: folder tree + thumbnails + preview + catalog
Three-pane browser: folder tree (cmd_treeShow, cmd_treeVTabs), thumbnail list with seven
view modes (cmd_viewAs1..7), a dockable preview that can also open "as tab"
(cmd_previewAsTab; [Preview] prevDocked=true, tabs=true), Categories panel (F9 =
cmd_catFocus), Favorites panel (FavoritesView / onAddToFavorites symbols), Info panel driven
by a bundled exiftool ([Preview] infoHeaderFlags=exiftool; AddOn/exiftool)
[~/.config/xnviewmp/default.keys:7,104,158-159,170-176;
~/.config/xnviewmp/xnview.ini:624-629; strings; ls /opt/xnviewmp/AddOn]. Lazy expansion
VERIFIED LIVE 2026-08-29 (private HOME, strace -e getdents64): opening the browser on a
27,930-directory tree (30x30x30, empty) made 262 getdents64 calls in the first 4 s and
showed the 30 top-level folders only - the tree does NOT walk children ahead of expansion.
The keyboard-expand step was not reached (focus was on the thumbnail pane), so per-node
expand cost is unmeasured. Thumbnail cache = Thumb.db, an SQLite 3 file (header "SQLite
format 3") in ~/.config/xnviewmp (59 MB here); catalog = XnView.db, also SQLite 3 (133 MB
here) with dated rotating copies XnView-<timestamp>.db [od -c ~/.config/xnviewmp/Thumb.db;
ls ~/.config/xnviewmp]. Thumbnails stored IN the DB at up to 705x545 with a byte cap ([DB]
thumbInDB=true thumbWidth=705 thumbHeight=545 maxCache=100 useMaxCache=true cacheComp=1)
[~/.config/xnviewmp/xnview.ini:261-276]. FAQ: "built-in SQLite-based catalog that indexes
folders you choose, storing thumbnails, EXIF/IPTC/XMP metadata, ratings and labels"
[https://www.xnview.com/en/faq/#catalog, accessed 2026-08-29]. Thumb.db grows past 2 GB,
"not aware of an automatic size regulation", manual Optimize only
[https://newsgroup.xnview.com/viewtopic.php?t=44671, accessed 2026-08-29]; lives in
~/.config not $XDG_CACHE_HOME, relocatable only via Settings > Integration > Paths,
unresolved 2024-08 [https://newsgroup.xnview.com/viewtopic.php?t=44776, accessed
2026-08-29]. Filters: quick filter Ctrl+Y, cmd_filterAll
[~/.config/xnviewmp/default.keys:38,106]; a thumbnail file-type bitmask
[~/.config/xnviewmp/xnview.ini:147]; catalog filter by rating/label/aspect ratio/orientation
with counters [/opt/xnviewmp/WhatsNew.txt:8,3995-3996; strings: ModelRatingFilter]. Details
view offers ~50 sortable columns incl. EXIF/IPTC fields, Rating, Color label, Categories
[~/.config/xnviewmp/xnview.ini:80]. Sorting: two name modes - "Name" (numeric: 1,2,3,10,11)
and "Name (not numeric)" (ASCII: 1,10,11,2,3); numeric mode splits on the LAST digit run and
sorts the prefix as text [https://newsgroup.xnview.com/viewtopic.php?t=41217, accessed
2026-08-29]; [Browser] sortNameMethod/sortID/sortOrder keys
[~/.config/xnviewmp/xnview.ini:135-139]. `.XnViewSort` RESOLVED: it is the per-folder store
of the "Custom" sort - drag-and-drop reordering of thumbnails in the browser switches the
sort to Custom and XnView keeps the order "by placing a small hidden text file (.XnViewSort)
into folders with manually rearranged images"
[https://newsgroup.xnview.com/viewtopic.php?t=43304 (XnTriq, forum librarian, 2022-05-02),
accessed 2026-08-29]; described the same way in 2009 ("MP saves the positions of the thumbs
to a hidden file stored in the image folder called '.XnViewSort'")
[https://newsgroup.xnview.com/viewtopic.php?t=18908, accessed 2026-08-29]; the changelog
carries its bug trail - 0.82 #780 "Custom sort", 0.84 #1005 "Slow start & .XnViewSort"
and #1046 "UTF8 in .XnViewSort", 0.85 #1106 ".XnViewSort never shown", 0.98.0 #1870 "Custom
sort" (one drag re-sorted the whole list by type; author fixed), 1.9.4 #3750 "Custom sorting
not used in View mode" [/opt/xnviewmp/WhatsNew.txt:3312,3246,3220,3185,2367,334;
https://newsgroup.xnview.com/viewtopic.php?t=41084, accessed 2026-08-29]; the filename is in
the binary next to "/folder.jpg" [strings: .XnViewSort]. So: a per-folder sidecar written
into the user's image folders, with a decade of "slow start" and "not shown" bugs. blik:
HAVE tree (v0.5, 2026-09-01: lazy whole-filesystem tree revealed to the opened folder,
`[keys.tree]`, set target N from the tree with a targets.toml state file, new folder, drag
images onto folders with spring-load, per-folder counts); HAVE grid (v0.3 virtualized,
worker-pool thumbnailer, 256 MiB in-memory); MISSING on-disk thumb cache (O-4 v0.8,
freedesktop PNG files - NOT an unbounded SQLite blob store: the 2 GB Thumb.db with no
auto-limit is the warning); HAVE natural sort (v0.5 default `[view] sort = "natural"`;
"name" keeps plain byte order); catalog DB REJECTED by design (DAM). PROPOSED: ADD v0.8
natural sort as ruled (XnView's LAST-digit-run rule is the one to beat: sort every digit run
numerically); REJECT per-folder order files (.XnViewSort is a sidecar written by the app -
rejected by design); KEEP live filter box + filter-by-flag POST-1.0.

## 2. Viewer: fit modes, zoom, fullscreen, overlay, navigation, read-ahead
Fit commands: fitAll `/`, fitLarge, fitSmall, fitWidth, fitHeight, fitWH, fitNone,
fitWindow, fitDesktopLarge, zoom100 `*`, realSize `Ctrl+/`, zoomIn `+`, zoomOut `-`,
lockZoom (unbound) [~/.config/xnviewmp/default.keys:226-234,270,312,367-369]. Zoom step =
sqrt(2) (zoomRelative=1.41421356), separate resample filters above and below 100%
(inZoomFilter/outZoomFilter), zoom-to-DPI option
[~/.config/xnviewmp/xnview.ini:841,875,900,957-959]. Alt+wheel zoom fixed 1.11.4
[/opt/xnviewmp/WhatsNew.txt:41]. Fullscreen F11, with its own default fit (fullscreenFit),
hide scrollbar/toolbar/mouse, optional second monitor (full2Monitor), start-in-fullscreen
[~/.config/xnviewmp/default.keys:47,239; ~/.config/xnviewmp/xnview.ini:827,860-866]. Overlay
`I`: a {token} template - {File Index} {Filename} {Format} {Size KB} {Width}x{Height}
{EXIF:Date Taken} {EXIF:Make} {Zoom}% {Tag status} {Rating} {Color label} - with opacity,
position, fullscreen-only flag [~/.config/xnviewmp/xnview.ini:881-885,927]; window title is
a template too (titleTemplate) [~/.config/xnviewmp/xnview.ini:937]. Navigation: PgDown/PgUp
next/prev, Home/End first/last, cmd_fileRandom (unbound), Shift+PgUp/PgDn/Home/End for pages
of multipage files [~/.config/xnviewmp/default.keys:219-223,288-291]; every mouse button x
modifier is a configurable action, Space key action configurable
[~/.config/xnviewmp/xnview.ini:886-909,932]; separate mouse actions for prev/next added
1.11.4 [/opt/xnviewmp/WhatsNew.txt:19]. Open-to-pixels: read one image ahead + keep the
previous ([Viewer] readAhead=true, cacheBehind=true)
[~/.config/xnviewmp/xnview.ini:849,911], author names them "Settings > View > Misc > Cache:
Read one image ahead / Keep current image"
[https://newsgroup.xnview.com/viewtopic.php?t=31164, accessed 2026-08-29]. No
progressive/scaled display found: the only "progressive" strings are JPEG encoder options
[strings]. `useEmbeddedThumb` scope RESOLVED: it is a BROWSER-THUMBNAIL option - the
settings page that carries it reads "Use embedded thumbnail" next to "Create from original
image if embedded thumbnail is smaller than thumbnail size", "Create thumbnails for whole
folder", "Go to Thumbnail DB related settings >>" under "Browser > Thumbnails + Labels"
[strings: Use embedded thumbnail; Create from original image if embedded thumbnail is
smaller than thumbnail size; DlgSettingsViewClass], and the loader logs it as
"loadParams->UseEmbeddedThumbnail: %d" [strings]; the ini key sits in [Load] with the other
decode flags [~/.config/xnviewmp/xnview.ini:566]. The VIEWER's RAW size choice is a
different control: the RAW read dialog offers "Embedded preview", "Half size", "Full size"
[strings: DlgReadCRaw; Embedded preview; Half size; Full size]; for RAW that single "Camera
RAW: Full size | Embedded preview" setting drives BOTH the browser preview and the viewer,
author: "Currently there is no way to use 'embedded preview' in preview and 'full size' in
image view" (2023-03-29) [https://newsgroup.xnview.com/viewtopic.php?t=45024, accessed
2026-08-29]. So JPEG embedded thumbs feed the grid only; RAW embedded previews feed
everything or nothing. blik: HAVE fit/fill/actual/width/height (`0` / shift+0), zoom to
cursor, info overlay `i` with `[info] fields`
(name/index/path/dims/format/size/mtime/zoom/rotation/frame), prefetch window radius 3 +
in-flight handoff; MISSING fullscreen (v0.8, own default fit), nearest/linear filter toggle
by zoom (v0.8), RAW embedded preview (v0.9, S7 spike). PROPOSED: ADD v0.8 fullscreen with
its own default fit as ruled; ADD v0.8 the two-filter rule (nearest above 100%, linear
below) as ruled; ADD v0.9 RAW embedded-preview-first with SEPARATE knobs for grid thumbnails
and the viewer (XnView's one-knob-for-both RAW setting is the trap, its JPEG grid-only knob
is the right shape); KEEP the title-bar template idea for `[info] fields` as a cheap
follow-on (no slice). [2026-09-01 v0.4.2 SUPERSEDES the radius-3 / 512 MiB mechanism:
`[perf] cache_mb` (default 256) caps the cache, the radius is derived 1..8 from it and the
current entry's size, neighbours are cached at FIT size (fast_image_resize), full-res
re-decoded on demand when zoomed past fit; headless --selftest RSS on the 16 MP folder 506
-> 150 MB, windowed numbers pending the next bench - journal 0024]

## 3. Cull loop: rating, labels, tags, Copy to / Move to, undo
Rating Ctrl+0..Ctrl+5 and color label Ctrl+Shift+0..9, bound identically in [Browser] and
[View] [~/.config/xnviewmp/default.keys:59-78,107-118,247-266,300-311]; the "...m" twins
RESOLVED: cmd_ratingNm / cmd_labelNm are "rate/label AND GO TO NEXT IMAGE" - the binary
pairs "##rating##" with slot onRating(int) and "##rating## (go to next image)" with slot
onRatingAndMove(int), with icon sets rating0..5.png and rating0m..5m.png
[strings: ##rating## (go to next image); 1onRatingAndMove(int); rating1m.png]; they ship
unbound in both contexts (default.keys:60-78,108-118,248-266,301-311). The ten label names
are user-editable ([ColorLabel] label_1=Important ...)
[~/.config/xnviewmp/xnview.ini:171-181]; rating shown in the viewer (showRating=true)
[~/.config/xnviewmp/xnview.ini:928]. Storage: author (xnview, 2025-04-18): "the rating is
saved in catalog"; catalog = xnview.db next to the ini; OPTIONALLY also written into the
file's XMP or an .xmp sidecar via Settings > General > File Operations / Metadata /
Metadata > Sidecar; sidecars recommended for RAW
[https://newsgroup.xnview.com/viewtopic.php?t=48938, accessed 2026-08-29]. Keys: [XMP]
xmpRating=false xmpLabel=false (write off) but xmpRatingImport=true xmpLabelImport=true
(read on); [Keywords] sidecarJPEG/PNG/Other/RAW=true
[~/.config/xnviewmp/xnview.ini:495-499,970-973]. Binary option text: "Write to embedded
metadata (JPEG/TIFF/PNG) and create XMP sidecar (others)", "Create XMP sidecar for all
files" [strings]. Years of sidecar/rating bugs in the changelog: "Rating on RAW files
doesn't create sidecar", "Rating overwrites categories in .xmp companion file", "Saving
rating label into sidecar and main file" [/opt/xnviewmp/WhatsNew.txt:452,2034,2295]. FAQ:
sidecars exchange ratings, labels, keywords with Lightroom/Bridge both ways
[https://www.xnview.com/en/faq/#lightroom, accessed 2026-08-29]. XMP is Adobe's
XMPCore/XMPFiles [strings: libXMPCore.so]. Tag = a transient per-file check: Ctrl+T toggle,
Shift+T show tagged files, select tagged / invert / untag all
[~/.config/xnviewmp/default.keys:133,149-160]; {Tag status} is an overlay token
[~/.config/xnviewmp/xnview.ini:885]. Then act on the selection with Copy to `Alt+C` / Move
to `Alt+M` (cmd_copyFileTo / cmd_moveFileTo, both contexts)
[~/.config/xnviewmp/default.keys:17,88,201,278] - a DIALOG listing "last used folders";
keyboard use = Alt+M, cursor up/down in the recent list, Enter (community answer,
2021-03-20, no author post) [https://newsgroup.xnview.com/viewtopic.php?t=41716, accessed
2026-08-29]; the dialog has a "New folder" button and moves companion files ([Companion]
section, showCompanionFiles=true) [/opt/xnviewmp/WhatsNew.txt:1336,2619;
~/.config/xnviewmp/xnview.ini:128,201]. THE ANSWER to the "1-9 targets" question: there is
NO key-to-folder cull. A user asked MP for "the Default Copy To/Move To option without
confirmation window from XnView Classic" and "one key shortcut (F8) for CopyTo"; the author
answered only "which confirmation?" and nothing shipped (2021-07..09)
[https://newsgroup.xnview.com/viewtopic.php?t=42167, accessed 2026-08-29]. Alternatives are
drag-and-drop onto the tree (sec 1) or the Favorites panel (bookmarks, not targets). Delete
RESOLVED: cmd_deleteFile is unbound in both contexts of the keys file
[~/.config/xnviewmp/default.keys:24,209] and yet the native Del key deletes - "By default,
deleting in view mode doesn't have any key set, but it uses Del, and it works. What doesn't
work is if you go to key shortcuts and assign Del to delete in view mode" (0.80, 2016-06-23;
the assign-Del bug fixed in 0.83 beta 1, author's interim advice "rename your default.keys")
[https://newsgroup.xnview.com/viewtopic.php?f=62&t=33324, accessed 2026-08-29]; ini:
useRecycleBin=true, confirmDel=true [~/.config/xnviewmp/xnview.ini:406,448]; Linux trash
support 0.60 / fixed 0.93.1 [/opt/xnviewmp/WhatsNew.txt:3893,2706]. File-operation undo
absence RESOLVED: Ctrl+Z/Ctrl+Y are image-edit undo/redo in [View] only
[~/.config/xnviewmp/default.keys:314,355]; every "undo" changelog line is paint/edit (e.g.
1.7.0 #3141 "Max undo steps setting") [/opt/xnviewmp/WhatsNew.txt:934,1389,2139]; the forum
has asked for a file-op undo since 2018 and the author never answered - "Do we have a move
undo?" (2018-09..2025-06, drag-and-drop moves lost 812 GB of project data for one user,
requests for undo or a confirmation dialog, no developer reply)
[https://newsgroup.xnview.com/viewtopic.php?t=37903, accessed 2026-08-29]; "No Undo
function" (2021-01, folder deleted by accident, recovered from the Windows Recycle Bin, "I
think there should be an 'undo' button in XNView", no developer reply)
[https://newsgroup.xnview.com/viewtopic.php?t=41464, accessed 2026-08-29]. blik: HAVE (v0.2:
bare 1-9 MOVE current-or-marked to slot N + advance, shift+1-9 COPY, Delete = XDG trash,
Shift+Delete permanent, `u` single-level undo of the whole batch with exact positions, cull
ARM-LOCK `c`; marks `m` / shift+m) - XnView cannot do any of this, and its rate-and-advance
twin commands are the closest it comes to blik's "act and advance"; MISSING runtime
targets + recent target list (v0.5, $XDG_STATE_HOME/blik/targets.toml), persistent flags /
ratings / labels (POST-1.0). PROPOSED: ADD v0.5 recent-target list as the set-target picker
as ruled (the Alt+M "last used folders" list is what XnView users actually navigate with);
REJECT XMP/sidecar write-back (rejected by design + the changelog's sidecar bug trail);
REJECT the ten-name label table (marks stay a bitmask); KEEP `u` undo as the
differentiator - seven years of unanswered undo requests is the evidence.

## 4. Compare view
Compare model VERIFIED LIVE 2026-09-01 (1.11.5, private HOME, two images, uinput;
screenshots in the session scratchpad): Ctrl+A in the thumbnail list + Shift+C opens a
"Compare 1-2" TAB beside the Browser tab (same window, not a new toplevel); two tiles side
by side, the ACTIVE tile carries a blue border; KP `+` zoomed BOTH tiles together (shared
transform confirmed); a bottom bar offers tile count radios 1/2/3/4, modes Normal / Tabs /
A/B, toggles Auto fit / Grid / Info / CRC / Histogram / Navigator / Clipping, a Thumbnails
strip (position selectable) and per-tile toolbars (zoom, fit, open, delete, rating). The
first attempt failed only because F6 had moved focus off the list - the binding itself
works. blik: MISSING (v0.9: compare view, 2-up linked zoom/pan, active + reference pane;
N<=4 tiles post-1.0). PROPOSED: ADD v0.9 as ruled; the live check fills in the details the
spec needs (per-tile offset gesture, center-keeping on re-layout, cull keys inside compare).

## 5. Batch convert / rename
Batch convert Ctrl+U opens a dialog whose state is an XML "XnView_script" with per-format
encoder options (JPEG, JPEGLI, WEBP, AVIF, JPEGXL, HEIC quality/effort,
keepEXIF/ICC/IPTC/XMP) [~/.config/xnviewmp/default.keys:15;
~/.config/xnviewmp/xnview.ini:248]; batch rename (cmd_batchRename) got a UI rework in 1.11.4
and a browser-sort-order fix in 1.11.5 [/opt/xnviewmp/WhatsNew.txt:5,8]; also contact sheet,
capture, wallpaper, FTP, email, web upload, join/split, create multi-page
[~/.config/xnviewmp/default.keys]. The owner's 5.4 MB batch_convert_log.txt shows real use
[ls ~/.config/xnviewmp]. blik: MISSING (v0.6 structural edit incl. single convert; v0.7 CLI
batch convert/resize/compress; pattern rename POST-1.0). PROPOSED: ADD as ruled, CLI verbs
only; REJECT the scripted-dialog model (XnConvert is the separate tool for that).

## 6. Formats + color management
"reads more than 500 image formats and can write to about 70"
[https://www.xnview.com/en/faq/#formats, accessed 2026-08-29]. Bundled decoders on Linux:
libjxl 0.11.2 (JXL animation 1.11.5), libheif 1.23.0 + libde265 + libx265 (HEIC encode),
libavif + libaom 3.13.1 + libdav1d 7, LibRaw 0.22.1 (liblibraw.so), OpenEXR 3.4, libwebp,
openjp2, libarchive 3.8.7, libmdk (video), exiftool [ls /opt/xnviewmp/Plugins; ls
/opt/xnviewmp/lib; /opt/xnviewmp/WhatsNew.txt:5,56-59]; About box credits libJPEG-turbo,
libPNG, Little CMS, jxrlib, LibRaw "based on dcraw", zimg, mdk-sdk, ExifTool [strings]. RAW:
[Load] RAWUseLibRaw=true, preview 256x256 [~/.config/xnviewmp/xnview.ini:544-549]. Color:
lcms2 2.19.1 compiled in (build-path strings) [strings]; [Load] useICCProfile=false (OFF in
this install), ICCIntent=1, ICCBPC=false, ICCProfile= (empty), useSystemICC=false, default
RGB/CMYK profiles [~/.config/xnviewmp/xnview.ini:520-526,569,572]; FAQ: reads embedded ICC
in JPEG/PNG/TIFF/PSD/JXL/most RAW, working space under Tools > Options > View > Color
management [https://www.xnview.com/en/faq/#icc, accessed 2026-08-29];
black-point-compensation added in 1.4.1 after a Photoshop mismatch (Windows/macOS thread)
[https://newsgroup.xnview.com/viewtopic.php?f=82&t=44568, accessed 2026-08-29]. Linux
monitor-profile source RESOLVED: the settings page offers a "System profile" checkbox (ini
useSystemICC) beside "Rendering intent:" and "Black Point Compensation" [strings: System
profile; useSystemICC], or a hand-picked profile file (ini ICCProfile=); the author
confirmed the system option reads the OS-configured monitor profile (2023-08/09 thread,
Windows) [https://newsgroup.xnview.com/viewtopic.php?t=45975, accessed 2026-08-29]; for
Linux the 2009-2012 request to auto-detect the monitor profile ended with "In Linux there
isn't a standard way of defining a global monitor profile" and the author's word that
profiles must be "set in option of XnView" by hand
[https://newsgroup.xnview.com/viewtopic.php?t=19161, accessed 2026-08-29]; the binary
carries no colord, no _ICC_PROFILE atom and no wp_color_management strings [strings grep,
2026-08-29], so on Linux the display profile is a manually chosen .icc path or nothing.
Warning from 0.90 on Ubuntu 18.04: with the display profile enabled the display transform
was baked into SAVED pixels, degrading on every save/load cycle; author: "yes, 'save' use
the image (with icc applied)" (2018-08-05)
[https://newsgroup.xnview.com/viewtopic.php?t=37720, accessed 2026-08-29]. Ships
AdobeRGB1998.icc + USWebCoatedSWOP.icc [ls /opt/xnviewmp/AddOn/ICCProfiles]. blik: HAVE
AVIF/HEIF (libheif feature), SVG, GIF, WebP; MISSING JXL (v0.9, jxl-oxide), RAW [blik: HAVE
(0.6.84, T-053, journal 0294, the embedded preview)], color management [blik: HAVE (0.6.84,
T-052, journal
0292: a profile that is not sRGB, ICC or a HEIF / AVIF colour tag, is converted to sRGB at
decode through moxcms in the viewer and the grid; `[view] colour_management`)]. PROPOSED:
ADD v0.9 JXL as ruled (XnView bundles libjxl 0.11); ADD v0.9 color management as ruled and
keep the display transform OUT of the pixel pipeline (the 0.90 save-with-display-profile bug
is the exact failure mode); monitor/display-profile stage is not in the v0.9 ruling -
PROPOSED POST-1.0, and on Linux/Wayland the only honest sources are a config path or the
wp_color_management protocol; ADD v0.9 RAW as ruled (LibRaw + embedded preview is the
standard recipe).

## 7. Linux specifics
Tarball = binary + bundled Qt 5.15.19 + ~100 .so; xnview.sh only sets LD_LIBRARY_PATH and
QT_PLUGIN_PATH, never QT_QPA_PLATFORM [/opt/xnviewmp/xnview.sh; /opt/xnviewmp/qt.conf].
Wayland: builds before 1.5.2 shipped no wayland Qt plugin ("Failed to load client buffer
integration: 'wayland-egl'", "No shell integration named 'xdg-shell'"), author "it will be
fixed in next release" 2023-06-21, workaround QT_QPA_PLATFORM="wayland;xcb",
Flatpak/AppImage/tar work, .deb had dependency trouble
[https://newsgroup.xnview.com/viewtopic.php?t=45432, accessed 2026-08-29]; author
2024-07-12: "XnView MP supports already Wayland", but 4K/fractional-scaling reports (fonts
too small, blurry, X11 indicator) 2024-10 and 2025-05 unanswered
[https://newsgroup.xnview.com/viewtopic.php?t=47475, accessed 2026-08-29]; Wayland app-icon
fix [/opt/xnviewmp/WhatsNew.txt:697]. A Qt6 beta build exists
[https://newsgroup.xnview.com/viewtopic.php?p=215287, accessed 2026-08-29]. Config + caches
in ~/.config/xnviewmp [https://www.xnview.com/en/faq/#settings, accessed 2026-08-29];
defaults are "'burnt' into the program code", deleting xnview.ini / default.bar /
default.keys regenerates them [https://newsgroup.xnview.com/viewtopic.php?t=35085 (moderator
helmut, 2017-03-10), accessed 2026-08-29]. Observed on this rig (sway 1.12, 2026-08-29,
benchmark run, not a doc claim): 1.11.5 comes up as a native Wayland client (app_id
`XnView`, xdg_shell) with the session's QT_QPA_PLATFORM; launched with a file argument while
the owner's ini had startBrowser=true it opened the BROWSER on that folder, not the viewer;
it does not honor XDG_CONFIG_HOME (nothing was written under a redirected one) and reads
$HOME/.config/xnviewmp directly - see "Measured" below. blik: HAVE native Wayland on
egui/wgpu, 0% idle, TOML config at $XDG_CONFIG_HOME/blik/config.toml. PROPOSED: REJECT the
model (bundled toolkit, X11 fallback, no XDG cache dir); KEEP.

## 8. Known weaknesses

ALL anecdotal forum reports, unmeasured - see "Measured" for this rig's numbers.

"takes forever for XnView to start up or load a photo" (1.4.3, ZorinOS) - vanished after an
OS reinstall, no numbers [https://newsgroup.xnview.com/viewtopic.php?f=82&t=44914, accessed
2026-08-29]; MP loads images "noticeably slower" than Classic even on SSD, community blames
Qt, unresolved (2021-02) [https://newsgroup.xnview.com/viewtopic.php?p=168163, accessed
2026-08-29]; 1.5 GB RSS browsing 300 x 1 MB JPEGs, author points at the read-ahead /
keep-current-image cache and in-memory thumbnails (2015)
[https://newsgroup.xnview.com/viewtopic.php?t=31164, accessed 2026-08-29]; "Freeze at
startup or when changing folder" fixed 1.10.5 [/opt/xnviewmp/WhatsNew.txt:148];
navigating/panning "much slower and laggier on Wayland than X11" in fullscreen at 100-125%
scaling on 1.11.5 + Qt6 beta, Plasma 6.6.5, Nvidia and Intel; author cannot reproduce on
clean Manjaro 26 (2026-07..08) [https://newsgroup.xnview.com/viewtopic.php?p=215287,
accessed 2026-08-29]; NAS tree 30 s [sec 1]; Thumb.db > 2 GB [sec 1]; .XnViewSort "slow
start" bug [sec 1]; file moves with no undo [sec 3]. blik: HAVE the counter-design (reactive
0% idle, byte-budgeted caches, readdir-only scan) - but on this rig blik's own RSS (498 MB
on 2026-08-29, 469 on 2026-09-01) is the highest of the seven and then of the twelve, and
its window map (191 -> 161 ms) is 10th of twelve (XnViewMP itself maps at 164 and shows
pixels at 207 vs blik's 241); both are v0.8 PERF DEBTS (`[perf] cache_mb` 256 with derived
prefetch radius; startup cost; O-8 scaled decode-to-fit). PROPOSED: KEEP, with the v0.8
debts as ruled. [2026-09-01 v0.4.2 SUPERSEDES the radius-3 / 512 MiB mechanism: `[perf]
cache_mb` (default 256) caps the cache, the radius is derived 1..8 from it and the current
entry's size, neighbours are cached at FIT size (fast_image_resize), full-res re-decoded on
demand when zoomed past fit; headless --selftest RSS on the 16 MP folder 506 -> 150 MB,
windowed numbers pending the next bench - journal 0024]

## 9. Keyboard shortcuts summary (owner's default.keys = factory bindings)
Factory status RESOLVED: XnView MP regenerates default.keys from built-in defaults when it
is missing ("All default settings are 'burnt' into the program code of XnView MP"
[https://newsgroup.xnview.com/viewtopic.php?t=35085, accessed 2026-08-29]; "when you delete
it, it returns to the defaults" and a fresh default.keys appears on restart
[https://newsgroup.xnview.com/viewtopic.php?t=42363 (2021-09), accessed 2026-08-29]), and a
custom file is only loaded through Settings > Shortcuts > Load or by renaming it to
default.keys [https://newsgroup.xnview.com/viewtopic.php?t=47513, accessed 2026-08-29]. The
owner's file vs its committed copy (`git diff HEAD -- default.keys` in ~/.config/xnviewmp:
47 insertions, 9 deletions) changes only commands, never a user choice: new commands arrive
with their factory keys (cmd_label6..9 Ctrl+Shift+6..9, cmd_pathFocus Ctrl+L,
cmd_switchPanel F6, cmd_savecopy Ctrl+Alt+Shift+S) and renamed ones move (cmd_properties
Alt+Enter dropped from [Browser], kept as Alt+Return in [View]); the changelog even patches
this file's defaults ("default.keys - Home/End/PgUp/PgDown shortcut in browser", 1.9.2)
[/opt/xnviewmp/WhatsNew.txt:418]. No template ships in /opt/xnviewmp (only UI/toolbar.ini
and the style sheets) [ls /opt/xnviewmp/UI]. Treat the bindings below as factory. Two
contexts, [Browser] and [View], each a flat `cmd_name Shortcut` list (369 lines; blank =
command exists, unbound) [~/.config/xnviewmp/default.keys:1,183]. Viewer: PgUp/PgDn
prev/next, Home/End, F11 fullscreen, `/` fit, `*` 100%, `Ctrl+/` real size, `+`/`-` zoom, I
info, H histogram, M alpha, Ctrl+R reload, Alt+Return properties, Pause quick slideshow,
Shift+R/L view rotate, Ctrl+Shift+R/L lossless rotate, Shift+E enhance, Shift+S resize,
Shift+X crop, Shift+H/V flip, L levels, Ctrl+Z/Y edit undo/redo, Ctrl+S save, Ctrl+P print,
native Del delete (unbound but active, sec 3). Browser: Ctrl+O open, Backspace up, Ctrl+L
path, Ctrl+Y quick filter, Ctrl+F search, F2 rename, F5 refresh thumbs, F6 switch panel, F7
new folder, F9 categories, Shift+C compare, Shift+L listing, Ctrl+U batch convert, Ctrl+I
IPTC, Ctrl+D comment, Ctrl+B banner. Both: Ctrl+0-5 rating, Ctrl+Shift+0-9 label (each with
an unbound rate-and-advance twin, sec 3), Ctrl+T tag, Shift+T show tagged, Alt+C/Alt+M
copy/move to, Ctrl+C/X/V file clipboard, Ctrl+Shift+C copy image, Ctrl+Alt+S export
[~/.config/xnviewmp/default.keys:4-181,184-369]. Binary keeps Ctrl+Left/Right, Ctrl+Z/Y,
Alt+F1..F11, Shift+F1..F11 and the compare-view rating/label keys as hard-coded strings
[strings]. blik: HAVE TOML `[keys]` tables that rebind everything (typos warned, file order
applied); `[keys.tree]` since v0.5. PROPOSED: KEEP the per-context split (viewer / grid /
tree tables); ADD nothing else.

## Measured on this rig (2026-08-29)
From bench/results/2026-08-29-desktop.md (harness bench/bench.py, commit 4315d80; full method
in BENCHMARKS.md, being written). Rig: AMD Ryzen 9 9950X3D, DP-1 3440x1440@175Hz, sway 1.12,
mesa 26.2.1, kernel 7.1.11, governor powersave. Image: one 16 MP JPEG (4592x3448, 8.6 MiB) +
its name-order neighbour; external screen probe (grim 96x96 region every ~14 ms, +24 ms
median probe overhead, same for every viewer); warm N=20, cold N=10, idle/RSS N=3; run 0
excluded.
| viewer | version | mapped warm | open warm | open cold | next warm | idle CPU | RSS MB |
|---|---|---|---|---|---|---|---|
| XnViewMP | 1.11.5 | 152 ms | 200 ms | 202 ms | 99 ms | 0% | 404 |
Sorted by open warm it is 5th of 7 (feh 118, swayimg 139, oculante 153, nomacs 195, XnViewMP
200, Loupe 248, blik 269); next-image 99 ms is the second slowest (blik/nomacs/swayimg/Loupe
37-40, oculante 87, feh 128). Fairness facts: it runs as a native Wayland client (app_id
XnView, bundled Qt 5.15); it IGNORES XDG_CONFIG_HOME, so the harness gave it a PRIVATE HOME
with a seeded xnview.ini (startBrowser=false, oneInstance=false, updater=0, survey=0, fit=1)
to skip the browser, the update check and the survey; its splash screen is inside the
open-to-pixels number; overlays off where a flag exists, window tiled to 3440x1416,
round-robin with the other viewers. blik's row for contrast: mapped 191, open 269 warm / 300
cold, next 40, idle 0%, RSS 498 (7 x 63 MB full-res prefetch frames) - the v0.8 PERF DEBTS
in blik-truth come from this table.

## Top 5 to steal (mechanism, not code)
1. Recent-target list in the move/copy path: Alt+M -> last-used folders, arrow, Enter
   (sec 3) -> blik's v0.5 "set target N" picker defaults to recent targets, as ruled.
2. Two sort-by-name modes with natural-number ordering as an explicit, named mode (sec 1) ->
   `[view] sort = "natural"` in v0.8, as ruled - and beat the LAST-digit-run rule.
3. Overlay AND title as {token} templates sharing one vocabulary incl. {Tag status}/{Rating}
   (sec 2) -> extend `[info] fields` to the title bar (no slice yet).
4. Compare = one shared transform over <=4 tiles, modifier-drag for per-tile offset, cull
   keys live inside (sec 4) -> the v0.9 2-up spec; details after the live check.
5. Separate resample filter above vs below 100% and a fullscreen-specific default fit
   (sec 2) -> both v0.8, as ruled; plus the rate-and-advance twin commands (sec 3) as
   confirmation that "act, then advance" is the cull primitive.

## Reject / overkill for blik
Catalog + categories SQLite DAM, Thumb.db blob store without limits, per-folder .XnViewSort
order files, XMP/sidecar write-back with its ten-year bug trail, ten named color labels,
raster edit stack (levels/curves/paint/watermark), batch-convert XML scripting,
FTP/email/web upload/Google Earth, video via mdk, bundled Qt5 + X11 fallback, one RAW knob
for both browser and viewer, display profile baked into saved pixels, dialog-only move/copy
with no undo (the exact gap blik's 1-9 slots + `u` fill).

## Round 2 (2026-11-14, T-089): the five techniques as the change log describes them
Behaviour only (D-159: proprietary, XnSoft; no code to read). Source: the change log
https://www.xnview.com/mantisbt/changelog_page.php (accessed 2026-11-14; newest release 1.12.3,
2026-10-13; read to the 1.9.0 section). Issue numbers below are its rows.
- **Big JPEG:** no row on a scaled or progressive JPEG display (section 2 found none in the binary
  either); the library rows are "LibJpeg 3.1.3" (0003907), "3.1.4.1" (0003988), "3.2.0" (0004089),
  which version numbers fit libjpeg-turbo's (UNVERIFIED which library). 1.12.4's open rows are
  big-picture costs: "Zoom&Pan: slow return to the original zoom on large images" (0004172).
- **JPEG XL and WebP:** "LibJPEGXL 0.11.2" (0003913) then "1.12.0" (0004069), "LibWebP 1.6.0"
  (0003908); JPEG XL fixes for animation speed (0004086), 48-bit (0004081) and RGB / RGBA
  (0003959); "Slow AVIF decoding" (0003690).
- **Tall pictures and tiles:** no row.
- **Archives through libarchive:** "LibArchive 3.8.6" .. "3.8.10" (0003915, 0003986, 0004088,
  0004138); archive rows: "Thumbnails not showing in uncompressed zip files" (0003757), "Folder
  thumbnail for zip" (0004082), "Fullscreen from archive item - no preview - blank" (0003707).
  How a page is read (in memory or to disk) is not in the log.
- **The first paint:** the embedded thumbnail feeds the browser only (section 2); no row on a
  read-ahead among those read.
- Findings for blik: none new (blik has the libraries' work and the read-ahead; no mechanism here
  to compare).
