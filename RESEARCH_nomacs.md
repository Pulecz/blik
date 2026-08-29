# RESEARCH: nomacs

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last verified: 2026-08-27. Changelog: 2026-08-27 written; 2026-08-29 unfrozen (rule change). Source: reference/nomacs/ImageLounge/src (behavior + ideas
only). License: GPL-3.0 (confirmed). Lang: C++/Qt5-6. The owner flagged nomacs as the ORGANIZER study;
this seeds blik's organizer half. Discipline: blik is NOT a DAM and NOT an editor - reject scope creep.

## 1. Organizer / browse surface (the important half)
- Filmstrip (DkFilePreview): virtual thumb strip, positionable N/S/E/W or docked, wheel scrubs, async
  thumbs + EXIF-embedded-thumb fast path. The riffle strip.
- Grid browser (DkThumbScrollWidget/DkThumbScene): what makes it an ORGANIZER - real range MULTI-SELECT
  (anchor/cursor, shift-range, keyboard+mouse), file ops on the selection (delete->trash w/ confirm,
  copy/paste, rename, drag-drop MOVE or COPY in/out and across instances), a LIVE FILTER BOX (narrow the
  folder by name as you type), thumb-size +/-, label toggle.
- FS tree dock (QTreeView over QFileSystemModel, inline-rename, scroll-to-current) + a folder-position
  scrollbar. Recent dirs with PINNING. Sort: filename/size/date/RANDOM, asc/desc.
- Pattern-rename primitive: DkFileNameConverter tokens (`<old>`, `<d:3>` zero-padded index, case) reused
  for BOTH inline single rename and multi-file prefix+index - one primitive.
  - blik verdicts: ADD the thumb grid with range multi-select + trash-delete + LIVE FILTER box (core cull
    surface); ADD the positionable filmstrip; ADD drag-drop move/copy (light); ADD the pattern-rename
    primitive (small, covers 90% of organize-time renaming, no batch UI); ADD recent-dirs with pinning; ADD
    random sort. DEFER the folder-position scrollbar + the dockable FS tree (leans DAM; a "jump-to-folder"
    input suffices).

## 2. Metadata + the rate-to-cull loop
- Exiv2 read EXIF/XMP/IPTC (human-readable) + WRITE-BACK (setRating/setDescription/setExifValue/
  saveMetaData). Metadata dock (tag tree + filter). Configurable positionable info HUD with USER-PICKED
  keys. STAR RATING 0-5 on NUMBER KEYS -> setRating -> XMP. Comment/description -> XMP.
  - blik verdicts: ADD EXIF/XMP/IPTC READ for the info overlay; ADD the configurable positionable info HUD
    with user-picked keys (matches blik's overlay ethos). ADD RATING 0-5 on number keys as a cull feature -
    BUT persist to blik's opt-in CENTRAL DB (O-5), NOT XMP write-back (blik is not a metadata editor / DAM;
    respects D-2 no-sidecars + D-3 not-an-editor). REJECT arbitrary EXIF/XMP write-back + the metadata tree
    dock (DAM scope creep). Comment/description: DEFER (edges toward DAM; if added, to the central DB).

## 3. Single-instance / sync (informs O-3)
- The classic single-instance shared-mem guard (DkRunGuard) is DEAD CODE - nomacs BUILT it and abandoned
  it. New window = new PROCESS (QProcess::startDetached). Multi-instance SYNC MESH over local TCP
  (DkSyncManager: peers exchange file nav + zoom/pan + window position; lockWindow groups them) for
  pixel-compare across tiled/overlaid windows.
  - blik verdict (O-3 direction): copy only the INTENT - a second launch opens the file in the RUNNING
    instance and raises it - via a MINIMAL unix-domain-socket / lockfile forwarder (Wayland-friendly). REJECT
    the shared-mem guard (they abandoned it) and the whole TCP peer-sync mesh (network + DAM-adjacent). A
    future in-app A/B compare beats multi-window overlay-sync. DEFER new-window-as-process (egui single
    process likely simpler).

## 4. Format breadth + plugins
- Loader: general via QImageReader (system plugins -> heif/avif/jxl/webp) + dedicated LibRaw RAW pipeline,
  PSD, multi-page TIFF, niche scientific. FAST-PREVIEW-FIRST: DkLoadOption `fast` uses the embedded RAW
  JPEG preview for speed, full decode on demand (loadPreviewRaw). Plugin taxonomy: basic (transform
  current) / batch (pipeline) / viewport (custom on-canvas UI), as compiled C++ QPluginLoader plugins + an
  online download repo.
  - blik verdicts: ADD FAST-PREVIEW-FIRST RAW (embedded JPEG now, full decode on demand) - key for a fast
    culler on RAW dirs, and aligns with O-8 + the embedded-thumb + slow-CPU (R-7) direction. ADD LibRaw
    behind an optional decoder feature (RAW deferred per D-4 but this is the mechanism). HAVE general
    formats (image-rs + optional crates). DEFER PSD/multi-page-TIFF; REJECT scientific/OpenCV-vec. The
    plugin TAXONOMY (basic/batch/viewport) is a useful conceptual template - DEFER; REJECT compiled-C++
    plugins + a download marketplace (blik = Rust decoder trait + lightweight language-agnostic scripting).

## 5. Light editing (scope boundary)
- Color/tone manipulators (hue/exposure/blur/threshold/tiny_planet...), crop widget, a full batch pipeline
  with saved profiles + token rename, set-as-wallpaper.
  - blik verdicts: REJECT color/tone manipulators (editor). Crop/rotate/resize/flip: blik KEEPS these as
    STRUCTURAL edits (D-3) - nomacs's crop widget is a fine reference for blik's crop UI (blik's crop is in
    scope; only color/tone editing is out). Auto-orient = HAVE (viewer concern). REJECT the full batch DAM
    engine + saved profiles (keep only the inline pattern-rename + blik's own CLI batch convert). Wallpaper:
    DEFER (cheap Linux nicety).

## Top 3 organizer ideas to steal
1. Rate-to-cull loop: ratings 0-5 on NUMBER KEYS (to blik's opt-in central DB, not XMP), grid shows the
   ratings, the filter box narrows by them - the keyboard culling workflow blik is for.
2. One pattern-rename primitive (`<old>`, `<d:3>` tokens) reused inline + multi - covers organize-time
   renaming without a batch UI.
3. Thumb grid as a real file manager: range multi-select + drag-drop move/copy + delete->trash-confirm +
   LIVE name filter + positionable filmstrip + pinned recent-dirs. Plus fast-preview-first RAW + the
   configurable info HUD. Steal the interaction set, not the Qt.
