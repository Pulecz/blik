# 0384 - The command palette: every command by name on `:` / ctrl+p (T-332)

- **Date:** 2026-11-24
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-330, D-331, D-332, D-333 (ruled 2026-11-15), D-343 (the build's choices)
- **Done when:** a public `Command::all` and a blik-core `palette.rs` (both NEW) with unit tests
  for the row list (every command, no wildcard), the match and its order, the digits rule and
  the blocked rows; `execute`'s guards in one function that the palette reads too, and a test
  that every command in every mode either acts or gives a reason; each direct pick bindable in
  `[keys]` and listed by `?`; chrome-test cases: `:` opens in the viewer, grid, compare,
  collage, on a video and in the tiles; ctrl+p opens on a picture and reaches mpv on a video;
  typed text + Enter runs a row; Esc closes and does not quit; a blocked row's reason; digits
  jump; the box has its size from its first frame (T-321); the overlay in the three themes in
  `scripts/ui-shots.py`; a B-n for the match time per typed key; default-config.toml, README
  and RESEARCH_vimiv-qt.md updated.

> Plain English for an owner who does not read Rust fluently.

## What + why
`:` now opens a box over blik's window in every mode, and so does ctrl+p, except on a video
and in the tiles: there ctrl+p stays mpv's own menu (D-330). The box lists all 200 of blik's
commands. Each row shows the command in words ("zoom in"), its config id dimmed after it
(`zoom_in`, the name `[keys]` binds), and its keys in the current mode on the right. A target
row also shows its folder's name, and a toggle that is on says "- on".

Typing narrows the list (D-332). Every typed word must start a word of the phrase or of the
id, in any order, case ignored: `so sh` finds shift+o's order ("order: list, sharpest, ...")
and `rot` finds every rotate. A row whose id is the whole query comes first (`fit` before
`scale_fit`). An empty line shows the last five commands run through the box first, newest
first, then everything in `?`'s group order. Digits alone put "go to picture N of M" first
("page" inside a comic book). Up / Down / PageUp / PageDown move the selection, Enter or a
click runs the row, and Esc closes the box without quitting. These keys are fixed while it
is up; no `[keys]` table applies.

D-333 said a row that cannot act now is listed last, dimmed, with its reason on Enter. It
also said the palette and `execute` read one guard function, so the two can never disagree.
`execute` had six guards, each its own `if` (a view tile has no tree, compare and the
collage keep their keys, a book's page is view-only, a spread is two pictures, a book in a
list is not a picture). The modes' own handlers had more (compare is off, the tiles are off,
the grid's cell size only in the grid, and so on). All of these moved into blik-core's
`palette::refusal`. `execute` asks it first and refuses with the line it gives. The palette
asks it for each row when it opens: since the box owns every key, nothing changes under it
while it is up.

Item 1 of 36.3 is in too: a direct pick wherever a key only cycles. That is 18 new commands
with config ids, so `[keys]` can bind any of them:
- the order by name: `order_list`, `order_sharpest`, `order_colour`, `order_time`;
- the filter by name: `filter_all`, `filter_rated`, `filter_labelled`,
  `filter_no_screenshots`;
- the collage's layout and the tiles' layout by name;
- a shipped theme for the session: `theme_dark`, `theme_black`, `theme_high_contrast`.

## Concepts explained
- **One list of every command.** `Command::all()` lists every plain command in the parser's
  order, then the numbered ones (targets 1-9, open with 1-9), the four chrome modes and the
  layouts by name. A test parses every id back and holds the list equal to the parser's, so a
  new command cannot be missing from the palette.
- **A match with no wildcard.** `palette::need` says, for every command, which mode it needs
  open (compare, the collage, the tiles, the clip screens, the grid, a book, a video, the time
  order). It is written out for all of them with no `_ =>` arm, so a new command does not
  build until someone places it.
- **A text box that owns the keys.** The palette counts as a prompt (`prompt_open`), as the
  shrink prompt does. While it is up, blik turns no key into a command, and on a video no key
  goes to mpv. egui's text box takes the typed characters. The box reads Up / Down / Enter /
  Esc itself, before the text box sees them.
- **A box that keeps its size.** The list area has a fixed height (14 rows) and a scroll bar
  that is always shown, so the box opens at its full size and keeps it while typing narrows
  the rows (T-321's lesson). chrome-test reads the box's first frames and finds one size and
  place through 7 typed keys.

## Key files walked
- `crates/blik-core/src/palette.rs` (NEW): `rows`, `matches`, `number`, `order`, `State`,
  `refusal`, `need`; 8 tests.
- `crates/blik-core/src/input.rs`: `OrderPick`, `ThemePick`, the six new variants with their
  ids, phrases, groups and parse arms, `Command::all`, `:` / ctrl+p in the tables, 2 tests.
- `crates/blik-core/src/config.rs`: `switch_theme` (a shipped theme with the `[colors]` roles
  of the start kept over it), 2 tests.
- `crates/blik/src/palette_ui.rs` (NEW): the overlay, `palette_state`, `refusal`,
  `order_to`, `theme_to`, `key_mode` (the command loop's mode choice, now one function).
- `crates/blik/src/main.rs`: `execute`'s guards replaced by `refusal`; the new arms;
  `order_list_own` split out of shift+o's cycle; `:` mapped from egui's Colon key (shift
  dropped, as for `?`).
- `crates/blik/src/collage.rs`, `video_tiles.rs`: the layout picks.
- `crates/blik-core/src/chrome.rs`: Help > Command palette... (the pointer's way in).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** every guard that refuses a command by state is in `refusal` now. **Would
  break if:** a handler keeps a state check of its own that `refusal` lacks. Then the row is
  not dimmed, though Enter still gives the handler's reason. Kept that way on purpose: the
  in-grid checks of the compare and collage toggles, compare's two-picture need, the tiles'
  "videos are off" and glow checks, a running export. **DESIGN bet:** D-333.
- **Assumed:** a few refusal lines change words without breaking a reader. Alt+up outside a
  book now says `leave_book: not inside a comic book` on the plate (its `--verbose` line,
  which ipc-test reads, is unchanged). ctrl+arrows outside the time order say
  `group_next: in the time order only ...`, and a clip-screen key without screens says
  `clip_pick: clip screens: none open ...`: the id comes first, as for every other refusal.
  Every refusal is now also printed as a `blik: <line>` verbose line. **Would break if:** a
  controller matched the old plate text (none in the suites; the media library organizer
  reads no plate text). **DESIGN bet:** D-343.
- **Assumed:** a layout pick not in `[collage] layouts` should still act. It joins the
  cycle for the session. **Would break if:** someone leaves a layout out to never see it;
  then the pick still shows it, and only for that session. **DESIGN bet:** D-343.
- **Assumed:** the tiles window's palette acts on the window. With a view tile focused, `:`
  is the window's palette, not the view's. `?` and `i` are the view's there (D-278). **Would
  break if:** a user wants the view's commands from a focused view tile; then the view's own
  palette becomes a later choice. **DESIGN bet:** D-343.

## How to verify
- `just test` (721; palette.rs's 8, input.rs's 2, config.rs's 2 new: a theme switch keeps the
  `[colors]` roles, and every direct pick binds in `[keys]` and shows in `?`).
- `just chrome-test`: 20 palette checks. `:` opens in the viewer, grid, compare and collage
  (200 rows; 48-65 blocked by mode). `zoom in` + Enter runs zoom_in, which then heads the
  empty line. `fit` puts fit first. Esc closes and blik runs (Esc alone quits the viewer).
  `compare swap` + Enter prints `compare_swap: compare is off (d opens it)`. `3` + Enter goes
  to picture 3. ctrl+p opens it. `theme black` + Enter switches the theme. The box keeps one
  size through 7 keys. Match time: median 10 us, max 47 us over 34 typed keys
  (image_viewer_organizator:B-84).
- `PARTS=palette just video-test`: 8 checks. On a playing video and in a two-tile window,
  `:` opens the box; q and space typed into it reach neither blik nor mpv (the video plays
  on); Esc closes it; ctrl+p goes to the core (`blik: video key Ctrl+p`) and opens no
  palette. This part is in video-test because the clips and the video rig live there; the
  done-when named chrome-test.
- `THEME=dark SIZES=1280x720 BLIK=target/release/blik python -I scripts/ui-shots.py palette
  palette-compare`, again with `THEME=black` and `THEME=high-contrast`: every shot taken (6).
  The empty line, and `compare` typed with compare's own rows dimmed while compare is off; in
  high-contrast the dimmed rows stay bright, since its weak text holds 7:1 (D-325).
