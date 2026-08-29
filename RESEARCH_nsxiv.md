# RESEARCH: nsxiv

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last verified: 2026-08-27. Changelog: 2026-08-27 written; 2026-08-29 unfrozen (rule change). Source: reference/nsxiv/ (behavior + ideas only).
License: GPL-2.0-or-later (confirmed) - described behavior + ideas ONLY, no code copied. Lang: C, Imlib2,
raw Xlib. Two modes: MODE_IMAGE, MODE_THUMB, over one global `files[]` array.

## The key-handler pattern (nsxiv's culling model) - most important
- A prefix key (`Ctrl-x`, cg_prefix_external) ARMS a one-shot; the NEXT key dispatches `run_key_handler`.
- Target set = MARKED files if any marks exist (thumb mode only), ELSE the current file. (Marked-if-any-
  else-current - clean, predictable.)
- Passes to the script: argv[1] = key combo string; STDIN = target filenames one per line (or NUL-sep with
  `-0`); env `NSXIV_USING_NULL`. Script path fixed: `$XDG_CONFIG_HOME/nsxiv/exec/key-handler`.
- Spawns via posix_spawn, BLOCKS (waitpid, UI frozen). Then INFERS what happened by stat-diff: mtime before
  vs after (changed -> reload) or stat now fails (moved/deleted -> unload thumb / drop from list). It NEVER
  learns what the script did - no structured protocol. Quirk: in thumb mode a script-deleted file lingers
  as a ghost cell until manual reload.
- blik verdict: ADD a NATIVE cull built on this INTERACTION model, REJECT the mechanism. Keep "a keystroke
  dispatches an action over the target set (marked-if-any-else-current)"; make the action native
  move/copy/trash to a TOML-mapped folder. Because blik KNOWS it moved A->B, it updates the list model
  directly (async, undoable) - no stat-diff guessing, no ghosts, no UI block. Recommended: a "cull/sort
  mode" with single-key bins (`1..9`/letters -> target dirs) - more discoverable than prefix-then-key. Keep
  an optional external/Lua hook as a power-user extra, not the mechanism.

## Marking model
- Per-file bit `FF_MARK` in files[]; globals markcnt + markidx (anchor). Commands: `m` toggle, `M` range
  from anchor, `Ctrl-m` invert, `Ctrl-u` clear, `N`/`P` jump to next/prev mark; right-drag paints marks in
  thumb mode. Display: `*` in statusbar / corner square on thumb. TRANSIENT (in-memory, lost on quit);
  `-o` prints marked files on quit (picker mode).
  - blik: ADD marks as first-class multi-select (per-file flag + count + anchor, range/invert/paint/jump).
    ADD beyond nsxiv: PERSIST marks + support multiple named mark-sets/bins. `-o` picker mode: DEFER.

## Thumbnail / gallery mode
- Parallel `thumbs[]`; size levels {32,64,96,128,160}; Imlib scaled + AA; EXIF-embedded-thumbnail
  fast-path; disk cache under `$XDG_CACHE_HOME/nsxiv/` mirroring source path, validity = mtime equality,
  atomic mkstemp+rename. Lazy incremental load; only visible+margin kept in memory, off-screen unloaded.
  Grid layout cols=win.w/dim; pixel->index hit-test; double-click <300ms opens image.
  - blik: HAVE/ADD (GPU-textured gallery). Steal: parallel array, visible-window load/unload, EXIF-thumb
    fast-path, mtime-keyed cache (but prefer the freedesktop thumbnail spec - see feh + O-4).

## Config model
- Compile-time config.h (suckless) + CLI flags only; NO runtime config file; keybinds are a flat
  `keymap_t {mask, ksym, cmd, arg}` table with a `mode` filter; multiple rows may share a key (all run);
  vim number-prefix accumulates counts (`5G`).
  - blik: REJECT compile-time config (TOML at runtime). STEAL the binding-table SHAPE
    `(modifiers, key, command, arg, mode)` -> TOML array-of-tables; ADD the vim number-prefix (great for
    `3` + move-to-bin) and the "command returns dirty" idea. DEFER multiple-actions-per-key.

## Other: inotify autoreload (ADD/DEFER); in-memory rotate/flip view-only + on-disk delegated (HAVE view,
REJECT editor); color correction (REJECT, editor); alternate-image toggle `''` (DEFER, cull compare);
recursive walk + stdin list + null-sep (HAVE - robust ingestion).

## Top 3 to steal
1. The cull INTERACTION model (keystroke -> action over marked-if-any-else-current) - built NATIVE, single
   key per target bin, replacing nsxiv's fragile spawn->stdin->waitpid->stat-diff back half.
2. The binding-table shape + vim number-prefix + "command returns dirty".
3. The lazy, mtime-cached, EXIF-fast-path thumbnail gallery primitives (reimplement on GPU + freedesktop).
