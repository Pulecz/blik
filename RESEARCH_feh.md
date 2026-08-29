# RESEARCH: feh

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last verified: 2026-08-27. Changelog: 2026-08-27 written; 2026-08-29 unfrozen (rule change). Source: reference/feh/ (behavior + ideas only).
License: MIT-style ("MIT-feh": MIT + an acknowledgment-in-docs clause) - confirmed; behavior-only study
triggers no obligation. Lang: C, Imlib2, X11.

## The --action system (feh's file-op model) - most important
- 10 fixed numbered slots (`--action`=0..`--action9`=9) bound to keys Return/1..9. Action = a shell string
  run via `system()` (blocking, no exit handling). No env vars; everything via format specifiers.
- Modifier prefixes on the action STRING: leading `;` = HOLD (after running, reload current + STAY, for
  in-place mutation); leading `[Title]` = a menu/legend label (stripped before exec).
- Format specifiers (feh_printf): `%f`/`%F` filename raw/SHELL-ESCAPED (`%f` rejected in actions - must use
  `%F`), `%n`/`%N` basename, `%m` mode, `%u`/`%l` index/count, `%w %h` dims, `%p`/`%P` pixels, `%s`/`%S`
  size raw/human, `%t` format, `%g`/`%W` window geom, `%z` zoom, `%r` rotation, `%L` writes filelist to a
  temp file + substitutes its path, `%%` literal.
- CULL LOOP semantics (keyevents.c): after a normal action feh STATs the file: if it VANISHED (moved/
  deleted) -> drop from list + advance; else advance. Hold action -> reload + stay. This "did the file
  leave the folder? drop+advance" IS a keypress-cull loop, achieved without feh knowing move/copy semantics.
- Built-in delete: `remove` (drop from list) vs `delete` (hard `unlink()`, batched) - NO trash, move, copy,
  or undo.
- blik verdict: ADD the cull-loop SEMANTICS as first-class (move/copy/trash-to-target on a keypress, then
  advance; the file leaving the folder is INTENDED state, not inferred from stat). ADD the `;` hold flag
  (mutate-in-place -> reload, don't advance - perfect for crop/rotate/convert). ADD the format-specifier
  VOCABULARY, but resolve tokens IN-PROCESS into argv vectors (no shell, no `%f`/`%F` footgun). REJECT
  `system()`+shell (injection/blocking/escaping) - blik execs argv directly or runs native ops; shell only
  via the optional Lua/CLI layer. REJECT the 10-fixed-slots rigidity (TOML binds any key to a named op).
  REJECT hard-unlink-no-trash (default to XDG trash + undo; permanent delete = explicit opt-in). ADD the
  `[Title]` label (powers an on-screen action legend).

## Thumbnails / cache -> resolves O-4
- Fully FREEDESKTOP Thumbnail Managing Standard: `$XDG_CACHE_HOME/thumbnails/<size>/<md5(file://URI)>.png`,
  size buckets normal=128 / large=256 / x-large=512 / xx-large=1024, PNG with Thumb::URI + Thumb::MTime
  metadata, validated against source mtime; opt-in `--cache-thumbnails`.
  - blik: ADD (strong steal, resolves O-4) - use the freedesktop shared thumbnail cache (path + md5(URI) +
    size buckets + mtime validation). Interop with every other Linux image app + file manager, near-free
    correctness. Contact-sheet grid: HAVE (GPU-tiled). Static `--index` PNG poster: DEFER (a
    `blik contact-sheet -o` CLI export). Per-cell metadata caption: ADD (toggleable).

## Config: keys / buttons / themes
- `~/.config/feh/keys`: `action_name key1 [key2 [key3]]` (up to 3 bindings/action), `mod-keysym` grammar
  (`C-`/`S-`/`1-`Alt/`4-`Super), `#` comments; empty binding = UNBIND a default; NO conflict detection.
  Model is action->keys (feh owns the action list). `buttons` file = same for mouse. `themes` = named
  bundles of CLI options (`--theme name` or symlink argv[0]).
  - blik: ADD the plain-text keymap w/ multi-binding + modifier chaining, but INVERT to key->named-op (TOML
    tables) and use platform-neutral (winit/xkb) key names not X11 keysyms (REJECT). ADD "empty = unbind".
    ADD conflict VALIDATION at load (REJECT feh's silent no-check). Mouse -> a `[mouse]` TOML table (one
    file). Themes -> blik PROFILES/presets in TOML (`[profile.cull]`, `--profile`) - genuinely useful for
    cull-mode vs view-mode. REJECT symlink-argv[0] dispatch.

## CLI surface worth carrying
- ADD: sort (`none|name|filename|dirname|size|mtime|width|height|pixels|format` + reverse + version/natural
  sort; note the cost TIERS - name free, size/mtime need stat, dims need preload); filelists (`--filelist`
  read/write a session list, `-`=stdin, `--start-at`) - save/restore a cull session, feed from `find`;
  slideshow delay + `--on-last-slide` policy; info-overlay (`--info` static templates AND optional command
  output; `--draw-exif`); CAPTIONS (`--caption-path dir` reads `dir/img.txt`, `c` = in-app caption edit +
  save) - a tiny built-in sidecar-text editor (light ADD, cull annotation); structural edit `--edit`
  (`<`/`>` rotate, `_` flip, `|` mirror WRITE BACK; lossless JPEG, resets EXIF orientation) + `save_image`
  copy to `--output-dir` (HAVE/ADD - do lossless JPEG, prefer copy-on-save); recursive; `--loadable`
  (print only decodable files - a validate mode).
- REJECT/skip: wallpaper/root-window (`--bg-*`, X11-only); X11 plumbing (`--class`, xinerama, `--insecure`
  HTTPS-noverify, ImageMagick-timeout fallback); `--montage`/`--index` as image GENERATORS -> DEFER to CLI.

## Top 3 to steal
1. The cull-loop semantics decoupled from the mechanism (op -> if file left folder, drop + advance; if
   mutated in place, reload + stay) - blik native (XDG trash + undo), not stat-inference.
2. Format-specifier VOCABULARY for naming destinations / batch ops - resolved in-process into argv, no shell.
3. The freedesktop shared thumbnail cache (md5(URI) + size buckets + mtime) - resolves O-4.
