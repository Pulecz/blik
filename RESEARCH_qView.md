# RESEARCH: qView

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last verified: 2026-08-27. Changelog: 2026-08-27 written; 2026-08-29 unfrozen (rule change). Source: reference/qView/ (behavior + ideas only).
License: GPL-3.0 (confirmed). Lang: C++/Qt5-6. Identity: "an image viewer designed with minimalism and
usability in mind." Architecture: QVApplication -> MainWindow (chrome/file-ops) -> QVGraphicsView
(zoom/pan) -> QVImageCore (async load/cache/sort).

## Distinctive lessons + draft verdicts
- Async neighbor-preload + cost-bounded shared cache + IN-FLIGHT HANDOFF (qvimagecore.cpp): a static QCache
  keyed by path+size+colorspace, decode on worker threads, PRELOAD neighbors +/-1 (or +/-4 aggressive),
  cost-based (KiB) eviction, refuse files > half the cache; and if you race ahead to a file the preloader
  is mid-decode on, CONSUME that pending result instead of re-reading. Plus a LAZY folder rescan (only if
  >3s since last load) so rapid next/next stays fast.
  - blik: ADD (TOP PRIORITY) - this is the nav-smoothness engine, enriches S2's prefetch model: worker-pool
    decode of +/-N neighbors, byte-cost eviction, in-flight handoff, lazy rescan. A keyboard culler lives
    or dies here.
- Two-tier zoom: cheap QTransform scale NOW + a debounced 50ms CPU resample (Qt::SmoothTransformation) of
  the source to exact screen pixels. Cursor-anchored zoom with sub-pixel rounding-error accumulation (no
  drift); nearest-vs-linear filter toggle by zoom level (pixel-peeping); huge virtual pan space; mirror/flip
  as free transform-sign flips; GIF/APNG via a per-frame resample.
  - blik (egui/GPU): REJECT the CPU-resample tier (GPU bilinear is smooth for free). ADD: cursor-anchored
    zoom + rounding-error accumulation, nearest/linear toggle by zoom threshold, huge pan space, mirror/flip
    as transform-sign flips. Animation = a frame clock (GPU avoids qView's per-frame resample cost).
- Minimal-but-discoverable UX: NO menubar/toolbar by default (OS titlebar + image only); EVERY action is
  always keyboard-live (cloned into a hidden action set added to the window, so accelerators fire with no
  visible menu); one rich right-click context menu; status info in the WINDOW TITLE (name / index/count /
  +WxH+size); errors PAINTED on the canvas (no dialog).
  - blik: HAVE/ADD - this is exactly blik's "minimal + usable" recipe: no persistent chrome, full keyboard
    always live, info in title/overlay, errors on canvas, one context menu. (Auto-resize-window-to-image +
    borderless-titlebar toggle: DEFER/REJECT - fight Wayland tiling + CSD.)
- File ops: Move-to-Trash (freedesktop; on Linux it shells to `gio trash`) + Delete-Permanently + UNDO
  stack ({trashPath, originalPath} restored by rename); Rename, Copy/Paste image+URL, Open-With from
  .desktop, AfterDelete=prev/next/stay, AskDelete confirm w/ don't-ask-again.
  - blik: ADD trash + UNDO stack (organizer core; use a Rust XDG-trash crate, NOT `gio`). Open-With: DEFER.
    Confirm-with-don't-ask-again: ADD.
- Sort: natural (QCollator numeric) / date / size / type / RANDOM (stable per-folder seed), asc/desc;
  extension-first folder scan with OPT-IN MIME content sniffing (default extension-only for speed); skip
  hidden (opt); auto-skip now-missing files during nav.
  - blik: ADD natural + random (+ date/size); ADD extension-first + opt-in MIME; ADD auto-skip missing.
- Config: QSettings/INI with a SINGLE `settingsUpdated()` signal every component subscribes to (clean
  observer). Recents (max 10, existence-audited, debounced 500ms write). GAP: qView does NOT persist the
  last image/zoom/pan - only window geometry + recents.
  - blik: ADD the observer shape (TOML + one change-signal -> all subsystems re-read); ADD recents with
    existence-audit + debounced write. REJECT the GUI options dialog (blik = TOML + external scripting).
    BEAT qView: persist "resume where you left off" (last folder, cursor, zoom, pan) - ties to shufti's
    per-image state + O-5. Remappable-shortcuts-as-strings -> the TOML keybind table (ADD).
- Per-display ICC color management: DEFER (valuable for Wayland color-accurate viewing, heavy; post-MVP).
  SVG rendered at largest screen dimension for crispness: ADD (small).

## Top 3 to steal
1. Async neighbor-preload + cost-bounded shared cache + IN-FLIGHT HANDOFF + lazy folder rescan - the
   instant-next/prev engine (enriches S2).
2. Cursor-anchored zoom + rounding-error accumulation + zoom-driven nearest/linear toggle (the details that
   make zoom FEEL right on the GPU path).
3. The minimal-but-discoverable UX recipe (no chrome, full keyboard always live via a hidden action set,
   info in title, errors on canvas, one context menu). Plus BEAT qView's gap: ship true resume-last-session.
