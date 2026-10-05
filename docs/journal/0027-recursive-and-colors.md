# 0027 - v0.5.1: recursive open + configurable colors

- Date: 2026-09-01
- Commits / spikes: recursive open 5877229; `[colors]` (this commit)
- DESIGN refs: sec 4 invocation contract, sec 5 "Image list" (recursive), sec 5 UX (colors);
  ROADMAP v0.5.1

## What + why
After the v0.5.0 package test the owner asked for two things before the v0.6 edit work.

RECURSIVE OPEN. `blik .` opened only the folder itself (the DESIGN contract), and `blik *`
in a folder with subfolders silently DROPPED the directory arguments (`resolve_sources` kept
only image files). Now `-r` / `--recursive` (or `[view] recursive = true`) makes a directory
load its subfolders, and a directory among several arguments expands in place - flat by
default, recursive with the flag. The order is a folder's own images first, then each
subfolder in turn, natural inside each (`natural_path_cmp`); dot-folders (`.git`, `.cache`)
are pruned and another filesystem is never entered. In the tree, Enter stays "just this
folder" and shift+Enter (or the row menu's "Open recursively") loads the subtree - a
per-folder choice, because one subtree you want flat and the next one whole.

COLORS. The five colors that define blik's look were constants in three files. `[colors]`
names them: `background` (viewer canvas), `grid_background`, `panel_background` (the tree
panel now has a filled frame), `accent` (grid cursor ring, tree cursor + focused header, the
picker cursor) and `mark` (mark rings, the marked count, the tree's targets line). Values
are `"#rrggbb"`; a bad value warns and keeps the default. Derived shades (the loaded
folder's row = accent blended into the panel, hover greys) are computed, not configurable.
Full theming stays unplanned.

## Concepts explained (Rust / Wayland / GPU / terminal)
- `walkdir::WalkDir` is a lazy iterator over a directory tree; `.max_depth(1)` makes it a
  plain listing, `.same_file_system(true)` refuses to step onto another mount, and
  `.filter_entry(..)` decides per directory whether to descend at all - that is how a
  dot-folder is pruned without ever being read.
- The walk is synchronous on the UI thread: readdir is fast (153k entries in 1-2 s measured
  earlier), but a huge subtree does block the window until the list exists. `--verbose`
  prints the scan time.

## Key files walked
- crates/blik-core/src/scan.rs - `scan_dir_with`, `natural_path_cmp`.
- crates/blik/src/main.rs - `resolve_sources` (directory arguments expand in place), `-r`,
  `load_dir(dir, recursive)`; tree.rs - "Open recursively"; input.rs -
  `Command::TreeOpenRecursive` (shift+Enter).
- crates/blik-core/src/config.rs - `[view] recursive`; `Palette` + `parse_hex_color` +
  `colors_from_toml` (RGB bytes: blik-core stays toolkit-free, `main.rs::color` makes the
  egui color).

## Assumptions + risks (the postmortem ledger)
- Assumed: a folder's own images before its subfolders is the order people expect. Would
  break if: a user wants a pure depth-first interleave (feh's order); `[view] sort = "name"`
  gives plain byte order of the full path instead. DESIGN bet: "own images first" reads like
  a file manager.
- Assumed: a synchronous recursive scan is acceptable. Would break if: a real tree (a NAS
  with hundreds of thousands of files) stalls the window for seconds on shift+Enter. DESIGN
  bet: off by default, per-folder in the tree, the scan time stamped under `--verbose`; an
  off-thread scan is the follow-up.
- Assumed: pruning every dot-folder is right. Would break if: someone keeps images under
  `.hidden/`. DESIGN bet: the tree shows dot-folders with `.` and loads one explicitly; the
  recursive walk only skips descending into them.

- Assumed: five colors are what people want to change. Would break if: someone wants the HUD
  text, the cull-armed / slideshow banners or the error red themed too. DESIGN bet: add keys
  as asked; a full style / font theme is a different feature.

## How to verify
- `make test`: scan recursive order + pruning, natural path order, config parse,
  `resolve_sources` with a file + a directory (flat and recursive).
- `./target/release/blik --selftest -r <nested scratch folder>` prints the list in
  folder-then-natural order without a window.
- Colors: a scratch config with `[colors] background = "#301010"` parses with no warning
  (smoke launch 2026-09-01); the visual check belongs to the owner's GUI pass (the agent's
  cropped screenshot missed the window - it sat on another output).

## Open questions (optional)
- Off-thread recursive scan if a real folder stalls (not built).
