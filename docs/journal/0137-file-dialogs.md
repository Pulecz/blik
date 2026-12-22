# 0137 - File dialogs: Open, Open folder, Save a copy as (T-079)

- **Date:** 2026-10-12
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-145 (the in-app picker egui-file-dialog), D-019 (never overwrite), D-107 (file
  work off the window thread); closes T-073
- **Done when:** agreed 2026-10-12 with the plan (TASKS T-079)

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner: "if you want to save current image to e.g. ~/Desktop how would you do it? it's not
possible to do with tree sidebar, right?" It was possible only through a target slot, without a
name of your own, and a picture shown from a URL could not be saved at all. Now:
- **File > Open...** (ctrl+o): a picker over blik; the picture you pick opens within its folder,
  at that picture (as a file dropped on the window does).
- **File > Open folder...** (ctrl+shift+o): the folder becomes the list.
- **File > Save a copy as...** (ctrl+s): the shown picture's bytes, unchanged, under its own name
  (you can change it) in the folder you pick. It never replaces a file: a taken name is refused
  and the picker comes back. `u` puts the copy in the trash, `U` brings it back. A URL picture is
  fetched again with its login header and saved; a URL without an extension (the media library
  organizer's `/blob/<hash>`) gets the one its bytes say, e.g. `abc123.png`.

The picker is egui-file-dialog (D-145), drawn inside blik in its dark look. Keys: `/` types a
folder path (Enter goes there), `~` jumps home, arrows walk, Enter opens, Esc closes it in one
press (blik catches Esc itself: egui's text field would otherwise take the first one).

**Saving to ~/Desktop by keyboard:** ctrl+s, Home, type `~/Desktop/` in front of the name, Enter.
The picker joins a typed name onto its folder `~` and all, so blik reads a `~` in the picked path
as home. Typing a whole path starting with `/` in the name field does not work: the picker's own
`/` shortcut opens its path field instead.

## Concepts explained
- **One copy, two undos:** the copy is an entry in blik's undo history like a move or an edit.
  Undo trashes it only while it is exactly as written (size and time); a copy you changed since is
  kept. Redo takes it back out of the trash.
- **Off the window thread:** reading a large file or fetching a URL happens on a worker; the
  window keeps drawing ("saving a copy ...") until the worker answers.

## Key files walked
- `crates/blik-core/src/save.rs` - `default_name`, `with_extension`, `write_new` (create_new),
  `undo` / `redo` through the trash; unit tests.
- `crates/blik-core/src/history.rs` - `Action::Saved`, `Redo::Saved`.
- `crates/blik/src/dialog.rs` - the picker per purpose, `expand_home`, `start_save` (the worker),
  `poll_save`.
- `crates/blik/src/main.rs` - the commands (`open_file`, `open_folder`, `save_copy`), the picker
  owning the keyboard, one-press Esc; Open refused while compare or the collage is up.
- `scripts/dialog-test.py` - 19 checks headless (a typed folder and the arrows open a picture, Esc,
  Open folder, a save to `~/...` byte for byte, a taken name refused and the picker back, nothing
  overwritten, `u` to the trash and `U` back, a URL picture behind a login saved as `abc123.png`).

## Results
dialog-test 19/19; chrome-test 31, ipc-test 117, compare-test 36, collage-test 47, url-test 32;
`just test` 359 core + 18 front-end, `just test-minimal` 322, clippy 0 on both feature sets, fmt.
The stripped binary grows 624 KB (36.81 -> 37.43 MB, the same features, built from e4afb62 and
from this commit). No frame is drawn while the picker sits open and idle.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** typing the folder, then picking, is enough for Open. **Would break if:** you
  expect to type a file's full path; the picker shows "No such file or directory" for one.
- **Assumed:** the picker's own refusal of a taken name plus blik's create_new cover every race.
- **Assumed:** sysinfo's disk list (the picker's "Devices") is cheap; it also lists network
  mounts (sshfs), read only when the picker opens.

## How to verify
`just dialog-test`; by hand: ctrl+s, Home, `~/Desktop/`, Enter; then `u`.

## The owner's package test (H-60, 2026-10-12)
The installed 0.6.33 passed chrome-test 30/30 and dialog-test 19/19 headless; the config was
written with `chrome = "toolbar"`; Save a copy as wrote one copy, byte for byte, under the
photo's own name. namcap on the package: the four known `W:` lines only. Tag v0.6.33 on 3d832de.
- The first start (journal 0136): "yes ok", and "The menu has to appear on very top, the
  toolbar has to shift bellow it."
- The file dialogs: "yes"; the picker: "ctrl+shift+o needs to open files with --recursive",
  then in chat: "make it a config, default on ... disable it in config if you don't like that
  ... I love the gui picker, no silly xdg_desktop_portal".

Both notes became journal 0140: Open folder loads subfolders by default (`[view]
open_folder_recursive`), and F10's menu bar sits on the very top with the toolbar below it.
