# RESEARCH: culling-tools (Photo Mechanic, FastRawViewer, Narrative Select, AfterShoot, darktable culling, digiKam Light Table)

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last verified: 2026-08-29. Changelog: 2026-08-29 written; 2026-08-29 unfrozen (rule change).
Source: vendor docs on the web, ALL accessed 2026-08-29 (no source clones). Citation prefixes: PMD = https://docs.camerabits.com/support/solutions/articles/ ,
FRV = https://www.fastrawviewer.com/ , NAR = https://help.narrative.so/en/articles/ , AS = https://support.aftershoot.com/en/articles/ ,
DT = https://docs.darktable.org/usermanual/5.0/en/ , DK = https://docs.digikam.org/en/ . Anything else is a full URL.
License: Photo Mechanic, FastRawViewer, Narrative, AfterShoot = Proprietary (Camera Bits / LibRaw LLC / Narrative / Aftershoot Inc.); darktable = GPL-3.0-or-later
[https://en.wikipedia.org/wiki/Darktable]; digiKam = GPL-2.0-or-later [https://en.wikipedia.org/wiki/DigiKam]. Described behavior only, no code.
Lang: commercial four = not stated (UNVERIFIED); darktable = C + GTK; digiKam = C++ Qt / KDE Frameworks; Linux = ONLY darktable and digiKam [the two Wikipedia
infoboxes]. Photo Mechanic: macOS 13+ / Windows 10 64-bit+, no Linux mention [PMD 48001080502-system-recommendations-compatibility]; FastRawViewer: macOS 10.13+ /
Windows 7-11 64-bit [FRV]; Narrative: macOS 12+ / Windows 11 + 2 GB VRAM DirectX 12 GPU [NAR 7337411-what-are-the-minimum-system-requirements-for-narrative];
AfterShoot: "all Windows and macOS-operated desktops and laptops" [AS 10601968-technical-answers-about-aftershoot]. Wayland: n/a for the four; GTK/Qt two not checked.

## 1. What culling IS - the pipeline these docs share
1. INGEST: copy card -> destination (+ secondary), rename by variables, apply an IPTC template, incremental (only new frames), unmount the card; "As soon as the
   Ingest operation copies some files to the destination, a Contact Sheet will open" [PMD 48000207409-ingesting-photos]. Narrative: "Import thousands of RAWs in seconds"
   [http://narrative.so/select]. Only Photo Mechanic and the AI tools have an ingest step; FRV/darktable/digiKam open folders or import.
2. FIRST PASS AT SPEED - what is on screen: Photo Mechanic "displays the JPEG that is embedded in the RAW, as this allows for the fastest browsing experience"
   [PMD 48000361354-supported-file-formats-in-photo-mechanic-6]; "Photo Mechanic is a RAW previewer" [https://camerabits.freshdesk.com/support/solutions/articles/48000361383-rendering-raw-files-on-photo-mechanic-with-adobe-dng-converter].
   Narrative "extracts and displays the high-quality embedded JPEG thumbnails directly from your RAW files", full decode "on the fly" = "unavoidable lag"
   [https://narrative.so/blog/narrative-review, vendor blog]. AfterShoot relies on "the lower-resolution embedded thumbnails" [AS 5353908-my-sony-arw-files-are-blurry-in-aftershoot].
   FastRawViewer alone renders the RAW "as the camera captured it and as RAW converters will 'see' it" because "A JPEG's preview and a JPEG histogram can be very
   deceptive" [FRV features]; claim "6-15 frames per second on a modern desktop computer for files from modern digital cameras 16-50 Mpix" [FRV] (claim, not measured).
3. REJECT / FLAG / CLASS / STAR: every tool has stars 0-5 + colors + a binary pick (PM/Narrative "tag", AfterShoot "flag"/"selected", LR "pick") + a reject (FRV
   rating -1, Narrative X, darktable R, digiKam pick "Rejected", AfterShoot Z) [per-tool cites in sec 2]. Storage: XMP sidecar beside the RAW is the default (PM
   [PMD 48001146198-iptc-xmp-preferences], FRV [FRV usermanual17/xmp-metadata], Narrative [NAR 7337367-use-ratings-to-select-your-images], AfterShoot [AS 10601968...]);
   embedded IPTC+XMP for JPEG (PM, AfterShoot); a database in darktable [DT overview/sidecar-files/sidecar/], digiKam [DK setup_application/metadata_settings.html], PM Plus [PMD 48001078324-introduction-to-photo-mechanic-plus-catalogs].
4. BURST GROUPING + COMPARE: grouping is the AI tools' contribution - AfterShoot "group the most similar ones together, putting the best one forward"
   [AS 5223473-get-started-with-aftershoot-culling], Narrative "Scenes" [NAR 11069214-narrative-quickstart-tutorial]. Compare = 2-up with LINKED zoom/pan in PM
   (L) [PMD 48000207552-how-to-zoom-and-check-for-critical-focus], 2- or 4-window with a padlock in FRV [FRV blog/FastRawViewer-2-0-Multi-window-Display-Mode],
   N-up with sync "by default" in darktable [DT lighttable/lighttable-modes/culling/], 2 panes + Synchronize in digiKam [DK light_table/lighttable_operation.html],
   up to 16 duplicates with synced zoom in AfterShoot Survey [AS 9189985-using-grid-loupe-and-survey-mode-views]. Focus check = 100% loupe (PM Z, 25%-800%)
   [PMD 48000207552...]; FRV adds focus peaking (P), over/under-exposure (O/U), per-raw-channel exposure statistics and a 0.1 EV RAW histogram
   [FRV usermanual17/exposure; usermanual17/focus-peaking-and-overlay-grid].
5. SECOND PASS ON KEEPERS: filter the same view by tag/rating/class (PM View > Tagged / Ratings / Color Classes [PMD 48001142232-tagging-photos; 48001143067-star-ratings]),
   darktable navigates "all selected images" in culling [DT ...culling/], digiKam label filters OR within a type, AND across types [DK left_sidebar/labels_view.html],
   AfterShoot Quick Filters Selected/Highlights/Maybe [AS 5223473...]. FRV instead re-opens the _Rejected subfolder [FRV node/122].
6. OUTPUT: PM Copy/Move Photos (Ctrl-Y; a "Move Photos" checkbox that a preference re-clears every time; rename-on-copy; "Open destination as Contact Sheet")
   [PMD 48000223598-copy-move-photos-tool]; FRV M move / C copy with remembered folders on Shift-C etc. [FRV usermanual17/single-file-operations]; Narrative
   "SHIP + EDIT" to the editor [NAR 11069214...]; AfterShoot export "copy ... or simply move them there" to a folder or a program [AS 7048858-exporting-images-from-aftershoot].
AI adds (LOCAL in both, no cloud): eyes-closed, focus, blur, duplicates, key faces, scores [AS 5223473...]; focus/eye/scene assessments, scenes "ranked by sharpness"
[http://narrative.so/select]; "photos never touch a cloud server ... processed on your local GPU" [https://narrative.so/blog/narrative-review], "works fully offline" [NAR 7337406-can-i-use-narrative-offline]; "It works locally on your device" [AS 10601968...].

## 2. Per tool
### 2.1 Photo Mechanic (Camera Bits) - "front-end photo ingesting, tagging, and browsing tool" [https://en.wikipedia.org/wiki/Photo_Mechanic]; markets itself as the
"world's fastest photo browser", "Flip from one image to the next without any render delay" [https://home.camerabits.com/tour-photo-mechanic/]. Current build 2026.6 build 9175
(AVIF + JPEG-XL read-only) [PMD 48000361354...]. Price: $14.99/mo, $149/yr, perpetual $299 [PMD 48001252734-photo-mechanic-pricing-and-information]; UNVERIFIED: Plus $249/yr.
Keys (Windows): T toggle tag, +/- tag on/off, Alt-1..5 stars / Alt-0, Ctrl-1..8 color class / Ctrl-0, arrows, Space preview, Z zoom, L "Link the Two Previews",
Tab switch pane, Ctrl-T select tagged, Y copy, Delete trash, M/Return rename, Ctrl-Z undo [PMD 48000317772/48000317837-keyboard-shortcuts-windows]; single-key
1-5 / 0-8 "if set in preferences" [PMD 48001143067...; 48001252564-color-class-ratings]. Eight color classes + none [PMD 48001252564...].
First pass = embedded JPEG; DNG-Converter RAW rendering exists "rarely needed and comes with a performance penalty", for Hasselblad (no preview), Sony ARW with
1616x1080 previews, CR3 HDR-PQ [PMD 48000361354...; freshdesk 48000361383...]. No fps number published - the speed claim is qualitative.
Compare: 2-up H/V, one active pane, the other is a "reference photo", G copies active -> reference, L locks scroll AND zoom [PMD 48000340032-viewing-2-up-previews; 48000207552...].
Output: Copy/Move dialog (above), Ingest (sec 1). Stores: RAW -> XMP sidecar by default "best option for speed and compatibility"; JPEG/TIFF/PSD embedded IPTC+XMP
[PMD 48001146198...]. Tag/ColorClass live in an XMP "photomechanic" namespace (Tagged 0/1; ColorClass 0 None .. 8 Trash; a Prefs string "Tagged:0, ColorClass:1,
Rating:2, FrameNum:3") plus an IPTC-format trailer [https://exiftool.org/TagNames/PhotoMechanic.html - search snippet only, page fetch 404/401]. PM Plus adds a
catalog "database ... that can span multiple drives and folders", "will not physically move your photos" [PMD 48001078324...].
### 2.2 FastRawViewer (LibRaw LLC) - "The only WYSIWYG RAW viewer" [FRV features]; v2.0.11.2088, $23.99 for two computers [FRV]; UNVERIFIED: 2.0.11 shipped 2026-05-01.
Keys: Left/Right/Space/Backspace nav; M move (ask), C copy (ask), later folders on Shift-C etc.; Ctrl+Shift+Del = "Move current file to _Rejected subfolder";
_Selected "Not assigned"; Alt+1..5 stars, Alt+6..9 red/yellow/green/blue; G grid; P focus peaking; O/U over/under; Ctrl+1 1:1; Ctrl+0 fit; Ctrl+Z "Undo last file
operation"; R/Alt-R/Ctrl-R run external program 1-3 [FRV usermanual17/keyboard-shortcuts; usermanual17/single-file-operations].
First pass = REAL RAW decode; "6-15 fps" (home) vs "6-8 fps for 16-36 Mpix" (features page) - two different claims on the same site, neither measured [FRV; FRV features].
Analysis: focus peaking cycles Off - Edges (green) - Fine details (red) - Both [FRV usermanual17/focus-peaking-and-overlay-grid]; overexposed = channel clipped,
underexposed = 8 EV below saturation by default, statistics = % under/over per raw channel, histogram "based on the unmodified RAW data" in 0.1 EV steps
[FRV usermanual17/exposure]. Compare: 2 or 4 windows, drag from filmstrip, padlock = "zoom and pan are synchronized across the main window and all of the
secondary windows" (same zoom / same width / same size), peaking + over/under applied to all windows at once [FRV blog/...Multi-window-Display-Mode].
Output: M/C, _Rejected = its own recycle bin (menu "Move, Move Previous, or Restore File"; Clear _Rejected is irreversible and has NO hotkey) [FRV node/122; search
snippet]; Undo reverses "Setting a rating and/or label; Copy operation; Move operation; Moving to a _Rejected subfolder" in reverse order [FRV usermanual17/undo].
Stores: sidecar XMP (JPEG may embed); label styles Bridge / Lightroom colors / Lightroom review status / custom; reject = rating -1 behind "Use XMP Reject rating";
Lightroom needs "Read metadata from files" [FRV usermanual17/xmp-metadata].
### 2.3 Narrative Select - "AI-Assisted Photo Culling", macOS + Windows, "No loading time" [http://narrative.so/select]. Price: Lite $7 / Standard $14 / Premium $28 /
Ultra $42 per month billed yearly ($15/$29/$59/$79 monthly), free Ultra trial [https://narrative.so/pricing]. Keys: 1-5 stars, 0 clear; 6-9 and P colors; T tag, X reject,
U clear "(mac only)"; Up/Down next/prev image, Left/Right next/prev SCENE; S scenes view; / close-ups panel [NAR 11069214...]. "Images that have been rejected are
not moved or copied" [NAR 7337367...]. First pass = embedded JPEG + local cache (vendor blog, sec 1). Compare = Close-ups face panel + per-scene ranking, no
classic 2-up documented (UNVERIFIED absence). Output = Ship to editor. Stores: ".XMP sidecar file in the source folder"; only stars/colors are universal; tag/reject
readable by Lightroom Classic/CC since Aug 2024 [NAR 7337367...; 7337393-my-editing-program-can-t-see-the-tags-or-reject-labels-i-apply-in-narrative].
### 2.4 AfterShoot - AI culling + editing; local; 8 GB RAM / 4 CPUs recommended [AS 10601968...]. UNVERIFIED: Selects plan $10/mo yearly, $15 monthly (aftershoot.com 403s).
Keys: 1-5 stars, 0 or = clear; 6-9 colors, - purple; P flag; A selected; Z "reject all images in a set"; , . prev/next DUPLICATE; S swap; Enter/E loupe, G grid,
N survey [AS 5227867-aftershoot-keyboard-shortcuts]. First pass = embedded thumbnails (sec 1). Compare: Survey shows "up to 16 duplicates", zoom "synchronized
across the group" [AS 9189985...]; Key Faces panel with scores over faces. AI: duplicates, closed eyes, blur, key faces, scores; strictness sliders; groups
Selected/Highlights/Maybe/Blurred/Closed Eyes [AS 5223473...]. UNVERIFIED speed claim "a few minutes per 1000 images" (blog, 403). Output: copy or move to a folder /
program, ratings + labels carried [AS 7048858...]. Stores: XMP sidecar; JPEG gets it embedded [AS 10601968...].
### 2.5 darktable culling mode - RAW developer, GPL-3.0-or-later, 5.6.1 on 2026-08-27 [https://en.wikipedia.org/wiki/Darktable; https://www.darktable.org/about/].
X = culling fixed (constant count), Ctrl+X = dynamic ("All of the selected images are shown"), < toggles; navigates the selection, or everything if <2 selected;
Ctrl+wheel zoom to 100%; "By default, zooming and panning are synchronized between all visible images", Shift = one image only; I = overlay [DT ...culling/].
0-5 stars, R reject ("removes the currently-applied star rating", R again undoes), F1-F5 colors [DT lighttable/digital-asset-management/star-color/]. Stores:
library.db first ("database entries take precedence over the XMP file") + auto-written XMP sidecars with "metadata, tags, and image processing steps" [DT ...sidecar/].
### 2.6 digiKam Light Table - DAM, GPL-2.0-or-later, 9.1.0 on 2026-06-07, Qt [https://en.wikipedia.org/wiki/DigiKam; https://www.digikam.org/about/]. Separate
window; Ctrl+L place / Ctrl+Shift+L add / Shift+L open; works with RAW [DK light_table/lighttable_overview.html]. Two panes, each with its own metadata sidebar;
Synchronize = "any zoom and panning in one window will be synchronously executed in the other pane"; By Pair = "two sequential images from the thumbbar will be
automatically inserted into the comparison panes" [DK light_table/lighttable_operation.html]; ratings/labels/tags via the preview context menu [DK ...lighttable_advanced.html].
Pick labels Rejected/Pending/Accepted; Alt+0..3 pick, Ctrl+0..5 stars, Ctrl+Alt+0..9 colors [DK left_sidebar/labels_view.html; DK setup_application/shortcuts_settings.html -
keys from a search snippet]. Stores: database by default; optional write to file (pick/color -> XMP), sidecar-only / item+sidecar / sidecar-for-read-only; "Write
metadata to RAW files" off by default [DK setup_application/metadata_settings.html].
### 2.7 Reference only (out of scope): Lightroom Classic C = Compare (Select vs Candidate, Down swaps, Up promotes, Shift unlinks Link Focus), N = Survey, / drops the active
image [https://jkost.com/blog/2024/06/using-compare-and-survey-view-in-lightroom-classic.html - Adobe evangelist; helpx timed out 3x]; UNVERIFIED: flags catalog-only until 13.2. Bridge: Ctrl+B Review carousel, Down drops a frame, H lists keys [https://helpx.adobe.com/sg/bridge/using/preview-compare-images-bridge.html - search snippet only].

## 3. blik mapping (blik state from DESIGN.md sec 5)
| stage | pro tools | blik today | PROPOSED |
| ingest | card copy + rename + IPTC template + open-while-copying (PM) | MISSING | REJECT - card copy is udisks/cp/rsync; blik opens the folder (not a DAM) |
| first pass, non-RAW | embedded-JPEG proxy, "no render delay" | HAVE (S2 73 ms 16 MP cold, prefetch + handoff) | - |
| first pass, RAW | embedded JPEG (PM/Narrative/AfterShoot) or full decode 6-15 fps (FRV) | MISSING (RAW OUT for v0; embedded-thumb-first paint PLANNED) | ADD embedded-preview extractor first (sec 4) |
| flag / rate / class | stars + colors + pick + reject in XMP sidecar | PARTIAL (marks in-memory; ratings MAYBE, flag bitmask + buckets PLANNED) | DEFER ratings; keep move-based; the flag bitmask covers "pick" |
| burst grouping | AI duplicate sets / scenes | MISSING | REJECT - ML; a time-gap grouping is the only cheap proxy, DEFER |
| compare | 2-up with linked zoom/pan (PM L, FRV padlock, darktable default, digiKam Sync) | MISSING | ADD one 2-up view with linked zoom/pan, active + reference pane |
| focus check | 100% loupe at cursor, zoom persists across images (PM); peaking (FRV) | PARTIAL (zoom-to-cursor, `actual` mode; nearest/linear PLANNED) | ADD sticky-zoom-across-next/prev; peaking DEFER (RAW-only value) |
| exposure truth | RAW histogram + over/under + per-channel stats (FRV) | MISSING | DEFER - needs a RAW pipeline blik does not have |
| second pass | filter by tag/rating in the same view | PARTIAL (folder = bin, so re-open the target dir; filter-by-flag PLANNED) | ADD filter-by-flag (already PLANNED) |
| output | copy/move dialog, rename, sidecar travels, hand-off to editor | HAVE move/copy/trash/undo; rename + exec-argv PLANNED; SIDECAR TRAVEL MISSING | ADD companion-file move (xmp, RAW+JPEG pair) - a silent data-loss bug otherwise |
| undo | FRV undo of rating/copy/move/reject; PM Ctrl-Z | HAVE single-level batch undo | - |
| AI assists | eyes/focus/blur/duplicates, local GPU | MISSING | REJECT - scope + model weights + GPU inference |

## 4. The RAW question
For "embedded preview is enough": three of the four commercial cullers (PM, Narrative, AfterShoot) ship on it and call full decode a lag [sec 1 cites]; PM has done so
for "almost 20 years" (testimonial) [https://home.camerabits.com/tour-photo-mechanic/]. Against: (a) the preview is camera-processed - "brightness adjusted, white
balance and tone curve applied, shadows plugged, highlights 'recovered'" - so "photographers are throwing away perfectly good captures while keeping captures that
are sub-optimal" [FRV blog/most-obvious-reasons-to-look-at-RAW]; documented cases: a frame "heavily overexposed" in its JPEG whose RAW histogram had "nearly no
overexposed pixels", and one that "looked properly exposed based on JPEG" but was "heavily underexposed" in RAW [FRV culling-raw-vs-jpegs]; (b) previews can be small
or absent: Sony ARW 1616x1080, Hasselblad none, CR3 HDR-PQ non-JPEG [freshdesk 48000361383...], AfterShoot's Sony blur article [AS 5353908...]. (a) is an EXPOSURE
argument, (b) is a size gate - neither says composition/focus culling needs a decode. Implication for blik (engineering note, uncited): a pure-Rust embedded-preview
extractor (IFD walk for NEF/CR2/ARW/DNG; CR3 is ISO-BMFF) + a preview-size gate with fallback, exactly PM's DNG-Converter pattern, covers the fast path; full decode
(libraw FFI or rawler) only earns its place for FRV-class exposure truth, which sec 3 DEFERs. Keep the decoder trait pluggable (DESIGN sec 5 RAW row).

## 5. Persistent flags vs moving files
Everything is flag-first; the only PRIMARY cull key that moves a file is FRV's Ctrl+Shift+Del -> a _Rejected SUBFOLDER of the current folder (_Selected exists but
ships unbound) [FRV usermanual17/keyboard-shortcuts; node/122] - FRV is blik's model with one fixed target plus undo. PM's tag is a per-file XMP bit; the move comes
later: Select Tagged (Ctrl-T) -> Copy/Move Photos (Ctrl-Y), whose "Move Photos" checkbox the app re-clears by default, so the default is COPY [PMD 48000317837...;
48000223598...]. Narrative ships copies of "images with ratings", rejects are never moved [NAR 7337367...]; AfterShoot export asks copy-or-move [AS 7048858...];
darktable/digiKam never move, they filter a database. blik's bare-digit MOVE is the most aggressive default in the field; FRV refuses ANY hotkey for its irreversible step.

## 6. Top 5 to steal (mechanism, not code)
1. Embedded-preview-first for RAW with a preview-size gate + explicit fallback (PM + AfterShoot's Sony case) - fits the PLANNED embedded-thumb-first paint.
2. Linked 2-up compare: active pane + fixed reference pane, L toggles sync of zoom AND pan, G copies active -> reference (PM); sync on by default (darktable).
3. Companion files travel with the image on move/copy/trash: .xmp sidecars, RAW+JPEG pairs, PM's "Copy WAV files" - blik's fileops today would orphan them.
4. FRV's file-op undo stack (rating, copy, move, reject in reverse order) and its rule that the irreversible action (Clear _Rejected) has NO hotkey at all.
5. PM's "Open destination as Contact Sheet" after a copy/move + View > Tagged/Ratings filters = the second pass without leaving the app.
## Reject / overkill for blik
AI assessments (local GPU inference, model weights, faces); catalogs (PM Plus, darktable library.db, digiKam DB); ingest with IPTC templates and code replacements;
RAW histogram / per-channel exposure statistics / focus peaking (worth it only on a real RAW pipeline); 4-up and 16-up survey grids (2-up covers the cull case);
XMP write-back of ratings (DESIGN already says central DB, not XMP - but READING xmp:Rating from sidecars for display is cheap and may be worth a later MAYBE).
