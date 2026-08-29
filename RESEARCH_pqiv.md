# RESEARCH: pqiv

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last verified: 2026-08-27. Changelog: 2026-08-27 written; 2026-08-29 unfrozen (rule change). Source: reference/pqiv/ (behavior + ideas only).
License: GPL-3.0-or-later (confirmed). Lang: C/GTK3 (~8.3k-line pqiv.c + backends/*.c). Identity: a fast
viewer whose spine is ONE sorted nav list that unifies loose files, archive members, and PDF pages.

## Core model (the spine)
- One global sorted list (a weight-balanced BOSTree): every viewable thing - filesystem file, archive
  member, PDF page, multi-frame - is a `file_t` node in this ONE tree. Nav = tree traversal. So "archive +
  filesystem unified" is not special-cased; archive members are just more nodes.
- TWO-PHASE lifecycle per node (the key elegance): `alloc_fn` (cheap: enumerate/expand, set metadata, NO
  pixels) vs `load_fn` (expensive: decode to a surface); `unload_fn` frees pixels. Lazy, gated by
  `is_loaded` + a per-node mutex.
  - blik: ADD - split blik's `Decoder` into ENUMERATE (cheap) vs DECODE (expensive). That split is what lets
    one file expand into N nav nodes.

## 1. Archive browsing (the cbz/comic feature)
- Two libarchive backends: archive_cbx (comics: cbz/cbr/cb7/cbt/cba - each entry -> a new file_t node named
  `archive#entry`, decode jpg/png) and archive.c (generic + recursive: each entry re-dispatched through the
  full backend matcher, so zip-in-zip / PDF-in-zip resolve). Archives treated as "logical directories" for
  next-dir jumps. Whole archive slurped into RAM; extraction is O(N) linear rescan per member -> O(N^2) to
  view a full comic (libarchive is streaming, no random access).
  - blik: ADD archive-as-virtual-nodes flattened into the one nav list (the cbz feature) - v1 = cbz/cbt via
    the Rust `zip`/`tar` crates with RANDOM-ACCESS by_index (fixes pqiv's O(N^2)); DEFER cbr/cb7 (rar/7z,
    needs a libarchive-class dep); DEFER recursive archive-in-archive. ADD the `archive#entry` virtual path
    (stable IDs for marks/config). REJECT whole-in-RAM + linear rescan (seekable per-entry + a decoded-
    surface LRU).

## 2. Loader backend model (vs blik Decoder)
- Interface = a struct of fn-pointers (alloc/free/load/unload/animation_init/animation_next_frame/draw) +
  a file-filter; each backend fills it. Dispatch = first handler whose filter matches (extension/glob or
  content-sniffed mime), explicit-arg fallback to handler[0]. Backends are dlopen .so plugins (or static).
  Animation hooks: init -> ms, next_frame -> ms.
  - blik: HAVE/ADD the vtable = blik `Decoder` trait; ADD the enumerate/decode split + optional animation
    hooks (decoder returns ms-to-next-frame - clean GIF/webp/APNG). ADD extension+content-sniff first-match
    dispatch. REJECT dlopen plugins (Rust static dispatch via enum / Box<dyn Decoder> + Cargo features).

## 3. Montage/thumbnail + ingestion
- Montage (grid) is its own input CONTEXT with cursor/page/mark bindings; --auto-montage when >1 image;
  thumbnails on file_t + adjacent-N preload; persistent cache = FREEDESKTOP thumbnail spec
  (XDG_CACHE_HOME/thumbnails/<size>/md5(uri).png). FOLLOW MODE = vimium-style: overlay typed mnemonics
  (asdfghjkl) on visible thumbnails, type the label -> jump there. Ingestion: `-` stdin image;
  `--additional-from-stdin` reads filenames/dirs live; `output_file_list` dumps the list to stdout;
  `--browse` (open a file -> also load its whole dir); inotify `--watch-files`.
  - blik: ADD grid as a distinct input context; ADD the freedesktop cache (confirms O-4); ADD adjacent-N
    thumb preload; ADD FOLLOW MODE (vimium labels on thumbnails - superb keyboard culling, on-brand); ADD
    stdin image + stdin filelist + output-selection (Unix glue: pipe fd/find in, pipe the marked set out);
    ADD `--browse`; DEFER live inotify (S5/notify crate).

## 4. Config + action model (confirms O-1)
- Action system: a flat enum (~90 actions) + a typed parameter union; actions are QUEUED on the main loop;
  the SAME action set drives keys, `--action`, config, and stdin remote-control. Keybindings = per-CONTEXT
  hash from a packed key value -> a binding that supports MULTIPLE actions per key AND key SEQUENCES/chords
  (nested, with a keyboard timeout). Custom INI-ish pqivrc with a hand-rolled binding mini-language; XDG
  search order. Marks/selection set (`marked` flag); `hardlink_current_image` hardlinks-or-copies into
  `./.pqiv-select/`; `command(STRING)` runs an external command on current/marked ($1=file, `>`popup,
  `-`pipe-marked-to-stdin, `|`filter-image-and-reload); 9 `--command-N` slots; `output_file_list`.
  - blik: ADD the action ENUM + typed param + key->[list of actions] + input contexts + optional chords
    (idiomatic Rust: `enum Action`, `HashMap<KeyChord, Vec<Action>>` per context) - the concrete shape of
    O-1's command-indirection; reuse one action list for keys + CLI + future IPC. REJECT the custom INI
    mini-grammar (blik = TOML: `[keys.default] "g g" = ["goto_first"]`). ADD marks/selection set; ADD the
    hardlink-else-copy-into-a-bucket primitive (generalize to move/copy/link into named cull buckets); ADD
    a `command()` subset on current/marked ($file / >popup / -marked-stdin) via SAFE argv (no shell string).
    REJECT the `|` image-filter-pipe (editor/DAM). DEFER runtime bind_key / action-from-stdin IPC.

## Top 3 to steal
1. Two-phase backend (enumerate cheap / decode lazy) + archive-as-virtual-nodes into ONE sorted list -> the
   cbz/comic feature (v1 cbz/cbt via zip/tar with random access; DEFER rar/7z), unified nav for free.
2. Action enum with typed params, key -> [actions], input contexts (+ optional chords) - the cleanest keymap
   architecture, idiomatic Rust, driven from TOML (concrete shape for O-1); one action list for keys/CLI/IPC.
3. Keyboard-first cull stack: montage FOLLOW mode (vimium labels on thumbnails) + a mark/selection set +
   output-selection + external-command glue + freedesktop thumbnail cache - blik's riffle+cull loop, Unix-
   composable.
