# 0324 - a tile's long list off the window thread (T-270)

- **Date:** 2026-11-13
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** none new (D-243: the window thread never waits on libmpv's core; D-310)
- **Done when:** the files after the first go to the core off the window thread (in order, the
  first's refusal still known); `codecswitch` logs no render gap at the start, and the loadlist to
  the first frame on the screen within 50 ms of a 3-line list's (median of 3 plays).

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
a media library organizer starts each tile with one `loadlist` of about 50000 files. blik read the list and handed every
file to the tile's mpv with a `loadfile ... append`, one call at a time, each waiting for mpv's core
to take it, all on the window thread: the thread that draws every tile. For 50000 files that is about
0.55 s in which the whole tiles window drew nothing; the tile logs showed it as one `render gap` of
539-586 ms at every start, with vo_libmpv's "not being called or stuck" lines meanwhile (journal 0322).

Now the first file is still loaded on the window thread, at once (mpv refusing it is still the
answer to a media library organizer's `loadlist`), and the rest go in one message to the tile's calls thread
(`blik-mpv-calls`, D-243), which appends them in order. The window thread goes on drawing; the first
file plays while the rest are added.

**Order.** Everything else a media library organizer sends on the tile's socket after the `loadlist` (its jump to the
clicked item, `set_property playlist-pos`; a `get_property playlist-count`) already runs on that same
calls thread (D-310), one request after the other, so it runs after the last file is in the list,
as before: a media library organizer's jump waits for the list in both versions. Appending in mpv's core costs about
11 microseconds a file either way; mpv's own `loadlist` from a list in memory was measured as an
alternative and took 824 ms for the same 50000 lines, slower, so it was not taken.

**A list replaced while it loads.** mpv's `loadfile ... replace` clears its playlist. If a media library organizer sends
a second list while the first one's files are still being appended, the first list's leftovers must
not end up in the second. Each list gets a number (`list_epoch`) before its first file is loaded;
the calls thread appends a file only while its list's number is still the current one, and holds a
lock over each single append, so the new list's replace waits at most for the one append in flight
(microseconds), and nothing of the old list comes after it. Files added later by `loadfile ...
append` belong to the list current then, and a later replace drops them too, as mpv's own replace
would.

**The window thread's other calls on a tile's list, audited.**
- A tile socket's own lines (`set_property`, `get_property`, `playlist-next`, any mpv command): on
  the calls thread already (D-310), so in order after the appends.
- A socket `loadfile` / `loadlist ... append` (`append_list`): moved to the calls thread the same
  way, in order behind a list still loading.
- A controller's key binding in blik's words (`keybind ... playlist-next`, `set playlist-pos`) still
  runs on the window thread at once, as before T-270 (its error is alerted). Pressed in the first
  half second of a 50000-file list it sees the files appended so far: a `playlist-next` finds the
  second file (the first file appended), a `playlist-pos` past the appended part is refused and
  alerted. Kept: a binding during a list's load is rare, and moving it would lose the alert.
- A tile's `http-header-fields` (`flags.apply`) runs before the list, not on it.
- The clip compare's screens and the video collage load one file per tile: no appends.

## The measurements
`PARTS=codecswitch` (a media library organizer's launch, a 50000-line list, uosc and thumbfast, 3 plays of 30
switches), on the dev build: no render gap at the start in any play (before: one of 539-586 ms a
play). Each play now times its `loadlist` to the first file's picture lit on the screen (90 % of
its area, from the window's own layout line, since a socket request would wait behind the list),
and three more plays do the same with a 3-line list:
- run 1 (the box loaded, load 18): 50000 lines 0.136 / 0.183 / 0.136 s, 3 lines 0.165 / 0.170 s
  and one play with no time (the reason was not printed then; the part now prints the lit share and
  the cells for such a play);
- run 2 (1 play, 3 switches): 50000 lines 0.137 s, 3 lines 0.167 / 0.172 / 0.159 s;
- run 3 (the full part, 8 of 8): 50000 lines 0.133 / 0.177 / 0.173 s, 3 lines 0.166 / 0.170 /
  0.161 s; medians 0.173 against 0.166 s, 7 ms after.

Between runs the long list's median sat 30 ms before to 7 ms after the short list's: the list's
length no longer shows in the first picture, which is what the done-when asks (at most 50 ms after).

## Concepts explained
- **A number that says which list is current.** Instead of cancelling queued work, each piece of
  work carries the number of the list it belongs to and checks it before running; a newer list
  simply takes a newer number. The check and the append happen under one lock, so there is no
  moment between "still current" and "appended" in which a replace can slip in.
- **A pure function for the loop.** `append_files` takes the lock, the list's number, the files and
  a closure that does the append; the unit test passes a closure that records the files (and
  refuses one), so the order, the refusal count and the drop are checked without mpv.

## Key files walked
- `crates/blik/src/video.rs` - `Call::Append`, `append_files`, `Video::append_soon`, `load_list`,
  `append_list`, `Mirror::list_epoch`.
- `scripts/video-test.py` - `codecswitch_part`: `run(k, first_only)`, the two T-270 checks.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a media library organizer's next request after a `loadlist` is happy to wait for the list's files on the
  calls thread (it waited for the `loadlist`'s reply before). **Would break if:** a media library organizer sends a
  request that must answer at once during the load (a `get_property` for its info panel): it now
  waits up to 0.5 s where before it waited for the `loadlist` reply anyway. Not a new wait, a moved
  one.
- **Assumed:** a binding pressed during a list's load is rare. **Would break if:** a media library organizer binds its
  next / previous as blik words and the owner presses it in a list's first half second: a jump past
  the appended part is refused with an alert.
- **Assumed:** `files.to_vec()` of 50000 paths on the window thread is cheap (a few ms). **Would
  break if:** lists grow to millions; then the list moves into the message instead of a copy.

## How to verify
- `just test` (`a_lists_files_append_in_order_only_while_it_is_the_current_list`).
- `PARTS=codecswitch just video-test`: 8 of 8.
