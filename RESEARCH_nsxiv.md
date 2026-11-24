# RESEARCH: nsxiv

> D-159 (2026-10-13): blik is GPL-3.0-or-later (D-129), so this file's "behavior + ideas
> only" guard is superseded where the licence named below allows code reuse: MIT, BSD,
> Apache-2.0, MPL-2.0, LGPL and GPL-2.0-or-later / GPL-3.0-or-later code may be copied with
> its notices; GPL-3.0-only code only per case with the owner. T-089 re-reads the code.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-11-14 (round 2 section, reference/nsxiv 691574e). Changelog: 2026-11-24 the
folder watch flipped to HAVE (T-326); 2026-11-24 the mark range and invert flipped to HAVE
(T-329); 2026-11-14 round 2 (T-089): the decoders, big pictures, archives and the first
paint read from the clone, the licence from its source; 2026-10-08 on-disk thumbnail cache
and the JPEG embedded-thumbnail fast path flipped to HAVE (T-015, T-050); 2026-09-16
rotate/flip write-back flipped (v0.6, journal 0029); 2026-09-01 -r recursive flipped to HAVE
(v0.5.1); 2026-09-01 [keys.tree] landed (v0.5); 2026-09-01 measured section replaced by the
published 2026-09-01 numbers (-n INDEX); 2026-08-27 written; 2026-08-29 unfrozen (rule
change); 2026-08-29 refreshed (blik status vs v0.4.1 + rulings, citations re-checked,
measured section added). Source: reference/nsxiv/ (behavior + ideas only). License:
GPL-2.0-or-later (confirmed) - described behavior + ideas ONLY, no code copied. Lang: C,
Imlib2, raw Xlib. Two modes: MODE_IMAGE, MODE_THUMB, over one global `files[]` array.

- Source read: `reference/nsxiv/` at c279758 (2026-05-01, "README: update loc badge", `git
  describe` = v34-7), cloned from the github.com/nsxiv/nsxiv mirror; the primary host is
  codeberg.org/nsxiv/nsxiv. Every `file:line` below was re-checked against that clone on
  2026-08-29.
- Upstream state: MAINTAINED, slow cadence - v32 2023-10-01, v33 2025-01-26, v34 2026-02-04
  (codeberg tags page + etc/CHANGELOG.md:11-12). 7 commits since v34, all docs/CI. Installed
  here: 34.
- Identity: the suckless-style sxiv fork; a keyboard viewer + thumbnail mode whose ONLY
  file-operation story is the external `key-handler` script.

## Verdict legend
`blik: HAVE / PARTIAL / MISSING (evidence). PROPOSED: ADD <slice> | REJECT why | POST-1.0 |
KEEP` (slices per blik-truth.md).

---

## 1. The key-handler pattern (nsxiv's culling model) - most important
- A prefix key `Ctrl-x` (g_prefix_external) [config.def.h:107; commands.c:115] ARMS a
  one-shot; the NEXT key is passed to `run_key_handler` [main.c:623,753].
- Target set = MARKED files if in thumb mode AND any marks exist, ELSE the current file
  [main.c:626,630] ("marked-if-any-else-current").
- Passed to the script: argv[1] = the key combo as `C-`/`M-`/`S-` + keysym name
  [main.c:651-655]; STDIN = target file names one per line, NUL-separated under `-0`
  [main.c:671]; env `NSXIV_USING_NULL` [main.c:649]. Script path fixed:
  `$XDG_CONFIG_HOME/nsxiv/exec/key-handler` [main.c:983; etc/nsxiv.1:561].
- Spawned via `posix_spawnp` [util.c:300-320] and BLOCKED on with `waitpid` [main.c:677] -
  the UI is frozen ("Running key handler..." in the bar, watch cursor [main.c:646-648]);
  input events that arrived meanwhile are DROPPED [main.c:697-698].
- Afterwards nsxiv INFERS what happened by stat-diff: it stat()ed each target before, and
  after the script it re-stats; a changed mtime OR a failed stat marks the thumb for reload
  and sets `changed` [main.c:661-666,680-692]. In image mode `changed` -> close +
  `load_image` [main.c:702-705], and `load_image` removes files that fail to load
  [main.c:381-400]; in thumb mode the thumb is unloaded and the idle loop reloads it,
  removing the entry when the reload fails [main.c:797-807]. So a moved/deleted file IS
  dropped in both modes, one event-loop turn later. It never learns what the script did - no
  structured protocol. blik: HAVE (v0.2 native cull built on exactly this INTERACTION model:
  a keystroke acts on marked-if-any-else-current, targets are `[targets]` slots 1-9,
  move/copy/trash/undo native + async, the list model updated directly - no stat-diff, no UI
  block; ARM-LOCK `c` replaces the prefix key). PROPOSED: KEEP. External hook as a
  power-user extra = O-3 IPC/hooks, ruled POST-1.0. REJECT spawn + waitpid + stat-diff as a
  mechanism.

## 2. Marking model
- Per-file bit `FF_MARK` [nsxiv.h:103]; globals `markcnt`, `markidx` (anchor), `prefix`
  [main.c:71-73]. Keys: `m` toggle, `M` range from anchor, `Ctrl-m` invert, `Ctrl-u` clear,
  `N`/`P` jump to next/prev mark [config.def.h:124-129; commands.c:174-225]; right-button
  drag PAINTS marks in thumb mode [config.def.h:204 `t_drag_mark_image`]. Display: `*` in
  the bar / a corner square on the thumb. TRANSIENT (in-memory, lost on quit). Picker mode:
  `-o` prints marked files on quit, `Q` (g_pick_quit) prints the current file if nothing is
  marked [options.c:112; commands.c:48-68; config.def.h:103]; `-0` NUL-separates
  [options.c:124]. blik: PARTIAL (marks `m` toggle / shift+m clear / count; right-click mark
  in the grid; anchor/range/invert since T-329; paint/jump + named bins + `%m` token
  PLANNED). Persistent marks/flags: ruled POST-1.0. PROPOSED: ADD paint/jump (range/invert
  done, T-329) in the slice
  where marks are next touched (not ruled to a version - flag for the owner; v0.8 table
  stakes is the natural home). Picker `-o`: POST-1.0 (the re-scoped S4 `--print` CLI verb is
  the same idea).

## 3. Thumbnail / gallery mode
- Parallel `thumbs[]` next to `files[]`; size levels {32,64,96,128,160}, startup index 3 =
  128 [config.def.h:85-88]; Imlib scaled with AA; EXIF-embedded-thumbnail fast path
  (libexif, default-on optional dep) [thumbs.c:318-345; config.mk:17]; disk cache under
  `$XDG_CACHE_HOME/nsxiv/` (fallback `~/.cache/nsxiv`) mirroring the source path
  [thumbs.c:214-228,48-52], validity = mtime EQUALITY [thumbs.c:68,113], written atomically
  via `mkstemp` + `rename` [thumbs.c:130-137]. Lazy incremental load from the idle loop
  [main.c:797-816]; only the visible range [first,end) stays in memory, the previously
  rendered range is unloaded on every relayout [thumbs.c:480-485]. Double-click window 300
  ms [nsxiv.h:123]. blik: HAVE (v0.3 virtualized grid, Thumbnailer worker pool, 256 MiB
  in-memory thumb cache, click / double-click / right-click). On-disk cache HAVE since
  0.6.24 (T-015, D-112: the freedesktop layout, see feh, not nsxiv's private mirror tree;
  off by default; temp file + rename). EXIF-thumb fast path: HAVE for JPEG in the GRID
  (T-050, journal 0094: the EXIF / MPF preview, else a scaled decode); RAW
  embedded-preview-first is post-1.0 (T-053, D-111). PROPOSED: KEEP.

## 4. Config model
- Compile-time `config.def.h` (suckless) + CLI flags; NO runtime config file. Keybinds are a
  flat table `keymap_t {mask, ksym_or_button, cmd{func, mode}, arg}` [nsxiv.h:158-168], one
  table for keys [config.def.h:100] and one per mode for mouse buttons
  [config.def.h:191,202]; a mode filter on each command; ALL rows matching a key run
  (process_bindings ORs their dirty flags) [main.c:713-729]; typed digits accumulate a
  vim-style count prefix consumed by the next command (`5G`, `3n`) [main.c:757-760]; each
  command returns "dirty" and the loop redraws once [main.c:764-765]. blik: HAVE (TOML
  `[keys]` tables at runtime, `[keys.tree]` since v0.5). Count prefix: MISSING. PROPOSED:
  KEEP the (modifiers, key, command, arg, mode) shape - it is what the TOML tables encode.
  REJECT the digit count prefix: blik's bare 1-9 ARE the cull slots, a count prefix would
  collide with the core key model. REJECT multiple commands per key (config presets POST-1.0
  may revisit).

## 5. Other
- inotify autoreload of the current file [autoreload.c:28-58; config.mk:12] - blik: MISSING
  (the shown file's reload); the folder watch HAVE (0.6.118, T-326) reloads no changed
  file. PROPOSED: POST-1.0.
- Alternate-image toggle `''` (ci_alternate jumps to the previously viewed index)
  [commands.c:273-275; main.c:70,395] - blik: MISSING; the v0.9 compare view (2-up linked
  zoom/pan) is the ruled answer. PROPOSED: v0.9 - note that a one-key "flip to previous" is
  a cheaper sibling worth adding alongside.
- In-memory rotate/flip are view-only [config.def.h:184]; on-disk edits delegated to the
  key-handler - blik: view rotate HAVE, rotate/flip write-back HAVE (v0.6, 2026-09-16,
  in-process lossless).
- Ingestion: `-i` stdin list, `-r` recursive, `-0` NUL [options.c:108,115,124; main.c:119] -
  blik: `-r` HAVE (v0.5.1, plus `[view] recursive` and the tree's shift+Enter); stdin list /
  NUL MISSING (adjacent loads POST-1.0). PROPOSED: POST-1.0 for the lists.
- Color correction (gamma/brightness/contrast keys) - blik: MISSING; light color adjustments
  ruled POST-1.0. PROPOSED: POST-1.0.

## Measured on this rig (2026-09-01; the 2026-08-29 calibrate rows are superseded)
PUBLISHED in BENCHMARKS.md (twelve viewers, N=20 warm / N=7 file-cold - three cold runs lost
to the Xwayland "window never mapped" race): nsxiv 34 (Xwayland, Imlib2) opens the 16 MP
JPEG to pixels in 131 ms warm / 136 file-cold (3rd of twelve, tied with imv, 2 ms behind
feh - same Imlib2 decode path; window mapped 88 / 92), next-image 107 ms with `space` (no
prefetch: it decodes on the key), idle 0%, RSS 138 MB (2nd lightest after feh's 81). blik:
241 / 263, map 161, next 42, RSS 469. The 2026-08-29 "next_key NOT VALIDATED" was the
harness's fault: `nsxiv FILE` is a ONE-image list, so `space` had nowhere to go; the driver
now runs `nsxiv -n INDEX DIR` and the key was proven in every valid run. The key choice was
RIGHT (`space` = i_navigate +1 [config.def.h:150], as are `n`, `p`, BackSpace).

## Top 3 to steal
1. The cull INTERACTION model (keystroke -> action over marked-if-any-else-current) - blik
   already ships it natively (v0.2); nsxiv's spawn -> stdin -> waitpid -> stat-diff back
   half is what NOT to do.
2. The full mark vocabulary: anchor + range (`M`), invert, clear, paint-by-drag, jump
   next/prev mark - the concrete list for blik's PLANNED marks work (anchor, range and
   invert built, T-329).
3. The gallery primitives: parallel thumb array, visible-window load/unload, EXIF-thumb fast
   path, atomic mkstemp+rename cache write (reimplement on the freedesktop layout for O-4).

## Reject / overkill for blik
Compile-time config.h; the external key-handler as THE file-op mechanism (blocking spawn,
stat-diff inference, dropped input); the vim digit prefix (collides with the 1-9 cull
slots); a private thumb cache tree instead of the freedesktop layout; raw Xlib/X11 (blik is
native Wayland); color-correction keys in a viewer.

## Round 2 (2026-11-14, T-089): the decoders, big pictures and the first paint
Source: reference/nsxiv/ (HEAD 691574e, 2026-09-15). Licence GPL-2.0-or-later: main.c:8-9
("either version 2 of the License, or (at your option) any later version"); LICENSE is the GPL-2.0
text. Under D-159 the code may be copied with its notice.
- **Every format through Imlib2** [image.c:191, :270 `imlib_load_image_frame`]: animated GIF and
  WebP frame by frame through Imlib2's own multi-frame API since Imlib2 1.7.5 (the comment at
  :301). JPEG XL, WebP and HEIF come from Imlib2's loaders. JPEG at full size.
- **EXIF orientation:** Imlib2 turns JPEGs itself since 1.7.5; libexif only for the rest
  [image.c:93-106, :301-306].
- **No progressive display, no tiles:** the picture is decoded whole, then drawn by Imlib2 at
  the shown size [image.c:518 `imlib_render_image_part_on_drawable_at_size`], anti-aliasing off
  in thumbnail mode (:172).
- **Thumbnails cached on disk** [thumbs.c:37-49 `cache_dir`, `tns_cache_filepath`], skipping
  pictures that are inside the cache folder itself.
- **Archives:** none.
- **The first paint:** load on the main thread, then draw; no prefetch of the neighbours (no
  preload code in the clone).
- Findings for blik: none new.
