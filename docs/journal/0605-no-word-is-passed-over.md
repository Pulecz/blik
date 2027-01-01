# 0605 - No word is passed over

- **Date:** 2027-01-01
- **Commits:** 665c1338 (the words), 20349d4e (undo), ca58e481 (the README), and this one with the version 0.8.12
- **Tier:** 2
- **Tasks:** T-645, T-647; T-648 is new
- **Decisions:** D-538 (what an undo asks), D-535 (the mirror), D-536 (the film), D-537 (a LOW may wait); D-533 is carried on
- **Done when:** each of auditer's three rows has a test that failed before it, no entry passes that 0.8.11 refused, and the
  gate is green

> Plain English. auditer has read 0.8.11. What was repaired there holds. Three things were open, and they are repaired here:
> one in the check of your own programs, one beside it, and one in undo.

## What + why
**A program can hide behind a name.** In `foot --title sh ssh host tool {path}` the title of the window is `sh`, and the
program is `ssh`. blik's check read `sh` as a shell and took `ssh` for its script. `ssh` hands all its words to a shell on the
other PC as one text, so the name of a picture could run there as a command. The repair of 0.8.11 knew this trick for shells
and interpreters, not for `ssh`, `make` or `watch`, because each place in the code had its own list of names to beware of.

auditer named three such places. Reading the file with that question in mind showed more: the words behind a text, the files of
`sed`, everything behind `su`, and the value in `--run=ssh`. So the repair is not a longer list. The words are now a type of
their own that gives a word away only after it has asked what the word is. Whoever adds a place later cannot forget it.

**An option right behind `--entrypoint=sh`** belongs to podman and not to `sh`, and the check could not know that. It refuses
such an entry now and says to write `--entrypoint` last.

**Undo took work away in a rare case.** A program saves a copy that blik made, with exactly as many bytes, and sets the old time
again. Undo of the copying saw the same size and the same time, and deleted the file. Now the time of the last change of any
kind counts too. That one no program can set.

## The trap in the third one
auditer's letter asked for the same time in the undo of an edit. It would have broken undo: each undo writes the file and so
changes that time itself. Two edits of one picture, two times `u`, and the second one would have said that somebody else had
changed the file. Only memory mode writes over the file, and there blik reads it anyway. So that undo compares the content, by
a checksum. A test makes two edits and goes back and forth in both modes.

## The README
**The film did not play on GitHub.** GitHub plays no video that lies in a repo. It does show moving pictures. So the README
shows a moving picture that links to the film, and zabagit, which knows that line, makes a player of it and leaves the moving
picture alone. One README for both. **The mirror** is named in one line, as in the four other projects.

## Concepts explained
- **ctime:** on Unix a file has two times that matter here: when its content was written (mtime, which any program can set) and
  when anything about it changed last (ctime, which only the system sets).
- **A type that guards:** `Words` keeps its list of words to itself. The rest of the file can only call its functions, so what
  they ask is asked everywhere.

## Key files walked
- `crates/blik-core/src/open_with/words.rs` - `known`, `program`, `Free`, `Words`, `Reader::read`, `env`, `powershell`.
- `crates/blik-core/src/cull.rs` - `run_copy`, `run_uncopy`; `batch.rs` - `Export`, `undo_export`; `os.rs` - `no_change_since`.
- `crates/blik-core/src/edit_undo.rs` - `EditUndo::Memory::wrote`, `Opened::is_of`, `Opened::still_there`.
- `scripts/demo-shots.py` - `moving`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** where a disk keeps both times, they are the same only when the last change was the writing itself. **Would break
  if:** the clock of the PC goes back to just that moment. **DESIGN bet:** D-538.
- **Seen on a folder mounted over ssh:** the undo of a copy, of an export and of two edits, back and forth, works there as on
  a disk of the PC. The four tests that save under the old time fail there, as they must: that folder gives one time for both,
  so blik cannot see such a save. It makes no links either, so the seven tests with a link do not run there.
- **Assumed:** a camera's card gives the time of writing for both once the system has read the file anew. Read in the kernel's
  source, not tried on a card. **Would break if:** another system for such disks makes up a time: then a copy stays with a
  message.
- **Assumed:** nobody names a window `sh` and starts a script of their own called `make` in it. Then the entry is refused.

## How to verify
`cargo test -p blik-core words` and `cargo test -p blik-core old_time`. The README: on GitHub the picture under the first
paragraph moves, on https://git.pulec.foo/blik it is a player.

## Standard feedback
- Helped: rule 14, the letter was checked against the code and not copied: its third repair would have broken undo.
- Hurt: nothing in 2.44.2; the upgrade was one command and one line.

## Security KB feedback
- A word that a parser passes over is asked the same questions as one that it stops at. Best by a type that lets no word go
  without them.

## Web UI KB feedback
- GitHub plays no video of a repo in a README; a moving picture that links to the film works there and as a player on zabagit.

