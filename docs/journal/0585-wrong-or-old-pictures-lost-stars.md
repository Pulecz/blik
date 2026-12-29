# 0585 - Wrong or old pictures, lost stars

- **Date:** 2026-12-29
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none new
- **Done when:** each of the entries 4, 10, 16, 18, 19 and 22 of the read of 2026-12-27 has a test that fails on the code
  before and passes now (T-624)

## What + why
Six places where the screen showed something else than the file, or blik forgot what it knew of a file. "Live" is the new part
`fresh` of `ipc-test.py`: 30 checks on testpc, 0.8.3 fails 9 or 10 of them, now none.

| entry | what | test | before | now |
|---|---|---|---|---|
| 4 | the grey brightness map of an Ultra HDR photo was its thumbnail | `a_gain_map_is_no_preview` | grey | the photo |
| 10 | a turn undone at once stayed turned on screen | live; `what_was_forgotten_while_it_was_decoded_...` | turned | as the file |
| 16 | a picture that another program renamed lost its stars; a new one had none | live | 1 of 3 rated | 3 |
| 16 | a new picture stood last in the orders by time and by sharpness | live | last | in its place |
| 16 | alt+d did not see a near duplicate that came later | live | 0 marked | 1 |
| 18 | the folder went while the kernel lost events: the list was emptied | live; `a_folder_is_told_from_another_...` | 0 of 3 | 3 of 3 |
| 19 | collage cells were blurred after a small window grew | live | edges up to 7 pixels wide | 2 |
| 19 | past 200 % one pane of compare was smooth, the other hard | live | edges 0 and 8 wide | 0 and 0 |
| 22 | a GIF frame without a delay stood for 20 ms | `frame_delay_clamps_to_u16_and_is_as_in_a_browser` | 50 a second | 10 |

**Entry 4 is narrower than it was written down.** Two public photos from a Pixel 6 Pro have colour thumbnails in 0.8.3 too:
the phone puts a small preview of 510 x 384 into the Exif block, and that one wins. Take the Exif block out, as many programs
do when they save a copy, and 0.8.3 makes a grey thumbnail of the same photo. Now it has its colours.

**Entry 22:** browsers show a frame of 10 ms or less for 100 ms (Firefox began it, WebKit wrote it down as its reason), and
ffmpeg does so for 0. blik does as browsers do. A frame of 20 ms keeps its 20 ms, and one of 16 ms is no longer stretched.

## The same mistake elsewhere
- **Entry 10:** the other places that keep a picture of a file did not hear of an edit either: a cell of the collage, a pane
  of compare, the second page of a spread. Undone in a collage, the turned picture stayed in its cell (live, fails in 0.8.3).
- **Entry 19:** the second page of a spread had the same key as the cells. All four places share one key now (`PaneKey`):
  which picture, which frame, how large the decode was, hard or smooth, which colour space.
- In compare the blur never showed, because the second pane asked for the whole picture as soon as its texture was too small.
  Each time a window grew, that was a full decode for nothing. The pane now waits for the fitting one, as the first one does.
- **Entry 16:** what blik knows of a file by its name is kept in five places: stars, facts for the filter, capture times,
  sharpness, and the list of hidden files. A rename by F2, by its undo and by another program tells all of them now, in one
  function (`names_follow`).
- **Entry 18:** a folder that was replaced by another of the same name counts as gone too, not only one that is missing.

## Concepts explained (Rust / Wayland / GPU / terminal)
**A key that says what was uploaded.** A texture is a copy of pixels on the graphics card. To know whether the copy is still
right, blik keeps a short note beside it, the key, and compares it with what it would upload now. What is not in the key can
change without anyone noticing: here the size and the filter.

**Forgotten while it is at work.** blik drops a picture from its cache when the file changes. But a worker may be decoding the
old bytes at that moment, and puts the old picture back a moment later. The cache notes what the worker is at; if that was
dropped meanwhile, the result is thrown away and the file is read once more.

**Lost events.** The kernel tells blik about changes in a folder through a queue. When it runs over, the kernel says only that
something is missing. blik then compares the folder with the list. Is the folder itself another one by then, that comparison
would say "all gone". So blik first asks for the folder's number on its disk, and for the time it was made.

## Key files walked
- `crates/blik-core/src/prefetch.rs` - `Cache::begin`, `publish`.
- `crates/blik-core/src/watch.rs` - `FolderId`, `names_follow`, `Change::rescan`.
- `crates/blik/src/list_filter.rs` - `names_follow`, `start_sidecar_read`.
- `crates/blik/src/app/order.rs` - `passes_follow`.
- `crates/blik/src/compare.rs` - `PaneKey`, `panes_edited`.
- `crates/blik-core/src/check.rs` - `mpf_images`, `Listed`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** only the kind "large thumbnail" in a photo's picture index is a smaller copy of the photo. **Would break if:**
  a camera marks its previews otherwise: then blik scales the photo itself, slower but right.
- **Open:** a grey thumbnail that 0.8.3 wrote into the folder that file managers share (`[perf] thumb_cache = true`, off by
  default) stays until that folder is cleared: its date fits the photo, so nobody can tell it from a right one.
- **Open:** a rating that another program changes while blik is open is seen when the folder is opened again (T-629).
- The blurred cells of 0.8.3 did not show in every run: it depends on which decode came in last. The new build never had one.
- `tests/big_lists.rs` failed once beside other projects' builds: 1.8 s, and 0.4 s alone. Its limit is 4 s now; what it guards
  against took 7 and 33 s.

## How to verify
`just test`; `IPC=fresh python -I scripts/ipc-test.py`.

## Rust KB feedback
A cache with a worker needs a word for "forgotten while it was at work", or the old value comes back.

## GUI KB feedback
A texture's key holds everything the upload depended on, the size and the filter too. A test of it needs a picture that was
decoded for the small window: a window that begins large hides the fault.
