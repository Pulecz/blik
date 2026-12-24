# 0562 - auditer's whole read: fourteen kinds of fault

- **Date:** 2026-12-24
- **Commits:** the commits of T-563 to T-576, this entry grows with each
- **Tier:** 2
- **Tasks:** T-563 to T-576
- **Decisions:** D-462 on (DESIGN 52)
- **Done when:** every finding has a test that fails before its fix, or a written reason

## What + why
auditer read the whole public copy at 92798805: 207 findings, 6 of them high, of 14 kinds. The release waits until each is
answered. One commit ends one kind, because the same slip stood in many places.

**Names that begin with a dash** (T-563, D-462). A shell turns `blik *` into the names of the folder, and blik read those
that begin with `-` as its own options: a stranger's folder could choose the config or the mpv folder. auditer's
advice was to stop reading options at the first name. That would end `blik folder --grid`, and it does not help when the
odd name comes first. What a `*` gives always stands in the folder, so blik asks exactly that: such a word that is also a
name here is refused, and the message says how to mean the one or the other. All commands read their words through one
place now, `crates/blik/src/words.rs`; before, there were six. Names that are not UTF-8 pass as they are (they ended the
program before).
`blik undo` is the one command that changes files with no option at all, so it does not start where something is named
`undo`. The programs of "Open with" get absolute paths, which never begin with a dash.

## Concepts explained
- **A glob** (`*`) is filled in by the shell. The program sees only the names, not that they came from a `*`.
- **`OsString`** is a text as the system has it, in any bytes; `String` must be UTF-8.

## How to verify
`cargo test -p blik --test cli_flags`.
