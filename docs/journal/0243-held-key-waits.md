# 0243 - A held key waits for the picture (T-185)

- **Date:** 2026-11-07
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-240 (a held next / prev waits for the picture under the cursor); DESIGN 23
- **Done when (TASKS T-185, ruled 2026-11-07, "Wait for the picture (Recommended)"):** a held
  arrow moves the cursor only once the picture under it is on screen, repeats that come while it
  decodes dropped; a headless riffle with slowed decodes where every shown place follows the last;
  B-57's z20 riffle again by the kit.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
B-57 on z20: with Right held, a key repeat came every 40 ms and a decode took 54-73 ms. Each
repeat moved the cursor on at once, so the decode blik started for the picture under the cursor
was never needed by the time it finished; the screen stayed on the 17th picture while the cursor
ran 160 places further. Now a repeat of next / previous in the viewer is dropped while the picture
under the cursor is not on screen yet (neither drawn nor shown as a "cannot decode" line). The
first press of a key always moves. So a riffle shows every picture it passes, at the speed the box
can decode, and a cull key pressed right after you let go acts on the picture you just saw. A box
that decodes faster than the repeat (testpc, laptop, this PC) riffles as before.

## Concepts explained (Rust)
- **"On screen" from what blik already keeps.** The viewer remembers which item its current
  texture belongs to (`tex_key`). When that is not the item under the cursor, the picture is still
  on its way. A failed decode counts as shown: its error line is what blik draws, and waiting for
  it would stop a riffle at every broken file.
- **Only in the plain viewer.** The check runs when the keys go to the viewer itself, not to the
  grid, a video, the compare view, the collage or tiles, which keep their own keys.

## Key files walked
- `crates/blik/src/main.rs` - the command loop (the repeat check), `picture_pending`.
- `scripts/ipc-test.py` - the `/slow/N` route of the loopback server (answers after 150 ms) and the
  `riffle:` checks.

## Measured
- `just test` 521 passed, `just test-minimal` 442; clippy zero warnings with the package features
  and with `--no-default-features`; `just fmt-check`.
- `just ipc-test` 226/226 on the headless rig (8 new, `riffle:`): 30 pictures read over the slow
  route, Right held 3 s: every shown place follows the last, the cursor at key up is on the last
  shown picture or one past it, and `blik: held next waits for the picture` was printed.
- The control, the same suite on the installed 0.6.67 (before the change): 224/226, the two
  `riffle:` FAILs are the bug: places `[1, 2, 3, 4, 5, 6, 30]` (pictures 7-29 skipped) and 0 waits.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the texture is uploaded in the same frame the decode lands, before the next key is
  read, so on a fast box a repeat never waits more than a frame. **Would break if:** an upload is
  put off (a tiled strip uploads while it draws, T-115); a held key over long strips could then
  slow down by a frame per picture.
- **Assumed:** a video under the cursor goes to the video's own keys once it shows (`Mode::Video`).
  **Would break if:** a video item never shows (a missing libmpv): the repeat waits there until the
  key comes up; a first press still moves on.
- **Risk:** on z20 the riffle's speed is now the decode's, not the key repeat's; the kit's riffle
  measures it.
- **Not covered:** the grid's own riffle (GridDown and friends move over thumbnails, unchanged).

## How to verify
- `just ipc-test` (the `riffle:` checks).
- On z20: the kit's riffle again (T-185 waits on it).
