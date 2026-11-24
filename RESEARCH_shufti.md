# RESEARCH: shufti

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-11-14 (round 2 section, reference/shufti 48c98e9). Changelog: 2026-11-24
the per-image view state flipped to PARTIAL (one session, T-333); 2026-11-14
round 2 (T-089): the decoders, big pictures, archives and the first paint read from the
clone, the licence from its source; 2026-08-27 written; 2026-08-29 unfrozen (rule change);
2026-08-29 refreshed (blik status vs v0.4.1 + rulings, citations re-checked, deepened).
2026-09-01 blik memory-budget / decode-to-fit lines superseded (v0.4.2, journal 0024).
Source: reference/shufti/shufti.py (ONE file, 420 lines, Python 3 + PyQt5 QtWidgets/QtSql;
clone at 48c98e9 2024-08-08, no tags). License: BSD-2-Clause (LICENSE; README) - ideas-only
study, zero obligation. Identity + maintenance: "The persistent image viewer" by Dan
MacDonald, 2017-2020 [shufti.py:5-9]; version string 2.4 in the file [shufti.py:5, 84, 105],
2.3 in the Windows cx_Freeze setup [setup.py:19]. DORMANT: 107 commits, 17 stars, last
commit 2024-08-08 is a README note ("shufti only works with xorg desktops ... not compatible
with Wayland") [git log; README.md; github.com/danboid/shufti, accessed 2026-08-29]; the
file header dates the code 2017-2020 (the shallow clone cannot show later code commits).
Packaged in the AUR [README.md]. Its one distinctive feature is PERSISTING per-image view
state in a central SQLite DB so reopening an image restores exactly where you were.

## 1. What it does (complete feature list)
- Opens ONE file given as `argv[1]` (full path expected), optional `argv[2]` = slideshow
  delay in ms, default 4000 [shufti.py:16-20, 103-106, 116-123]. Refuses unopenable files
  and unknown extensions [shufti.py:110-114, 125, 164-166].
- Formats by extension only (case-insensitive): png jpg jpeg gif bmp pbm pgm ppm xbm xpm dds
  icns jp2 mng tga tiff wbmp webp - whatever QPixmap decodes [shufti.py:108-109, 125]. No
  EXIF orientation, no animation, no SVG.
- View: a QGraphicsView over a single QPixmap [shufti.py:142-148]; zoom in/out by a fixed
  factor 1.05 per step [shufti.py:270-278]; zoom reset to 1:1 [280-283]; fit to view via
  `fitInView` with the resulting scale read BACK out of the transform matrix (m11 / m12
  depending on rotation) so it can be saved as `zoom` [295-305]; rotation in 90-degree steps
  stored as 0 / -90 / -180 / -270 [128-129, 285-293]; the whole view transform is rebuilt as
  `scale(zoom).rotate(rotate)` [307-309]. Hand-drag pan (`ScrollHandDrag`), scrollbars
  hidden [146-148].
- Window: fullscreen toggle [212-217]; "vertically maximize" / "horizontally maximize" set
  the geometry to the screen height / width themselves [384-396]; a new (never-seen) image
  gets a window of image size + 2 px, or screen size + fit if the image is larger than the
  screen [180-195].
- Directory browsing: `glob(dir/*)` filtered by extension, UNSORTED (glob order),
  wrap-around at both ends [149-158, 356-363]. No prefetch: the next QPixmap is loaded
  synchronously on the key press [375-378].
- Slideshow: a repeating QTimer that calls next [168-171, 177-178, 219-223]; the TODO for
  `--fullscreen` / `--slideshow` start flags was never done [173-175].
- Keys [shufti.py:225-251] and the right-click menu [43-60]: `+` / `=` / `e` zoom in, `-` /
  `d` zoom out, wheel zoom [35-41], `1` reset zoom, `f` fit, `r` rotate CCW, `s` rotate CW,
  Space next, Backspace previous, `p` slideshow, `v` vertical max, `z` horizontal max, F11
  or double-click fullscreen [253-255], `q` quit. Nothing is rebindable.
- What it does NOT do: sort, grid, thumbnails, marks, file ops, delete, copy, rename, config
  file, multiple windows, any CLI beyond two positional args.

## 2. The per-image view-state persistence design (the point)
- Schema: one table `shuftery(filename TEXT PRIMARY KEY, zoom REAL, winposx INT, winposy
  INT, winsizex INT, winsizey INT, hscroll INT, vscroll INT, rotate INT)` - 8 state fields
  per image: scale, window position, window size, pan (scrollbar values), rotation
  [shufti.py:265-267].
- Location: `~/.config/shufti/shufti.db`, created with `os.makedirs` on first run [130-133,
  257-268]; opened through Qt's QSQLITE driver [134-137].
- KEY = the `argv[1]` string VERBATIM (after quote-doubling), no realpath, no normalization,
  no hash [103, 350-354]. Consequences: `./a.jpg`, `/home/user/a.jpg` and a symlink path are
  three rows; move or rename = miss + an orphan row forever. When browsing, the key becomes
  the glob result path [369-370].
- WHEN it saves: on window close [69-78] and just before navigating to another image
  [364-368] - never on change. An `inshuft` flag decides INSERT vs UPDATE [126-127, 320-333,
  348, 373]. A crash or SIGKILL loses the current image's state; a process exit between two
  images loses nothing else because the previous image was flushed on nav.
- HOW it restores: `SELECT * FROM shuftery WHERE filename='<key>'`, positional column reads
  [335-348]; then `oldImage` rebuilds the transform, calls `setGeometry(winposx, winposy,
  winsizex, winsizey)` and sets both scrollbars [197-210]. Miss -> `newImage` defaults (fit
  if larger than the screen) [180-195].
- Query construction: SQL built by string concatenation; "sanitising" doubles single quotes
  (correct for SQLite), doubles double quotes (harmless) and doubles backslashes (WRONG for
  SQLite, which has no backslash escape - a path containing `\` is stored under a different
  key than it is looked up... actually the same mangled key both ways, so it round-trips but
  is not the real path) [320-337, 350-354]. Numeric fields are `str()`-interpolated. No
  parameter binding.
- Limits by construction: no orphan GC (rows for deleted files stay forever), no schema
  version, no migration path, single connection with no locking strategy (two instances on
  the same image = last writer wins), 8 columns hard-wired by position, the DB lives in
  CONFIG not STATE, window geometry is meaningless under Wayland (clients cannot
  self-position; the README's own LIMITATIONS say the display configuration must not change
  and WM-maximized windows break restore) [README.md LIMITATIONS].

## 3. Verdicts for blik (against v0.4.1 + the 2026-08-29 rulings)
- Per-image view-state restore (zoom + rotation + pan keyed by file): blik: PARTIAL (since
  2026-11-24, T-333: `[view] remember = "session"` gives each picture its zoom, pan, scale mode
  and rotation back within a session, keyed by path + size + mtime; nothing is persisted).
  PROPOSED: POST-1.0 (per-image view-state restore is post-1.0 by ruling). Re-engineered
  when it lands: key by canonical realpath + optional content hash so state follows renames;
  store only zoom / rotation / pan; write on change with a short debounce, not only on
  close; parameter binding; a schema version; orphan GC; the store in `$XDG_STATE_HOME/blik`
  next to the v0.5 `targets.toml`.
- A central per-image state store at all: blik: MISSING (no DB; the only persisted state in
  v0.5 is `targets.toml`). PROPOSED: POST-1.0 with the first consumer (persistent marks,
  view-state) - shufti shows one table is enough; do not add a DB before a feature needs it.
- Window position + size restore: blik: MISSING. PROPOSED: REJECT (Wayland cannot
  self-position; blik is fullscreen/tiled under sway; "resume last session" v0.8 restores
  the DIRECTORY + file, not geometry).
- Key by raw path string: PROPOSED: REJECT (see above).
- Save only on close / nav: PROPOSED: REJECT as-is; blik's cull already writes results
  directly and its post-1.0 state writes must be crash-tolerant.
- SQL by string concatenation: PROPOSED: REJECT (rusqlite bind params, if a DB ever ships).
- No orphan GC / no schema version / DB in ~/.config: PROPOSED: ADD the opposites in the
  post-1.0 slice (`user_version` pragma, vacuum on demand, XDG_STATE_HOME).
- Unsorted glob navigation: blik: HAVE sorted `[view] sort` (name/mtime/size). PROPOSED:
  KEEP.
- Fit / 1:1 / rotate / wheel zoom / fullscreen / slideshow: blik: HAVE all but fullscreen
  (v0.8). PROPOSED: KEEP; ADD v0.8 fullscreen.
- Fixed 1.05 zoom step: blik: HAVE zoom + zoom-to-cursor. PROPOSED: KEEP.
- Synchronous next-image load: blik: HAVE prefetch radius 3 + in-flight handoff. PROPOSED:
  KEEP. [2026-09-01 v0.4.2 SUPERSEDES the radius-3 / 512 MiB mechanism: `[perf] cache_mb`
  (default 256) caps the cache, the radius is derived 1..8 from it and the current entry's
  size, neighbours are cached at FIT size (fast_image_resize), full-res re-decoded on demand
  when zoomed past fit; headless --selftest RSS on the 16 MP folder 506 -> 150 MB, windowed
  numbers pending the next bench - journal 0024]
- Extension-only format detection: blik: HAVE extension today, magic-byte sniff v0.8.
  PROPOSED: KEEP v0.8 as ruled.

## Top thing to steal
The concept - a central store of per-image view state (zoom, rotation, pan) for O(1)
restore-on-open, one table, tiny - re-engineered: canonical-path (+ optional hash) key,
write-on-change, bind params, schema version, orphan GC, XDG_STATE_HOME, NO window geometry.
All of it POST-1.0 by ruling.

## Reject / overkill for blik
Window-geometry persistence, raw-string keys, string-built SQL, config-dir state, glob-order
navigation, synchronous loads, PyQt5.

## Round 2 (2026-11-14, T-089): the decoders and the first paint
Source: reference/shufti/ (HEAD 48c98e9, 2024-08-08; no newer commit on 2026-11-14), one file,
shufti.py (420 lines). Licence BSD-2-Clause: LICENSE:1. Under D-159 the code may be copied with its
notice.
- **Every picture through `QPixmap(path)`** [shufti.py:142, :377]: Qt's own image plugins (JPEG,
  WebP and JPEG XL only where qt6-imageformats or a kimageformats plugin is installed), full size,
  on the window thread. No scaled decode, no progressive display, no tiles, no prefetch.
- **Archives:** none.
- Findings for blik: none new.
