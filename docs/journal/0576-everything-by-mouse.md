# 0576 - Everything by mouse: the menus, the selector, the details

- **Date:** 2026-12-27
- **Commits:** the commits of T-611, T-612, T-613, T-614 and T-589, each adds its part here
- **Tier:** 2
- **Package:** 0.8.2-1
- **Decisions:** D-509, D-510, D-511, D-513
- **Done when:** no command is without a menu row or a named reason (T-611); the views are picked by mouse, menu and name
  and the last one comes back (T-612); the details list reads files only while it is open (T-613)

## What + why
**The menus.** 138 of the 235 commands had no menu row. 59 of them the mouse reaches in another way, 79 got a row now.
The menu bar's tables in blik-core hold them in the order the owner took from the drawing. The rows of a mode that is
not open are grey. They used to be grey without a word; now the pointer on one shows what its key would have said.

The key beside a row was looked up in two tables, the viewer's and the grid's. Compare, the collage, the tiles, videos
and the tree have tables of their own, so their rows had no key. One struct holds all seven now, and the three maps it
replaces are gone.

**The selector** (T-612). Picture, grid, rows and details are four buttons at one place, over the picture and over the
folder. Whether they fit depends on the font and on what else the bar holds, so the bar measures itself: the widths of
its groups in the last frame decide this one. The same numbers showed an old fault: in a window under about 850 points
(worked out from the widths) the last buttons of the grid's bar, undo, trash and help among them, were outside. A bar
that is too wide takes a second row now. The switch all / pictures / videos changes the `kind:` word of the filter and
leaves the rest; "all" needed a command of its own for that, `filter_any_kind`, which the drawing did not have.

**The details** (T-613). A layout with one column, so the keys, clicks, marks and drags are the grid's. The two enums
of orders, shift+o's and the palette's, became one, and every order can be turned round. Measured on testpc in the
headless rig, release build, 10,000 pictures, the arrow held for 3 s, the window thread's own time:

| | files opened until it stands still | ms a frame |
|---|---|---|
| grid, 0.8.1 | 114 | 0.76 |
| grid, now | 114 | 0.74 |
| rows, 0.8.1 | 10,001 | 0.82 |
| rows, now | 10,001 | 0.79 |
| details | 51 | 0.48 |

A click on Size there reads the other 9,936 files in 0.15 s from a warm cache, 1.42 ms a frame meanwhile. A cold disk
or a network folder takes longer; the count at the bottom says how far it is. A folder of videos sorted by pixels
starts ffprobe once for each, four at a time: not measured on a large one.

**The bars of compare and of the collage** (T-614). They stand where the picture's buttons were, with words. The drawing
says the words go in a narrow window; whether they fit is worked out from the last frame's widths and the words' own, so
the bar does not have to be drawn wide to find out. "Hold: the other one" is the first button of blik that acts while it
is pressed and not at the click.

**The icon** (T-589). No desktop lets a program on Wayland say what its icon is; it looks the window's app id up among
the menu entries. So the pick is a menu entry, and blik reads its own icon back from there. A copy of the package's
entry would get old: the next package may open one more kind of file, and the copy, which goes first, would hide it.
blik's copy is marked and is made anew at a start when the package's has changed.

A copy also hides more than the icon. Asked for the programs that open a PNG, GLib named blik with the package's entry
alone, not with the copy beside it, and again after `update-desktop-database` had run on the copy's folder. So blik
runs it, and without it takes the copy back. The manual told people since 0.7.0 to make such a copy by hand, without
that step.

**The README's pictures.** The one of the command field went for one of the details list, since the page may hold 2 MiB of
pictures and had 1.8; compare is shown with its bar now. The film is as it was: it has no bars in it.

**The owner's test** is `h196-views-and-details.sh` (H-208), eight steps, played by `route-replay.py` on the package in the
script's order and in another. The replay found a fault of the script: sorted by size, the first line is another file and
the one after it can be a video, so its step 5 sorts by name first.

**The owner's word** (2026-12-27): h196 all good, the list reads well, compare's words are clear. The question that came
with it, what the difference between rows and grid is, was the test's fault: its ten photos have one shape, and in such a
folder the two views are the same. A test that shows two looks needs pictures on which they differ.

**The suites on the package** (testpc, headless): video's tile, grid and menu parts 287, ipc 352, look 341, chrome 119,
compare 80, collage 61, dialog 40, answer 12, no check failed. Look was over its time, 77 s of 70: its three new parts
stood in one of the two halves that run side by side. With even halves it takes 70 s, for 341 checks where the budget was
made for 224, so the budget is 85 now. The rest of the video suite was not run: 0.8.2 touches no playback.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A test over a table.** `Command::all()` lists every command. The test asks of each: has it a menu row, or is it in the
  list of those the mouse reaches in another way? A command added later that is in neither fails the test, so the gap
  cannot come back unseen.
- **An immediate-mode menu** (egui) is drawn anew each frame. What it "is" exists only while it is drawn, so for a test
  blik prints where each row stood, once per opening.
- **Layout from the last frame.** An immediate-mode bar does not know its width before it is drawn. So it draws with the
  last frame's numbers and asks for another frame when they changed. It settles only if the numbers do not depend on the
  choice they make: the group that changes its form, the selector, is left out of the sum that decides about it.
- **inotify** tells a program which files of a folder are opened, by anyone. The count in the table is from it, so it
  is what blik did and not what its code says.
- **A popup's close rule.** egui closes a menu at any click inside it. blik's rows close it themselves when they run, so
  the bar asks for "only a click outside" and a click on a grey row leaves it open.

## Key files walked
- `crates/blik-core/src/chrome.rs` - `FILE` to `HELP`, the six tables; `by_mouse` in its tests, the reasons for no row.
- `crates/blik/src/chrome.rs` - `menus`, `menu_rows`, `menu_row`, `entry_refused` (the reason), `key_of`.
- `crates/blik/src/app/frame.rs` - `Keys`, each command's shortest key in every key table.
- `scripts/look-test.py` - the part `menubar`.

- `crates/blik/src/chrome.rs` - `toolbar`, `tools`, `bar_rows`: the four sets, the words, the rows.
- `crates/blik/src/views.rs` - the selector, the switch, what the bar asks of the whole list.
- `crates/blik-core/src/details.rs` - the columns, their places and words; `sorted` and `turned_round`.
- `crates/blik/src/details.rs` - the headings and the lines; `crates/blik/src/file_facts.rs` - the reads.
- `crates/blik/src/app/order.rs` - `order_facing`, `order_by_key`, `poll_facts`, `apply_order`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a file blik cannot read stays read: its line has empty columns until the list is loaded anew. **Would break
  if:** a network folder comes back after an outage; opening the folder again reads it anew. **DESIGN bet:** D-510.
- **Assumed:** the last view is welcome at the next start. **Would break if:** somebody opens one picture's folder from a
  file manager and meets a list they had left on by chance; one click, or `[grid] shape`. **DESIGN bet:** D-509.
- **Assumed:** a row that `execute` would refuse is the one `palette::refusal` names. **Would break if:** a command
  refuses in its own code only (undo with nothing to undo): its row is white and the plate says why after the click.
  **DESIGN bet:** D-333, D-511.
- **Assumed:** 23 rows in View are read, not hunted. **Would break if:** people say they cannot find a thing there; the
  submenus are one table to change.
- **Assumed:** GNOME and KDE take the icon from the user's own menu entry, as the standard says and GLib does. **Would break
  if:** one of them keeps the old one in a cache past the next login; neither desktop itself was looked at. **DESIGN bet:**
  D-513.

## How to verify
`cargo test -p blik-core chrome`, `LOOK=menubar,views,modebars,cats python -I scripts/look-test.py`.
By hand: F10, Tools, Compare, the pointer on a grey row.
