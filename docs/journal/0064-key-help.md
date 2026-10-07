# 0064 - `?`: the key help overlay

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-080 (T-028)
- **Tag:** v0.6.12 -> fd5c90c (owner package test H-19, 2026-10-07)
- **Done when:** `?` (or F1) in viewer, grid and tree lists every live binding of that
  mode - defaults with the owner's config applied - grouped in sections; Esc or `?` closes;
  keymap-listing unit test; the owner checks it in H-19.

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner, while ruling the shrink prompt: "we must add '?' help for all these options, the
number of hotkeys is getting out of hand". Pressing `?` (or F1) now opens a window listing
every key of the current mode in seven sections: navigate, view, cull, edit the file,
export copies, folders, app. Each row is a command's config name (the word you would use to
rebind it) and its keys, shortest first: `next   l  j  right  space  ...`. The list is built
from the live keymap, so a key rebound or unbound in the config shows up as it really is.
Opened from the folder tree it shows the tree's keys. While it is up it owns the keyboard:
Esc or `?` closes it, nothing else runs. When taller than the window, it scrolls.

Some keyboard layouts deliver `?` as shift + `/`. blik drops the shift for `?` and also
binds `shift+/`, so either spelling opens it. F1 is there for people who expect it.

## Concepts explained
- **Exhaustive match.** `Command::group` lists every command without a catch-all, so adding
  a command without choosing its help section is a compile error, not a missing row.

## Key files walked
- `crates/blik-core/src/input.rs` - `Command::Help`, `Command::group`, `Command::GROUPS`,
  `Keymap::bindings`.
- `crates/blik/src/main.rs` - `show_help`, the key routing (help owns the keyboard), `?` /
  `/` in `to_core_key`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** egui reports shift+/ as `Questionmark` on the owner's layout. **Would break
  if:** it reports something else - the status line then shows "unbound: ..." with the real
  spelling, F1 still works, and the binding is one config line.

## How to verify
- `make test` (input.rs `help_lists_the_live_keymap_grouped`: bound in all modes, sections
  in order, a config binding listed, an unbound key gone, chord order).
- Owner (H-19, 2026-10-07): in viewer, grid and tree - "yes great job, works".
