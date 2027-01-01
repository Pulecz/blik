# RESEARCH: IrfanView

> D-159 (2026-10-13): proprietary, so this file stays behaviour only; no code may be
> copied. T-089 re-checks the behaviour.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-11-14 (round 2 section, the vendor pages). Changelog: 2026-11-14 round 2
(T-089): the five techniques from the vendor's history, PlugIns and FAQ pages (behaviour
only); 2026-10-11 the slideshow line gains T-065 (shuffle, fade, progress line, collage
pages; journal 0129); 2026-09-01 runtime set-target + recent dirs flipped to HAVE (v0.5),
three proposals closed; 2026-08-29 written; 2026-08-29 unfrozen (rule change); 2026-08-29
verified pass (all 9 open labels resolved, FAQ anchors + changelog versions corrected,
blik/PROPOSED lines re-based on the 2026-08-29 rulings, deepened: cadence, hotkeys, F7/F8
flow, command line). 2026-09-01 blik memory-budget / decode-to-fit lines superseded (v0.4.2,
journal 0024). Source: no source code exists. Vendor pages (irfanview.com and irfanview.net
both carry "IrfanView - Official Homepage" / "Copyright 1996-2026 by Irfan Skiljan"
[https://www.irfanview.net/, accessed 2026-08-29]): https://www.irfanview.com/ ,
main_what_is_engl.htm , faq.htm , main_history.htm , history_old.htm , plugins.htm ,
main_formats.htm , 64bit.htm , main_download_engl.htm ; help:
https://www.irfanview.net/help/guida/hlp_hotkeys.htm , hlp_copy_file.htm ,
hlp_propertiesx_copyxmovexdel.htm , hlp_batch_conversion.htm , hlp_thumbnails.htm ,
hlp_slideshow.htm , hlp_command_line.htm ; https://en.wikipedia.org/wiki/IrfanView ;
third-party where marked. All accessed 2026-08-29. Unreachable on 2026-08-29:
https://www.irfanview.com/main_shortcuts.htm (404), irfanview.helpmax.net (ECONNREFUSED),
irfanview-forum.de (502 on two tries), appdb.winehq.org and forum.winehq.org (bot-check
pages, no content). The FAQ has no named anchors; its questions sit in numbered blocks
id="PAGE1".."PAGE17", cited below as faq.htm#PAGEn. License: Proprietary (Irfan Skiljan) -
"IrfanView is provided as freeware, but only for private, non-commercial use (that means at
home)"; "Free for educational use (schools, universities, museums and libraries)";
commercial license "US$ 18.00 or EUR 15,00", "Perpetual license, valid for all 32 and 64 bit
versions" [https://www.irfanview.com/main_what_is_engl.htm, accessed 2026-08-29]; home page:
"Freeware for non-commercial use" [https://www.irfanview.com/, accessed 2026-08-29].
Described behavior only. Lang: Windows-only ("Windows XP, Vista, 7, 8, 10 and 11"; 32-bit,
64-bit, 64-bit ARM) [https://www.irfanview.com/main_what_is_engl.htm, accessed 2026-08-29];
"There is no native-Linux version of IrfanView", Wine suggested
[https://www.irfanview.com/faq.htm#PAGE15, accessed 2026-08-29]; Win32 GUI, "Only one
EXE-File, no DLLs" [main_what_is_engl.htm, accessed 2026-08-29]. The implementation language
is not published anywhere (vendor site, Wikipedia infobox, web search 2026-08-29 all silent)
- do not guess it. Identity: Windows viewer/converter by Irfan Skiljan,
first release 1 June 1996; stable 4.75 on 15 May 2026
[https://en.wikipedia.org/wiki/IrfanView (infobox), accessed 2026-08-29;
https://www.irfanview.com/main_history.htm, accessed 2026-08-29]. One author for 30 years.

## 0. Release cadence (4.x, vendor dates)
Current: 4.75 2026-05-15 [https://www.irfanview.com/main_history.htm, accessed 2026-08-29].
Older, all from [https://www.irfanview.com/history_old.htm, accessed 2026-08-29]: 4.73
2025-11-13, 4.72 2025-05-12, 4.70 2024-10-11, 4.67 2024-04-05, 4.66 2023-12-20, 4.65
2023-12-09, 4.62 2022-12-09, 4.60 2022-03-18, 4.59 2021-12-01, 4.58 2021-05-26, 4.57
2021-01-13, 4.56 2020-10-21, 4.54 2019-12-12, 4.53 2019-05-15, 4.52 2018-12-12, 4.51
2018-02-27, 4.50 2017-10-10, 4.44 2016-12-20, 4.42 2016-03-10, 4.41 2015-11-29, 4.40
2015-07-31. So: 1-2 releases a year, and every release ends with "Several PlugIns are
changed/updated, please install the newest versions" [history_old.htm 4.72/4.73 entries,
accessed 2026-08-29] - the plugin pack is versioned in lock-step with the exe. 4.75
headline: "Many new transition effects for Fullscreen/Slideshow mode
(Properties->Fullscreen)", "New hotkeys: Num-Pad numbers 1-9 = scroll image to edges (5 =
center)", "Support for EXIF data in PNG files (EXIF dialog, 'eXIf' chunk)", "Option to
disable Fullscreen/Slideshow exit with non-used keys (Properties->Misc)" [main_history.htm,
accessed 2026-08-29]. 4.72: "New option in Batch dialog: Use Multithreading for conversion";
4.65: "Option for Dark mode: Properties->Viewing" and the AVIF plugin; 4.60: Compare +
Favorite menus; 4.57: LibRaw-based CamRAW; 4.54: multi-step edit undo + sidecar copy/move
[history_old.htm, accessed 2026-08-29]. blik: HAVE (v0.4.1 shipped 2026-08-28; v0.2..v0.4.1
landed in one week, so cadence is not comparable). PROPOSED: KEEP - nothing to take from the
cadence itself; "every release re-pins the plugin pack" maps onto blik's pinned-dependency
rule.

## 1. What makes it "light"
Size: "Fast and compact ( just 8 MB )" [https://www.irfanview.com/, accessed 2026-08-29];
the 64-bit exe is 3.57 MB and the 64-bit plugin pack 26.02 MB
[https://en.wikipedia.org/wiki/IrfanView (infobox), accessed 2026-08-29]; the vendor puts
the all-plugins package at "21.0 MB (installer); 19.3 MB (ZIP)"
[https://www.irfanview.com/plugins.htm, accessed 2026-08-29]. The two figures disagree by a
few MB (different pack versions); the order of magnitude is the point: the viewer is a
fraction of its optional codec/effect packs. Architecture: "Only one EXE-File, no DLLs, no
Shareware messages" [https://www.irfanview.com/main_what_is_engl.htm, accessed 2026-08-29];
every rare format, effect, codec or feature is an optional PlugIn DLL (sec 6)
[https://www.irfanview.com/plugins.htm, accessed 2026-08-29]. Speed claims (vendor /
encyclopedia, no numbers): "specifically optimized for fast image display and loading
times", known for "small size, speed, ease of use" [https://en.wikipedia.org/wiki/IrfanView,
accessed 2026-08-29]; vendor bullets "Fast directory view (moving through directory)",
"Batch conversion (with advanced image processing of all files and multithreading)"
[main_what_is_engl.htm, accessed 2026-08-29]. 32 vs 64-bit: 32-bit "Loads all files/images
for normal needs (max. RAM size is about 1.3 GB)" and "All PlugIns will work"; 64-bit "can
load VERY large files/images (image RAM size over 1.3 GB, for special users)", "Faster for
very large images (25+ Megapixels, loading or image operations)", but "not all PlugIns are
ported (yet) to 64-bit", "Some old 32-bit PlugIns work only in compatilibilty mode in
IrfanView-64", and "/scan etc. work only in 32-bit"; both can be installed side by side
[https://www.irfanview.com/64bit.htm, accessed 2026-08-29]. Startup model: opens the ONE
file given and enumerates its folder for Space/Backspace/PgDn ("Load next file in
folder/list") [https://www.irfanview.net/help/guida/hlp_hotkeys.htm, accessed 2026-08-29].
The FAQ's only slow-start answer blames antivirus / background software, and slow JPG
loading on "Quant-Smooth (Properties->JPG) or Color Management options"
[https://www.irfanview.com/faq.htm#PAGE15, accessed 2026-08-29]. No vendor or third-party
open-to-pixels numbers exist, and none can be produced on this rig (Windows-only; Wine is
outside BENCHMARKS.md's native-viewer scope) - IrfanView is a FEEL reference, not a number
reference. blik: HAVE (v0.4.1: one static binary, readdir-only folder scan, prefetch radius
3; open-to-pixels 269 ms warm / 300 ms cold on this rig, BENCHMARKS 2026-08-29). PROPOSED:
KEEP Cargo features as the plugin analogue (libheif is already a feature); REJECT runtime
DLL plugins; the startup debt (191 ms window map = wgpu/winit init, slowest of the 7
measured viewers) is already the v0.8 PERF DEBT slice - IrfanView is the reminder that
"light" is a felt property first. [2026-09-01 v0.4.2 SUPERSEDES the radius-3 / 512 MiB
mechanism: `[perf] cache_mb` (default 256) caps the cache, the radius is derived 1..8 from
it and the current entry's size, neighbours are cached at FIT size (fast_image_resize),
full-res re-decoded on demand when zoomed past fit; headless --selftest RSS on the 16 MP
folder 506 -> 150 MB, windowed numbers pending the next bench - journal 0024]

## 2. Viewer keys: navigation / fit / fullscreen / rotate / edit basics / delete
All keys from [https://www.irfanview.net/help/guida/hlp_hotkeys.htm, accessed 2026-08-29]
unless marked. Navigation: Space next, Backspace prev; PgDn / PgUp = next / prev "OR scroll
image down/up"; Home / End = "Scroll to begin/end (horizontal scroll) OR load first/last
file"; Ctrl+Home / Ctrl+End first / last; Ctrl+PgUp / Ctrl+PgDn = previous / next page of a
multipage image, else prev / next file; wheel up / down = prev / next file or scroll.
Navigation extras: Ctrl+M "Open random image from the folder/list"; Shift+R "Reopen file";
F5 or U "Refresh (display and folder/file list)"; Ctrl+N "Open current file in another
IrfanView window"; arrow keys move the selection rectangle when no scrollbars are visible;
Ctrl+F "Search files". Zoom: `+`/`=` zoom in, `-` zoom out, Ctrl+H "Original size (no
zoom)", Ctrl+wheel "Zoom in/out (center to mouse)". Fit (window mode): F toggles "'Fit
images to desktop' and 'Fit window to image'", Shift+F "Fit only big images to desktop",
Shift+O "Fit window to image (1:1 display)", Shift+W "Fit images to window". Fit is a set of
toggles, not a cycle. Fullscreen: Enter "Switch between Fullscreen and Window mode"; Esc
closes "main window, slideshow, full screen, thumbnails or a dialog"; inside fullscreen the
digit keys pick the fit mode - 1 "original size (1:1)", 2 "Fit to screen: large images
only", 3 "Fit to screen: all images/movies", 4 "Stretch all images/movies to screen", 5 "Fit
image width to screen width", 6 "Fit image height to screen height"; C "Center image on
screen, On/Off"; F11 "Show/hide mouse in Fullscreen/Slideshow mode". Slideshow keys: W
slideshow dialog, Ctrl+W "Start slideshow with current folder/list files", Shift+A
"Start/stop automatic viewing (slideshow in window)", Q "Pause a timer slideshow"; 4.75
added Num-Pad 1-9 scroll-to-edge (5 = center) [https://www.irfanview.com/main_history.htm,
accessed 2026-08-29]; since 2.32 "Enabled copy/move files in the fullscreen mode (F8/F7)"
[https://www.irfanview.com/history_old.htm, accessed 2026-08-29]. Rotate / flip: R rotate
right, L rotate left, H horizontal flip, V vertical flip, Ctrl+U "Fine/Custom Rotation".
Lossless JPEG: Ctrl+Shift+R / Ctrl+Shift+L "Lossless JPG rotation", Ctrl+Shift+J "Lossless
JPG crop" - both need the JPG_TRANSFORM plugin [https://www.irfanview.com/plugins.htm,
accessed 2026-08-29]. Edit basics: Ctrl+X "Cut out selection rectangle", Ctrl+Y "Crop
selection rectangle", Ctrl+Z "Edit -> Undo", Ctrl+J "Edit -> Redo", Ctrl+C / Ctrl+V
clipboard image, D "Clear display", Shift+C "Create custom selection", Ctrl+R
"Resize/Resample dialog", Ctrl+E "Effects setup", Shift+E "Enhance colors", Shift+S
"Sharpen", Ctrl+G "Create grayscale image", Ctrl+K "Adobe 8BF filters dialog", S "'Save as'
dialog", Ctrl+S save, Ctrl+P print, O open, Ctrl+A "Select/Unselect whole image or Select
all thumbnails", Ctrl+O "Start Google Earth with the EXIF-GPS data". Undo depth: "Multiple
Undo/Redo steps added (max. 20 steps, Properties->Editing)" in 4.54 [history_old.htm,
accessed 2026-08-29] - EDIT undo only. No vendor page (hotkeys, copy/move help, File
Handling properties, FAQ, changelog) documents any undo of a copy / move / delete; the FAQ's
only "Undo" is for burned-in text ("You can only use Edit->Undo and add a new text")
[faq.htm#PAGE6, accessed 2026-08-29]. Treat file-op undo as ABSENT. Info: I "Show image
information", E EXIF dialog, Ctrl+I IPTC dialog, Shift+H histogram, F3 hex viewer, A about.
External editors: Shift+1..Shift+0 = "Open in external viewer/editor 1-10". Delete / rename:
Del "Delete file (using Recycle Bin option)", Shift+Del "Delete file (without Recycle Bin)",
F2 or F6 "Rename file". Properties > File Handling: "Ask me before deleting files", "Deleted
files to Recycle Bin", "Jump to next file after deleting/moving", "Close IrfanView after
file delete", and "Delete/Copy/Move sidecar files. If checked, IrfanView will also
delete/copy/move files with same (base) filename"
[https://www.irfanview.net/help/guida/hlp_propertiesx_copyxmovexdel.htm, accessed
2026-08-29]; the sidecar option was widened to copy/move in 4.54 ("Extended sidecar files
option: Copy/Move possible (Properties->File Handling)") [history_old.htm, accessed
2026-08-29]. Tag while browsing: "Tag a file with X, untag with SHIFT+X, use SHIFT+Q to show
all tagged files in Thumbnails window" [https://www.irfanview.com/faq.htm#PAGE9, accessed
2026-08-29; hotkeys: "X - Browsing (window or fullscreen mode): tag current file"]; added in
4.10 ("Added option to tag/mark files during browsing") [history_old.htm, accessed
2026-08-29]. The tag lives for the session only; nothing documents persistence. blik: HAVE
next/prev/first/last with auto-repeat, fit/fill/actual/width/height (`0` / shift+0 cycle),
zoom to cursor, view rotate + EXIF orientation, Delete = XDG trash, Shift+Delete permanent,
`u` single-level undo of file ops (v0.2), info overlay `i`; MISSING fullscreen (v0.8 with
its own default fit), random + reopen (navigation PLANNED, no slice), companion files
travelling with move/trash (PLANNED v0.5-v0.8). PROPOSED: ADD v0.8 fullscreen as ruled;
REJECT digit-picks-fit-mode (blik's bare digits are cull slots, keep the `0`/shift+0 cycle);
ADD `space` -> next and `backspace` -> prev as default bindings (v0.8 table-stakes
candidate, `[keys]` tables already rebind everything); KEEP the companion-file plan
(IrfanView's "same base filename" rule is the simplest definition of a companion).

## 3. Move / Copy with F7 / F8: the preset-folder flow
Keys: F7 "Move file", F8 "Copy file", also inside fullscreen / slideshow
[https://www.irfanview.net/help/guida/hlp_hotkeys.htm, accessed 2026-08-29; history_old.htm
2.32, accessed 2026-08-29]. Mode (a) NO DIALOG: "The first section allows setting a default
folder/directory for Copy operations", "At second section you can set a default
folder/directory for Move operations" - with a default set and the dialog off, F7 / F8 act
immediately [https://www.irfanview.net/help/guida/hlp_propertiesx_copyxmovexdel.htm,
accessed 2026-08-29]. Mode (b) DIALOG: "Activate the check-box Show Copy-Dialog below,
IrfanView will show you a dialog with options before making any copies" / "Show Move-Dialog"
likewise [same]. The Copy/Move help says the same from the other side: "set a default
'copy-to'/'move to' folder for Copy/Move at the Properties and copy/move all files to same
folder", or "activate the option Ask me before copying/moving to show a dialog with several
destinations for each file" [https://www.irfanview.net/help/guida/hlp_copy_file.htm,
accessed 2026-08-29]. Paths: "you can use also relative paths, if you e.g. want to copy/move
the file into a subfolder of the current working/file folder" and IrfanView will
"create/handle the whole path automatically"; File-Copy can instead "create just a small
shorcut file (LNK) to the original file in the destination folder" [hlp_copy_file.htm,
accessed 2026-08-29]; 4.58 added "New option in File-Copy/Move dialog: Create duplicate file
(for existing files)" [history_old.htm, accessed 2026-08-29]. How many folders the dialog
offers: vendor changelog trail - 2.68 "Choosing between 5 copy/move directories (ask for
copy/move must be ON)", 3.85 "Expanded Copy/Move dialog (more folders)", 4.20 "Expanded
Copy/Move dialog (4 more folders)" [https://www.irfanview.com/history_old.htm, accessed
2026-08-29]; the vendor never states the total. Third-party count: "Moves the current file
to any of fourteen favourite folders. New folders will be created automatically if they do
not yet exist" [http://www.softerviews.org/IrfanView.html (review site), accessed
2026-08-29]; the helpmax mirror's "Move File" page repeats "fourteen favourite folders"
(search-engine snippet only; irfanview.helpmax.net refused connections on 2026-08-29).
Record it as "14 per two third-party sources; vendor text says 5, then more, then 4 more".
Auto-advance: "If Jump to next file after deleting/moving is checked, the next file is
automatically opened" [hlp_propertiesx_copyxmovexdel.htm, accessed 2026-08-29]. Recent
directories: a File > MRUDs menu since 2.35 ("'MRUDs' = 'most recently used directories'"),
"Number of MRUDs extended to 10" in 3.97, then "Menu 'File->Recent directories' removed
(MRUDs are now in the Open dialog)" in 4.30 [history_old.htm, accessed 2026-08-29]; hide
them with CommonFolders=0 under [Open] / [Save] in the INI
[https://www.irfanview.com/faq.htm#PAGE10, accessed 2026-08-29]. "Favorites" = "Option for
Favorite menus (Edit menu)" in 4.60 - menu favorites, not folder targets [history_old.htm,
accessed 2026-08-29]. So the cull loop is: view -> F7 -> either straight to the preset
folder (no dialog) or pick one of the remembered folders in the dialog -> auto-jump to next.
One preset per operation, no key-per-folder, no undo. blik: HAVE (v0.2: bare 1-9 MOVE
current-or-marked to `[targets]` slot N + advance, shift+1-9 COPY, `u` undo of the whole
batch, collision + EXDEV handled) - strictly more than IrfanView's one preset; runtime
set-target HAVE since v0.5 (a tree digit or the row menu binds the slot, no dialog ever;
saved to `$XDG_STATE_HOME/blik/targets.toml` only on request at exit). PROPOSED (all CLOSED
2026-09-01): the recent-target picker is covered by the tree's row menu + the v0.5
recent-folders picker; mkdir-on-move was already HAVE (`move_into` creates the target dir);
recent dirs moved from v0.8 into v0.5 by the owner.

## 4. Thumbnails window
T opens a separate Thumbnails window: "On the left side is a tree view with drives and
directories" [https://www.irfanview.net/help/guida/hlp_thumbnails.htm, accessed 2026-08-29];
thumbnails since 3.00 ("Finally: Thumbnails! Menu: File, Hotkey: T"), the tree since 3.20
("New feature: directory tree in thumbnail window")
[https://www.irfanview.com/history_old.htm, accessed 2026-08-29]. Keys / selection: Tab
"Switch between main and thumbnail window (if visible)", Ctrl+A selects all thumbs [hotkeys,
accessed 2026-08-29]; selection = Ctrl+click or Select all; sort "by EXIF Date or by Image
width/height" (not persisted), "Sort by image DPI" (4.25), manual order "using drag & drop",
contact sheet "with all selected thumbs", "Start batch dialog with selected thumbs"
[hlp_thumbnails.htm; history_old.htm, accessed 2026-08-29]. EXIF thumbs: option "Load
EXIF-Thumbnail for JPGs" - fast but small / blurry; the FAQ says deactivate it when thumbs
look unclear [https://www.irfanview.com/faq.htm#PAGE6, accessed 2026-08-29]. Big folders:
"the max. number of files in the thumbnails list is system dependent. Try to split files to
several folders OR set a smaller thumb size" [faq.htm#PAGE16, accessed 2026-08-29]. No
thumbnail cache: neither the Thumbnails help page nor the FAQ nor the 4.x changelog mentions
a cache or database (grep of history_old.htm for "thumbnail cache": no hit, 2026-08-29);
third-party confirms the consequence - IrfanView's thumbnail mode "does not cache, so it
loads them over every time" [forums.tomshardware.com thread 2755625, poster nukemaster,
2016-07-24, accessed 2026-08-29]. The irfanview-forum.de request thread (support/12840) was
502 on 2026-08-29 and is not cited. blik: HAVE virtualized grid + Thumbnailer worker pool
(v0.3, `[perf] thumb_workers` 6, in-memory 256 MiB cache only); MISSING on-disk cache (O-4,
v0.8, freedesktop layout). PROPOSED: KEEP O-4 at v0.8; REJECT the EXIF-thumb-OR-real-thumb
toggle (blik's plan is embedded first, real thumb later, in sequence); REJECT
thumbnails-without-a-cache.

## 5. Batch convert / rename, slideshow
Batch: B opens Batch Conversion/Rename with three modes - convert only, rename only, or
"combines the normal Batch Conversion with Batch Rename"
[https://www.irfanview.net/help/guida/hlp_batch_conversion.htm, accessed 2026-08-29].
Rename: patterns use `#` runs ("Pattern image_### with start index 1 will produce filenames
'image_001', 'image_002'"), the destination folder text "can also contain placeholders"
(date / width / ...), "Create subfolders in destination folder" mirrors the source tree,
"Run test rename" previews [same]. Advanced ops per image: crop, resize, color depth, flip,
rotate, grayscale, negative, sharpen, brightness / contrast, gamma, saturation, color
balance [same]; 4.72 "Use Multithreading for conversion" [history_old.htm, accessed
2026-08-29]. Slideshow dialog: four timing modes (after N seconds; on key / mouse; random
after N seconds; random on key / mouse), "Loop slideshow", fullscreen or window (window
coordinates may be negative for a second monitor), Add / Add all / Remove list building,
sort "by name, date, size or extension", file-info text overlay, "Hide mouse cursor", "saved
as self running EXE or SCR file" [https://www.irfanview.net/help/guida/hlp_slideshow.htm,
accessed 2026-08-29]. Slideshow exports: EXE / SCR need the SLIDESHOW plugin, MP4 export the
VIDEO plugin [https://www.irfanview.com/plugins.htm, accessed 2026-08-29]; 4.75 "Many new
transition effects" [main_history.htm, accessed 2026-08-29]. blik: HAVE slideshow (`s`,
`[view] slideshow_secs`, `slideshow_loop`, reactive - no timer wakeups while paused; since
0.6.30, T-065: shuffle, `[` / `]`, a fade, a progress line, collage pages - the owner ruled a
fade transition, D-133, so the REJECT below holds for the other effects only);
MISSING batch (v0.6 single convert / resize, v0.7 CLI batch convert / resize / compress;
pattern rename POST-1.0). PROPOSED: KEEP the slideshow minimal; ADD v0.7 batch as CLI verbs
only; REJECT transitions and EXE / SCR / MP4 export.

## 6. Formats via plugins
Core (no plugin): JPEG, PNG, GIF incl. animated, TIFF incl. multipage, BMP and the common
Windows set; PDF read / write only via plugin [https://www.irfanview.com/main_formats.htm,
accessed 2026-08-29]. Plugin pack on 2026-08-29 [https://www.irfanview.com/plugins.htm,
accessed 2026-08-29]: JPEG_XL 4.75.1 "read/write JPEG-XL files", built on LibJXL 0.12.0;
AVIF 4.74 "read AVIF files"; WEBP 4.73 "read/write WEBP"; CamRAW 4.75 "read Digital Camera
RAW files (formats: DNG, EEF, NEF, ORF, RAF, MRW, DCR, SRF/ARW, PEF)", credits LibRaw
0.22.2; FORMATS 4.74 "read some rare image formats"; JPG_TRANSFORM 4.75 lossless JPG ops;
LCMS 4.74; EFFECTS, PAINT, PSHOST (8BF filters), SLIDESHOW, VIDEO, EMAIL, OCR. CamRAW
provenance: 4.57 "New Camera RAW PlugIn (based on LibRAW, thanks to Alex Tutubalin)"
[https://www.irfanview.com/history_old.htm, accessed 2026-08-29] - same library XnViewMP
bundles (LibRaw 0.22.1 there). Timeline: WebP animated 4.51; HEIF 4.52 "Support for HEIF
format (with installed HEVC extensions/codec)" - the FAQ's answer is "You must install the
HEVC extension/codec" from the Microsoft Store or a third-party codec
[https://www.irfanview.com/faq.htm#PAGE7, accessed 2026-08-29]; JXL 4.59 "Support for JXL
format (JPEG XL, reading and saving; PlugIn)"; AVIF 4.65 "New PlugIn for AVIF format"; PNG
eXIf chunk 4.75 [history_old.htm; main_history.htm, accessed 2026-08-29]. RAW speed ladder:
"This depends which RAW plugin options are used in 'Properties->PlugIns'. The preview option
is the fastest, Half-size is fast and if both are deactivated: the full RAW image is loaded
=> very slow" [https://www.irfanview.com/faq.htm#PAGE7, accessed 2026-08-29]. blik: HAVE
JPEG, PNG, GIF, WebP, AVIF / HEIF (libheif feature, no OS codec dependency), SVG; MISSING
JXL (v0.9, jxl-oxide), RAW (v0.9 EMBEDDED PREVIEW FIRST behind spike S7; full decode
post-1.0 behind the decoder trait), TIFF beyond the image crate, PSD, EXR. PROPOSED: ADD
v0.9 JXL as ruled; ADD v0.9 RAW embedded-preview-first as ruled (IrfanView's preview / half
/ full ladder is the same trade-off, and its FAQ says preview is what makes RAW usable);
REJECT OS-codec dependencies (HEVC store extension) - a libheif feature flag is the right
shape.

## 7. Color management
Off by default and plugin-gated: the LCMS plugin "allows IrfanView to use color management"
[https://www.irfanview.com/plugins.htm, accessed 2026-08-29]. History: 4.10 "Support for
embedded color profiles in JPG/TIF (Properties->Viewing) LCMS PlugIn, thanks to Marti
Maria", 4.25 "New Color Management options in Properties->Viewing (new LCMS PlugIn needed)"
[https://www.irfanview.com/history_old.htm, accessed 2026-08-29; the third-party changelog
copy https://raw.githubusercontent.com/cpiger/tools/master/IrfanView/i_changes.txt agrees on
both versions, accessed 2026-08-29]. The FAQ's only mention is that Color Management can
make JPG loading slow [faq.htm#PAGE15, accessed 2026-08-29]. Monitor profile: no vendor page
describes it; a third-party guide documents the dialog - "Enable color management, set
display/output color profile (plugin)" under the View properties, with a radio "'Current
monitor profile' will normally be selected to use the profile that is the default for the
operating system" and an alternative field "'Custom ICC/ICM RGB profile file'"
[https://archivehistory.jeksite.org/chapters/appendixa.htm (Jim Kennedy, "Practical Color
Management", 2013-12-29), accessed 2026-08-29]. So the output stage is the Windows default
monitor profile or a hand-picked file, both behind the plugin. blik: MISSING (v0.9: embedded
ICC -> sRGB via moxcms, untagged = sRGB). PROPOSED: ADD v0.9 as ruled; the monitor /
display-profile output stage is not in the v0.9 ruling - PROPOSED POST-1.0 (IrfanView shows
even the reference "light" viewer ships it off and plugin-gated).

## 8. What does NOT exist
Ratings / stars / labels: no hotkey, no FAQ entry; the only per-file mark is the transient X
tag (sec 2) [hotkeys; faq.htm#PAGE9, accessed 2026-08-29]. Compare: "New File menu: Compare
current image with another image" in 4.60 - a two-image dialog, no synced tiles described
[history_old.htm, accessed 2026-08-29]. No catalog / database; no XMP sidecar writing (EXIF
/ IPTC dialogs only: E, Ctrl+I) [hotkeys, accessed 2026-08-29]. No file-operation undo (sec
2). Folder tree only inside the Thumbnails window, never beside the viewer (sec 4). No
thumbnail cache (sec 4). No native Linux (sec 9). No user-rebindable keys anywhere in the
help (the hotkey list is fixed; only external-editor slots and INI options vary) [hotkeys;
hlp_command_line.htm, accessed 2026-08-29]. blik: HAVE marks (`m` toggle / shift+m clear),
file-op undo (`u`), TOML `[keys]` rebinding; MISSING compare (v0.9: 2-up linked zoom / pan,
active + reference pane; N<=4 tiles post-1.0), persistent flags / ratings (POST-1.0).
PROPOSED: KEEP the rulings - IrfanView confirms a viewer can be beloved for 30 years without
ratings or compare, so neither belongs before the v0.5-v0.8 cull / tree work.

## 9. Linux status: Wine only
Vendor: "There is no native-Linux version of IrfanView. However, you can use IrfanView in
conjunction with Linux programs like WINE, Windows Linux emulators and Linux-based virtual
machines. Take the ZIP version of IrfanView and unzip it or copy your existing Windows
IrfanView folder to Linux. This is easier because the installer may need additional Windows
DLLs to run" [https://www.irfanview.com/faq.htm#PAGE15, accessed 2026-08-29]. Third-party
recipes agree on the one dependency: "IrfanView requires MFC42, install by: winetricks
mfc42", then run the x64 setup under wine [https://www.scivision.dev/irfanview-linux-wine/
(2019-01-12), accessed 2026-08-29]; a 2016 install needed winetricks mfc42 plus copying a
full Windows install folder for plugins, and quoted AppDB tests rated Platinum for 4.40 x64
on Ubuntu 14.04 and 4.41 x64 on Linux Mint 17.3
[https://raywoodcockslatest.wordpress.com/2016/04/15/irfanview-wine/, accessed 2026-08-29].
Not readable: the AppDB entry
(https://appdb.winehq.org/objectManager.php?sClass=version&iId=7834) served only a bot-check
page on 2026-08-29, so its CURRENT rating is not recorded here; the 2025 WineHQ thread "Wine
staging 10.11 and Irfanviev" (https://forum.winehq.org/viewtopic.php?p=148028) was 403 to
every fetch - the search-engine snippet says double-clicking an image gave "unknown format /
empty or damaged" while File > Open worked; snippet-level evidence only. Wikipedia: older
versions "can also be run in Linux under Wine" and "in macOS using WineBottler"
[https://en.wikipedia.org/wiki/IrfanView, accessed 2026-08-29]. blik: HAVE native Linux /
Wayland (egui / wgpu, app_id `blik`). PROPOSED: KEEP; nothing to take. IrfanView is not
benchmarkable next to the native seven in BENCHMARKS.md and stays a behaviour reference.

## 10. Command line + INI (the scriptable half)
Options are lower-case only ("Only lower case options are supported")
[https://raw.githubusercontent.com/cpiger/tools/master/IrfanView/i_options.txt (third-party
copy of the shipped options.txt), accessed 2026-08-29]; the vendor help page lists the same
set [https://www.irfanview.net/help/guida/hlp_command_line.htm, accessed 2026-08-29] - all
quotes below from that page. Viewer control: /one "force 'Only one instance'", /fs "force
Full Screen display", /bf "force 'Fit images to desktop' display option", /hide=X "hide
toolbar, status bar, menu and/or caption of the main window", /pos=(x,y),
/display=(x,y,w,h,zoom,sX,sY) "set position, size, zoom and scroll position of the IrfanView
window and image", /title=text, /page=X, /filepattern="x" "browse only specific files",
/thumbs "open Thumbnails window", /killmesoftly "close all IrfanView instances", /cmdexit
"close current IrfanView after command line processing". Slideshow: /slideshow=txtfile or
/slideshow=folder, /reloadonloop, /closeslideshow "close slideshow and close IrfanView after
the last image", /filelist=txtfile "use filenames from 'txtfile' as input",
/file=filename(s), /monitor=X, /window=(x,y,w,h), /clearmonitors (EXE slideshows). Convert
pipeline (headless): /convert=filename "save/convert input image(s)/file(s) to 'filename'
and CLOSE IrfanView", /makecopy, /resize=(w,h), /resize_long=X, /resize_short=X, /resample,
/aspectratio, /crop=(x,y,w,h,C), /rotate_r, /rotate_l, /hflip, /vflip, /gray, /invert,
/bpp=BitsPerPixel, /jpgq=X, /tifc=X, /sharpen=X, /contrast=X, /bright=X, /gamma=X,
/effect=(X,p1,p2), /advancedbatch "apply Advanced Batch Dialog options to image (from INI
file)", /jpg_rotate=(options) "JPG lossless rotation", /silent "don't show error messages
for command line read/save errors". Info / multipage / misc: /info=txtfile "write image
infos to 'txtfile'" with /fullinfo (EXIF, IPTC, comment) or /shortinfo (index + name),
/extract=(folder,ext), /append=tiffile, /multitif=(tif,files), /multipdf=(pdf,files),
/panorama=(X,files), /capture=X, /print, /wall=X, /clipcopy, /clippaste, /dpi=(x,y), /scan,
/scanhidden, /batchscan, /hotfolder="folder", /import_pal, /export_pal,
/transpcolor=(r,g,b). INI: one file holds all settings, "see the path/filename in:
Properties->Start/Exit tab"; 32-bit uses "i_view32.ini", 64-bit "i_view64.ini"
[https://www.irfanview.com/faq.htm#PAGE2, accessed 2026-08-29]; /ini "use the Windows folder
for INI/LST files (read/save)" or /ini="Folder" [hlp_command_line.htm, accessed 2026-08-29];
a read-only INI is the FAQ's first answer to "won't save settings" ("put the INI file into
the App-Data folder"; "You can also redirect the INI file to another folder")
[faq.htm#PAGE3, accessed 2026-08-29]; per-user INIs on a shared install are a separate FAQ
entry [faq.htm#PAGE11, accessed 2026-08-29]. blik: HAVE `blik FILE|DIR`, `--single`,
`--grid`, `--verbose` (prints `first-paint unix_ms=`), `--selftest-cull`,
`--selftest-thumbs`, `--help`; TOML config at $XDG_CONFIG_HOME/blik/config.toml with `blik
init`; MISSING batch verbs (v0.7 CLI convert / resize / compress), IPC / hooks (O-3,
POST-1.0), thumb-to-file `--print` verb (TUI re-scope, POST-1.0). PROPOSED: ADD v0.7 batch
as ruled, modelled on the /convert + /resize_long + /jpgq + /silent + /makecopy quartet (the
operations people actually script); ADD an `/info`-style `--print` of fields to stdout with
the POST-1.0 TUI re-scope; REJECT a slideshow-from-txtfile mode and every Windows-shell item
(/wall, /scan, /hotfolder, /clip*).

## Top 3 to steal (mechanism, not code)
1. F7 / F8 = "a preset folder means no dialog, ever; otherwise pick from a remembered list",
   then auto-jump to the next image (sec 3): this is exactly blik's slot semantics, and the
   remembered list is the v0.5 set-target picker (recent target list).
2. Companion files travel with the image, defined as "same base filename" (sec 2,
   Properties > File Handling): the simplest rule for blik's PLANNED v0.5-v0.8 companion
   handling.
3. The headless convert pipeline with a copy-not-overwrite switch (sec 10: /convert,
/resize_long, /jpgq, /makecopy, /silent): the shape of blik's v0.7 CLI batch verbs.
Runner-up: fullscreen with its own fit default (sec 2: digits 1-6 inside fullscreen, fit
toggles outside) - already ruled into v0.8.

## Reject / overkill for blik
Runtime DLL plugins, Microsoft-Store HEVC codec dependency, EXE / SCR / MP4 slideshow export
and transition effects, paint / effects / 8BF filters, scanner / TWAIN, email / wallpaper /
OCR / Google Earth, 32-bit 1.3 GB image cap, thumbnails-without-a-cache,
EXIF-thumb-OR-real-thumb toggle (blik does both in sequence), digit keys as fit modes
(blik's digits are cull slots), fixed non-rebindable hotkeys, Windows-only Win32 + Wine.

## Round 2 (2026-11-14, T-089): the five techniques as the vendor's pages describe them
Behaviour only (D-159: proprietary, Irfan Skiljan; no code to read, the binary not run). Sources,
all accessed 2026-11-14: https://www.irfanview.com/main_history.htm (newest 4.76, 2026-09-18),
https://www.irfanview.com/plugins.htm (PlugIns 4.76), https://www.irfanview.com/faq.htm.
- **Big JPEG:** the pages name no scaled decode and no progressive display; the FAQ's only JPEG
  speed answer is to turn off Quant-Smooth or colour management [faq.htm#PAGE14]. Very large
  pictures need the 64-bit build (section 1).
- **JPEG XL and WebP:** both through PlugIns: JPEG_XL 4.76.2 "Updated with LibJXL 0.13.0 (Brotli
  1.2.1 ...)", WEBP 4.76 "read/write WEBP" (no library named); AVIF 4.76.1 "Improved ICC support",
  and 4.76's history line "Support for animated AVIF files" [plugins.htm; main_history.htm].
- **Tall pictures and tiles:** nothing on the pages.
- **Archives:** no archive PlugIn is listed [plugins.htm], and the FAQ has none [faq.htm].
- **The first paint:** nothing beyond the vendor's "fast" claims (section 1); no read-ahead in the
  FAQ [faq.htm].
- Findings for blik: none (no mechanism is documented to compare against).
