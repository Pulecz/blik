# 0590 - The settings window

- **Date:** 2026-12-29
- **Commits:** the writer first, the window to come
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
- `crates/blik-core/src/os.rs` - `replace_own`.
- `crates/blik-core/src/config/write.rs` - `template_here`, `told_template`: without a file the template comes first.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a commented line `# name = value` in the right table is the default. **Would break if:** the user keeps an old
  value of their own as such a comment: the new line then goes under that one, which is harmless.
- **Assumed:** a table that holds only comments of the template's kind may have its head commented again. **Would break if:**
  the user had an empty `[view]` head on purpose; it means the same either way.
- **Changed by `toml` 1:** its error for a key that stands twice no longer names the key. blik adds the name from the place
  the parser gives; a test that was there already found it.

## How to verify
`just test`. Each of the 14 guards of the writer was taken out once and a test failed each time; four had none at first and
have one now, a fifteenth turned out to do nothing and is gone.

## Rust KB feedback
`toml` 1 drops the key's name from "duplicate key"; a program that shows the message to people adds it from `Error::span()`.
