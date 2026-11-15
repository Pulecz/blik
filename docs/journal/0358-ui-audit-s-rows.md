# 0358 - The UI / UX audit's S rows in 0.6.105 (T-302, T-303, T-304, T-306, T-308, T-311, T-312)

- **Date:** 2026-11-15
- **Commits:** 21aba78 T-302 + T-303; 9bfa978 T-304; 709d223 T-306; e295af2 T-308; 49c7701 T-311; (this) T-312
- **Tier:** 2 (each row's done-when ruled at the plan's start, D-323)
- **Decisions:** D-323 (this batch, its done-whens as written); D-150 (alerts amber on a plate);
  D-270 (S rows first)
- **Done when:** each row's TASKS line, as written in T-272 (DESIGN 35.1) and ruled by D-323

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
T-272's audit (DESIGN 35) shot every view of blik at 1280x720 and 3440x1440 and read each
shot against the GUI KB's house style. It found ten things; seven are small and go in
0.6.105 (D-323). This entry grows by one part per row.

## T-302 + T-303, the lines where there is no picture
- **T-302.** A picture that cannot open showed the decoder's own message in grey in the
  middle of the window, e.g. `damaged.jpg: decode error: Format error decoding Jpeg: "Found
  a marker with invalid length:0\n"`. Three problems:
  - it is no alert, though D-150 says a failure goes on the plate in amber;
  - `\n` is an escape the image crate left in its text, not a break;
  - it does not say how to go on.

  The line now goes on the status plate: `cannot open: damaged.jpg - decode error: Format
  error decoding Jpeg: "Found a marker with invalid length:0" - right / left the next /
  previous picture`. The keys are the ones bound now (a rebind shows its own; `--keys=mpv`
  too), and a list of one names none. An alert stays until the next key (H-59). A key that
  is not a move (`i`, say) clears it, so the line is raised again whenever the plate is
  empty while the picture shown is a failed one. Each visit raises it once.
- **T-303.** A filter that hid every picture left "no images in /the/whole/path" in the
  middle. That blames the folder for the filter's choice and says nothing of how out.
  It now reads `the filter (rated) hides all 10 pictures - ctrl+f changes it`. "no images
  in" is left for a folder that has none. The grid says the same.

Both lines come from one small module, `notice.rs` (D-261's advice: a new feature in its own
module, not in main.rs).


## T-304, the `i` panel as wide as its lines
The panel was 420 px whatever it held, so the path line and the assess line ran past it onto
the picture. It let 33 % of the picture through (black at alpha 170), where the status plates
let 8 % through (alpha 235, D-150): over a red picture the panel turned dark red.
- The panel is now as wide as its longest line, at least 280 px, so the histogram's 255 bins
  and the five swatches under it still fit. Its cap is half the area (the window, the grid,
  or a tile's cell).
- A longer line is cut in its middle with `...`, so a path keeps its start and its file name.
  The cut measures the text in the panel's font, character by character, so a wide character
  (a Japanese file name) is not counted as one column.
- The histogram and the swatch row take the text panel's width; the swatch boxes grow with it
  (their `--verbose` line says where they are, and plugin-test reads it).
- The panel, the histogram and the swatches are plates now: the palette's panel colour at the
  plates' alpha 235 (D-323), one constant `PLATE_ALPHA` that the status line uses too.

Measured on the dev build's shots (ui-shots info-short, info-full, video-info, both sizes):
- 1280x720: the panel ends at x 644 (half the window plus its 10 px margin) and the path
  reads `~/playground/claude/image_vi...ots/rig/media/photos/cc0-camera-01.jpg`;
- 3440x1440: the whole path fits, and the panel ends just after it;
- over the sky (150, 175, 208) the panel reads (38, 40, 45), the panel colour (28, 28, 32) at
  92 %. Before: (46, 56, 68) over (158, 181, 209), a third of the picture through;
- plugin-test 115/115, the swatch colours (check J) included.


## T-306, F10's floating bar as wide as its menus
In `minimal` (and in full screen) F10's menu bar floats over the picture. Its plate was 600
px wide behind 172 px of menu titles. The cause: egui's menu bar takes all the width it is
given, and an egui area (a floating box) gives 600 px by default until it has measured its
content. The area now starts 1 px wide, so the menu bar's content sets the width from the
first frame on; the plate ends one 4 px step after "Help". The docked bar of `menus`, `full`
and `toolbar` (D-147) is unchanged.

`--verbose` now says where the titles and the plate end (`blik: menu bar floats at y=0, its
titles end at x=N, its plate at x=N+4`); chrome-test checks the 4 px (39/39, 34 launches in
14.7 s). The shot shows the plate ending after Help (it ran to x 600 before).


## T-308, the tree marks a cut name
A folder name wider than the tree ran under the panel's edge with no mark. Now it ends in
`...` before the row's picture count, and the pointer on it shows the whole name. The cut
keeps the start, since a folder's name is read from its start; a path in the `i` panel keeps
its start and its end, so the two use their own cut (`fit.rs` holds both, measured in the
font they are drawn in). The tooltip is egui's own (`on_hover_ui`). Its closure runs only
while the tooltip shows, so `blik: tree tooltip: NAME` in `--verbose` means it was shown.

chrome-test opens the T-302 case's picture from a folder whose name is 68 characters long,
presses t, reads where the cut name is (`blik: tree name cut: NAME at X,Y`), moves the virtual
pointer there and waits for the tooltip line: 41/41, 34 launches in 15.5 s. ui-shots' media
now holds a folder with a long name, so the tree shot shows the cut.


## T-311, the clip screens' black: a core that never draws (T-318)
T-272's shots showed every clip screen black, and it was not known whether the shot came
too early (it waited for 30 of blik's window frames, not for a frame of each core) or a
screen stays black until play. Neither, as it turned out:
- On 0.6.104 the same shot was lit at both sizes, once each.
- 0.6.102's binary (from dist/), with the same 30-frame wait, 3 runs at both sizes: 3 of 6
  clip-screen shots black, the tiles shot part black.
- blik now says `blik: tile N first video frame` once per tile, when its core first draws a
  video frame into its texture (`Video::video_drawn`, T-277). ui-shots waits for that line
  from every tile, then two window frames, before the shot, and prints when each came. When
  every core drew, it came at window frame 2 to 8. So 30 frames were enough whenever the
  cores worked.
- But often a core never drew: 16 runs of the tiles and clip-screens shots at 1280x720 on
  the dev build, 5 shots with a tile that drew nothing in 15 s. The tile was a different one
  each time (h264, hevc, av1), once all three. Such a core logs no `clip tile N decoder`
  line, reports no shape, and blik makes no texture for it, so its cell stays black. The
  clip transport's barrier (D-296) then holds the other clips at frame 0: their cells show
  frame 0, paused.
- With `hwdec=no` in the cores' mpv.conf: 1 miss in 16. Hardware decoding raises the rate
  but is not the whole cause.

So the black is blik's (with libmpv), not the shot's. D-323 ruled "each screen draws its
first frame before play" for a screen that stays black until play. A screen whose core
starts already does that: its cell shows frame 0, paused at the barrier. The black is a core
that never decodes, which a first frame cannot fix. That is T-318 (M, opened today), with
the suite's check: the video suite's tile parts check the labels' plates, not that each core
drew. ui-shots now keeps each shot's blik log beside its picture
(`bench/scratch/ui-shots/SIZE/NAME.log`).


## T-312, the open dialog without raw devices
The picker's side list showed "Devices": every block device (`/dev/nvme0n1p3`, ...) and each
network mount as a wrapped `user@host:/drives/...` line. egui-file-dialog 0.16's options, read
from its source: `show_places`, `show_devices`, `show_removable_devices`,
`show_pinned_folders` and `add_quick_access` (a section of one's own).
- Places, Devices and Removable Devices are off. A "Folders" section holds Home, the
  pictures folder (when there is one) and the folders mounted where a user mounts them
  (under /mnt, /media, /run/media, or in home outside a hidden folder), each by its last path
  part (its parent's too when two share one).
- The mounts come from the text of `/proc/self/mounts`, so no mount is touched. The list's
  paths are added with the dialog's canonicalizing off, since that is a `stat`, which waits
  on a dead network mount (T-162).
- What the dialog lacks: it reads its disk list (sysinfo, a `statvfs` per mount) at every
  refresh, shown or not. A dead network mount would hang the window there, as T-162 hung
  Delete before. blik now gives the dialog a file system of its own (`NoDisks`): the system's
  for everything else, no disks.

Measured: the open-dialog shot (1280x720) shows "Folders: Home" and the box's /mnt drives by
name, no device line (the rig's home is a scratch folder, so the owner's sshfs mounts in
home show only on the real screen). dialog-test checks the `--verbose` line `blik: dialog
folders: Home, ...` (Home first, no `user@host`). Unit tests: a mount table with the system's
mounts, a portal, a gvfs mount in a hidden folder, an escaped space and a repeated mount
gives only the user's four; the names, with a shared last part.

## T-319, found by 0.6.105's suites: a short tree jumped a frame after its reveal
0.6.105's suites FAILed on testpc at T-308's second check (the pointer on the cut name shows
no tooltip), 2 of 2, while it passed here 3 of 3. A probe on testpc (chrome-test's case alone,
blik's whole log and three grabs kept) placed it:
- testpc's repo copy lives in `/tmp/tmp.X/`, so its tree has 39 rows; here, under the home's
  many projects, hundreds.
- To show the loaded folder, the tree scrolls it to 40 % of the view. On 39 rows that offset
  (372 px) runs past the list's end (110 px). egui clamps an offset only on the next frame, so
  the first frame drew the tree scrolled too far and the next jumped it 255 px down (the
  folder's row from y 330 to about 585). The row was on screen both times; the user saw a
  one-frame jump, since 0.5's tree.
- `--verbose` said the cut name's place once, from that first frame, so the check hovered
  another row, where no tooltip comes.

The fix: the reveal's offset stops at the list's end in the same frame (`reveal_offset`, a unit
test with testpc's numbers), and the cut line is said again whenever its row moves. chrome-test
waits for the tree to stop drawing and hovers the last place said.

h148's log said something else too: the owner's two runs never opened the tree (no `tree
reveal` line in either), so its y came from no look at 0.6.105; the owner then opened it by
hand and saw the cut ("I opened the tree now the ... works").


## Measured
- H-148 (the owner, 0.6.105 installed, /usr/bin/blik sha256 c7fffab6... = the package's): seven
  answers y. The logs back six rows: run-2 the plate's line (1, no escaped break), the panel,
  F10's plate 4 px after Help, the clip screens 3 of 3 drawn; run-1 (stopped at question 4) the
  dialog's Folders line (no user@host) and the filter's line. The tree was opened in neither
  run (T-319's part above); h149 on 0.6.106 is that row's look.
- H-149 (the owner, 0.6.106 installed, /usr/bin/blik sha256 3bfd3868... = the package's): run-2
  CHECK ok, the tree opened on the test folder, its name cut, the tooltip shown, answer y. Its
  replay here, both routes: the cut at 211,320, the tooltip in the grab.
- chrome-test's new case on the dev build: the plate's line found in `--verbose`
  (`blik: alert cannot open: damaged.jpg - ...`) with no `\n` in it and the keys named. Right
  moves on and raises nothing there; Left back raises it again. 38/38 checks; 34 launches in
  14.6 s (budget 19 s). On 0.6.104's binary the same three checks FAIL (no alert line).
- Unit tests: the reason folded to one line (the image crate's escaped break, real breaks
  and tabs, escaped quotes); the way on with both keys, one, none and a list of one; the
  emptied list's line for 10 hidden, 1 hidden, no key, and a folder with no pictures.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`Option::then_some`:** `(hidden > 0).then_some((rule, hidden))` is "the filter's facts
  if it hid any, else nothing". The line's function then has one `match` for every case.
- **Why the escape was there:** the image crate builds its message with `{:?}`, Rust's
  debug format. It quotes a string and writes a line break as the two characters `\` `n`.
  `one_line` folds those two, a real break and a tab into one space.

## Key files walked
- `crates/blik/src/notice.rs`: `one_line`, `cannot_open`, `empty_list`, and the two `App`
  methods that fill them from the key table and the filter.
- `crates/blik/src/main.rs`: `content`'s branch for a picture not decoded (or failed), and
  the `alerted_fail` field.
- `scripts/chrome-test.py`: the T-302 case.
- `crates/blik/src/main.rs`: `draw_info_panel`, `PLATE_ALPHA`, `plate_fill`, `INFO_MIN_W`,
  `swatch_w`; `fit.rs`: `fit_middle`, `fit_end`.
- `crates/blik/src/chrome.rs`: `draw_chrome`'s floating area, `Float`, `log_chrome`.
- `crates/blik/src/tree.rs`: `draw_row`, `name_in`, `RowAction::Tooltip`.
- `crates/blik/src/video_tiles.rs`: `Tile::drawn_said`; `scripts/ui-shots.py`: `first_frames`,
  the `("drawn", N)` wait, the log per shot.
- `crates/blik/src/dialog.rs`: `NoDisks`, `mounted_folders`, `side_folders`, the picker's options.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** ui-shots' rig shows what the owner's screen would. **Would break if:** the
  stuck core is the rig's alone (a fresh headless sway, three hardware decoders at once);
  T-318 places it, and the owner's h148 looks at the clip screens on the real screen.
- **Assumed:** half the area is wide enough for the panel's lines. **Would break if:** a
  the middle of a path is what tells two folders apart; only the middle is lost on screen
  (`--verbose`'s `picture info:` line keeps the whole path), and a wider window shows more.
- **Assumed:** a decoder's reason fits the plate's one line. **Would break if:** a long reason
  on a small window runs past its edge; the plate does not wrap (as before, where the centre
  text did not either).
- **Assumed:** the failed picture's id stays the same while it is shown. **Would break if:**
  a reload gives it a new id; the line is then raised once more, which is harmless.

## How to verify
- `cargo test -p blik --features heif,libwebp,wasm --bins notice`
- `just chrome-test` (the T-302 case); `BLIK=/usr/bin/blik python -I scripts/chrome-test.py`
  on 0.6.104 FAILs those three checks.
