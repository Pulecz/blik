# RESEARCH: gThumb

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last verified: 2026-08-27. Changelog: 2026-08-27 written; 2026-08-29 unfrozen (rule change). Source: reference/gthumb/src (Vala/GTK4). License:
GPL-2.0-or-later (confirmed) - behavior + ideas only, no code copied. Headline contrast with blik: gThumb
has NO database anywhere (grep sqlite = empty) - all state is XML files + per-file sidecars.

## 1. Catalogs / collections (highest-value idea)
- A catalog is a small XML file = a flat, ordered list of `<file uri>` references to images that STAY in
  their real folders (bytes never touched); has a name/date/sort. Stored centrally in
  ~/.local/share/gthumb/catalogs/. Surfaced as a virtual folder via a `catalog:///` URI scheme (a
  FileSource) so the browser renders it exactly like a directory. `catalog:///` subdirs = "libraries"
  (nestable folders of catalogs). Import can auto-create per-day / "Last Imported" / event catalogs.
  - blik: ADD (highest value) - a catalog = "a named, ordered list of path references shown as a virtual
    folder" = collections WITHOUT a DAM. In blik: rows in the opt-in central SQLite (collection +
    collection_member(path, order)), surfaced as a synthetic location in the SAME grid. Keep the discipline:
    REFERENCES ONLY, never move/copy a file to join a collection. Reject XML-file-per-collection (use the DB).

## 2. Selections = keyboard flag-buckets (the sleeper hit for a culler)
- Exactly 3 in-memory buckets, each a URI set, surfaced as virtual folders `selection:///1..3`. Keyboard,
  active in BOTH browser and viewer: Alt+1/2/3 add current to bucket n; Ctrl+Alt+1/2/3 remove; Ctrl+1/2/3
  jump to bucket. Persisted in ONE ~/.config/gthumb/selections.xml (not sidecars). "Catalogs-lite": instant
  scratch buckets you then flush en masse (move/copy/trash the whole bucket to a target).
  - blik: ADD (steal wholesale, adapted) - the missing piece nomacs did not cover. Press one key to toss the
    current image into bucket 1/2/3 while riffling, then flush a bucket to a target folder. Natural superset
    of rate-to-cull; maps exactly onto blik's keypress->target-folder cull. blik: N configurable buckets in
    TOML, state in SQLite, each a virtual location.

## 3. Saved searches
- A `.search` file = a catalog whose members are RECOMPUTED from a stored query (sources + a tests
  expression tree over type/name/size/dates/rating/tags, with and/or/not).
  - blik: DEFER - a DB makes this near-free (a stored WHERE clause materialized as a virtual location). Ship
    a live FILTER box first (rating/name/type in the current view); promote to named saved searches later.
    REJECT the boolean query-builder dialog (DAM-ish).

## 4. Metadata storage (validates blik's central DB)
- gThumb uses BOTH sidecars AND embedded write-back - the two things blik rejects. Sidecar (default):
  caption/note/place/RATING 0-5/tags/datetime -> per-image XML at <folder>/.comments/<file>.xml; embedded
  (opt-in pref): writes EXIF/IPTC/XMP INTO the file via Exiv2 and deletes the sidecar; also reads/writes
  .xmp sidecars. An ordered MetadataProvider registry (File -> Exiv2 -> Image -> Video -> Comment) merges
  into one `Metadata::*` namespace; "newer source wins" on read.
- THE COST blik avoids (concrete): because metadata lives beside/inside files, EVERY file op hand-syncs
  sidecars - CopyOperation copies the .comments + .xmp; DeleteOperation deletes both; move special-cases
  "sidecar already moved." That threading through the whole file layer is the maintenance tax a central DB
  removes.
  - blik: REJECT sidecars + REJECT embedded write-back (confirms D-2). ADD the READ-SIDE aggregation shape
    (read embedded EXIF/XMP into memory for display, merge with DB state under one namespace, never write
    back; "newer source wins" is a useful read-only merge precedent). Ratings/tags/notes -> the opt-in
    central SQLite keyed by path/inode, so file ops touch ZERO extra files. Cite gThumb's opt-in-embed
    toggle as the anti-pattern (sidecar sprawl + write-back corruption risk) blik exists to avoid.

## 5. Browse+view split, the FileSource abstraction, import
- One window: folder tree + thumbnail grid + a full viewer. The FileSource abstraction is the unifier:
  folders (file://), catalogs (catalog:///), selections (selection:///) ALL implement the same interface
  (get_roots/foreach_child/read_metadata/add_files/remove_files/save_order), so ONE tree + ONE grid render
  every location type; the browser just switches the context menu by URI scheme.
  - blik: HAVE the browse+view split. ADD the FileSource / one-interface-per-location abstraction (a Rust
    `LocationSource` trait) - it is what makes folders + collections + buckets share the same grid, viewer,
    sorting, and keybindings cheaply. REJECT the import subsystem (device ingest, date-subfoldering,
    auto-cataloging = photo-manager scope creep); auto-date-subfolder-on-move could be a DEFERred power option.

## 6. Batch tools
- Batch rename with a template mini-language (%F/%G/%E name/base/ext, %N number, %C/%M/%D dates+strftime,
  %A{attr}, ## counter, live preview). Batch convert/resize/lossless-rotate/clear-metadata/regen-thumbnail.
  - blik: DEFER a LEAN template rename (subset %F %E %D ## strftime, one action, no dialog - pairs with
    move-to-target). REJECT convert/resize/rotate/clear-metadata (editor/processing - shell out or skip).

## Top 3 to steal
1. Selections = keyboard flag-buckets (Alt+n toss -> virtual folder -> flush to target) - the lightest
   collect-then-act cull primitive.
2. Catalog = ordered list of path-references surfaced as a virtual folder (collections without a DAM;
   references only; store in the DB).
3. The FileSource one-interface-per-location abstraction (folders/collections/buckets = same trait) - what
   makes 1 and 2 cheap.

## DAM scope-creep to AVOID
Per-file sidecars + embedded write-back + the sidecar-sync tax in every copy/move/delete; the import
subsystem; editing/processing batch tools; the full boolean query-builder saved-search UI.
