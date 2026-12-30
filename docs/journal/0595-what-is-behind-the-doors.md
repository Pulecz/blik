# 0595 - What is behind the doors

- **Date:** 2026-12-30
- **Commits:** ff44ec0a (below the window), b8308b8b (the window), 5f85013a (the manual); 0.8.6
- **Tier:** 2
- **Decisions:** D-524, D-521
- **Done when:** T-632: in the real window each of the four sets, changes and takes out something by keys and by mouse, blik
  started again does it, and the file is what it was once all is taken back

## What + why
The settings window has a control for each setting that is one value. Four things are not one value: single colours, the
folders of the keys 1 to 9, the keys, the user's own programs. A click on one of them opened the file in an editor, so who had
opened the window to be spared the file was sent to it. D-524 puts an editor for each into the window.

The first part has nothing to see. It teaches the draft (what is changed and not saved) and the writer of config.toml the
four kinds of lines, and the running program to take them at once. The second one is the window: an editor for each stands
where the page's rows were, as it was drawn.

## Concepts explained (Rust / Wayland / GPU / terminal)
**A change is a wish, not a text.** The draft keeps "k goes to the next picture", not the new file. When another program wrote
the file meanwhile, the same wish is made again in the new text. For programs the wish is the whole list in its order, with
the names that were there when the window opened: a program that somebody added meanwhile is not on that list, so it stays.

**One key, two spellings.** `esc` and `escape` are the same key, and TOML takes both lines. The last one counts. A change
leaves one line at most, or the other would come alive.

**A map that has an order.** `e` starts the first program, and "first" is the order of the lines. Two TOML tables are equal
whatever their order is, so a comparison says nothing about it; the check after a change compares the lists.

**A modal counts for one frame more.** egui asks at the start of a frame which window lay on top in the last one, and gives
nothing under it the keys. The list of folders came up in the frame after the settings had stepped back, asked for the
keys, and got none: the first letters of a typed path were lost. It asks one frame later now.

**The last way of a drag comes with its end.** When the button goes up, egui says "the drag has ended" and no longer "it is
dragged", and the pointer's last movement is in that same frame. A slider that follows only while it is dragged stops short.

## Design / approach
- **The truth is what the reader makes of the text,** for keys above all: a change is right when the keymap of the new text
  says what was asked. What a key does at first needs no line, so a change to that takes the line out.
- **A key goes under its own comment.** The template has every key as a comment, `escape` among them where the status line
  says `esc`. The line is written as its comment writes it.
- **A program moves as a whole:** its lines and the user's comment above them, into the place where the other one stood. A
  program on one line cannot stand behind one with a table of its own (`[open_with.NAME]`): TOML would take it into that
  table. blik says so and changes nothing.
- **Folders:** the tree sets them too and keeps its own file, which wins over config.toml. The window shows the one that
  counts. Saved from here, a folder goes out of the tree's file, else it would be saved and never seen.

- **Every place the keys can be on is a value** (`Spot`), and an editor is a list of lines of them. Moving, the way back after a
  change, what `--verbose` says and the tests all read that list; nothing knows a place by its number on the screen.
- **The rows of the keys are made when something changed,** not in every frame: a keymap has some two hundred commands in seven
  places.

## Trade-offs
- An arrow on a command gives back its first keys. When another command had taken one of them, that one loses it, and has
  an arrow of its own from then on.
- A key taken back leaves blik's commented line for it in a file that had none, as every setting does (D-521).
- In a field narrower than the path in it the beginning is seen, not the end.
- When a program is taken out, the comment above it stays. It may be about the next one as well.
- `ctrl` with the logo key and signs no keyboard sends (`#`) are refused; in the file they are still only a warning.

## Key files walked
- `crates/blik-core/src/config/edit.rs` - `change_in`: a setting in a table of a table, a name in quotes.
- `crates/blik-core/src/config/programs.rs` - the records of `[open_with]`, their places and their order.
- `crates/blik-core/src/config/draft/own.rs` - the four kinds of changes, and what each says about itself.
- `crates/blik/src/app/settings_live.rs` - the running window takes them.
- `crates/blik/src/settings/editor.rs` and the four files below it - places, keys, clicks and the drawing of each.
- `crates/blik/src/app/frame.rs` - `event_chords`: which key each event of a frame is, for the settings and for everything else.

## What the tests found
- To go back to what the file says was refused when the file itself had a warning there: a program without `{path}`, changed
  and changed back. A warning the file already has is no news now.
- `ctrl` alone was taken for the new key and refused: egui 0.36 says shift, ctrl and alt as keys of their own.
- No dot at a changed key: its row asked the list of rows, and that list was out of the window while it was drawn.
- The list of folders without the keys, and a slider that stops short at the end of a fast drag; the second one was in 0.8.5
  for the settings' own sliders too.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the toml crate keeps the order of the file in its tables (`preserve_order`). **Would break if:** the feature is
  dropped; the tests on the order fail then. **DESIGN bet:** D-521.
- **Assumed:** nobody else writes the tree's own file while the window saves. **Would break if:** two windows of blik save in
  the same moment; the later one wins, as before.

- **Assumed:** egui has no other keys of its own than those two kinds. **Would break if:** an upgrade brings one; a key given to
  a command would then do two things. The live test gives `ctrl+q` and `ctrl+plus` to a command. **DESIGN bet:** D-524.

## How to verify
`cargo test -p blik-core --lib config::` has every key of every table to another command, to none and back, and the file is
the template again, byte for byte.

In the real window, headless: `SET=colours,folders,keys,programs python -I scripts/settings-test.py`. Each part sets, changes
and takes away by keys and by mouse, saves, reads the file with Python's TOML reader, sees it work, also after a new start,
and takes it back until the file is what it was.

## GUI KB feedback
- egui: a widget that asks for the focus in the first frame after a modal has gone does not get it (`top_modal_layer` is the
  last frame's). Ask one frame later.
- egui: `dragged_by` is false in the frame that ends the drag, and the last movement comes in that frame; `drag_stopped_by`
  belongs beside it.
- egui 0.36: a recorder of keys has to skip `ShiftLeft` and its like, turn off `quit_shortcuts` and `zoom_with_keyboard`, and
  read `Cut` and `Copy` as keys; for `ctrl+v` with an empty clipboard there is only the key's way up.

## Standard feedback
- Helped: rule 35, a disk that other projects had filled was seen before the first build; the builds went to another box.
- Hurt: the kit 2.43.1 came as 13 changed lines in five files that are no Markdown, one more than a small commit may have: it
  became three commits.
