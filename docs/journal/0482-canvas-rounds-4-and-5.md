# 0482 - canvas rounds 4 and 5 (T-499, T-500)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-401, D-418
- **Done when:** both pages are on the private canvas, and H-192 holds each point with its options and my pick.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Two pages on the same private canvas, twelve boards. Round 4: the folder tree, the grid's cells, the
toolbar while the grid is open, the filter's bar and a folded burst, and the picks together in the four
chrome modes. Round 5: the `i` panel, compare, collage, the first-start question, the menus, crop,
convert, rename, the recent folders, the Open dialog. Each starts from today's screen at 1:1 with the
gaps marked.

Found on the way, each a fault and not only a look:
- In the grid the toolbar's zoom, fit and rotate act on the picture behind it (`zoom_key`,
  `view.reset`, `view.rotate_cw`), so a press changes nothing on the screen.
- The first-start question, `chrome.rs` and the config file promise a right-click menu in minimal mode.
  There is none: a right click is previous, or marks a cell.
- Crop pressed before the full decode says to wait and forgets the key.
- The format chooser prints its line in the dialog and again at the bottom.
They are built with their points after H-192; the promise goes whatever RIGHT's answer is.

## Key files walked
- `crates/blik/src/tree.rs` (`draw_row`, the context menu), `grid.rs`, `chrome.rs`, `compare.rs`,
  `dialog.rs`; egui-file-dialog 0.17's `add_quick_access` and `update_with_right_panel_ui`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the folder's shape can be told from its first 50 pictures. **Would break if:** a folder
  starts with 50 uprights and goes on wide; it then shows wide pictures small.
- **Assumed:** the tree's places are the Open dialog's list (`side_folders`).

## How to verify
Open the canvas; H-192 in TODO_human.md.
