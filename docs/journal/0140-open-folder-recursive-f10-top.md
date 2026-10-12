# 0140 - Open folder loads subfolders; F10's menu bar on the very top (H-60's notes)

- **Date:** 2026-10-12
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-146 (Open folder with subfolders, `[view] open_folder_recursive`), D-147
  (F10's menu bar on top in `toolbar`, the toolbar moves; departs from the GUI KB's "chrome
  does not move under the pointer")
- **Done when:** agreed 2026-10-12 with the plan: Open folder loads subfolders by default;
  the key `false` loads only the folder, strict and documented; ctrl+o, the command line and
  drops unchanged; F10 in `toolbar` puts the menu bar on top with the toolbar below, back up
  on Esc, `minimal` and full screen unchanged; unit, dialog-test and chrome-test checks; all
  suites.

> Plain English for an owner who does not read Rust fluently.

## What + why
Your two notes from H-60 (journal 0137):
- "ctrl+shift+o needs to open files with --recursive ... make it a config, default on ...
  disable it in config if you don't like that." File > Open folder... now loads the folder
  you pick with every subfolder under it: the folder's own pictures first, then each
  subfolder in turn, the same walk as `blik -r FOLDER` (dot-folders skipped, another disk
  never entered). To load only the folder itself:
  ```
  [view]
  open_folder_recursive = false
  ```
  `[view] recursive` (default false) still rules folders given on the command line and
  dropped on the window, and File > Open... (ctrl+o) still shows a picture within its own
  folder only.
- "The menu has to appear on very top, the toolbar has to shift bellow it." In `toolbar`
  mode, F10 now shows the menu bar as the top bar and the toolbar moves down below it, as in
  most programs; Esc or F10 hides it and the toolbar moves back up. In `minimal` and full
  screen there is no toolbar, so F10's bar still floats at the top over the picture.

Two placements came before: 0.6.32 floated the bar over the toolbar ("strange", H-59),
0.6.33 floated it below the toolbar (H-60: on top, please). Both kept the toolbar still,
following the GUI KB's "chrome does not move under the pointer". Your ruling departs from
that rule for a bar you call with a key (D-147); the KB gets the story as evidence on that
rule.

On the way, bench_kit's handoff (kit 0.2.10): the persistent virtual pointer chrome-test
used for its toolbar click (journal 0135) is in the kit now as `vkbd.VirtualPointer`;
chrome-test uses the kit's and requires 0.2.10.

## Concepts explained
- **Panels push, areas float:** in egui a top panel takes a strip of the window and
  everything else (the toolbar, the tree, the picture) is laid out below it; an area is
  drawn on top of what is there and moves nothing. F10's bar is now a panel when the toolbar
  is up and an area otherwise.

## Key files walked
- `crates/blik-core/src/config.rs` - `open_folder_recursive` (default true, strict), its
  test.
- `crates/blik-core/default-config.toml` - the key, documented beside `recursive`.
- `crates/blik/src/dialog.rs` - Open folder calls `open_folder(path,
  open_folder_recursive)`.
- `crates/blik/src/chrome.rs` - `draw_chrome`: F10 with the toolbar is the menu-bar panel.
- `scripts/dialog-test.py` (22 checks), `scripts/chrome-test.py` (33 checks, the kit's
  pointer).

## Results
dialog-test 22/22 (new: a folder with a subfolder loads 2 pictures by default, 1 with the
key false, no config warning for it); chrome-test 33/33 (new: F10 in `toolbar` moves the
toolbar's Next down and logs no floating bar, Esc moves it back to its old y, F10 in
`minimal` floats at y=0); ipc-test 117, compare-test 36, collage-test 47, url-test 32; `just
test` 359 core + 48 others, `just test-minimal` 322 + 42, clippy 0 on both feature sets,
fmt.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** you want subfolders on the picker's folder pick every time. **Would break
  if:** you pick a big tree (home, a whole card dump): the walk loads every picture under
  it, as `blik -r` does; the key turns it off.
- **Assumed:** the picture moving down while F10's bar shows is fine (your ruling). **Would
  break if:** a click lands in the toolbar the moment the bar appears; the bar comes by a
  key, not a click, so the pointer is rarely there.

## How to verify
`just dialog-test`, `just chrome-test`; by hand: ctrl+shift+o on a folder with subfolders,
then the same with `[view] open_folder_recursive = false`; `[ui] chrome = "toolbar"`, F10.

## GUI KB feedback
- House-style point (for T-012): the owner on the in-app picker: "I love the gui picker, no
  silly xdg_desktop_portal, rust is the future!" An in-app picker over the desktop portal
  held on sway (blik's look, keyboard first, a headless test, no D-Bus); a candidate
  house-style line: "file dialogs are in-app, not the desktop portal, unless a project rules
  otherwise".
- Lessons written this session, in gui_lessons_learned (one commit each): egui `add_font`
  live next pass (4ee3bc8); one virtual pointer for headless clicks, a new testing page
  (7941b7e); an in-app picker owns Esc and expands `~` (3538c2e); information lines fade,
  failures stay (a4da01e); a first-run write previews and confirms (b6b82e3); F10's menu bar
  on top, a Battlefield widening "Chrome does not move under the pointer" (f030f67).

## The owner's package test (H-62, 2026-10-12)
The installed 0.6.34 passed chrome-test 32/32 (the start comparison skipped, the package being
the blik under test) and dialog-test 22/22 headless, the two Open folder checks included (a
subfolder's picture listed by default, only the folder with the key false). F10: "Yes" (the menu
bar on the very top, the toolbar below, Esc moves it back). Packaging unchanged, so no namcap on
the package (D-062). Tag v0.6.34 on 725cf6c.

**The script's Open folder step tested the wrong folder.** Both count checks came back empty.
h62.sh told the owner: `~`, type `tmp/blik_test/h62/nest`, Enter, Enter. Replayed headless
(bench_kit's rig, the installed blik): in egui-file-dialog 0.15 `~` jumps to home and the typed
letters do not open the path editor, so Enter picked home itself, and blik loaded home with its
subfolders. The route that works: `~`, then `/` (the path editor, prefilled with home), the path
relative to home, Enter, Enter. The owner's "yes" for Open folder most likely saw a home walk:
about 95,700 pictures under the owner's home (hidden folders skipped, counted read-only), scanned
on the window thread. H-60's ctrl+o step gave the same wrong route. The evidence for D-146 is the
headless dialog-test on the installed package, which types the path through `/`.

The lesson for the owner tests: every key route an `hNN.sh` prescribes is replayed headless
before it is handed over (a GUI KB lesson, testing page). A guard for a pick of home or `/` is the
owner's call (H-63).
