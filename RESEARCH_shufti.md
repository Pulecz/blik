# RESEARCH: shufti

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last verified: 2026-08-27. Changelog: 2026-08-27 written; 2026-08-29 unfrozen (rule change). Source: reference/shufti/shufti.py (single file, ~421 lines,
PyQt5). License: BSD-2-Clause (confirmed) - ideas-only study, zero obligation. Identity: a minimal viewer
whose one distinctive feature is PERSISTING per-image view state to a central SQLite DB so reopening
restores exactly where you were. Directly informs blik O-5 (metadata DB) + the "restore per-image state"
feature (blik had this MAYBE, idea from shufti).

## Persistence mechanism (the point)
- Schema: one table `shuftery(filename PK, zoom real, winposx/y int, winsizex/y int, hscroll int,
  vscroll int, rotate int)` - one row per image, 8 state fields (zoom, window pos, window size, pan h/v,
  rotation).
- Key = the raw `argv[1]` path string verbatim - NO realpath/canonicalization/hash. Move/rename -> cache
  miss + orphaned row forever; rel vs abs vs symlink = different rows.
- Saves on CLOSE + on nav-away (not on change) -> a crash loses the session. Queries built by string concat
  + manual escaping (injection surface). DB at ~/.config/shufti/shufti.db. No orphan GC (unbounded growth),
  no schema versioning, no concurrency handling.
- Restore: SELECT by key -> load 8 fields -> apply QTransform.scale(zoom).rotate(rot), setGeometry(pos,
  size), restore scrollbars (pan). Miss -> defaults (fit-to-screen).

## Draft verdicts for blik
- Central SQLite for opt-in per-image state: HAVE (blik O-5) - shufti validates it as lightweight + desired.
- Restore per-image zoom + rotation + pan: ADD (opt-in) - the signature idea; store these three.
- Restore per-image window position + size: REJECT - Wayland clients cannot self-position; multi-display
  fragile (shufti's own LIMITATIONS). Drop this half.
- Key by raw path string: REJECT - breaks on move/rename + rel/abs/symlink variance. blik keys by CANONICAL
  REALPATH (symlinks resolved) at minimum, + an OPTIONAL content-hash (size + xxhash/blake3 of file or head
  bytes) secondary key so state follows moved/renamed files (path-keyed default, hash-follow opt-in given
  the hashing cost). This is the biggest robustness win over shufti.
- Save on close/nav only: ADD-variant - save on nav + clean exit + a short debounce; do NOT depend on a
  close-only flush (tolerate crashes).
- SQL string interpolation: REJECT - parameterized queries (rusqlite/sqlx bind params).
- No orphan GC: ADD - prune rows for vanished files (periodic / on-demand vacuum).
- No schema versioning: ADD - version the DB (`user_version` pragma / sqlx migrations) from day one.
- DB in ~/.config: ADJUST - mutable STATE belongs in XDG_STATE_HOME (~/.local/state/blik); keep read-only
  TOML config under ~/.config/blik.
- Unsorted glob directory nav: REJECT - blik sorts deterministically (covered by swayimg/nsxiv).
- Slideshow, fit-to-view scale-readback: DEFER (common/minor).

## Top thing to steal
The core concept - a central SQLite DB holding per-image view state (zoom, rotation, pan) keyed for O(1)
restore-on-open - but re-engineered: key by canonical realpath + optional content-hash for move/rename
resilience; DROP window-geometry persistence (Wayland-incompatible); parameterized queries; schema
versioning; orphan GC; DB in XDG_STATE_HOME.
