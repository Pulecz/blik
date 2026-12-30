# 0595 - What is behind the doors

- **Date:** 2026-12-30
- **Commits:** this commit (below the window), then the window itself; comes with 0.8.6
- **Tier:** 2
- **Decisions:** D-524, D-521
- **Done when:** T-632: in the real window each of the four sets, changes and takes out something by keys and by mouse, blik
  started again does it, and the file is what it was once all is taken back

## What + why
The settings window has a control for each setting that is one value. Four things are not one value: single colours, the
folders of the keys 1 to 9, the keys, the user's own programs. A click on one of them opened the file in an editor, so who had
opened the window to be spared the file was sent to it. D-524 puts an editor for each into the window.

This first part has nothing to see. It teaches the draft (what is changed and not saved) and the writer of config.toml the
four kinds of lines, and the running program to take them at once.

## Concepts explained (Rust / Wayland / GPU / terminal)
**A change is a wish, not a text.** The draft keeps "k goes to the next picture", not the new file. When another program wrote
the file meanwhile, the same wish is made again in the new text. For programs the wish is the whole list in its order, with
the names that were there when the window opened: a program that somebody added meanwhile is not on that list, so it stays.

**One key, two spellings.** `esc` and `escape` are the same key, and TOML takes both lines. The last one counts. A change
leaves one line at most, or the other would come alive.

**A map that has an order.** `e` starts the first program, and "first" is the order of the lines. Two TOML tables are equal
whatever their order is, so a comparison says nothing about it; the check after a change compares the lists.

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

## Trade-offs
- When a program is taken out, the comment above it stays. It may be about the next one as well.
- `ctrl` with the logo key and signs no keyboard sends (`#`) are refused; in the file they are still only a warning.

## Key files walked
- `crates/blik-core/src/config/edit.rs` - `change_in`: a setting in a table of a table, a name in quotes.
- `crates/blik-core/src/config/programs.rs` - the records of `[open_with]`, their places and their order.
- `crates/blik-core/src/config/draft/own.rs` - the four kinds of changes, and what each says about itself.
- `crates/blik/src/app/settings_live.rs` - the running window takes them.

## What the tests found
- To go back to what the file says was refused when the file itself had a warning there: a program without `{path}`, changed
  and changed back. A warning the file already has is no news now.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the toml crate keeps the order of the file in its tables (`preserve_order`). **Would break if:** the feature is
  dropped; the tests on the order fail then. **DESIGN bet:** D-521.
- **Assumed:** nobody else writes the tree's own file while the window saves. **Would break if:** two windows of blik save in
  the same moment; the later one wins, as before.

## How to verify
`cargo test -p blik-core --lib config::` has every key of every table to another command, to none and back, and the file is
the template again, byte for byte.

## Standard feedback
- Helped: rule 35, a disk that other projects had filled was seen before the first build; the builds went to another box.
- Hurt: the kit 2.43.1 came as 13 changed lines in five files that are no Markdown, one more than a small commit may have: it
  became three commits.
