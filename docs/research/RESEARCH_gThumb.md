# RESEARCH: gThumb

> D-159 (2026-10-13): blik is GPL-3.0-or-later (D-129), so this file's "behavior + ideas
> only" guard is superseded where the licence named below allows code reuse: MIT, BSD,
> Apache-2.0, MPL-2.0, LGPL and GPL-2.0-or-later / GPL-3.0-or-later code may be copied with
> its notices; GPL-3.0-only code only per case with the owner. T-089 re-reads the code.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-11-14 (round 2 section, reference/gthumb c59700f). Changelog: 2026-11-14
round 2 (T-089): the decoders, big pictures, archives and the first paint read from the
clone, the licence from its source; 2026-09-01 natural sort flipped to HAVE (v0.5 default);
2026-08-27 written; 2026-08-29 unfrozen (rule change); 2026-08-29 refreshed (blik status vs
v0.4.1 + rulings, citations re-checked, deepened). 2026-09-01 blik memory-budget /
decode-to-fit lines superseded (v0.4.2, journal 0024). Source: reference/gthumb (shallow
clone, single commit 41c193b 2026-08-25 "Update Georgian translation", no tags; `version:
'4.0.beta'` [meson.build:3]). The tree is the 4.0 line: "Ported to GTK4, rewritten in Vala"
[NEWS:27-32] - 252 .vala files under src/ + src/Ext/<extension>/, 41 .c files left in
src/lib. Every line number below is against THAT checkout; the 2026-08-27 file cited the 3.x
C tree (extensions/*.c), those citations are gone. License: GPL-2.0-or-later (COPYING) -
behavior + ideas only, no code copied. Identity + maintenance: GNOME's browser + viewer +
light editor + importer (Paolo Bacchilega). ACTIVE, mid-rewrite: 4.0.alpha 2026-04-26,
4.0.beta 2026-06-22 [NEWS:1-3, 27-29; gitlab.gnome.org/GNOME/gthumb tags, accessed
2026-08-29]; last 3.x stable 3.12.10 2026-02-10 [NEWS:39-41]. The rewrite DROPPED web
albums, contact sheet, adjust time and the duplicate finder [NEWS:37] and ADDED a metadata
attribute cache, JXL save, WEBP/PNG animation [NEWS:5-6, 33-34]. Headline contrast with blik
still holds: NO database anywhere (grep sqlite over src = empty) - state is XML files,
per-file sidecars, and now a per-file metadata cache.

## 1. Catalogs (the highest-value idea, now confirmed in 4.0)
- A catalog is an XML file `<catalog version=...>` with `<name>`, `<date>` (EXIF date form),
  `<order type=... inverse=0|1>` and `<files><file uri="..."/>...</files>` - a flat, ORDERED
  list of URI REFERENCES to files that stay where they are
  [src/Ext/Catalogs/Catalog.vala:269-300]. Stored under `$XDG_DATA_HOME/gthumb/catalogs/`
  [Catalog.vala:116-120; src/UserDir.vala:12]; `.catalog` extension, `.search` for saved
  searches [src/Ext/Catalogs/NewCatalogDialog.vala:7;
  src/Ext/Catalogs/FileSourceCatalogs.vala:16].
- Surfaced as a VIRTUAL FOLDER through the `catalog:///` URI scheme by a FileSource (sec 5)
  [FileSourceCatalogs.vala:3; Catalog.vala:21-28]; subdirectories are "libraries" (content
  type `gthumb/library`), leaves are `gthumb/catalog` / `gthumb/search`; a broken file still
  renders with a cross icon and `gthumb::no-child` [Catalog.vala:125-160]. Date-based
  auto-placement: `catalog:///YYYY/YYYY-MM-DD.catalog` [Catalog.vala:103-112] (the
  importer's per-day catalogs).
- add_files = load the XML, append, save, fire `files_added` [Catalog.vala:188-200].
  Shortcut: Ctrl+Shift+C shows the catalogs pane [src/Ext/Shortcuts/Shortcuts.vala:159];
  there is no "add current to catalog N" key.
- blik: MISSING. PROPOSED: POST-1.0 (collections are post-1.0 by ruling). Lift then:
  references only, an order + sort stored WITH the list, one file per collection is fine at
  blik's scale - the 2026-08-27 "rows in the central SQLite" proposal is withdrawn (no DB is
  scheduled).

## 2. Selections = keyboard flag-buckets (the sleeper hit for a culler, unchanged in 4.0)
- Exactly THREE buckets: `MAX_SELECTIONS = 3` [src/Ext/Selections/Selection.vala:2], each an
  ordered file list, surfaced as virtual folders `selection:///1..3` by their own FileSource
  [src/Ext/Selections/FileSourceSelections.vala:1-3, 44-58]. Listing a bucket reads each
  member's metadata and silently REMOVES entries that fail to read (auto-prune of vanished
  files) [FileSourceSelections.vala:66-100]. add_files appends to the bucket
  [FileSourceSelections.vala:114-120].
- Keys, active in BOTH browser and viewer: Alt+1/2/3 add current to bucket n, Ctrl+Alt+1/2/3
  remove, Ctrl+1/2/3 show the bucket [src/Ext/Shortcuts/Shortcuts.vala:194-202]; a status
  bar widget shows the three counts [src/Ext/Selections/SelectionsStatus.vala:3-10;
  src/MainWindow.vala:1122-1126].
- Persisted in ONE `selections.xml` (`<selections version=...>` + one element per bucket) in
  the user CONFIG dir, written when the last window closes [src/Types.vala:8;
  src/Ext/Selections/Selections.vala:19-45; src/MainWindow.vala:1135-1143] - no sidecars.
  Crash before close = lost buckets.
- blik: PARTIAL (one mark bit `m` per image; named bins PLANNED). PROPOSED: POST-1.0
  (flag-buckets are post-1.0 by ruling). The design to lift then: N small numbered buckets,
  one key to toss / one to view, flush a bucket to a target, state in
  `$XDG_STATE_HOME/blik`, written on change not only at exit.

## 3. Saved searches + the live filter
- A `.search` is a catalog subtype whose members are recomputed from stored sources + a test
  tree [src/Ext/Catalogs/Catalog.vala:145; src/Ext/Search/SearchEditor.vala:2-49;
  src/Ext/Search/*]; the tests are shared with the filter bar: aspect ratio, date, int,
  size, string, string-list, expression groups [src/Ext/Filters/Test*.vala]; a FilterBar
  with named filters sits over the grid [src/Ext/Filters/FilterBar.vala:1-22].
- blik: MISSING. PROPOSED: POST-1.0 (live filter box is post-1.0); REJECT the query-builder
  dialog and saved searches (DAM).

## 4. Metadata storage - the DEFAULT FLIPPED to embedded write-back in 4.0
- `store-metadata-in-files` defaults to TRUE
  [data/schemas/org.gnome.gthumb.gschema.xml:3-5]; the writer then sets PREFER_EMBEDDED and,
  when Exiv2 can write the content type, loads the file, rewrites its EXIF/IPTC/XMP block
  and saves it back, then DELETES the sidecar; only when it cannot embed does it write
  `<folder>/.comments/<file>.xml` [src/Ext/Metadata/MetadataWriter.vala:5-10, 29-52;
  src/Ext/Comments/Comment.vala:133-143]. The 2026-08-27 file's "sidecar default, embedded
  opt-in" described 3.x; in 4.0 the original is mutated by default on every rating / tag /
  comment edit.
- THE COST blik avoids, still there: the file manager copies / moves the `.comments` XML and
  the `.xmp` sidecar alongside each file and special-cases "sidecar already moved"
  [src/Ext/FileManager/FileManager.vala:393, 420, 487-497].
- NEW in 4.0.beta: a per-file metadata attribute cache under
  `$XDG_CACHE_HOME/gthumb/metadata/<provider>-<hash>` keyed by provider id, invalidated on
  mtime change [src/Ext/Metadata/MetadataCache.vala:1-45, 267-274]. A `Migration` map
  renames 3.x attribute ids to the new `Namespace::Name` scheme [src/Migration.vala:1-30].
  Ratings live in `Xmp::xmp::Rating` [src/Ext/Exiv2/ExifMetadata.vala:125].
- blik: N/A by design (per-file sidecars written by blik and XMP write-back are REJECTED;
  blik reads EXIF orientation only). PROPOSED: REJECT both write paths - gThumb 4.0 is now
  the anti-pattern in its strongest form (mutate originals by default). The read-side cache
  idea maps to blik's O-4 on-disk thumbs (v0.8), not to a metadata cache (blik shows `[info]
  fields` from the decode, no persistent metadata read).

## 5. Browse + view + the FileSource abstraction + preloading
- One window with a browser page (folder tree + file grid) and a viewer page;
  `Gth.FileSource` is the unifier: abstract `supports_scheme / get_roots / get_display_info
  / read_metadata / foreach_child / add_files / remove_files`, virtual `monitor_directory /
  is_reorderable / save_order / files_renamed` [src/FileSource.vala:1-47]; registered
  sources: VFS folders, catalogs, selections [src/Application.vala:118;
  src/Ext/FileManager/FileSourceVfs.vala]. One tree + one grid render every location type.
- Preloading is exactly ONE image ahead and ONE behind, with `NO_BIG_IMAGES`, through a
  small ImageCache [src/Ext/Image/ImageViewer.vala:110-135;
  src/Ext/Preloader/Preloader.vala:1-35]. The viewer widget keeps a left/right preloaded
  neighbour for swipe transitions [src/SwipeableView.vala:20-77].
- Import subsystem (device ingest, date subfolders, auto per-day catalogs)
  [src/Ext/Import/].
- blik: HAVE the browse+view split (Enter toggles viewer <-> grid; prefetch radius 3 each
  side, 512 MiB byte [2026-09-01 v0.4.2 SUPERSEDES the radius-3 / 512 MiB mechanism: `[perf]
  cache_mb` (default 256) caps the cache, the radius is derived 1..8 from it and the current
  entry's size, neighbours are cached at FIT size (fast_image_resize), full-res re-decoded
  on demand when zoomed past fit; headless --selftest RSS on the 16 MP folder 506 -> 150 MB,
  windowed numbers pending the next bench - journal 0024] budget, in-flight handoff - deeper
  than gThumb's 1+1). PROPOSED: KEEP; a `LocationSource`-style trait is only worth it when a
  second location type exists (collections / buckets = post-1.0), so DEFER it; the v0.5 tree
  browses folders only. REJECT the import subsystem.

## 6. Batch tools
- Rename template codes: `%F` name, `%G` name without extension, `%E` extension, `%N`
  original number, `%C` creation time, `%M` modification time, `%D` digitization time, `%T`
  timestamp, `%A{attr}`, `##` counter, strftime sub-codes inside the time codes, live
  preview with highlighting [src/Ext/Rename/RenameTemplate.vala:2-12, 20-63]. Scripts use a
  sibling template (`%U %F %B %N %E %P %T %? %A`)
  [src/Ext/Scripts/ScriptTemplate.vala:2-11]. Convert / resize / rotate / editor filters
  live in src/Ext/Tools, Editor, Savers.
- Sorting: filename key = `collate_key_for_filename` (natural-ish, locale collation)
  [src/FileData.vala:84]; comparators for basename / uri / size / dimensions / aspect ratio
  [src/DefaultSorters.vala:1-80].
- blik: MISSING pattern rename; structural edits = v0.6, CLI batch convert/resize/compress =
  v0.7; natural sort HAVE (v0.5 default). PROPOSED: POST-1.0 for pattern rename (ruling);
  the code vocabulary above is the template to copy then. KEEP v0.6/v0.7 as ruled.

## 7. Keys
- 140 registered shortcuts with contexts (browser / viewer / both / slideshow) and
  categories, user-editable [src/Ext/Shortcuts/Shortcuts.vala]: `f` fullscreen [186],
  Delete = remove (from the current catalog/selection/folder view), Shift+Delete = delete
  from disk, Move to Trash unbound [174-176], Right = next in slideshow [268], selections as
  in sec 2. No rating keys are registered (grep rating/star over Shortcuts.vala = empty).
- blik: HAVE (`[keys]` tables, every action rebindable, applied in file order). PROPOSED:
  KEEP; the per-context split idea is the v0.5 `[keys.tree]`.

## Top 3 to steal
1. Selections = keyboard flag-buckets (Alt+n toss -> virtual folder -> flush) - the lightest
   collect-then-act cull primitive (post-1.0 flag-buckets).
2. Catalog = ordered list of URI references with its own sort, surfaced as a virtual folder;
   references only (post-1.0 collections).
3. The FileSource one-interface-per-location shape - only when blik grows a second location
   type.

## Reject / overkill for blik
Embedded write-back ON BY DEFAULT plus the sidecar-sync tax in every copy/move; the import
subsystem; the editor / filter stack; saved searches + the query builder; a metadata cache
for a viewer that shows no persisted metadata; GTK4/libadwaita.

## Round 2 (2026-11-14, T-089): the decoders, big pictures and the first paint
Source: reference/gthumb/ (HEAD c59700f, 2026-11-09), now a Vala application over a C library in
src/lib/. Licence GPL-2.0-or-later: meson.build:4 `license: 'GPL2+'`, COPYING is the GPL-2.0 text,
and the few files with a header say "either version 2 ... or (at your option) any later version"
(src/lib/jpeg/jmemorydest.c:10-11). Under D-159 the code may be copied with its notice.
- **JPEG through libjpeg, scaled only when a size is asked** [src/lib/io/load-jpeg.c:108, :175-191:
  `scale_denom` stepped 1..16 until the output would go under `requested_size`]. The viewer asks
  for no size [src/Ext/Image/ImageViewer.vala:86 `load_file` without one], so the shown picture
  decodes at full size; thumbnails ask for theirs [src/Thumbnailer.vala:235 `cache_size`].
- **JPEG XL through libjxl with its thread pool** [src/lib/io/load-jxl.c:34-41
  `JxlThreadParallelRunnerCreate` with the default worker count, `JxlDecoderSetParallelRunner`],
  as blik does (D-168).
- **WebP through libwebp's advanced API** [src/lib/io/load-webp.c:11 `WebPDecoderConfig`, :90
  `WebPDecode`, frames through WebPDemux]; libwebp's own scaling (`use_scaling`, :70-74) is
  compiled out (`#if SCALING_WORKS`, never defined in the clone).
- **The output in the monitor's profile:** every load takes `window.monitor_profile`
  [ImageViewer.vala:86], colour management in the loader.
- **The next pictures preloaded** [src/Ext/Preloader/Preloader.vala:18].
- **Archives:** none (no libarchive in the clone).
- Findings for blik: none new.
