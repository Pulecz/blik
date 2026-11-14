# RESEARCH: feh

> D-159 (2026-10-13): blik is GPL-3.0-or-later (D-129), so this file's "behavior + ideas
> only" guard is superseded where the licence named below allows code reuse: MIT, BSD,
> Apache-2.0, MPL-2.0, LGPL and GPL-2.0-or-later / GPL-3.0-or-later code may be copied with
> its notices; GPL-3.0-only code only per case with the owner. T-089 re-reads the code.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-11-14 (round 2 section, reference/feh 4852b6f). Changelog: 2026-11-14 round 2
(T-089): the decoders, big pictures, archives and the first paint read from the clone, the
licence from its source; 2026-10-01 crop flipped to BUILT (v0.6, journal 0032); 2026-09-16
rotate/flip write-back flipped (v0.6, journal 0029); 2026-09-01 recursive flipped to HAVE
(v0.5.1); 2026-09-01 natural sort flipped to HAVE (v0.5 default); 2026-08-27 written;
2026-08-29 unfrozen (rule change); 2026-08-29 refreshed (blik status vs v0.4.1 + rulings,
citations re-checked, measured section added). Source: reference/feh/ (behavior + ideas
only). License: MIT-style ("MIT-feh": MIT + an acknowledgment-in-docs clause) - confirmed;
behavior-only study triggers no obligation. Lang: C, Imlib2, X11.

- Source read: `reference/feh/` = a 1-commit shallow clone of the tag `v3.12.3` (commit
  8a743ab, "Release v3.12.3", 2026-08-26) from github.com/derf/feh. Every `file:line` below
  was re-checked against that clone on 2026-08-29.
- Upstream state: ACTIVELY MAINTAINED by Birte Friesel. Release cadence from ChangeLog:1-40:
  v3.11.4 2026-04-02, v3.12 2026-04-06 (%f/%n now rejected in --action/--info:
  shell-escaping security fix, issue #821), v3.12.1 2026-04-06, v3.12.2 2026-05-07 (Xwayland
  menu focus fix), v3.12.3 2026-08-26 (non-ASCII in caption entry). No GitHub "Releases"
  objects, only tags + ChangeLog. Installed here: `feh version 3.12.3`, compile-time
  switches `curl exif inotify help magic stat64 verscmp xinerama`.
- Identity: X11 image viewer + slideshow + montage/index generator + wallpaper setter,
  scriptable through shell `--action` strings; no Wayland backend (runs under Xwayland, see
  Measured).

## Verdict legend
`blik: HAVE / PARTIAL / MISSING (evidence). PROPOSED: ADD <slice> | REJECT why | POST-1.0 |
KEEP` (slices per blik-truth.md: v0.5 tree, v0.6 structural edit, v0.7 CLI batch, v0.8 table
stakes + perf debts, v0.9 compare/color/JXL/RAW, v1.0, post-1.0).

---

## 1. The --action system (feh's file-op model) - most important
- 10 fixed numbered slots: `--action` = slot 0 [src/options.c:487], `--action1..9` = slots
  1-9 [src/options.c:736-760]; default keys action_0 = Return / 0 / KP_0, action_N = N /
  KP_N [src/keyevents.c:169-178]. An action is a shell string handed to `system()` after
  format expansion [src/slideshow.c:379-391] - blocking, exit status ignored beyond `== -1`.
- Modifier prefixes on the action STRING [src/options.c:945-954]: leading `;` = HOLD (after
  running, reload the current image and STAY - for in-place mutation); leading `[Title]` = a
  menu/legend label, stripped before exec.
- Format specifiers, `feh_printf` [src/slideshow.c:408, cases 431-592]: `%f` raw filename is
  now an ERROR inside shell commands ("not allowed in shell commands. Use %F instead")
  [src/slideshow.c:441] and `%n` likewise [src/slideshow.c:490]; `%F`/`%N` are shell-escaped
  [src/slideshow.c:451-459]; `%m` mode, `%u`/`%l` index/count, `%w %h` dims, `%p`/`%P`
  pixels, `%s`/`%S` size raw/human, `%t` format, `%g`/`%W` geometry, `%z` zoom, `%r`
  rotation, `%L` = write the whole filelist to a /tmp file once and substitute its path
  [src/slideshow.c:476-484], `%%` literal.
- CULL LOOP semantics, `feh_event_invoke_action` [src/keyevents.c:280-313]: in slideshow
  mode, after a normal action feh `stat()`s the file - if it VANISHED (moved/deleted) it is
  dropped from the list and the view advances, otherwise it just advances
  [src/keyevents.c:289-292]; hold action -> reload + stay [src/keyevents.c:287-288]. In a
  single-file window the window is destroyed instead [src/keyevents.c: 294-301]; in the
  thumbnail (index) window the selected cell is marked removed [src/keyevents.c:302-311]. So
  "did the file leave the folder? drop + advance" IS a keypress-cull loop, obtained without
  feh knowing move/copy semantics.
- Built-in delete: `remove` (drop from list only) vs `delete` (queue for hard `unlink()`)
  [src/keyevents.c: 577-586]; the unlink happens either immediately [src/filelist.c:117] or
  batched at exit [src/filelist.c:300-307]. NO trash, no move, no copy, no undo. blik: HAVE
  (v0.2 cull: bare 1-9 MOVE current-or-marked to `[targets]` slot N + advance, shift+1-9
  COPY, Delete = XDG trash, Shift+Delete = permanent, `u` = whole-batch undo; the file
  leaving the folder is INTENDED state, list updated directly, async). Hold-and-reload
  semantics for in-place mutation: MISSING. `[Title]` legend: PARTIAL (HUD shows the cull
  state; no per-slot legend in the truth table). PROPOSED: ADD to v0.6 structural edit the
  feh `;` semantic = "mutate in place -> reload, do not advance" (crop / rotate write-back /
  convert must land on the same image). KEEP the rest. REJECT `system()`+shell (blik runs
  native ops; a shell only via O-3 hooks POST-1.0), REJECT 10 fixed slots (TOML binds any
  key), REJECT hard-unlink-without-trash.

## 2. Thumbnails / index / freedesktop cache -> resolves O-4
- Opt-in `--cache-thumbnails` [src/options.c:371,543]. Fully FREEDESKTOP Thumbnail Managing
  Standard: size buckets normal=128 / large=256 / x-large=512 / xx-large=1024 chosen from
  the requested thumb size [src/thumbnail.c:186-208]; directory
  `$XDG_CACHE_HOME/thumbnails/<bucket>/` with `~/.cache/thumbnails` fallback
  [src/thumbnail.c:610-614]; file name = md5 of the `file://` URI
  [src/thumbnail.c:623-631,664]; PNG written to a temp fd with `Thumb::URI`, `Thumb::MTime`,
  `Thumb::Image::Width/Height` text chunks [src/thumbnail.c:721-736]; on read the stored
  MTime is compared to the source [src/thumbnail.c:757-766].
- The index/montage window is a static poster image (Imlib rendered), with per-cell captions
  (`--index-info`), and `--montage`/`--index` also write the poster to a file. blik: grid
  HAVE (v0.3 virtualized thumbnail grid, worker pool `[perf] thumb_workers`, in-memory 256
  MiB thumb cache); on-disk cache MISSING (O-4, ruled v0.8). PROPOSED: ADD v0.8 = exactly
  this layout (freedesktop path + md5(URI) + size buckets + Thumb::MTime validation) so blik
  interoperates with every file manager and other viewer. Static poster export: POST-1.0 (a
  CLI verb, fits the re-scoped S4 `--print`/thumb-to-file idea). Per-cell caption in the
  grid: POST-1.0.

## 3. Config: keys / buttons / themes
- `~/.config/feh/keys` (fallback `/etc/feh/keys`) parsed line by line as `action_name key1
  [key2 [key3]]`
  - at most 3 bindings per action, `#` comments, unknown action = warning
  [src/keyevents.c:225-257]. Key grammar = X11 keysym optionally prefixed by chained
  modifiers `C-` Control, `S-` Shift, `1-` Mod1 (Alt), `4-` Mod4 (Super)
  [src/keyevents.c:92-112; man/feh.pre:1525-1560]. An action listed WITHOUT keys unbinds its
  defaults [man/feh.pre:1566]. Model is action -> keys (feh owns the action list); no
  conflict detection anywhere in the parse loop (two actions may claim one key; last match
  order decides in the `feh_is_kp` chain).
- `buttons` file = the same grammar for mouse [man/feh.pre:1433,1925]. `themes` = named
  bundles of CLI options in `~/.config/feh/themes` or `/etc/feh/themes`, selected by
  `--theme name` or by the argv[0] name (symlink dispatch) [src/options.c:147-182]. blik:
  HAVE (TOML `[keys]` tables rebind everything, typos warned, keys applied in file order;
  `[mouse]` table with `click_navigates`). Unbinding a default = bind the key to the command
  `"none"` (crates/blik-core/src/config.rs test
  `keys_apply_in_file_order_with_a_same_key_warning`); two spellings of the same key warn
  "same key" and the later line wins (config.rs:476-479 apply_keys) - both HAVE. PROPOSED:
  KEEP key->named-op TOML (inverse of feh); nothing to add here. Themes -> config presets
  (vim/mc) are ruled POST-1.0. REJECT symlink-argv[0] dispatch, REJECT X11 keysym names.

## 4. Sorting
- `--sort`: none / name / filename / dirname / mtime / width / height / pixels / size /
  format [src/filelist.c:513-549], `--reverse` [src/filelist.c:554]; `--version-sort`
  switches name comparisons to `strverscmp` = natural number order [src/filelist.c:425-430;
  src/options.c:448]. Cost tiers are explicit in the code: width/height/pixels/format force
  a preload of every image, size/mtime force a stat pass, name is free
  [src/filelist.c:497-503]. blik: HAVE (`[view] sort` = natural (default, v0.5) | name |
  mtime | size + `sort_reverse`; name = plain byte order). PROPOSED: KEEP. REJECT
  width/height/pixels/format sort (needs a full decode pass; not a viewer job); EXIF-date
  sort is ruled POST-1.0.

## 5. Filelists / session / slideshow
- `--filelist FILE` reads AND rewrites a session list (`-` = stdin) [src/options.c:386,624],
  `--start-at` [src/options.c:407], `--on-last-slide hold|quit|resume` [man/feh.pre:662],
  slideshow delay `-D`. Recursive directory walk `-r`, `--loadable` prints only decodable
  paths (a validate mode) [src/options.c:375,588]. blik: slideshow HAVE (`s`, `[view]
  slideshow_secs`, `slideshow_loop` covers on-last-slide); `blik FILE|DIR` +
  `--single`/`--grid` HAVE; recursive HAVE (v0.5.1 `-r`); filelist read/write, stdin list:
  MISSING. PROPOSED: KEEP slideshow. "resume last session" is ruled v0.8 - a written
  filelist is one cheap way to implement it (path + index), note for that slice. stdin/`-f`
  filelists: POST-1.0 (recursive landed in v0.5.1; adjacent-folder loads stay post-1.0).
  `--loadable`: POST-1.0 CLI verb.

## 6. Info overlay, EXIF, captions
- `--info` = a format-specifier template OR a command whose stdout is drawn
  [src/options.c:436,793; src/imlib.c:1305 runs it through feh_printf]; `--draw-exif`
  (compile switch `exif`, present here) [src/options.c:431,775]. CAPTIONS: `--caption-path
  DIR` reads `DIR/<image>.txt` [src/options.c:366, 524]; key `c` = toggle_caption opens an
  in-window caption editor that saves the sidecar text [src/keyevents.c:195,440-445]; 3.12.3
  added non-ASCII entry. blik: overlay HAVE (`i`, `[info] fields` =
  name/index/path/dims/format/size/mtime/zoom/rotation/frame). Command-output overlay:
  MISSING. Caption sidecars written by blik: REJECTED by design (per-file sidecars).
  PROPOSED: KEEP; REJECT command-output overlay (shell) - O-3 hooks POST-1.0 cover it;
  REJECT caption editing (blik never writes sidecars; EXISTING companion files travel with
  move/trash, ruled v0.5-v0.8).

## 7. Structural edit (--edit) and save
- `--edit` enables `<`/`>` rotate, `_` flip, `|` mirror that WRITE BACK
  [src/keyevents.c:757-766 -> src/imlib.c:1559 `feh_edit_inplace`]; JPEG goes through
  `jpegtran -copy all` (lossless, exec'd, not linked) [src/imlib.c:1739-1780]; other formats
  are re-encoded by Imlib. `--output-dir` for saved copies [src/options.c:390,642]. blik:
  PARTIAL (2026-09-16: rotate/flip write-back BUILT v0.6 in-process via the turbojpeg
  crate - no jpegtran exec - + PNG re-encode; 2026-10-01: crop BUILT v0.6 (journal 0032,
  lossless MCU-snap); resize / convert still MISSING, later v0.6.x slices). PROPOSED: ADD
  v0.6 (already ruled); do lossless JPEG in-process (a Rust crate, not an exec of jpegtran)
  [DONE v0.6]; combine with the sec 1 hold semantic. Ruling note: feh resets EXIF
  orientation after a lossless rotate - v0.6 must do the same.

## 8. Out of scope (X11 plumbing)
- Wallpaper/root window (`--bg-*`), Xinerama, `--class`, `--insecure` HTTPS no-verify, curl
  URL loading, ImageMagick `--conversion-timeout` fallback, `--montage`/`--index` as image
  generators. blik: MISSING by design. PROPOSED: REJECT all (Wayland-first, no network, no
  wallpaper); poster export POST-1.0 per sec 2.

## Measured on this rig (2026-08-29)
From measured.md / bench/results/2026-08-29-desktop.md (bench/bench.py at 4315d80). PUBLISHED
row: feh 3.12.3 - window mapped warm 106 ms, open-to-pixels warm 118 ms, file-cold 128 ms,
next-image 128 ms, idle CPU 0%, RSS 81 MB. Notes that matter: feh is an X11 client running
under Xwayland (it is not a Wayland viewer); 4 warm + 1 cold runs were INVALID because the
window never mapped within the probe window (a map race, so warm N=16 and cold N=9 instead
of 20/10); NCC 0.10 = the title-bar offset in the fit-rect detector; next-image 128 ms
equals a cold open, i.e. feh has NO prefetch of the neighbour (it decodes on the keypress) -
blik's next-image is 40 ms with its radius-3 prefetch. Probe overhead (+24 ms median) is
identical for every viewer and is not subtracted. feh is second-fastest to open after
nsxiv's calibrate-only run and is the lowest-RSS viewer measured.

## Top 4 to steal
1. The cull-loop semantics decoupled from the mechanism (op -> if the file left the folder,
   drop + advance; if mutated in place, reload + stay) - blik already ships the first half
   natively (v0.2); the hold/reload half is the v0.6 structural-edit contract.
2. The format-specifier VOCABULARY (`%F %N %u %l %w %h %s %t %z %r %L`) as the model for
   blik's `[info] fields` tokens and a future `%m` marks token - resolved in-process into
   argv, never a shell string.
3. The freedesktop shared thumbnail cache exactly as feh does it (md5(URI) + size buckets +
   Thumb::MTime) -> the v0.8 O-4 design.
4. `--version-sort` as a separate switch rather than a changed default -> `[view] sort =
   "natural"` IS blik's default (v0.5).

## Reject / overkill for blik
`system()` action strings and the %f/%F escaping footgun (feh needed a security release for
it in v3.12); 10 fixed action slots; hard unlink with no trash/undo; X11 keysym key names
and argv[0] theme dispatch; wallpaper/root-window, Xinerama, curl/HTTPS loading, ImageMagick
fallback; command-output overlays; caption sidecar editing (blik never writes sidecars).

## Round 2 (2026-11-14, T-089): the decoders, big pictures and the first paint
Source: reference/feh/ (HEAD 4852b6f, 2026-09-16). Licence MIT-style: COPYING:1-4. Under D-159
the code may be copied with its notice.
- **Every format through Imlib2's loaders** [src/imlib.c:375 `imlib_load_image_with_error_return`].
  The decoders are Imlib2's, not feh's: Arch's imlib2 1.12.7 ships jpeg, webp, jxl, heif, svg and
  others (`pacman -Ql imlib2`, 2026-11-14). JPEG at full size, no scaled decode.
- **No progressive display:** the progress callback is set to none [src/imlib.c:163;
  src/gib_imlib.c:36], so a picture appears once whole.
- **Big pictures:** decoded whole, scaled in software by Imlib2 for each draw (X11, no GPU). No
  tiles.
- **URLs through libcurl** [src/imlib.c:50, :368-371 `feh_http_load_image`, a temporary file].
- **Archives:** none.
- **The first paint:** the load happens on the main thread before the window draws; no
  prefetch of the neighbours. `--preload` loads every file first only to sort it or drop the
  broken ones [src/filelist.c:310, :497-499].
- Findings for blik: none new.
