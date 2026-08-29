# RESEARCH: Geeqie

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last verified: 2026-08-27. Changelog: 2026-08-27 written; 2026-08-29 unfrozen (rule change). Source: reference/geeqie/src (C/GTK). License:
GPL-2.0-or-later (confirmed) - behavior + ideas only, no code copied. Geeqie is the CLOSEST open tool to
blik's "fast keyboard culler with light organizing"; studied closely.

## 1. Collections (.gqv) - the headline
- A collection = a saved, ORDERED, CROSS-FOLDER list of absolute image paths (not a folder, not copies),
  stored as plain UTF-8 text (`#Geeqie collection`, optional `#geometry`, per-entry optional `#i <note>`
  then `"path"`, `#end`). Tolerates missing paths. Store `$XDG_DATA_HOME/geeqie/collections/`, `.gqv`.
  In-memory CollectionData carries its own sort + per-item CollectInfo (fd, pixbuf, flag_mask, infotext).
  Created by "append from main window / selection / another collection" or drag-drop. A "collect manager"
  journals edits so an on-disk collection updates even when its window is closed. USED IN CULLING: opening
  a collection makes the COLLECTION ITSELF the navigation set - next/prev/first/last walk the collection
  ACROSS folders (with read-ahead). Slideshow can run from a collection.
  - blik: ADD (core) - a named, ordered, cross-folder set that BECOMES the nav set is exactly blik's "gather
    from many folders, then cull the set." Store as a row-set in the central SQLite (collections +
    collection_items(path, ord, note)); keep optional `.gqv` import/export for interop; keep per-item note,
    tolerate-missing, and "go to original." DEFER the standalone collection WINDOW (the same grid/viewer
    widget just switches its backing list - see gThumb's FileSource / a `LocationSource` trait).

## 2. Culling - two complementary models
### 2a. Marks (numbered flags)
- 10 marks as a per-file bitmask + lazy valid bits (UI surfaces 1-6). Set/get/toggle; SET ALGEBRA between
  marks and the selection (mark->selection OR/AND/MINUS; selection->mark SET/RESET/TOGGLE); per-mark
  actions add/clear/filter/select/deselect/intersect/unselect. FILTER BY MARK (show only images with a
  given flag = the keep/reject isolation step). Persist two ways: (1) an opt-in CENTRAL marks-cache file
  (`path,<bitmask>` per line - a central path->state map, NO sidecar); (2) mark bound to an XMP keyword
  (read/writes the original on toggle).
  - blik: ADD (core cull primitive) - a small set of numbered/lettered flags as a bitmask per image in the
    central DB; FILTER-BY-FLAG to isolate keep/reject; the set algebra (selection<->flag union/intersect/
    subtract) - cheap, powerful, keyboard-native. The marks-cache file validates "central path->state, no
    sidecar." REJECT binding flags to XMP by default (DAM creep, mutates originals - export only). DEFER
    10 marks; blik wants ~3-6.
### 2b. Sort bar = the cull-to-folders engine (blik's cull almost verbatim)
- A user-curated bookmark list of destination folders; selecting one applies the current ACTION
  (COPY/MOVE/FILTER=run-command) to the current-or-selected image. AUTO-ADVANCE after COPY/FILTER
  (cull-one, jump-to-next; MOVE advances implicitly). SINGLE-LEVEL UNDO (reversible: undo MOVE moves back,
  undo COPY deletes copies, undo collection-add removes from the .gqv). COLLECTION mode: bookmarks are
  collections; one gesture appends to a set. Trash via a trash module.
  - blik: ADD (this is blik's cull, near-verbatim) - a user-defined TARGET list (folders AND collections),
    one keystroke per target, action = move/copy/trash, AUTO-ADVANCE after the op, a reversible UNDO stack.
    blik's differentiator: bind each target to a DIRECT KEY (Geeqie routes through bookmark clicks); e.g.
    Delete=trash, 1..9=named targets. Keep FILTER only as a generic "run command on file" (safe argv).

## 3. Nav / panes / fullscreen
- Configurable layout: folder pane (tree/list) + file pane (list/thumb icons) + image pane + optional
  THUMBNAIL STRIP. Dockable sidebar panes (comment/EXIF/histogram/keywords/GPS/rating). Fullscreen + a
  templated image OSD (filename/rating/marks). Keybindings are data-driven (a GAction table + an editable
  accels keyfile) - but marks and ratings ship with NO default keys (users must bind them).
  - blik: HAVE keyboard-first + fullscreen GPU view. ADD the thumbnail STRIP beside the main image (context
    while culling); ADD a fully remappable TOML keymap BUT ship SENSIBLE DEFAULTS for marks/cull/ratings
    (unlike Geeqie's empty defaults - cf. blik's discoverable-defaults rule). REJECT the metadata sidebar
    panes (DAM). DEFER pan/calendar/timeline views.

## 4. Metadata storage (validates blik's central DB)
- Geeqie offers all three targets: XMP sidecar (default durable), embedded (off by default, mutates
  originals), and a legacy CENTRAL .meta dir ($XDG_DATA_HOME/geeqie/metadata, path->data, originals
  untouched). DEFERRED, BATCHED writes: a write queue with optional confirm + a TIMEOUT auto-commit; edits
  held in RAM so the UI stays responsive + originals untouched until commit. Ratings = XMP Rating 0-5 +
  rejected, SEPARATE from marks.
  - blik: central DB is the ONLY default (Geeqie's central .meta dir is prior art); DROP XMP sidecars;
    embedded/XMP EXPORT only as an explicit opt-in action. ADD the DEFERRED WRITE QUEUE with timeout
    auto-commit (batch the SQLite writes; non-blocking cull). ADD rating (0-5 / reject) as FIRST-CLASS,
    SEPARATE from binary marks - blik wants both a fast reject flag AND a star rating.

## 5. Sort / filter / duplicates / search
- Sort: name/natural/size/mtime/ctime/path/EXIF-date/EXIF-digitized/RATING/CLASS; collections keep their
  own sort. Filter by mark / file class / filename-regex. DUPLICATE FINDER: match by name/size/date/dims/
  MD5/path/PERCEPTUAL similarity (downsampled fingerprint threshold) - results grid is actionable (cull
  dupes). Search + SEARCH-AND-RUN command palette.
  - blik: ADD a sort subset (name/natural, mtime, EXIF-date, RATING); ADD filter-by-mark + quick type
    filter; ADD (light) a search-and-run COMMAND PALETTE (very keyboard-culler-friendly). DEFER the
    duplicate finder for v1 BUT note perceptual-hash near-dup grouping is a strong future CULLING aid
    (burst/near-dupe). REJECT the full multi-criterion match matrix + heavy metadata search (DAM-scale).

## Top 3 to steal
1. Collection = named, ordered, cross-folder list of paths that BECOMES the nav set - blik's "gather then
   cull the set" (store in the central DB; keep per-item note, tolerate-missing, go-to-original).
2. Marked-set cull with SET ALGEBRA + FILTER-BY-MARK - numbered flags as central-DB state, isolate keep/
   reject, combine with selection by union/intersect/subtract, keyboard, no sidecars.
3. The sort-bar cull engine: keypress -> move/copy/trash/append-to-collection to a chosen target,
   AUTO-ADVANCE, single-level UNDO - blik's cull loop, but targets bound to direct keys.
   Honorable mention: the central-metadata-dir + deferred-write-queue-with-timeout (prior art for blik's
   opt-in central SQLite, originals untouched, batched writes).
