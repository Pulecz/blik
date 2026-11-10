# 0275 - T-222: a tile whose video restarts swings every tile's size

- **Date:** 2026-11-10
- **Commits:** (this commit) the digest; the fix follows in this entry
- **Tier:** 2
- **Decisions:** D-226 (the mpv tiles), D-255 (`--log-file`), D-243 (the window thread never waits)
- **Done when (TASKS T-222, 2026-11-10):** headless `PARTS=tilechurn just video-test` plays four
  tiles with lists of short lit clips of mixed shapes and one restarting clip; each file change or
  restart reshapes a tile at most once, every lit line after 1 s reads at least 0.9, no render size
  exceeds the area; it FAILs on 0.6.78 and PASSes on the fix; the digest of H-116's logs names what
  the swinging tile's video did (restarts, reinits, hwdec) as counts, here; if the dark tile does
  not reproduce headless, T-221 stays open on h117's digest.

> Plain English for an owner who does not read Rust fluently.

## What + why
H-116's render lines (journal 0273) showed the tile bug's shape for the first time: in a play of
four tiles, one tile swings between 4:3 and 16:9, every other tile resizes with it, dozens of
times, and that tile is the one that draws dark. 16:9 is what the layout gives a tile whose video
reports no shape, which mpv does between files and while a video starts again. Why that tile's
video keeps starting again is in the same libmpv logs, but those also hold the owner's file names
and URLs, so the session never reads them.

## The digest (`scripts/tile-log-digest.py`)
Code goes to the data: the owner runs the digest on the logs, the session reads its output only.
It prints, per tile log, a timeline and counts built from mpv's own fixed messages:
- blik's `blik: render` lines;
- each decoder open (codec name), hardware or software decoding, a hwdec fallback, the decoder's
  and the VO's size and pixel format, the decoder's end;
- `vo stuck` (libmpv's "mpv_render_context_render() not being called or stuck");
- video EOF and mpv's end code;
- commands by name (loadfile, seek, quit, ...), properties set by name, never their values;
- errors and warnings counted by module.

A guard stops the whole run, printing nothing, if a line would hold a token that is not a number,
a size, a word of the digest's vocabulary or a short lowercase name: a path, a URL, a capital
letter or a dot outside a number stops it. `--selftest` plants a name and a URL in every message
the digest reads and checks neither is printed (13/13).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** every value the digest prints comes from a message mpv writes itself, in a fixed
  shape, never from a title or a URL. **Would break if:** an mpv version prints a title inside one
  of those messages (say, a decoder line). The guard then stops lowercase words only if they hold a
  dot, a slash or a capital; a lowercase one-word title in such a slot would pass. **DESIGN bet:**
  D-255.

## How to verify
```
python -I scripts/tile-log-digest.py --selftest
```
