# 0588 - Keys that never fired, a right drag that moved files, and the parts nobody had read

- **Date:** 2026-12-29
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none new; D-148 is read on a worker now
- **Done when:** the entries 20 and 23 of the read of 2026-12-27 are repaired, and each part which that read left out is
  read: what was found is here, and repaired (T-626)

## What + why
The last two entries, then the unread parts. "Live" is the new part `hands` of `ipc-test.py`: 18 checks on testpc, all pass
now; 0.8.3 fails 12 of them.

| from | what | test | before | now |
|---|---|---|---|---|
| 23 | `"-"`, `"="`, `'`, `\`, the backtick, `\|`, `!` and F13 to F24 as keys were taken and never fired | live; `a_sign_is_the_key_...`, `every_key_a_config_can_name_...` | nothing | work |
| 23 | a sign that no key gives (`"#"`) was taken without a word, in the config and by `keybind` on the socket | live | silent | a warning; refused |
| 23 | `"shift+?"` in the config never fired | live | the help, not the command | is `?` |
| 20 | code that nothing needs: a list, two functions, a copy of a third | the compiler | 38 lines | gone |
| new | **a right or middle drag from the grid onto a folder of the tree moved the file** | live | moved | nothing |
| new | a right or middle press on a timeline went to that place, on the volume it set the volume | live; `only_the_left_button_pulls` | goes there | nothing |
| new | a folder opened with its subfolders froze the window while it was read | live | 166 ms for 300,000 files, all of it frozen | 4 ms |
| new | a second "save a copy" while the first still ran lost the first one's answer | `every_copy_that_was_asked_for_lands` | no undo, no word of a failure | both told |
| new | the window drew without end while the tiles were put in order | live | 201 pictures in a still second | under 5 |
| new | a middle click in the crop that slipped a little began a new frame | none, one line | a new frame | the picture fits |

**The right drag** is the worst of them. A right click marks a picture; a hand that slips while the button is down drags,
and over the tree that was a move. Undo brings the file back, but nobody who wanted to mark expects a move at all.

**The large folder.** 300,000 files are 0.2 to 0.4 s on testpc's disk, with all of it in memory. A home folder on a slow
disk is minutes. Now a worker reads, the status line says so, and Esc stops it. It holds for Open folder, for shift+Enter in
the tree and for a folder dropped with `[view] recursive`. The command line still reads before the window opens.

## What was read, and how
- **Line by line:** `input/key.rs`; `dialog.rs`, `dialog_preview.rs`, `context_menu.rs`, `chrome.rs`, `style.rs`,
  `held_keys.rs`; of the tiles `tiles_draw.rs`, `tiles_frame.rs`, `tiles_mouse.rs`, `menu.rs`, `more.rs`, `bar.rs`,
  `buttons.rs`, `pointer.rs`, `timeline.rs`, `ctl.rs`, `screens.rs`, `clip_view.rs`, `socket.rs`; `video/ffi.rs`; the 28 fuzz
  targets with `fuzz/src/lib.rs` and `fuzz-run.py`; the scripts that build, clean and start the suites.
- **`video/ffi.rs` against libmpv's headers:** a small C program printed 53 constants, the size and the places of every
  struct, and the 25 function types. All agree with mpv 0.42.
- **MANUAL.md against every setting:** a program held all 288 settings of the template, their defaults and the ranges in
  `config/read.rs` against it. Defaults and names agree; six ranges were left out and are there now.
- **The test suites by program, not line by line** (`video-test.py` alone has 12,300 lines): no check that cannot fail, and
  every line of blik's that a script waits for is still printed. Eight unused names left the scripts.
- **`spikes/`** by shellcheck and ruff only: three harmless warnings. Fourteen scripts in `scripts/` were one-time probes
  that nothing starts; they stay.

The new faults were in the parts read line by line. A program found none of them.

## The same mistake elsewhere
- **The wrong button:** the grid, the crop, three timelines, two volume sliders, the pressed look of the buttons. A middle
  drag still moves a picture in the viewer: nothing is changed by that.
- **An answer that a newer one drops:** the clipboard has it too. There the newer copy replaces the older one anyway.
- **The window reading a tree of folders:** the next folder at a list's end and the way back out of a comic book read
  again what was read before, on the window. A folder watch that lost events does too. Rare; left.

## Concepts explained (Rust / Wayland / GPU / terminal)
**`retain`.** A list keeps the entries for which a function says yes. The copies on their way are such a list: each is asked
"are you done?", and the ones that are leave it.

**A flag between two threads.** `AtomicBool` is a yes or no that two threads may touch at once. The worker looks at it at
each file; Esc sets it. When the window drops the read for any other reason, `Drop` sets it as well.

## Key files walked
- `crates/blik-core/src/input/key.rs` - `is_sent`, `is_typed_sign`.
- `crates/blik/src/app/folder.rs` - `FolderRead`, `read_folder`, `poll_folder_read`.
- `crates/blik-core/src/scan.rs` - `scan_dir_within`.
- `crates/blik/src/glyph.rs` - `held_left`.
- `crates/blik/src/dialog.rs` - `landed`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** no keyboard sends a sign outside the list as a key of its own. **Would break if:** egui names more keys one
  day: the test `every_key_a_config_can_name_is_sent` then fails and says which.
- **Assumed:** a list that comes a moment after shift+Enter surprises nobody. **Would break if:** a script reads the list
  right after `tree_open_recursive`: it still sees the old one.
- **Open:** on Windows each file put into the bin lists the bin twice (journal 0584); T-630 measures it.

## How to verify
`just test`; `IPC=hands python -I scripts/ipc-test.py`.

## Rust KB feedback
A field that holds one worker's answer drops the first when a second starts: a list, or a refusal.

## GUI KB feedback
egui's `is_pointer_button_down_on()`, `dragged()` and `drag_started()` are true for every mouse button. A slider, a timeline
and above all a drag that moves files ask for the left one. A config that takes any single sign as a key warns about those
that no key sends.
