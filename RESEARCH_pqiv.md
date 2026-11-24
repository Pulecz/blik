# RESEARCH: pqiv

> D-159 (2026-10-13): blik is GPL-3.0-or-later (D-129), so this file's "behavior + ideas
> only" guard is superseded where the licence named below allows code reuse: MIT, BSD,
> Apache-2.0, MPL-2.0, LGPL and GPL-2.0-or-later / GPL-3.0-or-later code may be copied with
> its notices; GPL-3.0-only code only per case with the owner. T-089 re-reads the code.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-11-14 (round 2 section, reference/pqiv 275c7c0). Changelog: 2026-11-24 the
folder watch flipped to HAVE (T-326); 2026-11-14 round 2 (T-089): the decoders, big
pictures, archives and the first paint read from the clone, the licence from its source;
2026-11-11 RAW previews flipped to HAVE (0.6.84, T-053, journal 0294); 2026-11-07 books in a
folder's list, Enter opens, alt+Up back (T-182, journal 0238); 2026-11-06 archive viewing
flipped to PARTIAL (T-086, journal 0237); 2026-09-01 [keys.tree] landed (v0.5); 2026-09-01
natural sort flipped to HAVE (v0.5 default); 2026-09-01 measured section replaced by the
published 2026-09-01 numbers (--browse); 2026-08-27 written; 2026-08-29 unfrozen (rule
change); 2026-08-29 refreshed (blik status vs v0.4.1 + rulings, citations re-checked,
measured section added). Source: reference/pqiv/ (behavior + ideas only). License:
GPL-3.0-or-later (confirmed). Lang: C/GTK3 (8325-line pqiv.c + backends/*.c + lib/).
Identity: a fast viewer whose spine is ONE sorted nav list that unifies loose files, archive
members, and PDF pages.

- Source read: `reference/pqiv/`, a 1-commit shallow clone at 275c7c0 (2026-01-24, "Fix for
  only build error with C23") from github.com/phillipberndt/pqiv; `PQIV_VERSION "2.13.3"`
  [pqiv.h:32]. Every `file:line` below was re-checked against that clone on 2026-08-29.
- Upstream state: MAINTAINED at a low rate. Releases (GitHub releases page, 2026-08-29):
  2.13.1 2024-03-11, 2.13.2 2024-10-31, 2.13.3 2024-11-14 ("backends now have a priority so
  more specialized or faster ones are preferred", ffmpeg 8 compat); post-release commits are
  build fixes (C23, 2026-01). Installed here: 2.13.3.

## Verdict legend
`blik: HAVE / PARTIAL / MISSING (evidence). PROPOSED: ADD <slice> | REJECT why | POST-1.0 |
KEEP` (slices per blik-truth.md).

---

## 1. Core model (the spine)
- One global sorted list, a BOSTree = "self-balancing order statistic tree"
  [lib/bostree.h:2] (the old note called it weight-balanced; the header says self-balancing
  order-statistic - index-by-rank is the point). Every viewable thing - filesystem file,
  archive member, PDF page, multi-frame - is a `file_t` node in this ONE tree; navigation is
  tree traversal, so "archive + filesystem unified" is not special-cased.
- TWO-PHASE lifecycle per node: `alloc_fn` (cheap: enumerate/expand, set metadata, NO
  pixels) vs `load_fn` (expensive: decode to a surface) vs `unload_fn` [pqiv.h:134-144];
  lazy, gated by `is_loaded` [pqiv.h:84] and a per-node `GMutex lock` [pqiv.h:101]. blik:
  MISSING as an explicit split (the decoder produces frames; the list holds paths; RAW
  embedded-preview-first [2026-11-11: built without the split, 0.6.84, T-053, journal 0294:
  the preview is read at decode] is the first feature that needs "cheap metadata now, pixels
  later"). PROPOSED: ADD v0.9 an enumerate/decode split inside the decoder trait (RAW
  preview + JXL land there); archive-as-nodes waits for the POST-1.0 archive/cbz feature.

## 2. Archive browsing (the cbz/comic feature)
- Two libarchive backends. `archive_cbx.c`: zip/rar/7zip/tar formats
  [backends/archive_cbx.c:42-47], the archive is opened FROM MEMORY (whole file slurped)
  [backends/archive_cbx.c:52], each entry becomes a new node named `<archive>#<entry>` for
  both display and sort names [backends/archive_cbx.c:80-83], and loading one member
  re-iterates the headers from the start until the name matches
  [backends/archive_cbx.c:49-56] -> O(N) per member, O(N^2) to page through a comic
  (libarchive is streaming, no random access). `archive.c`: generic + recursive - each entry
  is re-dispatched through the full backend matcher, so zip-in-zip / PDF-in-zip resolve
  [backends/archive.c:156,176]. Archives count as "logical directories" for next/prev-dir
  jumps, split on `/` or `#` [pqiv.1:456-461; pqiv.c:3344-3391]. blik: PARTIAL (0.6.65, T-086,
  T-182, DESIGN 26): a book on the command line or in a folder's list (its cover, Enter opens
  it, alt+Up back), its pages named `BOOK:PAGE`, view-only; no archive-in-archive, no next /
  previous book from inside one. Earlier: viewing ruled POST-1.0.
  PROPOSED: POST-1.0 - when it lands: virtual `<archive>#<entry>` nodes in the one list,
  zip/tar via Rust crates with random-access by index (fixes pqiv's O(N^2)), rar/7z behind a
  feature, no recursive archive-in-archive. REJECT whole-archive-in-RAM + linear rescan.

## 3. Loader backend model (vs blik's decoder)
- A backend is a struct of fn-pointers
  (alloc/free/load/unload/animation_initialize/animation_next_frame/ draw) plus a
  `GtkFileFilter` of handled types [pqiv.h:157-172]; dispatch = the first handler whose
  filter matches [pqiv.c:1525-1537], with a content sniff (`g_content_type_guess` on the
  first bytes) when the name does not match, and the explicit-argument fallback to
  `handler[0]` [pqiv.c:1600-1615]. Backends build as static objects or as `.so` plugins
  found on a search path [GNUmakefile:103-139; backends/shared-initializer.c]. Animation
  hooks return milliseconds to the next frame [pqiv.h:148-152]. 2.13.3 added backend
  priorities (release notes). blik: PARTIAL (fixed decoder set, animated GIF/WebP with frame
  step HAVE; magic-byte sniff v0.8). PROPOSED: ADD v0.8 extension-then-sniff first-match
  dispatch (ruled); ADD v0.9 the ms-to-next-frame animation hook shape if the decoder trait
  is (re)designed then. REJECT dlopen plugins (Cargo features
  + static dispatch); WASM plugins are ruled POST-1.0 anyway.

## 4. Montage (grid), follow mode, ingestion
- Montage is a compile-time optional mode [pqiv.c:375] and its own INPUT CONTEXT (`DEFAULT`
  vs `MONTAGE` binding tables) [pqiv.c:497-500]; `--auto-montage-mode` when >1 image
  [pqiv.c:439]; `--thumbnail-size WxH` [pqiv.c:469]; `--thumbnail-preload COUNT` preloads
  the adjacent N thumbs [pqiv.c:470]; `--thumbnail-persistence DIR` = the FREEDESKTOP cache:
  `$XDG_CACHE_HOME/thumbnails`, size levels normal/large/x-large/xx-large plus a private
  `x-pqiv` level, validated by the `Thumb::URI` + `Thumb::MTime` PNG chunks
  [lib/thumbnailcache.c:58,143-146,219-226]. FOLLOW MODE = vimium-style: `g` in montage
  overlays typed mnemonics from `asdfghjkl` on the visible thumbnails and typing a label
  jumps there [pqiv.c:511,625,658,6387-6505].
- Ingestion: `-` = an image on stdin [pqiv.c:1571-1578]; `--additional-from-stdin` reads
  names/dirs live [pqiv.c:416]; `output_file_list` action dumps the list to stdout
  [pqiv.c:700]; `--browse` = open a file and also load its whole directory [pqiv.c:449];
  `--watch-files on|off|changes-only` via GFileMonitor on files and directories
  [pqiv.c:475,1727,2513]. blik: grid HAVE (v0.3, own key context - `[keys]` tables per
  context, `[keys.tree]` since v0.5); adjacent thumb preload HAVE (visible-first worker
  pool); on-disk cache MISSING (O-4 v0.8); follow mode MISSING; `--browse` behaviour HAVE
  (`blik FILE` riffles the folder, `--single` opts out); stdin/list ingestion MISSING
  (POST-1.0); the folder watch HAVE (0.6.118, T-326; no reload of a changed file). PROPOSED:
  ADD v0.8 O-4 with the same freedesktop layout (confirmed twice now, feh + pqiv);
  follow-mode labels: POST-1.0 (not in any ruled slice; cheap and on-brand for keyboard
  culling - flag to the owner as a candidate to pull forward); stdin list +
  output-selection: POST-1.0 (the `--print` CLI verb); `--watch-files`: POST-1.0.

## 5. Config + action model (confirms O-1)
- Actions: a flat enum of 70 actions `ACTION_NOP .. ACTION_CLEAR_MARKS` [pqiv.h:224-295]
  (the old note said ~90; count is 70) with a typed parameter descriptor per action
  (NONE/INT/DOUBLE/CHARPTR/2SHORT) [pqiv.c:667-739]; actions are QUEUED on the main loop
  [pqiv.c:653,813]; the SAME set drives keys, `--action`, config, `--actions-from-stdin`
  remote control [pqiv.c:436] and `--bind-key` / the `bind_key(...)` action for runtime
  rebinding [pqiv.c:444,706].
- Key bindings: per-CONTEXT hash from a packed (mouse-bit, modifier state, keycode) value
  [pqiv.c:495-497,647] to a `key_binding` that chains `next_action` (MULTIPLE actions per
  key) and `next_key_bindings` (key SEQUENCES) [pqiv.c:639-647], with a 0.5 s keyboard
  timeout [pqiv.c:333,717]. Config = `pqivrc` with a hand-rolled binding mini-language,
  searched in `$XDG_CONFIG_HOME/pqivrc`, `~/.config/pqivrc`, `~/.pqivrc`,
  `$XDG_CONFIG_DIRS/pqivrc`, `/etc/pqivrc` [pqiv.c:1291-1307].
- Marks: per-file `marked` flag [pqiv.h:110-112], `o` toggles in both contexts
  [pqiv.c:564,620]; `hardlink_current_image` hardlinks-or-copies into `./.pqiv-select/`
  [pqiv.c:688,3718-3733; pqiv.1:465-466]; `command(STRING)` runs an external command with
  `$1` = the shell-quoted current file [pqiv.c:694,3487-3497], and a leading `>` shows
  stdout in a popup, `-` pipes the MARKED list to its stdin, `|` filters the current image
  through it and reloads [pqiv.c:3578,3597,3635; pqiv.1:126]; 9 `--command-N` slots on keys
  1-9 [pqiv.c:423-431]. Sort: `-n` natural order via strnatcmp [pqiv.c:25,414], `--sort-key
  name|mtime` [pqiv.c:467,1069-1074]. blik: action set + `[keys]` tables HAVE (named ops,
  any key); marks PARTIAL (toggle/clear/count; the rest PLANNED); copy-to-slot HAVE
  (shift+1-9 COPY = pqiv's bucket idea, generalized); chords / multiple actions per key
  MISSING; remote control MISSING (O-3 POST-1.0); natural sort HAVE (v0.5, the default);
  `command()` MISSING (O-3). PROPOSED: KEEP the enum-with-typed-params shape (it is what
  blik's key tables encode; reuse ONE action list for keys + CLI + future IPC); POST-1.0
  sequences/chords (config presets); POST-1.0 hooks with the `-` pipe-marked-list variant as
  the first O-3 primitive (safe argv, no shell); REJECT the `|` image-filter-pipe (raster
  editing) and hardlinking (COPY exists; hardlinks surprise users on EXDEV).

## Measured on this rig (2026-09-01; the 2026-08-29 calibrate rows are superseded)
PUBLISHED in BENCHMARKS.md (twelve viewers, N=17 warm / N=7 file-cold - the rest lost to the
Xwayland "window never mapped" race): pqiv 2.13.3 (GTK3 under Xwayland) opens the 16 MP JPEG
to pixels in 266 ms warm / 289 file-cold (window mapped 204 / 224; 11th of twelve, just
behind blik's 241), next-image 32 ms with `space` - the FASTEST next of the twelve (blik 42,
qView 36), idle 0%, RSS 271 MB (N=1). The 2026-08-29 "next_key NOT VALIDATED" was the
harness's fault: `pqiv FILE` is a ONE-image list, so `space` had nowhere to go; the driver
now runs `pqiv --browse --sort --hide-info-box FILE` and the key was proven in every valid
run. The key choice was RIGHT (`space` = goto_file_relative(+1) [pqiv.c:576]; Right is a
pan/shift [pqiv.c:532] and Page_Down is -10 [pqiv.c:579], so do NOT switch to those). Note
the image is drawn at 80% of the window (pqiv's non-fullscreen default). Harness limits: the
fit-rect detector assumes the image fills the lone window; each viewer's next-key needs its
own proof. Idle CPU / RSS were not recorded for pqiv.

## Top 3 to steal
1. Two-phase backend (enumerate cheap / decode lazy) + one sorted list of virtual nodes ->
   the v0.9 RAW-preview split now, the POST-1.0 cbz feature later (random-access zip, not
   pqiv's O(N^2)).
2. Action enum with typed params, key -> [actions], input contexts, one action list for keys
   / CLI / remote control - the concrete shape of O-1, already what blik's `[keys]` tables
   encode; keep it single-sourced when O-3 IPC arrives.
3. Keyboard-first cull glue: montage FOLLOW labels + a mark set + `-` pipe-marked-to-stdin +
   `output_file_list` + the freedesktop thumbnail cache - Unix-composable culling; blik has
   the marks and the cache design, the rest is POST-1.0 candidates.

## Reject / overkill for blik
GTK3 + Xwayland; the custom pqivrc binding mini-language; dlopen backend plugins;
PDF/PostScript/video backends (poppler/spectre/libav) and ImageMagick (wand);
whole-archive-in-RAM with linear rescans; `|` image-filter pipes and hardlink buckets;
`--actions-from-stdin` until O-3.

## Round 2 (2026-11-14, T-089): the decoders, archives and the first paint
Source: reference/pqiv/ (HEAD 275c7c0, 2026-01-24; no newer commit on 2026-11-14). Licence
GPL-3.0-or-later: pqiv.c:7-9. Under D-159 the code may be copied with its notice.
- **Backends** [backends/*.c]: gdk-pixbuf (JPEG, PNG and whatever gdk-pixbuf's loaders read,
  JPEG XL among them where its loader is installed), libwebp, libarchive, poppler (PDF), spectre
  (PS), ImageMagick's wand, libav (video).
- **WebP through libwebp's simple API** [backends/webp.c:72 `WebPGetFeatures`, :91-94
  `WebPDecodeARGBInto` / `WebPDecodeBGRAInto`, straight into the cairo surface's memory]: no
  copy between the decoder's buffer and the drawn one. blik decodes WebP through libwebp too
  (T-083).
- **gdk-pixbuf by chunks** [backends/gdkpixbuf.c:124 `gdk_pixbuf_loader_new`, :143
  `gdk_pixbuf_loader_write`]: the file goes to the loader in pieces, but pqiv shows the picture
  only once it is whole, so no progressive display.
- **Archives through libarchive** [backends/archive.c:40-45 zip, rar, 7z, tar, every filter;
  :50 `archive_read_open_memory`, the whole archive in memory; :88-95 each page found by walking
  the headers from the start until its name matches]. So page N costs a walk over N headers.
  blik's books are on libarchive too (T-086, DESIGN 26); its page reads are a check for the
  findings (below).
- **Big pictures:** decoded whole into one cairo surface [backends/gdkpixbuf.c:222]; no tiles.
- **The first paint:** one image loader thread [pqiv.c:146 `image_loader_thread_ref`]; the
  neighbours preloaded [pqiv.c:782 `preload_adjacent_images`], and `--thumbnail-preload COUNT` [pqiv.c:470] for the montage.
- Findings for blik: none new; blik's book reads are checked under T-089's record (journal 0343).
