# 0095 - The disk thumbnail cache, off by default (T-015, D-112)

- **Date:** 2026-10-08
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-112, D-013, O-4, D-109
- **Done when:**
  - unit tests: the spec's md5 vector, a round trip, a changed mtime or size misses, trash and move
    drop the entry, a pool hit;
  - the selftest pool line counts hits;
  - H-33 on the sshfs folder gives the second-run hit rate and thumbs/s.

> Plain English for an owner who does not read Rust fluently.

## What + why
H-32 found the grid read-bound on the owner's sshfs folder: 84 % of each thumbnail was spent
reading the photo over the network (journal 0094). The owner ruled to build the cache, off by
default (D-112).

With `[perf] thumb_cache = true`, the grid looks for a thumbnail on disk before it reads the photo:
- **A hit** shows that thumbnail and never reads the photo.
- **A miss** decodes the photo as before, then saves the thumbnail.

The cache is the freedesktop shared one (D-013), the folder file managers use:
- **One folder, shared both ways.** `~/.cache/thumbnails/large/` holds one PNG per photo, named by
  the md5 of the photo's `file://` address. blik reads the thumbnails other apps made, and they
  read blik's.
- **Each PNG records which file it shows** (`Thumb::URI`) and that file's modification time
  and size (`Thumb::MTime`, `Thumb::Size`). blik uses a thumbnail only when all three still
  match. A photo edited elsewhere gets a new mtime, so its old thumbnail is ignored.

Kept private, as the spec asks:
- The files are created readable only by you (0600) and the folders 0700. This is set when blik
  creates them; it never changes an existing file's mode.
- **Whether the cache is on or not,** blik removes a photo's cached thumbnails (every size, any
  app's) when it trashes, deletes, moves, renames or edits that photo. A deleted photo must not
  live on as a thumbnail. The edit case matters on its own: with `[edit] rotate_keeps_mtime` a
  rotated photo keeps its mtime, so the mtime check alone would keep showing it unrotated.

## Measured (2026-10-08, sandbox: 2000 hard links to the ten G80 JPEGs, local NVMe)
| | first run (cache empty) | second run |
|---|---|---|
| from the disk cache | 0 | 2000 |
| stored | 2000 | 0 |
| per thumbnail | 11 ms (read + camera preview) + 0.4 ms store | 0.5 ms lookup |
| workers busy | 46 % | 2 % |

- On a local disk the scroll rate doesn't change (242/s both runs). The bench scrolls at a fixed
  pace that the pool already keeps up with there, which is why the cache is off by default. The
  win shows where the read is slow; H-33 measures it on the sshfs folder.
- **Size:** 2000 thumbnails took 177 MB, about 90 KB each (a 256 px PNG at fast compression).
  The owner's 17250-photo folder would take about 1.5 GB.

## The owner's sshfs folder (H-33 steps 1-2, 0.6.24 package, 2026-10-08)
The same folder as H-32, the cache on and empty at the start, two runs back to back:

| | run 1 | run 2 | H-32, no cache (run 1 / run 2) |
|---|---|---|---|
| thumbnails while scrolling | 1771 in 42 s (42/s) | 2856 in 42 s (68/s) | 39/s / 59/s |
| from the disk cache | 0 | 1119 (39 %) | - |
| stored | 1771 | 1737 | - |
| per thumbnail read + decode (the misses) | 100.0 + 25.2 ms | 97.4 + 23.2 ms | 125.7 + 24.0 ms |

- **Run 2 is 15 % faster than H-32's run 2** (68 against 59/s), with only 39 % hits. The bench
  scrolls at a fixed pace, and the faster second pass reaches cells the first run never decoded.
  So 39 % understates a real revisit, where every thumbnail already seen comes from the cache.
- The printed "lookup + store" mean (10.7-13.9 ms) mixed hits, misses and stores; 598b57d splits
  them, and the next run shows a hit's own cost.
- **Size:** 3508 thumbnails took 361 MB, 103 KB each on these photos.
- **Step 2, all CHECK ok:** a cached thumbnail per photo; `blik datefolders --apply` moved every
  photo and left no cached thumbnail for the old paths; `blik undo` brought them back.
- Step 3 (Delete + VRAM) hung on the script, not on blik: its output ran through `sed` into a
  pipe, which block-buffers, so the instructions never showed while it waited for Enter. Fixed
  (`sed -u`).
- **Steps 3-4, rerun (all CHECK ok):**
  - Delete trashed one photo and its cached thumbnail went with it.
  - VRAM went up 111 MB while blik was open: the D-110 small-block default in the package
    (journal 0093 measured 121; 0.6.23 used 285).
  - On an exFAT card, a rotate (`edit RotateCW: written, 266 ms`) then undo (`undo edit: 1/1
    back`) left every photo byte-identical to its original. The trash-based undo works on
    exFAT too.

T-015 is done, and v0.6.24 is tagged on the H-33 pass.

## Concepts explained
- **Why the md5 of the address.** The spec names each thumbnail by the md5 of the file's URI,
  so every app finds the same file without an index. The URI must be spelled exactly as GLib
  spells it, or the names differ. `uri()` percent-encodes the same characters as GLib's
  `g_filename_to_uri`; the test strings were checked against GLib itself (python-gobject).
- **Temp file + rename.** A thumbnail is written under a temporary name in the same folder,
  then renamed into place. A rename within one folder is atomic, so another app (or a second
  blik) never reads half a PNG.
- **`cfg!(test)` for the cache root.** In blik-core's unit tests the cache root is a scratch
  folder, so no test reads or deletes in the real `~/.cache/thumbnails`.

## Key files walked
- `crates/blik-core/src/thumb_cache.rs` (new): `uri`, `Stamp`, `load`, `store`, `forget`.
- `crates/blik-core/src/thumbs.rs`: `decode_thumb` looks up and stores; the pool counts hits,
  stores and failed stores. `Thumbnailer::new` takes the flag.
- `crates/blik-core/src/fileops.rs`: `trash`, `permanent_delete` and the one move every move
  path uses (`move_noclobber`) forget the entry.
- `crates/blik-core/src/edit_undo.rs`: `Sink::commit` and `undo` forget it.
- `crates/blik-core/src/config.rs`, `default-config.toml`: `[perf] thumb_cache`.
- `crates/blik/src/main.rs`: passes the flag. `--selftest-thumbs` prints a "disk cache" line.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** other apps' "large" thumbnails are upright (EXIF orientation applied).
  **Would break if:** a thumbnailer stores them as the camera wrote them. Portrait photos
  would then show sideways in blik's grid when a file manager made the thumbnail first.
  UNVERIFIED for every thumbnailer, GNOME's included (not checked here). **DESIGN bet:**
  D-112.
- **Assumed:** a whole-second mtime plus the size tells a changed file apart. **Would break
  if:** a program rewrites a photo with the same size inside the same second. That is rare,
  and blik's own edits forget the entry anyway.
- **Assumed:** the path blik sees is the one other apps use. **Would break if:** the folder
  is reached through a symlink. blik does not resolve symlinks, and GLib doesn't either, so
  the same path gives the same name. Only a different path to the same file misses.
- **Assumed:** a failed store doesn't matter (a full disk, a read-only cache). It is counted
  and never fails the thumbnail; the next time is a miss again.
- Thumbnails of files changed or moved by OTHER programs stay in the cache until something
  cleans it. The spec leaves that to a cleaner, and blik has none.

## How to verify
- `just test`:
  - `thumb_cache::tests::*` (the spec vector, GLib escaping, round trip, misses, private
    modes, forget);
  - `thumbs::tests::a_second_pool_reads_the_thumbnail_from_the_disk_cache`;
  - `fileops::tests::a_move_and_a_delete_forget_the_cached_thumbnail`;
  - `config::tests::perf_thumb_cache_defaults_off_and_turns_on`.
- Sandbox: a scratch `XDG_CONFIG_HOME` with `[perf] thumb_cache = true`, then
  `blik --selftest-thumbs <folder>` twice. The second run's "disk cache" line shows the hits.
- The owner: H-33 on the sshfs folder, with the 0.6.24 package.
