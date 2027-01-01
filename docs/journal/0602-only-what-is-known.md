# 0602 - Only what is known

- **Date:** 2027-01-01
- **Commits:** a2976a3e (files), e475c485 (the Windows test), faaf700a (the table of readers), 6d761e79 (the
  version 0.8.10), and the one that corrects the table, 0.8.10-2
- **Tier:** 2
- **Tasks:** T-643
- **Decisions:** D-533
- **Done when:** each repair has a test that failed on the code before it or was seen at work, and the gate is green

> Plain English. auditer looked at 0.8.9: all five old rows are closed, and five new ones were open. One of them came in with a
> repair of the evening before.

## What + why
**The check for your own programs is turned around.** It is there so that the name of a file is never read as a command by a
shell. Three times in a row it was repaired by adding the spelling that was missing, and each time the next read found another
one. A list of what is harmful is never complete. So now there is a list of what is harmless: for each shell and interpreter the
options that stand alone, those with a value, those with a text. What is in no list is refused, with a message. Something that
was forgotten costs an entry that would have been fine, and opens nothing. Of 62 new examples in the test the check of 0.8.9 let
53 through.

**The real programs tried it.** Writing down what each option of 19 programs does is a good way to get some wrong, and I did.
A script took every option from their help and manuals, in pairs and in several orders, asked the check, and ran what was let
through in a sandbox, with names that leave a mark when they are read as commands. The first runs found mistakes in the rows
for fish, ruby, node and expect: an option whose text I had taken for the script, when the program still wants a script after
it. After the repair 45,992 lines were let through and tried, and no mark was left. The same run over the old check finds the
two rows of auditer. That is the difference to the rounds before: the check was held against the programs and not against my
reading of their manuals.

**And then the trial was wrong as well.** Reading the new lines once more before they went to the copy showed what it could
not see. `luajit -j` takes the next word, but only when that word is a good one such as `off`, and the script had tried `x`.
`perl -n` opens each file by its name, and a name that ends in `|` is a command to it; all made names ended in `.jpg`. So the
script got good values and such names, and a container with the shells and awks that this PC lacks. That found more: csh goes
on with its options after `-c TEXT`, and the awks that are not gawk pass over an option they do not know. Programs such as
`deno`, `bun` and `npm` have so many ways to run something that they are refused whole. In the end 22,630 lines on the PC and
28,044 in the container were let through and tried, without a mark.

**`xdg-open` by its whole path, or behind `env`,** is the same program as the bare name, and goes the same way now.

**A move to another disk deletes only what it copied.** Such a move is a copy and then a deletion. If another program saved the
picture in between, the new version was deleted and the old one kept. Now the file is looked at when it is opened and once more
before it goes: same file, same size, same times. Else both stay and the message says so. The PNG of an edit had the same gap.

**The Windows test writes with an administrator's rights only in a folder nobody else can write in.** It made that folder in a
place where normal programs may write, and there a link in place of a folder would have led it elsewhere. Seen at work: with
such links put there on purpose, what they led to stayed as it was.

## Concepts explained
- **Allow-list and deny-list:** a deny-list names what is bad and lets the rest through; an allow-list names what is good and
  refuses the rest. When something is forgotten, the first fails open and the second fails closed.
- **ctime:** the time Linux writes down when anything about a file changes, its content or its rights. A program can set the
  other times back, this one it cannot.
- **Security descriptor at creation:** on Windows a folder can be made together with the list of who may use it. Made first and
  closed after, it would be open for a moment.

## Key files walked
- `crates/blik-core/src/open_with/words.rs` - the table `READERS`, `text_fault`, and the generated test that gives each option
  the picture.
- `crates/blik-core/src/open_with.rs` - `has_opener`, `start_on`, `back_from_png_after`.
- `crates/blik-core/src/os.rs` - `unchanged`; `fileops.rs` - `copy_then_remove_after`.
- `scripts/windows-test.py`, `scripts/windows-drive.ps1` - `closed`, `away`, `-From`, `-Back NAME`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the programs' options mean what they meant on 2027-01-01. **Would break if:** a new version gives a known letter
  another meaning. **DESIGN bet:** D-533.
- **Assumed:** a program that is no known reader does not hand its words to a shell. **Would break if:** one does; that is said
  in SECURITY.md. **DESIGN bet:** D-533.
- **Assumed:** ctime does not change when a file is only read, on network folders too. **Would break if:** a server does it
  otherwise: then a move says "was changed" and keeps both files, which is a nuisance and no loss.
- **Not tried:** yash, xonsh, julia, Rscript, osascript, bun and PowerShell are in neither place; their rows come from their
  manuals alone.

## How to verify
- `cargo test -p blik-core --lib -- words:: a_move_to_another a_png_edit xdg_open_is`
- In `config.toml`: `[open_with]` with `x = ["node", "--print", "{path}"]`. blik says at the start that the entry is skipped.
- `just windows-test --cut bin` and `--cut links`: the run breaks off, and the account is as it was.
