# 0594 - The window with every setting

- **Date:** 2026-12-29
- **Commits:** this commit; comes with 0.8.5
- **Tier:** 2
- **Decisions:** D-523, D-518, D-521
- **Done when:** T-627: a test finds every setting on a page, and in the real window each one is turned by keys, saved, read
  back from the file and set back

## What + why
Until now a setting existed for whoever read a file of 1,200 lines. `Ctrl+,` opens a window now that has all 130 of them, in
plain words, on 13 pages, with a search. Journal 0590 built what is below it: the table, the writer, and what the running
program does with a change. This is what you see and press.

The owner approved the drawing (H-211) with the button "Only what I changed". It was built board by board: the window, an open
list, a refused number, a search, a search that finds nothing, changes that are not saved, a narrow window.

The second part is small. The notice of a refused link did not fit into the owner's box for notices. It is a title and one
short sentence now, and the long words stay in the terminal.

## Concepts explained (Rust / Wayland / GPU / terminal)
**Immediate mode and focus.** egui keeps no buttons; each frame draws them anew. It does keep which one has the keyboard, and
moves that by its own rules for Tab and the arrow keys. This window needs other rules (Up and Down over rows, Left and Right a
step), so it keeps its own place (`At`) and lends egui's focus to a text field only while somebody types in it.

**A frame is not a key.** When a program is busy for a moment, three keys arrive in one frame. The first version threw away
all keys of the frame that opened the window, so `Ctrl+,` with two quick Downs behind it stayed on the first page. Now it
takes those that came behind the key that opened it.

**A `const` table has no address.** `PAGES` is a `const`: the compiler may make a copy of it at each use. Two pointers to "the
same" page were different, and every page was empty. Pages are compared by their id.

## Prior art (cited)
ds has the model of this window (`ds-gui`), and `../standard_desktop/settings-window.md` has its rules with their sources. New
against ds: Esc asks once before it takes changes back, what is behind a door is counted, one button shows all that was
changed.

## Design / approach
- **`Act`:** a click and a key ask for the same thing by the same word, and one function carries it out. So nothing can be
  done by mouse alone or by keys alone.
- **First drawn, then the keys.** A field takes its letters while it is drawn. An Enter that came behind them has to find
  them there.
- **The window says where it is.** With `--verbose` it prints its page, row, value and marks at each change, and the place of
  each part in pixels. The live test reads these lines and has no picture to interpret.

## Trade-offs
- Keys, colours, target folders and own programs are counted, not edited here. Each needs an editor of its own.
- The words of a program with its options are typed with blanks between them, as in a terminal; the drawing had commas.
- 960 px is a high border for "narrow": under it a control stands below its words, and a page takes more scrolling. The other
  way was to cut sentences.

## Key files walked
- `crates/blik/src/settings.rs` - the state, what each key does (`key`), what each act does (`settings_do`), the line at the
  foot.
- `crates/blik/src/settings/paint.rs` - the drawing, every part placed by hand from the box inwards.
- `crates/blik/src/style.rs` - `modal_in`, a box at a fixed place.
- `crates/blik-core/src/open_with.rs` - `edit_text`: the user's text editor, on three systems.
- `scripts/settings-test.py` - the live test, six parts, two rigs side by side.

## What the tests found
| found by | fault |
|---|---|
| the drawing test, 800 px wide | nine sentences were cut |
| a unit test of the filter | `decode_max_mb` counted as "changed": blik itself writes it into the first file |
| the live test, on a busy box | keys in the opening frame were lost |
| the live test, the door | back from the editor the old count stood there: a hidden window draws nothing, so it never saw that it had lost the keyboard |
| a test that was there | the template did not list the new key |
| the package's own tests, on a loaded PC | a link's turn stayed taken: its lock ended with the last copy of the file, and a program being started has one |

## Assumptions + risks (the postmortem ledger)
- **Assumed:** `xdg-open` opens a `.toml` in a text editor. **Would break if:** another program is set for that kind of file;
  that one opens then, and the message still names the file.
- **Assumed:** no other part of blik takes keys while the window is up. **Would break if:** a new box is added without
  `prompt_open`: `keys_taken` is the list to look at.
- **Known:** a screen reader hears nothing: blik's egui is built without `accesskit`, here and everywhere else.

## The owner's run
`h198-settings.sh` on the owner's screen, 2026-12-29, 0.8.5: five checks ok, the editor opened, the window and the notice look
right (H-213). The suites on the package and the Windows test were stopped for the owner's other programs; they run once, on
0.8.6, which has the four editors (D-524).

## How to verify
`just settings-test`: 52 checks. All 130 settings are turned by keys in the window, saved, read by Python's TOML reader, read
again by the window, and given back; then the file is what it was, byte for byte. Four settings of the whole program are seen
at work: colours of a P3 picture, a picture over the memory limit, one from the web over its limit, and none from the web at
all. The check for quick keys fails on the version before its repair.

The Windows test has a part `settings`: the window by keys and mouse, a change in the file, a visit to the editor.
