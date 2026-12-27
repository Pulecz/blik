# 0575 - The help from one table: one screen, everything, and a man page

- **Date:** 2026-12-27
- **Commits:** f94c1d4f (T-615), and the commit of T-590
- **Tier:** 2
- **Decisions:** D-512
- **Done when:** the short help has at most 40 lines of 100 columns, the three cannot differ, and a wrong flag prints
  its error and one line (T-615); `just test` leaves nothing in a fresh temp folder (T-590)

## What + why
`blik --help` was one text of 79 lines, wrapped by hand, and every wrong flag printed all of it, so the error stood a
screen above the prompt. Now the flags are data, and three printers read them: the short help, the full help, and the
man page.

Two unit tests left a folder in /tmp at each run. Their helper made it and trusted every test to remove it at its end.

Beside it: `just clean` no longer deletes bench/scratch (POSTMORTEM 2026-12-27); `just clean-scratch` does, with a word.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A table instead of a text.** `const FLAGS: [(&str, &[Flag]); 6]` is a list of groups, each a list of flags, known
  when blik is compiled. A printer walks it and wraps the words itself, so nobody counts columns.
- **`include_str!`** puts a source file into the test as text. The test takes the flags out of the arms of the `match`
  that reads them and compares them with the table: a flag nobody told the help about fails there.
- **roff**, the language of man pages: a line that begins with a dot is an order (`.TP` a term and its text, `.nf` no
  wrapping). A dash is written `\-`, or a copied flag has a typographic dash in it.
- **`Drop`**: the code a value runs when its owner ends. `testutil::Scratch` removes its folder there, and keeps it when
  the test failed, so no test can forget.

## Key files walked
- `crates/blik/src/usage.rs` - the table, `short`, `full`, and in its tests the man page.
- `crates/blik/src/cli.rs` - `refuse`, the two lines of a command's refusal.
- `scripts/tidy-tests.sh` - runs the tests with a temp folder of their own and fails when something is left in it.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** nobody reads the text of `--help` by a program. **Would break if:** a script looks for a flag there; it
  finds it in `--help all`. **DESIGN bet:** D-512.
- **Assumed:** the arms of `app/flags.rs` begin their line with the flag. **Would break if:** a flag is read elsewhere;
  the test then says that the table tells of a flag nobody reads.
- **Assumed:** the other systems' recipes take `pkg/blik.1` in the round of the public release (T-069); only Arch's has
  it now.

## How to verify
`blik --help`, `blik --help all`, `man -l pkg/blik.1`, `blik --gird`. `cargo test -p blik usage`; after a flag was
added, `BLIK_WRITE_MANUAL=1 cargo test -p blik usage` writes the man page.
