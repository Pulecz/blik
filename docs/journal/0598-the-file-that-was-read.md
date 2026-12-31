# 0598 - An edit changes the file it read

- **Date:** 2026-12-31
- **Commits:** this one (edits), and the next (libraries, the default app, addresses)
- **Tier:** 2
- **Tasks:** T-638
- **Decisions:** D-528
- **Done when:** each of the four has a test that failed on the code before it, `just test` and `just test-minimal` pass on
  Linux, and the tests pass on a Mac

> Plain English. auditer read everything that came after 0.7.0. Four things were not as strict as they should be, and they are
> repaired here: which file an edit writes to, where a Mac gets a library from, what the default app is given, and how much
> of a web address blik shows.

## What + why
**An edit asked for its file by name, twice.** It read the picture, turned it, and then went to the name again to replace it. A
name is not a file: another program can put something else there in between. Now the name is followed once, the file is opened,
and blik keeps what the system says of it (its number, size and time). Right before the picture is replaced or goes to the
trash, blik looks whether that same file still lies there. If not, nothing is written, both files stay, and the message says
so. The undo and the redo do the same, and they remember which file the edit had changed, for a link can lead elsewhere later.

**A Mac has no one place for libraries.** Homebrew and MacPorts each have a folder of their own. blik looked in those first and
then let the system search. Now a library comes out of these folders or not at all, and the message names them.

**"Default app" was for pictures and videos on Windows only.** Now it is so everywhere. The user's own programs get any file.

**A tile named an address as if it were a path.** It has the same rule as the title now: the last part of the path, or the
server. The info panel and the log leave out what stands behind a `?` too, since a key can be in it.

## Concepts explained
- **Inode:** the number of a file on its disk. Two names with one number are one file, and another file has another number, as
  long as the first one exists. blik holds the file open until it is replaced, so its number cannot be given away.
- **`rename` without replacing:** when the original is in the trash, its place is free. The new picture goes there only if it
  still is (`fileops::rename_noclobber`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the number, the size and the time together tell files apart. **Would break if:** a network drive gives a file
  another number each time it is asked; an edit there would be refused, never written wrongly.
- **Assumed:** people look at an address to know where it is, not to copy it. **Would break if:** a site names its pictures
  behind the `?` only (`view?id=5`): the panel shows the page then, not the picture. ctrl+shift+c copies all of it.

## How to verify
- `cargo test -p blik-core --lib -- edit_undo default_app entry_of_a_list urls_location`
- `blik "https://me:pw@example.org/a.jpg?key=1"`, then `i`: neither `pw` nor `key` is in the panel.

