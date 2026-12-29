# 0590 - The settings window

- **Date:** 2026-12-29
- **Commits:** the writer first, then the table and the draft, the window to come
- **Tier:** 2
- **Decisions:** D-518 (the window), D-521 (how the file is written)
- **Done when:** T-627's row: a test finds every setting on a page, and in the real window each one is turned by keys, saved,
  read back from the file and set back

## What + why
The first half has no window yet: it is the part that writes one setting into your `config.toml` and leaves the rest alone.
It does not depend on how the window will look, so it did not wait for the answer about the drawing (H-211).

The file is yours. It has your comments, your order, perhaps a link into a repo of dotfiles. So blik does not write it anew:
it finds the place of the one value and changes those bytes. A setting without a line gets one, right under its commented
default:

```
[view]
# sort = "natural"
sort = "size"
```

Taking it out again gives the file as it was, byte for byte. A test does that with each of the 132 settings.

The second part is the table and the draft. The table says for each setting which page it is on, what it is called, one
sentence, and its control; it is the drawing's, 130 rows, and a test finds a setting without a page. The draft is what you
changed and have not saved. It holds nothing but the text of the file: each change makes a new text, and the reader of every
start reads that. If the reader has something new to say about it, the change is refused with the reader's own words, less
the parts only a terminal needs. So the window cannot let through what the next start would not take.

Two things came out of the tests. A default was looked up in the template's 1,200 lines each time, 260 times for one step: one
test took 9.7 s, and in the window every click would have waited. They are looked up once now, 0.7 s for all 111 tests of the
config. And one guard ("defaults only for what is your own") did nothing the next line did not do already; it is gone.

The third part is what the running program does with a change. It is one long `match`, an arm for each setting, since a value
that is read once at the start has to be put where it is used. The test builds blik anew from the changed config and compares
more than 80 fields with the running one, so an arm that forgets something is found. It found one at once: the order of the
slideshow was taken, the switch that shuffles was not. `Cancel` brings back what ran before the window opened, which is more
than the file says: a key may have changed the seconds or the size of the tiles since the start.

Nothing calls this part yet. It waits on the branch `settings-window` for the answer about the drawing (H-211).

## Concepts explained (Rust / Wayland / GPU / terminal)
**Span.** The parser can say for each key and value from which byte to which byte it stands in the text. That is a
`Range<usize>`. `toml` 1 hands these out (`DeTable`); version 0.8 kept them to itself.

**Read back before writing.** The new text is parsed and compared with the old one, that one setting changed in memory. If
they differ in anything else, blik says that it cannot change this file and writes nothing. This one check is worth more
than all the care in finding the place: a head that looks like one inside a long text, a table in one line, a head that
would take the lines after it along are all caught by it.

**Rename over.** The new text goes into a second file beside the first, is put on the disk, and takes the first one's name in
one step. A crash leaves the old file or the new one, never half of one. Right before that step blik reads the file once
more: if an editor saved it meanwhile, the change is made again on what is there now.

## Key files walked
- `crates/blik-core/src/config/edit.rs` - `change` (one setting in a text), `added` and `taken` (where a line goes and what
  stays when it leaves), `says_only` (the read back), `write` (the file), `default_of`, `every_setting`.
- `crates/blik-core/src/config/pages.rs` - `PAGES` (the table), `Control` (a value as words, and what was typed as a value),
  `Slider`, `Row::is_here` (what this build or system has not is not shown), `find`.
- `crates/blik-core/src/config/draft.rs` - `Draft`: `set`, `type_in`, `defaults`, `take_back`, `save`; each gives a `Step`,
  the settings that are other than before it.
- `crates/blik-core/src/os.rs` - `replace_own`.
- `crates/blik-core/src/config/write.rs` - `template_here`, `told_template`: without a file the template comes first.

- `crates/blik/src/app/settings_live.rs` - `as_running` (what runs now, as a config), `settings_to` (the settings of a step,
  laid over the running program), `setting_to` (the arm of each).
- `crates/blik/src/app/order.rs` - `sort_again`: the folder in another order, worked out on a thread.
- `crates/blik/src/folder_watch.rs` - `watch_to`: a watch that is on again reads the folder once, for what came meanwhile.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** four settings hold for the whole process (`view.colour_management`, `perf.decode_max_mb`, `plugins.http`,
  `http.max_mb`), and the test leaves them out, since tests share a process. **Would break if:** one of these arms is wrong:
  the live test of the window has to show them.
- **Assumed:** a commented line `# name = value` in the right table is the default. **Would break if:** the user keeps an old
  value of their own as such a comment: the new line then goes under that one, which is harmless.
- **Assumed:** a table that holds only comments of the template's kind may have its head commented again. **Would break if:**
  the user had an empty `[view]` head on purpose; it means the same either way.
- **Changed by `toml` 1:** its error for a key that stands twice no longer names the key. blik adds the name from the place
  the parser gives; a test that was there already found it.

## How to verify
`just test`. 13 guards of the draft and the table, the same way: two had no test at first. Each of the 14 guards of the writer
was taken out once and a test failed each time; four had none at first and have one now, a fifteenth turned out to do nothing
and is gone.

Eight guards of the live part, the same way: a test failed for each.

## Rust KB feedback
`toml` 1 drops the key's name from "duplicate key"; a program that shows the message to people adds it from `Error::span()`.
