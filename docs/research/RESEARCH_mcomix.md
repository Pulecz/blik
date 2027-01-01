# RESEARCH: mcomix

> D-159 (2026-10-13): blik is GPL-3.0-or-later (D-129), so this file's "behavior + ideas
> only" guard is superseded where the licence named below allows code reuse: MIT, BSD,
> Apache-2.0, MPL-2.0, LGPL and GPL-2.0-or-later / GPL-3.0-or-later code may be copied with
> its notices; GPL-3.0-only code only per case with the owner. T-089 re-reads the code.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-11-14 (round 2 section, reference/mcomix 5b5850f). Changelog: 2026-11-14
round 2 (T-089): archives, the decoders and the first paint read from the clone, the licence
from mcomix/__main__.py; 2026-11-07 books in a folder's list, Enter opens, alt+Up back
(T-182, journal 0238); 2026-11-06 archive viewing flipped to PARTIAL (T-086, journal 0237);
2026-11-05 sec 3 re-read at 5b5850f (unchanged rules, manga stored as the next books'
default); 2026-10-08 on-disk thumbnail cache flipped to HAVE (T-015, journal 0095);
2026-09-01 natural sort flipped to HAVE (v0.5 default); 2026-08-29 written; 2026-08-29
unfrozen (rule change); 2026-08-29 verified pass (unverified claims resolved, blik status
refreshed). 2026-09-01 blik memory-budget / decode-to-fit lines superseded (v0.4.2, journal
0024). Source: reference/mcomix/ (behavior + ideas only) - shallow clone of
https://git.code.sf.net/p/mcomix/git at 7591c88 (2026-08-24). License: GPL-2.0-or-later
(confirmed at reference/mcomix/COPYING:1-2 "GNU General Public License ... gpl-2.0";
pyproject.toml:15 classifier "GPLv2"; AUR mcomix tags GPL-2.0-or-later
[aur.archlinux.org/rpc/v5/info?arg[]=mcomix, accessed 2026-08-29]) - described behavior
only, no code copied. Lang: Python >= 3.7 + GTK 3 through PyGObject, pycairo, Pillow
[pyproject.toml:11-25; mcomix/run.py:108-113]; ~20.8k lines of .py [wc over mcomix/].
Wayland: VERIFIED native-by-default, never executed here. The tree contains no
wayland/x11/GDK_BACKEND code at all (grep over *.py empty, 2026-08-29), so backend choice is
GDK's: GTK 3.24's backend table is tried in compiled order quartz, win32, wayland, x11,
broadway when GDK_BACKEND is unset
[https://gitlab.gnome.org/GNOME/gtk/-/raw/gtk-3-24/gdk/gdkdisplaymanager.c, accessed
2026-08-29; https://docs.gtk.org/gtk3/running.html, accessed 2026-08-29], and Arch's gtk3
3.24.52 links libwayland-client/-cursor/-egl [ldd /usr/lib/libgtk-3.so.0, 2026-08-29]. The
pyproject classifier "Environment :: X11 Applications :: GTK" [pyproject.toml:13] is a PyPI
category, not a backend choice. Identity: a comic/manga viewer (fork of Comix) that opens
folders AND archives as page sequences, with double-page + manga modes and an sqlite
"library" of books [README.md:5-10]. Last release 3.2.0 on 2026-08-20 [ChangeLog.md:1-2];
tree is 3.2.1-dev0 [mcomix/constants.py:11]; self-classified "Development Status :: 6 -
Mature" [pyproject.toml:12]; AUR mcomix 3.2.0-1 updated 2026-08-21 [aur rpc, accessed
2026-08-29]; not in the Arch official repos [pacman -Ss ^mcomix$ empty]. Maintenance: alive
but slow - 3.1.0 2024-01-21, 3.1.1 2025-09-06, 3.2.0 2026-08-20 [ChangeLog.md:1-28].

## 1. Archive reading - which libraries
- Format table: ZIP (zip/cbz), RAR (rar/cbr), TAR (tar/gz/bz2/cbt), 7z (7z/cb7/xz/lzma),
  LHA, PDF (pdf/cbp), MobiPocket (azw3) [mcomix/constants.py:87-107]; mime and extension
  both matched [mcomix/archive_tools.py:102-125].
- Handler priority per format [mcomix/archive_tools.py:26-72]: ZIP -> Python's zipfile
  (in-process) [mcomix/archive/zip.py:6,28]; a zip whose members use anything but
  stored/deflate is re-routed to an EXTERNAL tool, 7z preferred over unzip
  [mcomix/archive/zip.py:15-22; archive_tools.py:32-36]. TAR/GZIP/BZIP2 -> tarfile
  in-process [archive/tar.py:6]; XZ -> the 7z executable [archive_tools.py:46-48]. RAR ->
  libunrar via ctypes first [archive/rar.py:3-4,20-21], then the unrar/rar executable
  (unrar-free is explicitly rejected) [archive/rar_external.py:173-192], then 7z as last
  resort [archive_tools.py:50-54]. 7z -> the 7z executable only
  [archive/sevenzip_external.py:19-20]. PDF -> PyMuPDF (fitz) in-process
  [archive/pdf_multi.py:40-60], else mutool/mudraw rendering pages at 288 dpi default, 720
  max [archive/pdf_external.py:31-37,75-115; constants.py:112-114].
- External tools are probed once (first use) and unavailable handlers are skipped
  [archive_tools.py:73-85]; extraction pipes the member through stdout (`unrar p -inul`, `7z
  x -so`) [archive/rar_external.py:50-51; archive/sevenzip_external.py:51-52].
- Archive-in-archive is flattened transparently (RecursiveArchive re-dispatches members that
  are archives) [mcomix/archive/archive_recursive.py:3,11-27]. Encrypted archives prompt for
  a password [archive/archive_base.py:118-131; archive/password.py:8].
- blik: PARTIAL (0.6.65, T-086, T-182, DESIGN 26): `blik BOOK.cbz|cbr|cbt|cb7` opens a book's
  pictures through the system libarchive, format from the content, view-only; a folder's list
  holds books by their cover (Enter opens, alt+Up back, the cull keys move the book file), and
  Open opens one; encrypted books refused, never a password asked; no archive-in-archive; no
  book in the folder tree (D-237).
  Earlier: PROPOSED: POST-1.0 - zip/tar as virtual nodes with viewing-order extraction, per the
  ruling; REJECT the external-process backends (unrar is non-free, 7z/mutool are fat runtime
  deps) - cbr/cb7/pdf stay out.

## 2. Extraction strategy - temp dir, not in-memory
- Every archive is extracted to a `mkdtemp('mcomix.')` directory; the page list is the list
  of paths inside it; the dir is deleted on a thread at close
  [mcomix/file_handler.py:280-285,303,222-224]. There is no in-memory member path at all - a
  page IS a temp file.
- One extractor worker thread; non-solid archives extract member by member in queue order;
  solid rar/7z (a flag parsed from the listing) extract EVERYTHING in one pass before any
  page is usable [mcomix/archive_extractor.py:123-144; archive/rar_external.py:56-88;
  archive/sevenzip_external.py:59-96]. `max extract threads` default 1, concurrency only for
  non-solid + backends that allow it [mcomix/preferences.py:103;
  archive_extractor.py:124-127].
- Order: on open the last-read page is bumped toward the front of the queue
  [file_handler.py:160-177]; the image handler then asks for a window around the cursor in
  the order current(+partner) -> next -> previous, window size = `max pages to cache`
  (default 7; 0 = current only; -1 = 10 and keep all) [mcomix/image_handler.py:445-470;
  preferences.py:85]; those names are moved to the head of the extractor queue
  [file_handler.py:614-627]. The MAIN thread blocks on a condition until the current page's
  file exists [file_handler.py:597-611; image_handler.py:423-425].
- Decoded-page cache: dict index -> GdkPixbuf, trimmed to the wanted window each page
  change, filled by one decode thread [image_handler.py:35-36,49-51,111-136;
  mcomix/worker_thread.py:10-24].
- blik: HAVE the folder equivalent (v0.4.1 prefetch window radius 3, byte-bounded 512 MiB
  cache, in-flight handoff; radius derivation from `[perf] cache_mb` = v0.8). PROPOSED:
  REJECT temp-dir extraction (blik's Decoder takes bytes and zip is random-access, so no
  disk round trip); POST-1.0 - the "extract in viewing order, last-read first" queue when
  archives land. [2026-09-01 v0.4.2 SUPERSEDES the radius-3 / 512 MiB mechanism: `[perf]
  cache_mb` (default 256) caps the cache, the radius is derived 1..8 from it and the current
  entry's size, neighbours are cached at FIT size (fast_image_resize), full-res re-decoded
  on demand when zoomed past fit; headless --selftest RSS on the 16 MP folder 506 -> 150 MB,
  windowed numbers pending the next bench - journal 0024]

## 3. Double-page + manga (right-to-left)
- `d` toggles double page, `m` toggles manga [mcomix/event.py:150-152,176-178]. Manga swaps
  the draw order of the two pixbufs and the meaning of left/right navigation
  [mcomix/main.py:399,547,991; image_handler.py:102].
- "Virtual double page": in double mode a page is shown ALONE when (a) it is page 1 of an
  ARCHIVE (a cover - folders are not treated so) or (b) either page of the pair is wider
  than tall after EXIF rotation; both rules are bits of one preference
  [image_handler.py:150-183; preferences.py:41; constants.py:76]. Never double on the last
  page [main.py:912-917]. `double page autoresize` picks how two different-sized pages are
  matched [preferences.py:114].
- Page keys: PageDown flips 1 or 2 pages depending on mode, Ctrl+PageDown always one,
  Shift = ten [event.py:62-85].
- Re-read 2026-11-05 at 5b5850f (2026-09-25; T-087, T-088): the rules above hold
  [mcomix/image_handler.py:150-182 `get_virtual_double_page`]: page 1 alone only for an
  archive (`SHOW_DOUBLE_AS_ONE_TITLE`), a pair broken when either page is wider than tall
  after the EXIF turn (`SHOW_DOUBLE_AS_ONE_WIDE`), both on by default
  [preferences.py:41-42; constants.py:77], never a pair on the last page. Manga is one global
  switch: `m` toggles it and writes it as the default for every next book
  (`prefs['default manga mode']`, main.py:729-731), `--manga` turns it on for a start
  [run.py:59; main.py:159-160]; no per-archive memory. It swaps the two pages' order
  [image_tools.py:558] and the arrow and scroll directions [event.py:510-516, 644-645, 761-763].
- blik: MISSING (the v0.9 compare view is a 2-up of two arbitrary images with linked
  zoom/pan, active + reference pane - not a page pair; the archive "portrait pair /
  landscape alone" rule is ruled POST-1.0 with archive viewing). PROPOSED: POST-1.0 - lift
  the cover-alone + wide-alone rule, cover-rule gated on archives only; REJECT manga RTL (no
  photo-cull use).

## 4. Fit modes / zoom / scroll
- Modes: best fit `b`, width `w`, height `h`, size `s` (fit into a configured pixel bound,
  separate bounds for wide pages since 3.1.0), manual `a`; `y` = allow upscaling
  ("stretch"); zoom +/-/Ctrl+0 [event.py:155-205; mcomix/zoom.py:26-52,151-172;
  ChangeLog.md:37-40].
- Fit is computed over the UNION size of the 1-2 displayed pages along a distribution axis,
  so a pair of different-sized pages is scaled to a common height and their combined width
  is what fits [zoom.py:53-130; mcomix/layout.py:11-66].
- Rotate `r`/Shift+`r`; `k` keeps the transform across pages; auto-rotate from EXIF on by
  default, plus an auto-rotate-by-aspect option [event.py:208-214; preferences.py:73-74].
- Arrows scroll; Space = "smart scroll" that walks the page in reading order by a window
  percentage and flips at the bottom [event.py:378-395,668-672; preferences.py:53-55]. Lens
  magnifier `l` [event.py:190-192; mcomix/lens.py:1]; brightness/contrast/saturation/negate
  enhance dialog [mcomix/image_tools.py:460; ChangeLog.md:33-36].
- All scaling is CPU GdkPixbuf interpolation, nearest when a threshold is passed
  [image_tools.py:87-132]; no GPU path. Color management: VERIFIED absent - grep for lcms /
  ImageCms / icc_profile / color profile over mcomix/ finds only GdkPixbuf.Colorspace.RGB
  constructor constants [grep 2026-08-29; hits are Pixbuf.new(...) calls in thumbbar.py:254,
  image_tools.py:147,232,281,584 and similar]; embedded ICC is ignored, pixels are shown
  as-is. Idle CPU: not measured (mcomix is not installed on this box and the agent does not
  install packages); code-level, the viewer has no periodic tick - the only GLib timers are
  the slideshow interval [mcomix/slideshow.py:19], the OSD hide timeout [mcomix/osd.py:61]
  and a 2 s cursor-hide timer [mcomix/cursor_handler.py:74]; everything else is idle_add
  one-shots [grep timeout_add/idle_add over mcomix/, 2026-08-29].
- blik: HAVE (v0.4.1 fit/fill/actual/width/height + `0` / shift+0 cycle; rotate + EXIF
  orientation). PROPOSED: KEEP; union-fit belongs with the POST-1.0 page pairs, not with the
  v0.9 compare view (which links zoom/pan instead of sharing one fit box); REJECT
  smart-scroll (comic reading, not photo riffling); light color adjustments are ruled
  POST-1.0.

## 5. Keyboard model
- Actions are registered by name with a LIST of default GTK accelerators; the registry
  asserts unknown names; user edits persist in keybindings.conf (JSON) via a keybindings
  editor dialog [mcomix/keybindings.py:39-45,152-175,199-208,275-289; constants.py:23;
  mcomix/keybindings_editor.py].
- Digits 1-9 run user-defined EXTERNAL commands with %-tokens for file / archive / directory
  paths [event.py:398-401 (key_press_event dispatch); mcomix/openwith.py:192-247]. Tab = OSD
  info panel, `i` hides all chrome, `f`/F11 fullscreen, F9 thumbnail sidebar, Delete
  deletes, Ctrl+Shift+N/P jumps to the next/previous archive, Ctrl+S slideshow
  [event.py:274-276,340-394].
- blik: HAVE (v0.4.1 TOML `[keys]` tables rebind everything, typos warned, file-order
  application). PROPOSED: REJECT digits-as-commands (blik's bare 1-9 are the shipped cull
  slots); the %-token exec idea is the ruled POST-1.0 IPC/hooks (O-3) - nothing new here.

## 6. Library / bookmarks / resume
- sqlite `library.db`, schema version 7: `book` (path UNIQUE, pages, format, size, added),
  nested `collection` (supercollection), `contain`, `watchlist` (path + recursive ->
  auto-import new books), `recent` (book, page, time_set), `info`
  [mcomix/library/backend.py:1,36,631-670; constants.py:19]. Covers cached under
  `library_covers/` [constants.py:21].
- Resume: the `recent` row holds the last page; on open a "Continue reading from page N?"
  prompt (rememberable) [file_handler.py:353-370; mcomix/last_read_page.py:56-78]; legacy
  lastreadpage.db is migrated in [last_read_page.py:157-198].
- Bookmarks: a pickle file holding name/path/page/pages/type/date
  [mcomix/bookmark_backend.py:4,50-53; constants.py:25]. Preferences are JSON (a pickle
  fallback remains) [constants.py:22-28].
- blik: MISSING (resume last session + recent dirs are ruled v0.8; per-image view-state
  restore and collections are POST-1.0 on the opt-in O-5 SQLite). PROPOSED: KEEP those
  slices; REJECT a book library, the watchlist (a DAM shape) and pickle state; the `recent`
  row (path -> last position) is the same thing blik's v0.8 resume needs, and "ask before
  resuming, remember the answer" is the no-modal-friendly form only if the default is
  "resume silently".

## 7. Thumbnails + cache
- Freedesktop-style: PNG at $XDG_CACHE_HOME/thumbnails/normal/<md5(file URI)>.png with
  Thumb::URI / MTime / Size / Mimetype / Image::Width / Height tEXt keys, mtime-validated on
  reuse [mcomix/thumbnail_tools.py:150-152,185-200,227-265; mcomix/tools.py:117-131]; 3.2.0
  moved this back from ~/.thumbnails [ChangeLog.md:11-16].
- Thumb size = the `thumbnail size` preference, default 80 px [preferences.py:45;
  thumbnail_tools.py:80-82] - yet written into the `normal/` bucket (the spec's 128 px
  bucket): my reading is that other spec readers may pick up an 80 px file as a "normal"
  thumb. Flagged, not tested.
- Archive thumbnails extract ONLY the guessed cover (a filename heuristic over the listing)
  into a tmp dir [thumbnail_tools.py:118-150,268-270]. Thumbnailing can run on an ad-hoc
  thread per file [thumbnail_tools.py:91-96].
- The F9 sidebar: VERIFIED partially virtualized. The ListStore gets one row per page up
  front, all pointing at one shared filler pixbuf [mcomix/thumbbar.py:155-176]; the view is
  a ThumbnailTreeView whose draw handler asks the model for the VISIBLE range plus half a
  page ahead and behind, clears the worker queue and generates only those thumbnails
  (never-generated rows are re-queued on the next draw)
  [mcomix/thumbnail_view.py:51-84,121-135; thumbbar.py:41-46,271-273]. So thumbnail DECODE
  is visible-window-bounded; row allocation and generated pixbufs are not evicted (a
  thousand-page archive keeps every generated 80 px pixbuf in the store).
- blik: HAVE (v0.3 in-memory 256 MiB byte-budget thumb cache; the on-disk freedesktop
  cache since 0.6.24, T-015 / D-112, `[perf] thumb_cache`, off by default: 256 px into
  large/ with Thumb::URI / MTime / Size; normal/ is not written). PROPOSED: KEEP; mcomix's
  80-in-normal is the anti-pattern. POST-1.0: cover-only thumbs for archive nodes.

## 8. Image formats / animation
- Two decoders, GdkPixbuf first then Pillow; the supported set is the UNION of GdkPixbuf's
  installed loaders and Pillow's registered formats computed at startup (MPEG/PDF removed) -
  there is no explicit format list, so JXL/AVIF/HEIF depend on which gdk-pixbuf loaders /
  Pillow plugins the distro installed [image_tools.py:345-370,654-716]. VERIFIED on this
  Arch box (2026-08-29): gdk-pixbuf2 2.44.7 depends on glycin 2.1.5 and delegates to the
  installed glycin loaders (heif, image-rs, jxl, svg confs under
  /usr/share/glycin-loaders/2+/conf.d/), so GdkPixbuf.Pixbuf.get_formats() reports avif,
  heic, jxl, webp, svg, tiff, qoi, openexr, dds, tga, bmp, gif, ico, png, pnm, xbm, xpm,
  plus a `raw` entry whose backing is unclear (no glycin-raw conf is installed) [python
  GdkPixbuf.Pixbuf.get_formats(); pacman -Qi gdk-pixbuf2; ls
  /usr/share/glycin-loaders/2+/conf.d]; Pillow 12.3.0 adds AVIF, WebP, JPEG 2000, PSD, TIFF
  and no HEIF/JXL plugin (python-pillow-heif and pillow-jxl are not installed) [PIL.features
  / PIL.Image.OPEN, pacman -Q]. Net: on this distro mcomix would open JXL and HEIF through
  gdk-pixbuf -> glycin sandboxes, without knowing it.
- Animation via GdkPixbuf.PixbufAnimation when `animation mode` is on
  [image_tools.py:354-356; preferences.py:113]. No RAW handling of its own.
- blik: HAVE (v0.4.1 explicit image / resvg / libheif decoders, GIF + WebP animation;
  magic-byte sniff = v0.8; JXL/RAW = v0.9). PROPOSED: REJECT the dual-decoder union (blik's
  ordered-fallback probe is the deliberate version); the gdk-pixbuf-via-glycin fact is a
  data point for the Loupe file's sandbox discussion, not for blik's decoder.

## 9. Misc
- Sort orders name / path / size / mtime / literal / GLib collate (new in 3.2.0)
  [constants.py:80; ChangeLog.md:17-18]. Next/previous archive or directory at the ends,
  with "open first file in previous" preferences [file_handler.py:458-556;
  preferences.py:21-22]. A Packer writes selected images into a NEW zip (comic editing)
  [mcomix/archive_packer.py:1-12]. Comment files (txt/nfo/xml) inside archives are shown in
  a dialog [constants.py:85; file_handler.py:308-314,404-421].
- blik: HAVE sort name/mtime/size + reverse (natural = the v0.5 default, name = plain byte
  order); next_dir/prev_dir PARTIAL (listed PLANNED in the truth table with no slice).
  PROPOSED: KEEP; REJECT pack-to-zip and comment files; EXIF-date sort is POST-1.0.

## Architecture notes (mechanism only)
- Three actors: FileHandler owns "what is open", the tmp dir, the extractor and the wait
  condition [file_handler.py:31-73]; ImageHandler owns the page index, the pixbuf cache and
  the priority orders [image_handler.py:18-54]; Extractor is one worker thread + a set of
  extracted names + a condition it notifies per file [archive_extractor.py:16-60,164-169].
  Flow: list members -> extract to tmp -> file_available -> decode into the cache ->
  FiniteLayout distributes 1-2 boxes along an axis -> draw [layout.py:11-66].
- Everything is path-based, which is why any decoder works unchanged on archive pages; the
  price is disk churn per archive and a full-extract stall on solid rar/7z
  [archive_extractor.py:129-142].
- Thumbnail generation is draw-driven: the view's draw event computes the needed range and
  replaces the worker queue, so scrolling fast never queues off-screen work
  [thumbnail_view.py:51-84].

## Top 3 to steal (mechanism, not code)
1. Extraction order = viewing order: cursor first, next before previous, last-read page
   bumped ahead at open, queue re-prioritized on every page change
   [file_handler.py:171-177,614-627; image_handler.py:463-470]. (POST-1.0 archive slice.)
2. "Cover or wide page stands alone" rule for a two-up view, with the cover rule gated on
   archives only [image_handler.py:150-183]. (POST-1.0 archive slice.)
3. Cover-only extraction for archive thumbnails plus the full tEXt key set for freedesktop
   thumbs [thumbnail_tools.py:118-150,185-200]. (tEXt keys = v0.8 O-4; cover-only =
   POST-1.0.)

## Reject / overkill for blik
- Temp-dir extraction; external unrar / 7z / mutool processes; sqlite book library +
  watchlist; pickle bookmarks; GdkPixbuf + Pillow union; smart-scroll; manga RTL; the zip
  packer; digits bound to external commands; a thumbnail store that never evicts generated
  pixbufs.

## Round 2 (2026-11-14, T-089): archives first, then the decoders and the first paint
Source: reference/mcomix/ (HEAD 5b5850f, 2026-09-25; no newer commit on 2026-11-14). Licence
GPL-2.0-or-later: mcomix/__main__.py:4-8 ("either version 2 of the License, or (at your option)
any later version"), COPYING the GPL-2.0 text. Under D-159 the code may be copied with its notice.
Paths below are under mcomix/.
- **A book is extracted to a temporary folder** [file_handler.py:280 `tempfile.mkdtemp`, :272-316
  the open], page by page on a worker thread (archive_extractor.py:115-145), each page signalled
  as it is ready. blik reads pages from the book itself, nothing on disk (D-236).
- **Backends:** Python's zipfile and tarfile, `unrar`'s library, and the external `7z`, `rar` and
  `lha` programs [archive/zip.py, tar.py, rar.py, sevenzip_external.py, rar_external.py,
  lha_external.py]; one archive inside another through archive_recursive.py.
- **Solid archives in one pass** [archive_extractor.py:125-145: a solid book gets one thread and
  `_extract_all_files`, :171-192; archive/sevenzip_external.py:162-180 one `7z` run whose output is
  read entry by entry, skipping the unwanted; tar is always solid, tar.py:18-19]: the whole book
  is decoded once, in archive order. A non-solid book extracts file by file, up to `max extract
  threads` (preferences.py:103, default 1).
- **The shown page first** [file_handler.py:614-627 `_ask_for_files`: the pages asked for move to
  the front of the extract queue].
- **Pages decode at full size** [image_handler.py:65 `load_pixbuf`, image_tools.py:345-372: GdkPixbuf
  or Pillow]; only thumbnails decode scaled [thumbnail_tools.py:148, :162 `load_pixbuf_size`;
  image_tools.py:410 GdkPixbuf `new_from_file_at_size`, :413 Pillow's `draft`, the JPEG scaled
  decode]. JPEG XL and WebP only through the installed GdkPixbuf loaders or Pillow.
- **Pages kept around the shown one** [image_handler.py:111-137, preferences.py:85 `max pages to
  cache` 7].
- **Tiles:** none.
- Findings for blik: none new. mcomix's one-pass solid read is D-236's "unpacking the book to
  disk", not taken; blik's written limit (a solid LZMA1 7z late in the book) stays.
