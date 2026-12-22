# 0487 - the card at the end of a folder (T-458)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-413
- **Done when:** look-test's part `end` reads the card, its place and what a second press shows, under each `[view] list_end`.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Next on the last picture did nothing and said nothing: a stuck key and the end of the folder looked the
same. Now a card says "Last of 340. Press right again for rocks, 214 pictures. g: the first one", and the second
press goes there. Previous on the first picture is the mirror and opens the other folder at its last picture.

Two presses in 0.3 s count as one riffle: without that, tapping through a folder at speed would run into
the next one before the card could be read. A held key puts the card up and stays.

The next folder is looked for on a thread of its own and stops at the first hit. The plan had the tree's
counting workers do it; those count every folder they are given, in any order, and pictures only, while this
needs the first in the tree's order with anything the list would show, videos and books included.

## Key files walked
- `crates/blik-core/src/beside.rs`: `beside`, the search; `crates/blik/src/list_end.rs`: `step_list`, the card.
- `main.rs`: `load_dir_at` opens a folder at its first or last file; `presses` counts the fresh key presses, which
  is how a key that ran no command of blik's (a video's, an unbound one) drops the card too.
- `folder_watch.rs`: `start_watch` is called for a folder's own list only, so it notes which list that is.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the owner wants the next folder's first picture, not the one last seen there (D-413 says neither).
- **Would break if:** a suite presses next past a folder's end twice, slowly, and expects to stay.
- A video's own end still quits on the last file, as mpv does; only a key goes on.

## How to verify
`LOOK=end just look-test`; `cargo test -p blik-core beside`.
