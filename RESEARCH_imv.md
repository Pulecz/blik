# RESEARCH: imv

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last verified: 2026-08-27. Changelog: 2026-08-27 written; 2026-08-29 unfrozen (rule change). Source: reference/imv/ (read behavior + ideas
only). License: MIT (confirmed). Lang: C, X11+Wayland, GL-rendered, keyboard-driven.

## What imv is
A lightweight GL image viewer for tiling WMs with an INI config + a trie-based bind/command engine +
socket IPC. No native file ops (shells out via `exec` = system()).

## Distinctive lessons + draft verdicts (blik: HAVE/ADD/REJECT/DEFER)
- Backend seam: `window.h` opaque `imv_window` + a fat tagged-union `imv_event` (incl. an injected CUSTOM
  variant) + ~15 free functions; TWO impls (wl_window.c / x11_window.c) chosen at COMPILE time (two
  binaries + a wrapper). Shared xkb->descriptor layer (keyboard.c) decouples input from the display backend.
  - blik: REJECT the link-time two-binary swap (winit/egui already give a runtime Wayland-first seam). ADD:
    keep a thin event-seam + a CUSTOM/injected event variant to route scripted (Lua) commands through the
    same loop.
- Config + binds: INI (inih), `[binds] keys = cmd; cmd`. Keys are literal chars or `<Mod+Key>` descriptors
  (fixed order Ctrl+Meta+Shift); MULTI-KEY SEQUENCES by concatenation (`gg`, `<Ctrl-a>p`) stored in a TRIE
  (binds.c) with partial/match/invalid lookup + DOUBLE-ESC abort. Commands are a flat name->handler
  registry (commands.c); `bind` is itself a command (live rebinding); aliases resolve recursively; a `:`
  ex-console runs the same command table.
  - blik: REJECT the INI format (TOML), but ADD the `<Mod+Key>` descriptor grammar INSIDE TOML string
    values; ADD the trie multi-key + double-esc; ADD the named-command registry + single dispatch sink
    (the key structural idea); DEFER the `:` console/palette + aliases.
- `exec` = `system(argstr)` after exporting ~13 `imv_*` env vars (current file/index/count/dims/scale...).
  This is imv's ENTIRE file-ops story (delete/tag/rotate = shell out).
  - blik: REJECT system()+env-vars for the core cull path (blik cull is native). ADD the idea as the
    optional Lua hook - expose the same STATE SURFACE (the env-var list is a good spec of "what a script
    needs") to Lua, not to a shell.
- Decoder abstraction (the cleanest thing here): two levels - `imv_backend` factory with tri-state probe
  (SUCCESS / BAD_PATH / UNSUPPORTED) + ordered fallback + self-sniffed magic bytes; `imv_source` vtable
  (load_first_frame / load_next_frame for animation + frametime). Decode runs ASYNC on a background thread,
  posts frames via callback; output normalized to ABGR bitmap or vector.
  - blik: ADD (near-direct port) - a `Decoder` trait with a tri-state `probe()` + ordered fallback and a
    `Source` (first/next frame + duration), decoded async on a threadpool with neighbor prefetch. Rust
    collapses most formats into one `image`/`zune` backend + special decoders (RAW/HEIF/JXL/SVG) behind it.
- Navigator = playlist (ordered paths + cursor) with a dirty flag (poll_changed) + mtime watch -> LIVE
  RELOAD; remove-updates-selection-by-last-direction (matters for cull cursor landing).
  - blik: ADD (core); live-reload ADD.
- Overlay + title = programmable templates: default title uses `${imv_*}` vars; `generate_env_text` runs
  `wordexp()` expanding `$vars` and `$(cmd)`.
  - blik: ADD the user-configurable `{token}` overlay/title idea (index/count/name/dims/EXIF), but REJECT
    the wordexp/`$()` mechanism - use SAFE `{token}` interpolation over blik's state (no shell). egui draws
    the overlay natively.
- IPC (`imv-msg <pid> <cmd>` over a socket -> CUSTOM event): DEFER (route via Lua/socket later).
- Slideshow: DEFER.

## Top 3 to steal
1. The two-level decoder abstraction (tri-state probe + ordered fallback + self-sniff magic; Source vtable
   for animation; async decode on a thread) - a clean Rust trait pair.
2. The trie multi-key bind engine + `<Mod+Key>` descriptor grammar + double-esc, fed by a shared
   xkb->descriptor layer decoupled from the display backend.
3. One programmable STATE SURFACE driving title + overlay (and the optional Lua/CLI hook) - define blik's
   state vocabulary once; safe `{token}` interpolation, never shell.
