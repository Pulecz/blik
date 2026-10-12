# 0141 - Open folder refuses a folder with too many pictures (H-63)

- **Date:** 2026-10-12
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-148 (`[advanced] open_folder_limit`, default 20000, 0 = off)
- **Done when:** (the owner's H-63 answer, written into the plan) Open folder counts while
  it walks and refuses past the limit with a polite line, the list kept; 0 turns it off;
  strict config, documented; the command line, drops and the tree unchanged; unit tests,
  dialog-test, all suites.

> Plain English for an owner who does not read Rust fluently.

## What + why
H-62 showed the risk of D-146 (Open folder with subfolders): a pick that lands on home walks
every picture under it, about 95,700 on your machine, into one list. Your answer to H-63:
"Guard, before opening too many pictures write polite warning and why blik refused. Add
option to disable it guard, some kind of [advanced] setting?"

Now File > Open folder... first counts the pictures the folder would load, by the same walk
(one disk, dot-folders skipped, subfolders when `open_folder_recursive` is on), and stops at
the first one past the limit. Over the limit, nothing changes and the status line says (one
line on screen):

```
sorry, not opened: /home/you holds more than 20000 pictures with its subfolders - too many to
load at once. Pick a smaller folder, or raise [advanced] open_folder_limit (0 = no limit)
```

The line stays until your next command (a refusal, journal 0136). To change or switch off
the limit:

```
[advanced]
open_folder_limit = 50000   # or 0: no limit
```

The command line (`blik -r ~`), a dropped folder and the tree's shift+Enter are not limited:
there you named the folder yourself. `[advanced]` is a new table for limits of this kind, as
you suggested.

## Concepts explained
- **Stopping early:** the count asks the walk for the 20,001st picture and stops when it
  gets it (`Iterator::nth`). Refusing home costs the walk up to that point, not the whole
  tree. A folder under the limit is walked twice, once to count and once to load; for 20,000
  pictures each walk takes a fraction of a second (fd listed all 95,700 under home in 0.8
  s).

## Key files walked
- `crates/blik-core/src/scan.rs`: `more_images_than` and `image_walk`, the walk
  `scan_dir_with` now shares; a unit check.
- `crates/blik-core/src/config.rs`: `[advanced] open_folder_limit` (0 .. 100000000, strict),
  `DEFAULT_OPEN_FOLDER_LIMIT`; unit checks.
- `crates/blik-core/default-config.toml`: the `[advanced]` section.
- `crates/blik/src/dialog.rs`: the refusal before `open_folder`.
- `scripts/dialog-test.py`: 25 checks (new: a folder over a limit of 2 is refused with the
  line and the list stays; a folder at the limit opens).

## Results
dialog-test 25/25; chrome-test 33, ipc-test 117, compare-test 36, collage-test 47, url-test
32; `just test` 407, `just test-minimal` 364, clippy 0 on both feature sets, fmt.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 20,000 is "too many" for an Open folder pick. **Would break if:** your real
  archive folders hold more; the key raises it.
- **Assumed:** walking twice below the limit costs little. **Would break if:** a folder of
  20,000 pictures sits on a slow network mount (sshfs): both walks are slow there, and the
  count adds one.
- **Risk:** the count runs on the window thread, like the load itself (D-107 moved file
  work, not folder walks, off it).

## How to verify
`just dialog-test`; by hand: `[advanced] open_folder_limit = 5`, ctrl+shift+o on a folder
with more than 5 pictures.
