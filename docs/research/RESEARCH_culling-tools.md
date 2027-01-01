# RESEARCH: culling-tools

> D-159 (2026-10-13): blik is GPL-3.0-or-later (D-129), so this file's "behavior + ideas
> only" guard is superseded where the licence named below allows code reuse: MIT, BSD,
> Apache-2.0, MPL-2.0, LGPL and GPL-2.0-or-later / GPL-3.0-or-later code may be copied with
> its notices; GPL-3.0-only code only per case with the owner. T-089 re-reads the code.

Tools: Photo Mechanic, FastRawViewer, Narrative Select, AfterShoot, darktable culling,
digiKam Light Table.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-09-01. Changelog: 2026-11-24 burst grouping flipped to PARTIAL (time-gap
groups, T-328); 2026-11-24 rate flipped to PARTIAL+ (sidecar ratings
read, filtered by threshold and shown on grid cells, T-330; range / invert marks, T-329);
2026-11-11 RAW previews flipped to HAVE (0.6.84, T-053, journal 0294); 2026-09-01 companion files + tree flipped to HAVE (v0.5);
2026-08-29 written; 2026-08-29 unfrozen (rule change); 2026-08-29 verified pass (unverified
claims resolved, blik status refreshed). 2026-09-01 blik memory-budget / decode-to-fit lines
superseded (v0.4.2, journal 0024). Source: vendor docs on the web, ALL accessed 2026-08-29
(no source clones). Citation prefixes: PMD =
https://docs.camerabits.com/support/solutions/articles/ , FRV =
https://www.fastrawviewer.com/ , NAR = https://help.narrative.so/en/articles/ , AS =
https://support.aftershoot.com/en/articles/ , DT =
https://docs.darktable.org/usermanual/5.0/en/ , DK = https://docs.digikam.org/en/ . Anything
else is a full URL. License: Photo Mechanic, FastRawViewer, Narrative, AfterShoot =
Proprietary (Camera Bits / LibRaw LLC / Narrative / Aftershoot Inc.); darktable =
GPL-3.0-or-later [https://en.wikipedia.org/wiki/Darktable]; digiKam = GPL-2.0-or-later
[https://en.wikipedia.org/wiki/DigiKam]. Described behavior only, no code. Lang: the four
commercial vendors state no implementation language on any page read, and the Photo Mechanic
Wikipedia infobox has no language field either
[https://en.wikipedia.org/wiki/Photo_Mechanic, accessed 2026-08-29]; darktable = C + GTK;
digiKam = C++ Qt / KDE Frameworks; Linux = ONLY darktable and digiKam [the two Wikipedia
infoboxes]. Photo Mechanic: macOS 13+ / Windows 10 64-bit+, no Linux mention [PMD
48001080502-system-recommendations-compatibility]; FastRawViewer: macOS 10.13+ / Windows
7-11 64-bit [FRV]; Narrative: macOS 12+ / Windows 11 + 2 GB VRAM DirectX 12 GPU [NAR
7337411-what-are-the-minimum-system-requirements-for-narrative]; AfterShoot: "all Windows
and macOS-operated desktops and laptops" [AS 10601968-technical-answers-about-aftershoot].
Wayland: n/a for the four; GTK/Qt two not checked. Fetch status 2026-08-29: aftershoot.com
returns HTTP 403 on every path tried (/, /pricing/, /blog/..., /culling-faq/, /selects/);
only support.aftershoot.com answers. helpx.adobe.com timed out on every attempt (three
pages, two tries each); Adobe facts below come from Adobe-hosted community threads and are
marked as such.

## 1. What culling IS - the pipeline these docs share
1. INGEST: copy card -> destination (+ secondary), rename by variables, apply an IPTC
   template, incremental (only new frames), unmount the card; "As soon as the Ingest
   operation copies some files to the destination, a Contact Sheet will open" [PMD
   48000207409-ingesting-photos]. Narrative: "Import thousands of RAWs in seconds"
   [http://narrative.so/select]. Only Photo Mechanic and the AI tools have an ingest step;
   FRV/darktable/digiKam open folders or import.
2. FIRST PASS AT SPEED - what is on screen: Photo Mechanic "displays the JPEG that is
   embedded in the RAW, as this allows for the fastest browsing experience" [PMD
   48000361354-supported-file-formats-in-photo-mechanic-6, re-read 2026-08-29]; "Photo
   Mechanic is a RAW previewer"
   [https://camerabits.freshdesk.com/support/solutions/articles/48000361383-rendering-raw-files-on-photo-mechanic-with-adobe-dng-converter].
   Narrative "extracts and displays the high-quality embedded JPEG thumbnails directly from
   your RAW files", full decode "on the fly" = "unavoidable lag"
   [https://narrative.so/blog/narrative-review, vendor blog]. AfterShoot relies on "the
   lower-resolution embedded thumbnails" [AS
   5353908-my-sony-arw-files-are-blurry-in-aftershoot]. FastRawViewer alone renders the RAW
   "as the camera captured it and as RAW converters will 'see' it" because "A JPEG's preview
   and a JPEG histogram can be very deceptive" [FRV features]; claim "6-15 frames per second
   on a modern desktop computer for files from modern digital cameras 16-50 Mpix" [FRV]
   (claim, not measured).
3. REJECT / FLAG / CLASS / STAR: every tool has stars 0-5 + colors + a binary pick
   (PM/Narrative "tag", AfterShoot "flag"/"selected", LR "pick") + a reject (FRV rating -1,
   Narrative X, darktable R, digiKam pick "Rejected", AfterShoot Z) [per-tool cites in sec
   2]. Storage: XMP sidecar beside the RAW is the default (PM [PMD
   48001146198-iptc-xmp-preferences], FRV [FRV usermanual17/xmp-metadata], Narrative [NAR
   7337367-use-ratings-to-select-your-images], AfterShoot [AS 10601968...]); embedded
   IPTC+XMP for JPEG (PM, AfterShoot); a database in darktable [DT
   overview/sidecar-files/sidecar/], digiKam [DK setup_application/metadata_settings.html],
   PM Plus [PMD 48001078324-introduction-to-photo-mechanic-plus-catalogs].
4. BURST GROUPING + COMPARE: grouping is the AI tools' contribution - AfterShoot "group the
   most similar ones together, putting the best one forward" [AS
   5223473-get-started-with-aftershoot-culling], Narrative "Scenes" [NAR
   11069214-narrative-quickstart-tutorial]. Compare = 2-up with a "Lock scrolling toggle
   (keyboard shortcut L) drags both images at the same time" in PM [PMD
   48000207552-how-to-zoom-and-check-for-critical-focus, re-read 2026-08-29], 2- or 4-window
   with a padlock in FRV [FRV blog/FastRawViewer-2-0-Multi-window-Display-Mode], N-up with
   sync "by default" in darktable [DT lighttable/lighttable-modes/culling/, re-read
   2026-08-29], 2 panes + Synchronize in digiKam [DK light_table/lighttable_operation.html,
   re-read 2026-08-29], up to 16 duplicates with synced zoom in AfterShoot Survey [AS
   9189985-using-grid-loupe-and-survey-mode-views], up to 12 images side by side in
   Narrative Survey mode (N) [NAR 7337370-survey-mode]. Focus check = loupe (PM Z, "between
   1/4 (25%) and 8x (800%) magnification") [PMD 48000207552...]; FRV adds focus peaking (P),
   over/under-exposure (O/U), per-raw-channel exposure statistics and a 0.1 EV RAW histogram
   [FRV usermanual17/exposure; usermanual17/focus-peaking-and-overlay-grid].
5. SECOND PASS ON KEEPERS: filter the same view by tag/rating/class (PM View > Tagged /
   Ratings / Color Classes [PMD 48001142232-tagging-photos; 48001143067-star-ratings]),
   darktable navigates "all selected images" in culling [DT ...culling/], digiKam label
   filters OR within a type, AND across types [DK left_sidebar/labels_view.html], AfterShoot
   Quick Filters Selected/Highlights/Maybe [AS 5223473...]. FRV instead re-opens the
   _Rejected subfolder [FRV node/122].
6. OUTPUT: PM Copy/Move Photos (Ctrl-Y / Cmd-Y; a "Move Photos" checkbox plus the preference
   "Always clear 'Move photos' option when showing this dialog"; "Rename Copied Images As"
   with variables; "Open destination as Contact Sheet" = "Creates a new Contact Sheet tab of
   the destination folder") [PMD 48000223598-copy-move-photos-tool, re-read 2026-08-29]; FRV
   M move / C copy with remembered folders on Shift-C etc. [FRV
   usermanual17/single-file-operations]; Narrative "SHIP + EDIT" to the editor [NAR
   11069214...]; AfterShoot export "copy ... or simply move them there" to a folder or a
   program [AS 7048858-exporting-images-from-aftershoot]. AI adds (LOCAL in both, no cloud):
   eyes-closed, focus, blur, duplicates, key faces, scores [AS 5223473...]; focus/eye/scene
   assessments, scenes "ranked by sharpness" [http://narrative.so/select]; "photos never
   touch a cloud server ... processed on your local GPU"
   [https://narrative.so/blog/narrative-review], "works fully offline" [NAR
   7337406-can-i-use-narrative-offline]; "It works locally on your device, occupies minimal
   space, and you decide how much processing power it can use" [AS 10601968..., re-read
   2026-08-29].

## 2. Per tool
### 2.1 Photo Mechanic (Camera Bits)
"front-end photo ingesting, tagging, and browsing tool"
[https://en.wikipedia.org/wiki/Photo_Mechanic, re-read 2026-08-29]; markets itself as the
"world's fastest photo browser", "Flip from one image to the next without any render delay"
[https://home.camerabits.com/tour-photo-mechanic/]. Current build 2026.6 build 9175 (AVIF +
JPEG-XL "Read Only Support in 2026.6 build 9175") [PMD 48000361354..., re-read 2026-08-29].
Price: Photo Mechanic $14.99/mo, $149.00/yr, perpetual $299.00; Photo Mechanic Plus
$24.99/mo, $249.00/yr, perpetual $399.00; perpetual = one year of updates; 30-day trial
[https://home.camerabits.com/get-photomechanic/, accessed 2026-08-29; the pricing article
PMD 48001252734-photo-mechanic-pricing-and-information lists only the non-Plus figures].
Keys (Windows): T toggle tag, +/- tag on/off, Alt-1..5 stars / Alt-0, Ctrl-1..8 color class
/ Ctrl-0, arrows, Space preview, Z zoom, L "Link the Two Previews", Tab switch pane, Ctrl-T
select tagged, Y copy, Delete trash, M/Return rename, Ctrl-Z undo [PMD
48000317772/48000317837-keyboard-shortcuts-windows]; single-key 1-5 / 0-8 "if set in
preferences" [PMD 48001143067...; 48001252564-color-class-ratings]. Eight color classes +
none [PMD 48001252564...]. First pass = embedded JPEG; DNG-Converter RAW rendering exists,
"this option is rarely needed and comes with a performance penalty", for Hasselblad (no
preview), Sony ARW with 1616x1080 previews, CR3 HDR-PQ [PMD 48000361354..., re-read
2026-08-29; freshdesk 48000361383...]. No fps number published - the speed claim is
qualitative. Compare: 2-up H/V ("keyboard shortcuts H and V"), "you can only select one
active photo pane at a time ... The photo on the other pane does not change and serves as a
reference photo", G "to copy a photo from your active pane into your reference pane" [PMD
48000340032-viewing-2-up-previews, re-read 2026-08-29]; L = "Lock scrolling toggle ... drags
both images at the same time" [PMD 48000207552..., re-read 2026-08-29]. CITATION FIX
2026-08-29: the earlier text "L locks scroll AND zoom" is not on either page - 340032 does
not mention L at all, 207552 says scrolling only; whether zoom is linked too is not stated
on the pages read. Output: Copy/Move dialog (above), Ingest (sec 1). Stores: RAW -> XMP
sidecar by default "best option for speed and compatibility"; JPEG/TIFF/PSD embedded
IPTC+XMP [PMD 48001146198...]. Tag/ColorClass live in an XMP "photomechanic" namespace
(Tagged 0/1; ColorClass 0 None .. 8 Trash; a Prefs string "Tagged:0, ColorClass:1, Rating:2,
FrameNum:3") plus an IPTC-format trailer [https://exiftool.org/TagNames/PhotoMechanic.html -
search snippet only, page fetch 404/401]. PM Plus adds a catalog "database ... that can span
multiple drives and folders", "will not physically move your photos" [PMD 48001078324...].
### 2.2 FastRawViewer (LibRaw LLC)
"The only WYSIWYG RAW viewer" [FRV features]; current download = "FastRawViewer-2.0.11.2088"
[FRV download, accessed 2026-08-29]; $23.99 for two computers [FRV]. No release date for
2.0.11 appears on any vendor page (the release post, the download page and the
version-history list carry none) [FRV blog/FastRawViewer-2-0-11-Release; FRV
blog/releases/frv, both accessed 2026-08-29]; a 2.0.12 beta is listed above it [FRV
blog/releases/frv]. Keys: Left/Right/Space/Backspace nav; M move, C copy, later folders on
Shift-C etc.; Ctrl+Shift+Del = "Move to _Rejected subfolder"; "Move to _Selected
subfolder" = "Not assigned"; Alt+1..5 stars, Alt+6..9 red/yellow/green/blue (purple has no
shortcut); G "Toggle view: Image/Grid"; P focus peaking; O/U over/under; Ctrl+1 1:1; Ctrl+0
fit; Ctrl+Z "Undo last file operation"; R run external program 1 [FRV
usermanual17/keyboard-shortcuts, re-read 2026-08-29; usermanual17/single-file-operations].
First pass = REAL RAW decode; "6-15 fps" (home) vs "6-8 fps for 16-36 Mpix" (features
page) - two different claims on the same site, neither measured [FRV; FRV features].
Analysis: focus peaking cycles Off - Edges (green) - Fine details (red) - Both [FRV
usermanual17/focus-peaking-and-overlay-grid]; overexposed = channel clipped, underexposed =
8 EV below saturation by default, statistics = % under/over per raw channel, histogram
"based on the unmodified RAW data" in 0.1 EV steps [FRV usermanual17/exposure]. Compare: 2
or 4 windows, drag from filmstrip, padlock = "zoom and pan are synchronized across the main
window and all of the secondary windows" (same zoom / same width / same size), peaking +
over/under applied to all windows at once [FRV blog/...Multi-window-Display-Mode]. Output:
M/C, _Rejected = its own recycle bin (menu "Move, Move Previous, or Restore File"; Clear
_Rejected is irreversible and has NO hotkey) [FRV node/122; search snippet]; Undo reverses
"in reverse order of their completion": "Setting a rating and/or label", "Copy operation",
"Move operation", "Moving to a _Rejected subfolder", and rotation of groups of marked files
(single-file rotation is not undoable) [FRV usermanual17/undo, re-read 2026-08-29]. Stores:
sidecar XMP (JPEG may embed); label styles Bridge / Lightroom colors / Lightroom review
status / custom; reject = rating -1 behind "Use XMP Reject rating"; Lightroom needs "Read
metadata from files" [FRV usermanual17/xmp-metadata].
### 2.3 Narrative Select
"AI-Assisted Photo Culling", macOS + Windows, "No loading time"
[http://narrative.so/select]. Price: Lite $7 / Standard $14 / Premium $28 / Ultra $42 per
month billed yearly ($15/$29/$59/$79 monthly), free Ultra trial
[https://narrative.so/pricing]. Keys: 1-5 stars, 0 clear; 6-9 and P colors, Ctrl/Cmd-0 clear
color; T tag, X reject, U clear "(Mac only)"; Up/Down next/prev image, Left/Right next/prev
SCENE, Ctrl/Cmd-Up/Down cycle inside a scene; E loupe, G grid, S scenes, N survey, F
fullscreen; Space zoom mode, +/- zoom, / close-ups panel [NAR 11069214..., re-read
2026-08-29]. "Images that have been rejected are not moved or copied from Narrative to a
different location" [NAR 7337367..., re-read 2026-08-29]. First pass = embedded JPEG + local
cache (vendor blog, sec 1). Compare = Survey mode: "hit (N) to open and (esc) to dismiss",
"Select up to 12 images when you're in any view and open Survey mode to see them all at
once", "compare faces from up to 6 images at once"; the article says nothing about linked
zoom [NAR 7337370-survey-mode, accessed 2026-08-29] - so Narrative has an N-up survey, not a
linked 2-up. Output = Ship to editor. Stores: ".XMP sidecar file in the source folder"; only
stars/colors are universal; tag/reject readable by Lightroom Classic/CC since Aug 2024 [NAR
7337367...;
7337393-my-editing-program-can-t-see-the-tags-or-reject-labels-i-apply-in-narrative].
### 2.4 AfterShoot
AI culling + editing; local; "at least 8GB of RAM and 4 CPUs" recommended [AS 10601968...,
re-read 2026-08-29]. Price: not on any fetchable vendor page (aftershoot.com 403s, the
support article carries no prices) - deleted 2026-08-29; only third-party summaries exist
and are not cited here. Keys: 1-5 stars, 0 or = clear; 6-9 colors, - purple; P flag; A
selected; Z "reject all images in a set"; , . prev/next DUPLICATE; S swap; Enter/E loupe, G
grid, N survey [AS 5227867-aftershoot-keyboard-shortcuts]. First pass = embedded thumbnails
(sec 1). Compare: Survey shows "up to 16 duplicates", zoom "synchronized across the group"
[AS 9189985...]; Key Faces panel with scores over faces. AI: duplicates, closed eyes, blur,
key faces, scores; strictness sliders; groups Selected/Highlights/Maybe/Blurred/Closed Eyes
[AS 5223473...]. Speed: the vendor publishes no throughput number on a fetchable page (the
earlier "a few minutes per 1000 images" blog claim could not be re-read - 403 - and is
deleted). Output: copy or move to a folder / program, ratings + labels carried [AS
7048858...]. Stores: XMP sidecar; JPEG gets it embedded [AS 10601968...].
### 2.5 darktable culling mode
RAW developer, GPL-3.0-or-later, 5.6.1 on 2026-08-27
[https://en.wikipedia.org/wiki/Darktable; https://www.darktable.org/about/]. X = culling
fixed (constant count), Ctrl+X = dynamic ("All of the selected images are shown. If no
selection is set (or if only one image is selected) the last value from fixed mode is
used"); Ctrl+wheel zoom to 100%; "By default, zooming and panning are synchronized between
all visible images", Shift = one image only; I = overlay on demand when "no overlays" is set
[DT ...culling/, re-read 2026-08-29]. 0-5 stars, R reject ("removes the currently-applied
star rating", R again undoes), F1-F5 colors [DT
lighttable/digital-asset-management/star-color/]. Stores: library.db first ("database
entries take precedence over the XMP file") + auto-written XMP sidecars with "metadata,
tags, and image processing steps" [DT ...sidecar/].
### 2.6 digiKam Light Table
DAM, GPL-2.0-or-later, 9.1.0 on 2026-06-07, Qt [https://en.wikipedia.org/wiki/DigiKam;
https://www.digikam.org/about/]. Separate window; Ctrl+L place / Ctrl+Shift+L add / Shift+L
open; works with RAW [DK light_table/lighttable_overview.html]. Two panes, each with its own
metadata sidebar; Synchronize = "If the two images have the same aspect ratio ... any zoom
and panning in one window will be synchronously executed in the other pane"; By Pair = "the
two sequential images from the thumbbar will be automatically inserted into the comparison
panes" [DK light_table/lighttable_operation.html, re-read 2026-08-29]; ratings/labels/tags
via the preview context menu [DK ...lighttable_advanced.html]. Pick labels
Rejected/Pending/Accepted; Alt+0..3 pick, Ctrl+0..5 stars, Ctrl+Alt+0..9 colors [DK
left_sidebar/labels_view.html; DK setup_application/shortcuts_settings.html - keys from a
search snippet]. Stores: database by default; optional write to file (pick/color -> XMP),
sidecar-only / item+sidecar / sidecar-for-read-only; "Write metadata to RAW files" off by
default [DK setup_application/metadata_settings.html].
### 2.7 Reference only (out of scope)
Lightroom Classic C = Compare (Select vs Candidate, Down swaps, Up promotes, Shift unlinks
Link Focus), N = Survey, / drops the active image
[https://jkost.com/blog/2024/06/using-compare-and-survey-view-in-lightroom-classic.html -
Adobe evangelist; helpx timed out 3x]. Flags were catalog-only until Lightroom Classic 13.2
(2024-02-21): "When reading metadata from and writing metadata to the files, Lightroom now
includes flags. This is primarily for compatibility with Lightroom Desktop, and is not
supported by other apps like Bridge"
[https://www.lightroomqueen.com/whats-new-in-lightroom-2024-02/, accessed 2026-08-29; helpx
whats-new page timed out]. Bridge: Ctrl/Cmd+B Review Mode, 1-5 / 6-9 ratings and colors
inside it, [ ] rotate; H and L no longer work in Bridge 2023; Bridge 2024 made shortcuts
customizable
[https://community.adobe.com/t5/bridge-discussions/bridge-2023-and-review-mode-shortcuts/td-p/13292364 -
user thread on Adobe's forum, accessed 2026-08-29]; Down drops a frame
[https://helpx.adobe.com/sg/bridge/using/preview-compare-images-bridge.html - search snippet
only].

## 3. blik mapping

blik state = v0.4.1 per blik-truth / DESIGN.md sec 5; slices = the 2026-08-28/29 rulings.

| stage | pro tools | blik today | PROPOSED |
| ingest | card copy + rename + IPTC template + open-while-copying (PM) | blik: MISSING (no ingest in any slice) | REJECT - card copy is udisks/cp/rsync; blik opens the folder (not a DAM) |
| first pass, non-RAW | embedded-JPEG proxy, "no render delay" | blik: HAVE (v0.1 fast path, prefetch radius 3, in-flight handoff; S2 internal stamp 73 ms cold 16 MP, but the external probe on 2026-08-29 says 269 ms warm / 300 ms cold = slowest of 7 viewers, 191 ms of it wgpu/winit window init) | KEEP; the startup + memory debts are v0.8 (scaled decode-to-fit O-8, `[perf] cache_mb`) [2026-09-01 v0.4.2 SUPERSEDES the radius-3 / 512 MiB mechanism: `[perf] cache_mb` (default 256) caps the cache, the radius is derived 1..8 from it and the current entry's size, neighbours are cached at FIT size (fast_image_resize), full-res re-decoded on demand when zoomed past fit; headless --selftest RSS on the 16 MP folder 506 -> 150 MB, windowed numbers pending the next bench - journal 0024] |
| first pass, RAW | embedded JPEG (PM/Narrative/AfterShoot) or full decode 6-15 fps (FRV) | blik: HAVE (0.6.84, T-053, journal 0294: the largest embedded JPEG, turned by the RAW's orientation, D-288) | ADD v0.9 RAW = embedded preview first, gated by spike S7 (crate, preview-size gate, orientation); full decode post-1.0 behind the decoder trait - ruling 2026-08-29, sourced from sec 4 of this file |
| flag / rate / class | stars + colors + pick + reject in XMP sidecar | blik: PARTIAL (v0.2 marks toggle `m` / clear shift+m / count, range alt+shift+m and invert ctrl+shift+m since T-329; XMP sidecar ratings and labels READ: the ctrl+f filter (T-200), its alt+f threshold 1+ .. 5+ and the grid's stars (T-330); no persistence, no rating written, D-256) | POST-1.0 (persistent marks / flags with filter-by-flag, flag-buckets, ratings - ruling 2026-08-29); XMP write-back REJECTED by design |
| burst grouping | AI duplicate sets / scenes | blik: PARTIAL (no ML; time-gap groups in shift+o's time order, ctrl+right / ctrl+left group to group, bars in the grid, `[cull] group_gap_s`, T-328) | REJECT - ML; the time-gap proxy is built (T-328, D-341 R5) |
| compare | 2-up with linked zoom/pan (FRV padlock, darktable default, digiKam Sync; PM links scroll) | blik: MISSING (v0.4.1 has one pane) | ADD v0.9 compare view = 2-up linked zoom/pan, active + reference pane; N<=4 tiles post-1.0 - ruling 2026-08-29, sourced from this file |
| focus check | loupe at cursor 25-800% (PM); peaking (FRV) | blik: PARTIAL (zoom to cursor, `actual` mode, `0` cycles fit/fill/actual/width/height; nearest/linear filter toggle by zoom = v0.8) | ADD "keep zoom level across next/prev" - not in the 2026-08-29 rulings, smallest fit is v0.9 beside compare (DESIGN to place); peaking REJECT (value only on a real RAW pipeline), superseded by D-160 B: blik: PARTIAL since T-092 (shift+f, focus peaking on the decoded frame, journal 0218; no RAW) |
| exposure truth | RAW histogram + over/under + per-channel stats (FRV) | blik: PARTIAL (the `i` histogram, T-090; over / under marks on the decoded frame with shift+f, T-092, journal 0218; no RAW) | REJECT for v1.0 - needs full RAW decode, which is post-1.0 |
| second pass | filter by tag/rating in the same view | blik: PARTIAL (a target folder IS the bin - re-open it; no filter) | POST-1.0 (filter-by-flag + live filter box - ruling 2026-08-29) |
| output | copy/move dialog, rename, sidecar travels, hand-off to editor | blik: HAVE move/copy/trash + undo (v0.2) + companion-file travel (v0.5: .xmp / .txt / RAW+JPEG pair move, copy, trash and undo with the image); MISSING pattern rename, exec hand-off | pattern rename + IPC/hooks (O-3) POST-1.0 |
| undo | FRV undo of rating/copy/move/reject; PM Ctrl-Z | blik: HAVE (v0.2 single-level whole-batch undo `u`, exact positions, refuses to overwrite) | KEEP |
| AI assists | eyes/focus/blur/duplicates, local GPU | blik: MISSING | REJECT - scope + model weights + GPU inference |

## 4. The RAW question
For "embedded preview is enough": three of the four commercial cullers (PM, Narrative,
AfterShoot) ship on it and call full decode a lag [sec 1 cites]; PM has done so for "almost
20 years" (testimonial) [https://home.camerabits.com/tour-photo-mechanic/]. Against: (a) the
preview is camera-processed - "brightness adjusted, white balance and tone curve applied,
shadows plugged, highlights 'recovered'" - so "photographers are throwing away perfectly
good captures while keeping captures that are sub-optimal" [FRV
blog/most-obvious-reasons-to-look-at-RAW]; documented cases: a frame "heavily overexposed"
in its JPEG whose RAW histogram had "nearly no overexposed pixels", and one that "looked
properly exposed based on JPEG" but was "heavily underexposed" in RAW [FRV
culling-raw-vs-jpegs]; (b) previews can be small or absent: Sony ARW 1616x1080, Hasselblad
none, CR3 HDR-PQ non-JPEG [freshdesk 48000361383...], AfterShoot's Sony blur article [AS
5353908...]. (a) is an EXPOSURE argument, (b) is a size gate - neither says
composition/focus culling needs a decode. Implication for blik (engineering note, uncited):
a pure-Rust embedded-preview extractor (IFD walk for NEF/CR2/ARW/DNG; CR3 is ISO-BMFF) + a
preview-size gate with fallback, exactly PM's DNG-Converter pattern, covers the fast path;
full decode (libraw FFI or rawler) only earns its place for FRV-class exposure truth, which
sec 3 rejects for v1.0. Keep the decoder trait pluggable (DESIGN sec 5 RAW row). RULING
(2026-08-29, from this section): v0.9 RAW = EMBEDDED PREVIEW FIRST; spike S7 gates the crate
choice, the preview-size gate and orientation handling; full decode is post-1.0 behind the
decoder trait. blik: MISSING today. PROPOSED: ADD v0.9 (S7 first).

## 5. Persistent flags vs moving files
Everything is flag-first; the only PRIMARY cull key that moves a file is FRV's
Ctrl+Shift+Del -> a _Rejected SUBFOLDER of the current folder (_Selected exists but ships
"Not assigned") [FRV usermanual17/keyboard-shortcuts, re-read 2026-08-29; node/122] - FRV is
blik's model with one fixed target plus undo. PM's tag is a per-file XMP bit; the move comes
later: Select Tagged (Ctrl-T) -> Copy/Move Photos (Ctrl-Y), whose "Move Photos" checkbox the
"Always clear 'Move photos' option" preference re-clears, so the default is COPY [PMD
48000317837...; 48000223598..., re-read 2026-08-29]. Narrative ships copies of "images with
ratings", rejects are never moved [NAR 7337367...]; AfterShoot export asks copy-or-move [AS
7048858...]; darktable/digiKam never move, they filter a database. blik's bare-digit MOVE is
the most aggressive default in the field; FRV refuses ANY hotkey for its irreversible step.
blik: HAVE the FRV shape (v0.2: bare 1-9 move, shift+1-9 copy, Delete = trash,
Shift+Delete = the only non-undoable step, `c` arm-lock with `[cull] arm_on_start` false).
PROPOSED: KEEP; persistent flags stay POST-1.0 (ruling 2026-08-29).

## 6. Top 5 to steal (mechanism, not code)
1. Embedded-preview-first for RAW with a preview-size gate + explicit fallback (PM +
   AfterShoot's Sony case). blik: MISSING. PROPOSED: ADD v0.9 after spike S7 (ruled).
2. Linked 2-up compare: active pane + fixed reference pane, G copies active -> reference, a
   toggle links the panes (PM L = scrolling; FRV padlock and darktable default = zoom AND
   pan). blik: MISSING. PROPOSED: ADD v0.9 (ruled; N<=4 tiles post-1.0).
3. Companion files travel with the image on move/copy/trash: .xmp sidecars, RAW+JPEG pairs,
   PM's "Copy WAV files" - blik's fileops today would orphan them. blik: HAVE (v0.5:
   `fileops::companions` - same-stem .xmp/.txt/RAW + `<name>.xmp` travel on
   move/copy/trash/undo; blik never writes sidecars of its own).
4. FRV's file-op undo stack (rating, copy, move, reject in reverse order) and its rule that
   the irreversible action (Clear _Rejected) has NO hotkey at all. blik: HAVE (single-level
   batch undo; Shift+Delete is the one non-undoable key and IS bound). PROPOSED: KEEP; a
   multi-level stack is not in any slice.
5. PM's "Open destination as Contact Sheet" after a copy/move + View > Tagged/Ratings
   filters = the second pass without leaving the app. blik: PARTIAL (the v0.5 tree panel
   jumps to the target folder - click / Enter loads it; no filters). PROPOSED: POST-1.0 for
   the filters (ruled).
## Reject / overkill for blik
AI assessments (local GPU inference, model weights, faces); catalogs (PM Plus, darktable
library.db, digiKam DB); ingest with IPTC templates and code replacements; RAW histogram /
per-channel exposure statistics / focus peaking (worth it only on a real RAW pipeline, which
is post-1.0); 4-up, 12-up and 16-up survey grids (2-up covers the cull case at v0.9; N<=4
tiles post-1.0); XMP write-back of ratings (REJECTED by design - blik writes no sidecars;
READING xmp:Rating from existing sidecars for display would be cheap but belongs with
post-1.0 ratings).
