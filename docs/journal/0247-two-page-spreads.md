# 0247 - Two-page spreads on a key (T-180)

- **Date:** 2026-11-07
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-233 (which pages pair), D-241 (the keys, the refusal on a pair, the wait);
  DESIGN 26.2
- **Done when (TASKS T-180, agreed 2026-11-07):** (1) `b` (`spread_toggle`) turns spreads on / off
  for the session, in a book or a folder, off by default; (2) pairing per D-233: the first page
  alone, a landscape page alone, two portraits pair, the last page never pairs; pairs already seen
  stay going back; `shift+b` (`spread_shift`) shifts the pairing by one page from the current
  spread on; (3) next / prev move by a spread; the position names both pages ("5-6/24"); zoom and
  pan act on the spread as one picture; the cull keys and Delete refuse on a spread with a line;
  (4) tests: blik-core unit tests of the pairing, ipc-test on a book of mixed portrait / landscape
  pages; (5) the owner's look (H-105).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
A comic is drawn in two-page spreads; one page at a time halves every double-page picture. D-233
ruled one page by default (a culling viewer must never pair a folder of photos) and spreads on a
key. Now `b` turns them on for the session, in a book or in a folder. Going forward, a page shows
with the next one when it is not the cover, the next one is not the last page, and both are
portrait still pictures; a landscape page, a video or an animation shows alone. Next and previous
move by a spread, and going back takes the pairs already shown, so a page that came as the right
half of a pair comes back as that pair. When a book's pairing is off by one (a missing page, a
cover printed as two), `shift+b` on a pair makes its first page show alone, and every pair after
it moves by one page; `shift+b` again pairs it back. On a page that shows alone by the rule it
says why ("the cover", "a landscape page", "the last page").

The pair is drawn as one picture: the second page scaled to the first one's height, both side by
side, so fit, zoom, pan and turning the view act on the whole spread. The position says both pages
("5-6/24") in the info overlay and the window title. A cull acts on the picture seen, and a pair is
two pictures, so the cull keys, Delete, writing a turn back, crop and the file tools refuse on a
pair with "a spread shows two pages - b shows one". The View menu has a Pages submenu with the
three keys beside their rows.

## Concepts explained (Rust)
- **The rule as a plain function.** `blik_core::spread::forward` takes a page number, the list's
  length and two small functions: one that gives a page's size (or nothing while it decodes) and
  one that says whether `shift+b` made it stand alone. It returns Pair, Alone(why) or Unknown. The
  viewer passes closures over its own list; the unit tests pass closures over a fixed array, so
  the cover, the landscape page, the last page, the shift and the unknown size are each one test.
- **Waiting for a size.** The rule needs the next page's shape before it can say "pair". While the
  read-ahead has not decoded it, the spread waits and the screen says "decoding 5-6/24 ...", the
  way a page that is still decoding does, so a pair never flashes up as one page first. The rule
  reads its facts in order, so a page that shows alone anyway (the cover, a landscape page) never
  waits for its neighbour.
- **A second texture.** The current page keeps its usual texture; the partner gets its own,
  uploaded once and kept while it is the same page and size, as the compare view keeps its
  reference.

## Key files walked
- `crates/blik-core/src/spread.rs` - `forward`, `back`, `Page`, `Alone`, the tests.
- `crates/blik/src/spreads.rs` - `spreads_on_screen`, `step_target`, `position_text`,
  `spread_toggle`, `spread_shift`, `spread_upload`.
- `crates/blik/src/main.rs` - the draw (two quads around the pair's centre), the refusal on a pair,
  Next / Prev by `step_target`; `ipc.rs` - the socket's playlist-next by a spread too.
- `crates/blik-core/src/input.rs` - `spread_toggle` on `b`, `spread_shift` on `shift+b`;
  `crates/blik-core/src/chrome.rs` - View > Pages.
- `scripts/ipc-test.py` - the `spread:` checks.

## Measured
- `just test` 532 passed, `just test-minimal` 451 (the pairing's 6 tests in blik-core `spread`, the
  View > Pages test, the config template with the three new keys); clippy zero warnings with the
  package features and with `--no-default-features`; `just fmt-check`.
- `just ipc-test` 266/266 on the headless rig (23 `spread:` checks): a 9-page book (page 5
  landscape) walks 1, 2-3, 4, 5, 6-7, 8, 9 and back the same way; the screen shows pages 2 and 3
  side by side, 2 on the left, one height; `shift+b` on 2-3 shows 2 alone and the next is 3-4,
  `shift+b` again pairs it back, on the cover it says "the cover"; `b` off moves one page; in a
  folder of 4 portraits 2-3 pair and Delete / shift+Delete refuse with the line, the 4 files stay.
- The first run of the walk back FAILED: from page 9 it went to 7-8, not 8. Going forward, 6-7
  paired and 8 showed alone (the page before the last); going back, the rule read from 9 paired 7
  with 8. Pages shown alone are now remembered as well as pairs (`spread_note_alone`), a unit test
  holds the case, and the rerun passed.
- The release 0.6.68 (D-228): `just test-package` 1064 passed; on the packaged binary (sha256
  418b6ecf...) `just installed-test` chrome 33/33, dialog 31/31, video 225/225 in 286 s (D-231's
  limit 300 s, 14 s left; 0.6.67 took 277 s), and `just ipc-test` 266/266. The first `just build`
  died in makepkg's check() with rustc killed by SIGSEGV: the root filesystem was full (0 bytes
  free of 1.8 TB; this repo's target/ held 16 GB of it). `just clean` and the owner's clean-up in
  another project freed 31 GB; the rebuild passed.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the read-ahead always holds the page after the cursor (its radius is at least 1).
  **Would break if:** a huge page shrank the radius to 0; the spread would then wait until the
  cursor moved. **DESIGN bet:** D-241.
- **Assumed:** a picture is portrait when its decoded size is taller than wide (EXIF turn applied).
  **Would break if:** a scan has a white border that makes a single page square; it then pairs
  with nothing and shows alone, which is the safe side.
- **Assumed:** a jump into the middle of a book (the grid, the socket) pairs from where it lands.
  **Would break if:** the reader expects the cover's parity; `shift+b` is the fix, and going back
  over pages already seen keeps their pairs.
- **Not covered:** a partner with a LUT preview or focus peaking (shift+l, shift+f) shows without
  it (only the current page's texture carries the preview); zooming a pair past its fit copies does
  not ask for the full decodes (the pages stay at fit sharpness); a first press of next while the
  partner's size is still unknown moves by one page.

## How to verify
- `cargo test -p blik-core spread`.
- `just ipc-test` (the `spread:` checks: the walk 1, 2-3, 4, 5, 6-7, 8, 9 and back, the pixels of a
  pair, shift+b, the refusal in a folder).
- On a screen: the owner's H-105.

## The owner's package test (H-105, 2026-11-07)
- The installed package 0.6.68-1: `blik --version` CHECK ok; /usr/bin/blik sha256 418b6ecf... is
  the binary the installed-test ran on (D-228).
- On screen, spreads.cbz (9 numbered cards, page 5 wide): after b and Right, pages 2 and 3 side by
  side, 2 on the left, one height: yes; Right x3 showed 4 alone, 5 alone, then 6-7: yes; Left went
  back through 5, 4, then 2-3: yes; shift+b on 2-3 showed 2 alone with its line, the next Right
  3-4: yes; View > Pages listed the three rows with b, shift+b and alt+b: yes. Notes: none.
- The owner: "h105 done". Tagged v0.6.68.
