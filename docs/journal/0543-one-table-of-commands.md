# 0543 - The core's long functions cut (T-532, D-445)

- **Date:** 2026-12-23
- **Commits:** the commands and the default keys; the config reader; the player's start
- **Tier:** 2
- **Decisions:** D-445

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
**Commands.** blik has 215 commands. Six long lists said something about each: its name in the config, the name back to the
command, its section in the help, its words there, all of them, and all of them once more for the tests. A new command had to be
written into all six, 1,239 lines apart. Now there is one table with one row a command: the command, its name, its section, its
words. Everything else reads that table.

The table is a **macro** (`commands! { ... }`): a pattern that writes code at compile time. It is one because of a promise the
old lists gave: a command left out of the names or the words did not compile. From the rows the macro writes a `match` with no
"anything else" branch, so a command without a row still stops the build.

**Default keys.** One function of 555 lines became one for each place where keys count: picture, grid, tree, compare, collage,
video, tiles. The 51 rows that the picture and the grid had twice stand once, in `picture_and_grid_keys`.

**How it was proved.** Before the change a throwaway test printed every command with its name, section and words, every name
read back, and every default key of every mode with and without the mpv profile: 1,385 lines. After the change the same test
printed the same 1,385 lines.

**A gap in the manual, closed.** MANUAL.md's table of commands is written by a test from the list of all commands. It used the
tests' own list, which lacked eleven: the four `chrome_*`, four `collage_layout_*` and three `tiles_layout_*`. They have been
usable in `[keys]` all along; the manual names them now.

**The config reader.** `parse_in` was 479 lines that asked for one key after another, each with the same four arguments. Now a
small `Section` knows the table and where a warning goes, so a key is one line that names it, its limits and its default; ten
functions, one a topic (files, view, panels, video, tiles, grid ...), are called in the old order. Proof: a throwaway test set
every key blik knows to every value worth trying, 18,470 configs, and printed what the reader made of each and every warning;
the old code and the new one printed the same.

**The player's start.** `Video::new` was 572 lines, half of them two threads written inside it. The threads are a file of their
own, `video/threads.rs`: one hears what libmpv says and writes it down, one makes the calls that may have to wait. The start
itself is four steps: the core with its options, what the role sets after the config, the renderer, what to watch. Five places
that each turned libmpv's pointer into a property are one, so blik has 288 `unsafe` sites instead of 292.

## Decision ledger
- **Assumed:** the order of the table is the order of the manual and of the `:` list where two entries rank the same. The
  numbered commands stand together now, so the manual's rows moved.
- **Not done:** the enum made by the macro too. Its comments say what each command does for a reader of the code; inside a
  macro the editor and the documentation tool see less of them.

