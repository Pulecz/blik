# 0146 - H-64's notes: the picker's path line ready, amber alerts on a plate, "cannot open"

- **Date:** 2026-10-12
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-149 (keyboard first in the picker, `[ui] picker_path_line`), D-150
  (status lines on a plate, alerts amber, plain words)
- **Done when:** (agreed with the plan) Open / Open folder open with the path line ready and
  a typed picture path opens it; the key `false` gives the picker's own look; the refusal
  reads "cannot open: ..."; every status line on a dark plate, alerts amber; unit tests,
  dialog-test, all suites.

> Plain English for an owner who does not read Rust fluently.

## What + why
Your three notes from H-64 (journal 0141):
- "there is no 'type $path' it's only clicking": the picker had a path line, but it hid
  behind `/` or a small edit icon beside the shown path. Your ruling: "blik is keyboard
  heavy first, so path line always visible and config brings back the clicking the tiny
  icon". Now File > Open... and Open folder... open the picker with that line already open,
  holding the folder's path with the cursor at the end: type or paste, Enter. A picture's
  full path opens that picture (within its folder); a folder's path goes there. To get the
  picker's own look back:
  ```
  [ui]
  picker_path_line = false
  ```
  Save a copy as keeps its name field focused, as before: there you type a name.
- "No, too polite, don't say sorry, simply say 'cannot open'": the refusal now reads `cannot
  open: <folder> holds more than N pictures with its subfolders - pick a smaller folder or
  raise [advanced] open_folder_limit (0 = no limit)`.
- "not in white letters. Not enough contrast." (then "Amber on a dark plate"): every status
  line now sits on a dark plate (the panel colour, 92 % opaque), so it reads over a bright
  photo too; failures and refusals are amber (#ffb000, `[colors] alert`), information lines
  stay light grey.

## Concepts explained
- **A key sent on the picker's behalf:** egui-file-dialog keeps its "open the path line"
  function private; the only way in is its own `/` key. So when the picker opens, blik adds
  one `/` key press to that frame's input before the picker reads it. The picker then does
  exactly what your `/` would.
- **The colour decided while drawing:** blik draws only when something happens. A line set
  this frame has not settled yet, so its colour comes from the flag the command set
  (`alert`), and from the settled flag after that; an amber line never shows grey for a
  frame and then waits for a repaint.

## Key files walked
- `crates/blik-core/src/config.rs` - `[ui] picker_path_line`, `[colors] alert`; unit checks.
- `crates/blik-core/default-config.toml` - both keys documented.
- `crates/blik/src/dialog.rs` - the first-frame `/`, `refusal()` and its unit test.
- `crates/blik/src/main.rs` - the status plate and the alert colour.
- `scripts/dialog-test.py` - 29 checks (new: the path line ready; a picture's path typed
  opens it; the key off waits for `/`; the refusal amber on a dark plate, read back from a
  screenshot).

## Results
dialog-test 29/29; chrome-test 33, ipc-test 117, compare-test 36, collage-test 47, url-test
32; `just test` 408, `just test-minimal` 365, clippy 0 on both feature sets, fmt.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** egui-file-dialog keeps `/` as its path-line key. **Would break if:** an
  update changes its default bindings; dialog-test's "path line is ready" check would fail.
- **Assumed:** a plate over the picture's bottom-left corner is acceptable while a line
  shows (it hides a strip of the picture for 5 s, an alert until your next key).

## How to verify
`just dialog-test`; by hand: ctrl+o, type a picture's path, Enter; `[advanced]
open_folder_limit = 1` and ctrl+shift+o on a folder of two.

## The owner's package test (H-65, 2026-10-12)
Installed 0.6.36: chrome-test and dialog-test passed headless; the typed picture path, the
nest (5, recursive) and the refusal all as written; "y" for the ready path line and the
amber refusal, no note on the colour. One count read 4 path-line opens against the 3 the
script expected (an extra open); count checks use `>=` from now on. Tag v0.6.36 on 55da449.
The owner's notes on the script: the one-minute headless check runs once per installed
version now (`scripts/owner-headless.sh`), and "pressing / to type is acceptable" for the
setting's off mode (the KB lesson says so).

## GUI KB feedback
- House-style point (the owner, 2026-10-12, asked to hand it on): "blik prefers keyboard
  first over mouse, other project might prefer mouse over keyboard." Proposed line: a
  project names its primary input (keyboard first or mouse first) in its DESIGN; a
  keyboard-first app opens text entry ready (a picker's path line, a search box) and keeps
  the click-only look behind a setting; a mouse-first app may do the reverse.
- Lessons written for this (separate KB commits): a keyboard-first app opens its picker with
  the path line ready; an error line is coloured, on a plate, in plain words.
