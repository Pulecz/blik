# 0035 - v0.6.0 tagged + owner rulings (undo, no-gpu, open-with, bench)

- **Date:** 2026-10-06
- **Commits:** this commit; tag `v0.6.0` -> 11c7299
- **Tier:** 2 (decide-session, docs only)
- **Decisions:** D-046 (open with), D-047 (`--no-gpu`), D-048 (edit undo), D-049 (bench)
- **Done when:** tag on the packaged commit; rulings are ledger rows with TASKS / TODO_human
  rows behind them; `make docs-check` shows no new failure.
- **Tag:** v0.6.0

## What + why
The owner ran the v0.6.0 package test (`pacman -Qi blik` = 0.6.0-1, built 2026-10-03
02:09, i.e. from 11c7299; the next commit is from 2026-10-06) and verified the features, so
v0.6.0 is tagged on that commit. The same reply ruled five questions:

- **Undo for crop.** The owner was surprised that Enter writes the crop with no way back.
  D-035 had ruled "no backup" with rotate in mind, where the reverse rotation is the undo;
  a crop and the lossy re-encode throw pixels away. Ruled (D-048): `u` undoes the last
  destructive edit, with a configurable store - `[edit] undo = "trash"` (default),
  `"memory"`, `"off"`, both tested. The cost facts behind the default: trash on the same
  filesystem is a rename (instant, no copy, the original keeps the space it already
  used); trash elsewhere copies or fails; memory holds the encoded file bytes (a 500 MB
  file = 500 MB of RAM) and is lost on quit. A refused trash refuses the write - no silent
  fall-back to RAM.
- **Bench.** `--quick` is enough for 0.6.0: since 0.4.1 only the v0.4.2 perf core touched
  the hot path, and quick measured it. The full twelve-viewer run stays the v1.0 gate
  (D-049).
- **Open with.** A v0.8 table stake (D-046): configurable argv entries (satty, swappy,
  GIMP, Krita, Inkscape, Patchy as commented presets), an "Open with..." menu that also
  lists the desktop apps registered for images, reload when the file changes. Patchy was
  looked at (Qt, MIT, Photoshop-class: layers, PSD, healing) and is not worth a research
  clone: it is an editor, outside D-003; blik only needs its launch command.
- **Slow box.** R-7 runs on the Toshiba Portege Z20 from exarch (Core m5-6Y57), which is
  powered on only on demand - TODO_human H-4.
- **`--no-gpu`.** Kept, and moved from post-1.0 into v0.8 as a v1.0 requirement (D-047).
  The owner keeps VRAM for local LLMs (foot instead of GPU terminals, Firefox GPU
  acceleration off). Spike S10 first: measure blik's real VRAM per process, then compare a
  softbuffer CPU renderer against the same wgpu UI on Mesa lavapipe (a CPU Vulkan driver -
  possibly a zero-VRAM path with almost no new code).

## Concepts explained
- XDG trash: a file "deleted to the trash" is moved into a `Trash/files` directory on the
  same filesystem plus a small `.trashinfo` note of where it came from - which is why it is
  cheap and why restoring it is exact (same bytes, same mtime).
- VRAM per process: the kernel's DRM driver reports each process's GPU memory in
  `/proc/<pid>/fdinfo/<fd>` (`drm-memory-vram`), so S10 can measure blik alone, not the
  whole card.

## Key files walked
- `DESIGN.md` - ledger rows D-046..D-049, sec 5 catalog lines, R-9, D-040 now points at
  D-046.
- `TASKS.md` (T-019 rewritten, T-020, T-021), `TODO_human.md`, `ROADMAP.md`, `CLAUDE.md`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the package was built from 11c7299. **Would break if:** `make build` ran on a
  later tree - ruled out: the build time (2026-10-03 02:09) is before every later commit
  (2026-10-06). **DESIGN bet:** D-032.
- **Assumed:** trash is the right default store for edit undo. **Would break if:** the
  owner's photos mostly live on mounts without a usable trash (NFS, USB without
  `.Trash-uid`) - then every crop is refused until `undo = "memory"`; the message must say
  exactly that. **DESIGN bet:** D-048.
- **Assumed (and wrong, corrected here):** that `--no-gpu` could be dropped because the CPU
  path is slower. D-005 had named its purpose - the low-VRAM fallback - and the
  recommendation ignored it. Lesson: read a decision's stated reason before proposing to
  drop it. **DESIGN bet:** D-047.

## How to verify
- `git tag -n1 v0.6.0`; `git rev-list -n1 v0.6.0` = 11c7299.
- `make docs-check`: only the seven vendor/eframe lines (journal 0034).
