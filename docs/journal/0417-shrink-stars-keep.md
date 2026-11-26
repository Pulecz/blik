# 0417 - a media library organizer's stars, the bar that shrinks the tiles, a kept tile button, trash 5.4 (T-392, T-393, T-395, T-380)

- **Date:** 2026-11-26
- **Commits:** see each part
- **Tier:** 2
- **Decisions:** D-376, D-377, D-379
- **Done when:** the rows' own (TASKS T-392, T-393, T-395, T-380)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why

### T-392: a media library organizer's rating stars drew as boxes (D-379)
a media library organizer's Tab panel and its item toast carry the rating as U+2605 (a filled star) and U+2606 (an
empty one). In a view tile, which is what a media library organizer opens its video lists as, blik draws that text
itself with egui. egui 0.37 split its fonts: `default_fonts` now holds only Ubuntu-Light, Hack
and a few icons. The two emoji fonts that hold the stars, NotoEmoji and emoji-icon-font, moved
behind a new feature, `monochrome_emoji_fonts`. blik moved to eframe 0.37 in 0.6.103 (T-292) and
asked for `default_fonts` only. So from 0.6.103 to 0.6.129 every star, check mark or emoji in
blik's own text was a box (POSTMORTEM 2026-11-26).

eframe does not pass that feature on, so blik's Cargo.toml names egui itself, at eframe's exact
version and only for the feature. Cargo merges the features of one crate at one version, so blik
still builds one egui, the one eframe uses. The arboard line next to it is the same trick. The
fonts add 743 KB to the binary.

A plain tile is a libmpv core: its OSD text goes through libass and fontconfig, as in mpv, and
blik sets no OSD font there, so a plain tile was never affected.

Checks: a unit test asks egui's font set for U+2605, U+2606 and U+2714. `--verbose` prints
`blik: show-text glyphs missing N (first U+XXXX)` and the same for `osd-overlay`: a count and a
code point, never the text. ipc-test sends a media library organizer's toast and panel shapes with the stars and wants
0 missing.

### T-393: the bar shrinks the tiles while it shows (D-376)
With one maximized video tile, the bottom bar (36 px, drawn over the tiles since T-391) covered
uosc's 40 px seekbar while it showed, leaving 4 px. Now, while the bar shows, the tiles get the
area they have with `tiles_bar_hide_secs = 0` (the window less the bar's strip), and the whole
window again once it hides. It is one reshape each way, on every edge. The reveal zone (the
edge's 36 px) and the 3 s hide are unchanged (the owner's option A). Reaching for a bottom
seekbar shows the bar and lifts the seekbar 36 px; it drops back 3 s after the pointer leaves the
bar. `tilebar` checks the tile's bottom at the shown bar, at the window's bottom once it hides,
and at the bar again.

### T-395: a kept controller tile button (D-377)
a media library organizer wants its "new tile with this actor" and its Tab info panel button never to go to the
more list (a media library organizer T-837). `button_add` takes an optional sixth word, `keep`, on a tile button only
(the bar keeps every button anyway). In a row too narrow for everything, the kept ones stay as
maximize and close do, first among the controller's buttons and in add order; blik's own
droppable buttons, the `i` info button among the first, go to the list before any kept one. A
tile too narrow even for the kept ones lists them, the last added first. At most 3 kept per list;
a 4th is refused with an error reply, and a blik before 0.6.130 refuses six words.

### T-380: trash 5.4.0, chrono out of the lock
trash 5.4.0 (2026-11-17) dates its deletions with jiff instead of chrono, which RUSTSEC-2026-0543
flags as unmaintained (auditer's floor). chrono and iana-time-zone leave the lock, jiff 1.0.3
(with jiff-core and jiff-static) comes in, and five old `windows` crates go.

The releases between (5.2.7 .. 5.4.0), read for the Linux path:
- 5.3.0 adds an XDG portal backend, off unless a build picks it, so blik keeps the freedesktop
  backend.
- One fix changes what blik's Delete does. When a mount's own trash (`$topdir/.Trash-$uid`) cannot
  be made because the mount's root refuses (PermissionDenied), the file now goes to the home trash,
  which the spec allows. That is a copy across devices and then a delete, where 5.2.6 returned an
  error. So Delete on such a NAS mount now works, but it copies the whole file to the local disk
  first: a long wait for a big video.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a Delete on a mount whose root refuses a trash folder is rare and small (photos).
  **Would break if:** someone deletes big videos there: trash 5.4.0 copies each into the home
  trash first, off the window thread, but with no progress line. **DESIGN bet:** none yet (a row
  if it bites).
- **Assumed:** a reshape at each show and hide costs one clear and redraw per tile (T-179), not
  a new file load. **Would break if:** a tile's core treats a size change as a restart (T-222's
  render swings). **DESIGN bet:** D-376.
- **Assumed:** the feature-only `egui` entry stays at eframe's exact version. **Would break if:**
  an eframe bump leaves it behind; Cargo then builds two copies of egui. The release's
  `cargo tree -d` shows it, and `just check` fails on the type mismatch. **DESIGN bet:** D-379.

## Results (testpc, the dev build, 2026-11-26)
- ipc-test 268 / 268, with "A: show-text and osd-overlay draw a media library organizer's stars (no glyph missing)".
- tilebar, tilechurn, tilebuttons, tilectl green. Two test faults found on the way, none in
  blik: the shrink reshapes every tile 3 s after a tiles window opens, so a part reading a tile's
  place early clicked where it no longer was (tilebuttons' sound check). video-test's `config()`
  now gives every part the bar's own strip (`tiles_bar_hide_secs = 0`) unless it names the
  setting; tilebar names 3 where it tests the hide. The keep check first met the 12-button
  limit, then stacked tiles at 600 px; it now runs at 400 px.

The owner's H-173 is two short scripts, h173-bar.sh and h173-stars.sh. The stars script sends
a media library organizer's toast and panel itself, through a small panel.py; scripts/route-replay.py holds the same
text and replays both routes headless (`ROUTES=h173`).

H-173 passed on the 0.6.130 package (2026-11-26, h173.log): the bar went and came back (3 each),
the video changed its height with the bar (4 heights), the seekbar whole above the bar (y); the
toast and the panel each had a glyph for every star, and the owner saw stars, not boxes (y).
The release's suites: dialog 32 / 32, ipc 268 / 268, chrome 118 / 118, video 510 / 510 twice on
testpc after T-396's check fix (07f7ce9; the first run's 509 / 510 was that check). Tagged v0.6.130.

a media library organizer round 0373 / 0374 (2026-11-26): a media library organizer sends `keep` on `a media library organizer-n` / `a media library organizer-info` only, to 0.6.130 or later. The
owner made a tile very small and saw the more button come while both kept buttons stayed, so D-377's order holds
as a media library organizer expects. a media library organizer's longest label (43 characters) is over D-361's 40 and is refused; the reply asks a media library organizer to
shorten its labels. Its two asks are T-402 / T-403, ruled into 0.6.131.

## How to verify
- `cargo test -p blik text_font_has_the_stars`.
- `just ipc-test`: "A: show-text and osd-overlay draw a media library organizer's stars (no glyph missing)".
- The owner: Tab on a rated file in a tiles window from a media library organizer shows stars.
