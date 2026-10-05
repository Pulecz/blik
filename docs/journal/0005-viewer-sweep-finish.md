# 0005 - viewer sweep finish (qView, pqiv, nomacs, shufti)

- Date: 2026-08-27
- Commits / spikes: this commit; RESEARCH_qView/pqiv/nomacs/shufti.md
- DESIGN refs: section 4 (Decoder), 5 (feature catalog), 7 (pipeline), 10 (log), 11 (O-3,
  O-5)

## What + why
Finished the viewer research sweep with four more (studied in parallel), then one
consolidation into DESIGN. These filled in the fast-nav engine, the organizer/cull
feature-set, archive viewing, and the per-image-state DB - and resolved O-5. The viewer
sweep is now essentially complete (minor/archived ones skipped: PhotoQt, Ristretto,
Viewnior, qimgv; gThumb/Geeqie go to the organizer sweep).

Key outcomes folded into DESIGN:
- Fast next/prev engine [qView]: not just a read-ahead thread but a cost-bounded (byte)
  cache with IN-FLIGHT HANDOFF (if you race ahead to a file the preloader is mid-decode on,
  consume that pending result) + a lazy folder rescan (only when stale). This is what makes
  a keyboard culler feel instant.
- Decoder trait [pqiv]: split ENUMERATE (cheap, lists nodes) from DECODE (lazy, produces
  pixels) so one file - a cbz archive or a multi-frame image - expands into N nodes in the
  ONE navigation list. That is how archive viewing (cbz/cbt) drops in for free. Plus
  fast-preview-first for RAW [nomacs] (show the embedded JPEG now, full decode on demand) -
  great for slow CPUs (R-7).
- Cull/organizer feature-set: follow-mode (type a label on a thumbnail to jump/select,
  vimium-style) [pqiv]; a live filter box; a pattern-rename primitive (<old>/<d:3> tokens);
  ratings 0-5 on number keys; recent-dirs with pinning; grid-as-file-manager (range
  multi-select + drag-drop move/copy + trash-confirm) [nomacs].
- O-5 RESOLVED [shufti, re-engineered]: a central opt-in SQLite DB (off by default,
  XDG_STATE_HOME) for per-image view state (zoom/rotation/pan - NOT window geometry, which
  Wayland can't restore) + ratings/ marks/tags, keyed by canonical realpath + an optional
  content-hash so state follows moved files; parameterized queries, schema versioning,
  orphan GC. O-3 DIRECTED: a minimal unix-socket forwarder for open-in-existing-window (not
  nomacs's abandoned shared-mem guard or its TCP sync mesh).

## Concepts explained
- In-flight handoff: the background decoder is already working on the next image; if the
  user presses "next" before it finishes, blik waits for that same in-progress result
  instead of starting a second decode of the same file. Avoids duplicated work during fast
  scrubbing.
- Enumerate vs decode: listing what images exist (including inside a zip) is cheap; turning
  one into pixels is expensive. Separating them lets blik show a full folder/archive
  instantly and decode lazily.
- Keying per-image state by realpath + hash: a file's path can change (move/rename); storing
  an optional content fingerprint lets blik re-find "the same image" and keep its saved
  zoom/rating.

## Key files walked
- reference/{qView,pqiv,nomacs,shufti}/ source (image core/cache, backends+archive, thumb
  grid + metadata, the SQLite persistence). Wrote RESEARCH_qView/pqiv/nomacs/shufti.md
  (frozen). Amended DESIGN sections 4, 5, 7, 10, 11 (O-5 resolved, O-3 directed) + SURVEY
  (steal/avoid per tool).

## Assumptions + risks (the postmortem ledger)
- Assumed: ratings/marks/per-image state belong in blik's opt-in central DB, not written
  back to XMP/EXIF. Would break if: users expect their ratings to travel in the files for
  other apps. DESIGN bet: D-002 (no sidecars, optional central DB) + D-003 (not a metadata
  editor); revisit an XMP EXPORT if asked.
- Assumed: archive viewing = cbz/cbt via Rust zip/tar with random access is enough; rar/7z
  deferred. Would break if: users mainly have cbr/cb7. DESIGN bet: cbz first, add a
  libarchive-class dep only if needed.
- Assumed: in-flight-handoff + cost-bounded cache is the right nav engine. Validated by
  qView's design; to be proven in the app build + slow-CPU test (R-7).

## How to verify
- RESEARCH_{qView,pqiv,nomacs,shufti}.md committed + frozen + license-guarded; verdicts
  match DESIGN section 5 + O-3/O-5. SURVEY marks all four STUDIED. `make ascii-check` clean.

## Open questions
- Organizer sweep (gThumb, Geeqie, KPhotoAlbum, Shotwell, digiKam-skim); then processing,
  compression, color pickers; then the "most-similar program + market gap" synthesis; then
  the v0.1 app plan.
- Exact archive backend crates + the O-3 forwarder mechanism (decide at app-build time).
