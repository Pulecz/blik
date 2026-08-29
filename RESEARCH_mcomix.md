# RESEARCH: mcomix

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last verified: 2026-08-29. Changelog: 2026-08-29 written; 2026-08-29 unfrozen (rule change).
Source: reference/mcomix/ (behavior + ideas only) - shallow clone of https://git.code.sf.net/p/mcomix/git at 7591c88 (2026-08-24).
License: GPL-2.0-or-later (confirmed at reference/mcomix/COPYING:1-2 "GNU General Public License ... gpl-2.0"; pyproject.toml:21 classifier "GPLv2"; AUR mcomix tags GPL-2.0-or-later [aur.archlinux.org/rpc/v5/info?arg[]=mcomix, accessed 2026-08-29]) - described behavior only, no code copied.
Lang: Python >= 3.7 + GTK 3 through PyGObject, pycairo, Pillow [pyproject.toml:15,32-36; mcomix/run.py:111]; ~20.8k lines of .py [wc over mcomix/]. Wayland: a GTK 3 client, so native through GDK's wayland backend in principle; UNVERIFIED for mcomix itself - the tree has no wayland-specific code (grep for wayland/GDK_BACKEND is empty).
Identity: a comic/manga viewer (fork of Comix) that opens folders AND archives as page sequences, with double-page + manga modes and an sqlite "library" of books [README.md:5-10]. Last release 3.2.0 on 2026-08-20 [ChangeLog.md:1-2]; tree is 3.2.1-dev0 [mcomix/constants.py:11]; self-classified "Development Status :: 6 - Mature" [pyproject.toml:21]; AUR mcomix 3.2.0-1 updated 2026-08-21 [aur rpc, accessed 2026-08-29]; not in the Arch official repos [pacman -Ss ^mcomix$ empty]. Maintenance: alive but slow - 3.1.0 2024-01-21, 3.1.1 2025-09-06, 3.2.0 2026-08-20 [ChangeLog.md:1-28].

## 1. Archive reading - which libraries
- Format table: ZIP (zip/cbz), RAR (rar/cbr), TAR (tar/gz/bz2/cbt), 7z (7z/cb7/xz/lzma), LHA, PDF (pdf/cbp), MobiPocket (azw3) [mcomix/constants.py:87-107]; mime and extension both matched [mcomix/archive_tools.py:102-125].
- Handler priority per format [mcomix/archive_tools.py:26-72]: ZIP -> Python's zipfile (in-process) [mcomix/archive/zip.py:6,28]; a zip whose members use anything but stored/deflate is re-routed to an EXTERNAL tool, 7z preferred over unzip [mcomix/archive/zip.py:15-22; archive_tools.py:32-36]. TAR/GZIP/BZIP2 -> tarfile in-process [archive/tar.py:6]; XZ -> the 7z executable [archive_tools.py:46-48]. RAR -> libunrar via ctypes first [archive/rar.py:3-4,20-21], then the unrar/rar executable (unrar-free is explicitly rejected) [archive/rar_external.py:173-192], then 7z as last resort [archive_tools.py:50-54]. 7z -> the 7z executable only [archive/sevenzip_external.py:19-20]. PDF -> PyMuPDF (fitz) in-process [archive/pdf_multi.py:40-60], else mutool/mudraw rendering pages at 288 dpi default, 720 max [archive/pdf_external.py:31-37,75-115; constants.py:112-114].
- External tools are probed once (first use) and unavailable handlers are skipped [archive_tools.py:73-85]; extraction pipes the member through stdout (`unrar p -inul`, `7z x -so`) [archive/rar_external.py:50-51; archive/sevenzip_external.py:51-52].
- Archive-in-archive is flattened transparently (RecursiveArchive re-dispatches members that are archives) [mcomix/archive/archive_recursive.py:3,11-27]. Encrypted archives prompt for a password [archive/archive_base.py:118-131; archive/password.py:8].
- blik: MISSING (no archive support; DESIGN sec 5 "Archive viewing" is MAYBE). PROPOSED: ADD zip/tar as virtual nodes per the existing DESIGN line; REJECT the external-process backends (unrar is non-free, 7z/mutool are fat runtime deps) - cbr/cb7/pdf stay DEFER.

## 2. Extraction strategy - temp dir, not in-memory
- Every archive is extracted to a `mkdtemp('mcomix.')` directory; the page list is the list of paths inside it; the dir is deleted on a thread at close [mcomix/file_handler.py:280-285,303,222-224]. There is no in-memory member path at all - a page IS a temp file.
- One extractor worker thread; non-solid archives extract member by member in queue order; solid rar/7z (a flag parsed from the listing) extract EVERYTHING in one pass before any page is usable [mcomix/archive_extractor.py:123-144; archive/rar_external.py:56-88; archive/sevenzip_external.py:59-96]. `max extract threads` default 1, concurrency only for non-solid + backends that allow it [mcomix/preferences.py:103; archive_extractor.py:124-127].
- Order: on open the last-read page is bumped toward the front of the queue [file_handler.py:160-177]; the image handler then asks for a window around the cursor in the order current(+partner) -> next -> previous, window size = `max pages to cache` (default 7; 0 = current only; -1 = 10 and keep all) [mcomix/image_handler.py:445-470; preferences.py:85]; those names are moved to the head of the extractor queue [file_handler.py:614-627]. The MAIN thread blocks on a condition until the current page's file exists [file_handler.py:597-611; image_handler.py:423-425].
- Decoded-page cache: dict index -> GdkPixbuf, trimmed to the wanted window each page change, filled by one decode thread [image_handler.py:35-36,49-51,111-136; mcomix/worker_thread.py:10-24].
- blik: HAVE the equivalent for folders (prefetch window + handoff, DESIGN sec 5 "Open-to-pixels"). PROPOSED: REJECT temp-dir extraction (blik's Decoder takes bytes and zip is random-access, so no disk round trip); ADD the "extract in viewing order, last-read first" queue idea when archives land.

## 3. Double-page + manga (right-to-left)
- `d` toggles double page, `m` toggles manga [mcomix/event.py:150-152,176-178]. Manga swaps the draw order of the two pixbufs and the meaning of left/right navigation [mcomix/main.py:399,547,991; image_handler.py:102].
- "Virtual double page": in double mode a page is shown ALONE when (a) it is page 1 of an ARCHIVE (a cover - folders are not treated so) or (b) either page of the pair is wider than tall after EXIF rotation; both rules are bits of one preference [image_handler.py:150-183; preferences.py:41; constants.py:76]. Never double on the last page [main.py:912-917]. `double page autoresize` picks how two different-sized pages are matched [preferences.py:114].
- Page keys: PageDown flips 1 or 2 pages depending on mode, Ctrl+PageDown always one, Shift = ten [event.py:62-85].
- blik: MISSING. PROPOSED: DEFER - two-up is the seed of the COMPARE view in the criteria list, and "wide page or cover stands alone" is the rule to lift when it lands. REJECT manga RTL (no photo-cull use).

## 4. Fit modes / zoom / scroll
- Modes: best fit `b`, width `w`, height `h`, size `s` (fit into a configured pixel bound, separate bounds for wide pages since 3.1.0), manual `a`; `y` = allow upscaling ("stretch"); zoom +/-/Ctrl+0 [event.py:155-205; mcomix/zoom.py:26-52,151-172; ChangeLog.md:37-40].
- Fit is computed over the UNION size of the 1-2 displayed pages along a distribution axis, so a pair of different-sized pages is scaled to a common height and their combined width is what fits [zoom.py:53-130; mcomix/layout.py:11-66].
- Rotate `r`/Shift+`r`; `k` keeps the transform across pages; auto-rotate from EXIF on by default, plus an auto-rotate-by-aspect option [event.py:208-214; preferences.py:73-74].
- Arrows scroll; Space = "smart scroll" that walks the page in reading order by a window percentage and flips at the bottom [event.py:378-395,668-672; preferences.py:53-55]. Lens magnifier `l` [event.py:190-192; mcomix/lens.py:1]; brightness/contrast/saturation/negate enhance dialog [mcomix/image_tools.py:460; ChangeLog.md:33-36].
- All scaling is CPU GdkPixbuf interpolation, nearest when a threshold is passed [image_tools.py:87-132]; no GPU path. Color management: none found (no lcms/ICC in the tree) - UNVERIFIED. Idle CPU: UNVERIFIED (not run).
- blik: HAVE fit/fill/width/height/actual + cycle. PROPOSED: DEFER union-fit with compare; REJECT smart-scroll (comic reading, not photo riffling).

## 5. Keyboard model
- Actions are registered by name with a LIST of default GTK accelerators; the registry asserts unknown names; user edits persist in keybindings.conf (JSON) via a keybindings editor dialog [mcomix/keybindings.py:39-45,152-175,199-208,275-289; constants.py:23; mcomix/keybindings_editor.py].
- Digits 1-9 run user-defined EXTERNAL commands with %-tokens for file / archive / directory paths [event.py:398-401; mcomix/openwith.py:192-247]. Tab = OSD info panel, `i` hides all chrome, `f`/F11 fullscreen, F9 thumbnail sidebar, Delete deletes, Ctrl+Shift+N/P jumps to the next/previous archive, Ctrl+S slideshow [event.py:274-276,340-394].
- blik: HAVE (TOML keymap, multi-key). PROPOSED: REJECT digits-as-commands (blik's 1-9 are LOCKED cull slots); the %-token exec idea is already PLANNED ("exec argv vectors", DESIGN sec 5 File ops) - nothing new.

## 6. Library / bookmarks / resume
- sqlite `library.db`, schema version 7: `book` (path UNIQUE, pages, format, size, added), nested `collection` (supercollection), `contain`, `watchlist` (path + recursive -> auto-import new books), `recent` (book, page, time_set), `info` [mcomix/library/backend.py:1,36,631-670; constants.py:19]. Covers cached under `library_covers/` [constants.py:21].
- Resume: the `recent` row holds the last page; on open a "Continue reading from page N?" prompt (rememberable) [file_handler.py:353-370; mcomix/last_read_page.py:56-78]; legacy lastreadpage.db is migrated in [last_read_page.py:157-198].
- Bookmarks: a pickle file holding name/path/page/pages/type/date [mcomix/bookmark_backend.py:4,50-53; constants.py:25]. Preferences are JSON (a pickle fallback remains) [constants.py:22-28].
- blik: PARTIAL (resume-last-session and collections are PLANNED on the opt-in SQLite, O-5). PROPOSED: REJECT a book library (DAM-shaped) and pickle state; the per-file "last position" row is the same thing blik plans.

## 7. Thumbnails + cache
- Freedesktop-style: PNG at $XDG_CACHE_HOME/thumbnails/normal/<md5(file URI)>.png with Thumb::URI / MTime / Size / Mimetype / Image::Width / Height tEXt keys, mtime-validated on reuse [mcomix/thumbnail_tools.py:150-152,185-200,227-265; mcomix/tools.py:117-131]; 3.2.0 moved this back from ~/.thumbnails [ChangeLog.md:11-16].
- Thumb size = the `thumbnail size` preference, default 80 px [preferences.py:45; thumbnail_tools.py:80-82] - yet written into the `normal/` bucket (the spec's 128 px bucket): my reading is that other spec readers may pick up an 80 px file as a "normal" thumb. Flagged, not tested.
- Archive thumbnails extract ONLY the guessed cover (a filename heuristic over the listing) into a tmp dir [thumbnail_tools.py:118-150,268-270]. Thumbnailing can run on an ad-hoc thread per file [thumbnail_tools.py:91-96].
- The F9 sidebar is a GTK TreeView holding a row per page, filled as pages become available - no visible-window virtualization seen [mcomix/thumbbar.py:14,155-190,271-273]; UNVERIFIED behavior on thousand-page archives.
- blik: PARTIAL (in-memory byte-budget thumbs BUILT; the on-disk freedesktop cache is PLANNED, O-4). PROPOSED: ADD cover-only thumbs for archive nodes; when O-4 lands write 128 px into normal/ and 256 px into large/ - mcomix's 80-in-normal is the anti-pattern.

## 8. Image formats / animation
- Two decoders, GdkPixbuf first then Pillow; the supported set is the UNION of GdkPixbuf's installed loaders and Pillow's registered formats computed at startup (MPEG/PDF removed) - there is no explicit format list, so JXL/AVIF/HEIF depend on which gdk-pixbuf loaders / Pillow plugins the distro installed [image_tools.py:345-370,654-716]. UNVERIFIED which exotic formats work on Arch.
- Animation via GdkPixbuf.PixbufAnimation when `animation mode` is on [image_tools.py:354-356; preferences.py:113]. No RAW.
- blik: HAVE (explicit image / resvg / libheif decoders, GIF+WebP animation). PROPOSED: REJECT the dual-decoder union (blik's ordered-fallback probe is the deliberate version).

## 9. Misc
- Sort orders name / path / size / mtime / literal / GLib collate (new in 3.2.0) [constants.py:80; ChangeLog.md:17-18]. Next/previous archive or directory at the ends, with "open first file in previous" preferences [file_handler.py:458-556; preferences.py:21-22]. A Packer writes selected images into a NEW zip (comic editing) [mcomix/archive_packer.py:1-12]. Comment files (txt/nfo/xml) inside archives are shown in a dialog [constants.py:85; file_handler.py:308-314,404-421].
- blik: HAVE sort name/mtime/size; next_dir/prev_dir PLANNED. REJECT pack-to-zip and comment files.

## Architecture notes (mechanism only)
- Three actors: FileHandler owns "what is open", the tmp dir, the extractor and the wait condition [file_handler.py:31-73]; ImageHandler owns the page index, the pixbuf cache and the priority orders [image_handler.py:18-54]; Extractor is one worker thread + a set of extracted names + a condition it notifies per file [archive_extractor.py:16-60,164-169]. Flow: list members -> extract to tmp -> file_available -> decode into the cache -> FiniteLayout distributes 1-2 boxes along an axis -> draw [layout.py:11-66].
- Everything is path-based, which is why any decoder works unchanged on archive pages; the price is disk churn per archive and a full-extract stall on solid rar/7z [archive_extractor.py:129-142].

## Top 3 to steal (mechanism, not code)
1. Extraction order = viewing order: cursor first, next before previous, last-read page bumped ahead at open, queue re-prioritized on every page change [file_handler.py:171-177,614-627; image_handler.py:463-470].
2. "Cover or wide page stands alone" rule for a two-up view, with the cover rule gated on archives only [image_handler.py:150-183].
3. Cover-only extraction for archive thumbnails plus the full tEXt key set for freedesktop thumbs [thumbnail_tools.py:118-150,185-200].

## Reject / overkill for blik
- Temp-dir extraction; external unrar / 7z / mutool processes; sqlite book library + watchlist; pickle bookmarks; GdkPixbuf + Pillow union; smart-scroll; manga RTL; the zip packer; digits bound to external commands; the non-virtualized thumbnail sidebar.
