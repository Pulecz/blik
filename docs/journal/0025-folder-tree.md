# 0025 - v0.5 folder tree: lazy tree model, counts pool, folder switching, the panel

- Date: 2026-09-01 (living entry: grows with each v0.5 slice; commit list below is appended per slice)
- Commits / spikes: spike S6 (spikes/tree_panel, PASS, journal 0022); slice 2 = blik-core `tree` + `counts`
- DESIGN refs: sec 5 "Folder TREE side panel" / "Drag-and-drop cull" / "New folder from the tree" / Cull
  (runtime set-target), sec 6 S6, O-12; ROADMAP v0.5

## What + why
v0.5 adds the XnViewMP-style folder tree the owner chose on 2026-08-28: browse the whole filesystem
lazily, load a folder into the viewer / grid, set cull targets at runtime, make a folder, drag images onto
one. The spike proved every risky part inside the vendored eframe fork's single `ui()` at 0% idle; this
entry is the fresh app code written from the spike's patterns (the spike crate itself is never promoted).

Slice 2 (this commit): the toolkit-free model in blik-core. `tree.rs` is the lazy tree - a directory is
read once, the first time it is expanded, never recursively - with the flattened row list the panel
paints and the pure keyboard contract (`Nav` -> `NavEffect`). `counts.rs` is the background pool that
counts images per VISIBLE folder row. Both are unit-tested without a window.

## Concepts explained (Rust / Wayland / GPU / terminal)
- Lazy tree = a `HashMap<PathBuf, Children>` cache plus a `HashSet<PathBuf>` of expanded paths. Nothing
  walks the disk: `expand(dir)` does exactly one `read_dir` if that directory was never read. That is why
  a symlink loop (`loop -> ..`) or `/proc` cannot hang blik - each expand only opens one level.
- `d_type`: `read_dir` entries carry the entry type from the directory listing itself (`file_type()`),
  so classifying 10k entries costs no per-file `stat` syscall. Only a symlink needs one `metadata` call to
  learn whether it points at a directory. The R-3 lesson (a stat per entry on a NAS = seconds) shapes this.
- Flatten-then-virtualize: egui has no lazy tree widget, so the expanded part of the tree is flattened into
  a `Vec<Row>` (only when something changed) and the panel paints just the visible slice of it.
- Condvar-gated pool: the count workers sleep on a condition variable until the wanted set changes; an
  unchanged set is a no-op (no wake, no work). Same shape as the thumbnail pool - the anti-spin gate that
  keeps idle CPU at 0.0% (D-5b).

## Key files walked
- crates/blik-core/src/tree.rs - `Tree` (expand / collapse / reveal / flatten / apply), `read_children`
  (one readdir, natural-sorted, symlink + mount flags), `mount_points` (one `/proc/self/mountinfo` read).
- crates/blik-core/src/counts.rs - `Counter` (set_want / get / forget) and `count_dir`.
- crates/blik-core/src/scan.rs - `natural_cmp`, shared by the playlist sort (journal 0026) and the tree.

## Assumptions + risks (the postmortem ledger)
- Assumed: one readdir per expand is always cheap enough to run on the UI thread. Would break if: a
  single folder over a slow mount takes seconds to list (the spike measured 5 ms for 10k subdirs on tmpfs,
  44 ms for /usr/lib cold, 39 ms for a depth-8 reveal over sshfs). DESIGN bet: laziness bounds the cost to
  the one folder the user asked for; an off-thread expand is the follow-up if a real folder stalls.
- Assumed: mount points from `/proc/self/mountinfo` are the right "other filesystem" signal. Would break
  if: autofs / bind mounts appear after start (they are then plain rows and descend on click - harmless).
  DESIGN bet: cheapness over completeness; never a stat per row.
- Assumed: the cursor as a PATH key survives every row rebuild. Would break if: a folder is renamed under
  blik (the cursor then points at nothing and the next nav starts from the top). DESIGN bet: acceptable
  for a single-user tool; no inotify watch before post-1.0.
- Assumed: counts on visible rows only, cached for the session, are cheap on a NAS. Would break if: visible
  rows each hold 100k entries over a slow mount - two workers grind in the background (no UI stall, but a
  busy NAS). DESIGN bet: `[tree] counts = false` exists for that; other-filesystem rows are never counted.

## How to verify
- `make test`: tree (9) + counts (2) tests pass alongside the rest (100 core tests after slice 2).
- Later slices add the GUI proof (fullscreen DP-1, scratch copies, focus-guarded keys).

## Open questions (optional)
- Off-thread reveal on a slow network mount (spike RESULTS.md "Decision" last bullet) - not built; the
  synchronous reveal happens only when the panel opens, on the user's request.
