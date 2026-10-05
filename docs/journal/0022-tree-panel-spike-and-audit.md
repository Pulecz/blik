# 0022 - the S6 tree-panel spike, the two ledger guards, and the research-gap audit

- Date: 2026-08-28 (evening; the same review session as 0021, after v0.4.1 shipped)
- Commits / spikes: 68f3585 (Frames clock saturation + HEIF plane guard), bd02dda (spike S6
  spikes/tree_panel + DESIGN/ROADMAP/HANDOFF fold-in), (this: DESIGN audit fixes + sec 7
  research gaps + SURVEY audit note + this entry)
- DESIGN refs: 2 (positioning, audit note), 5 (Folder TREE / drag-drop cull / new folder /
  Cull runtime targets), 6 (S6), 7 (Research gaps), O-12; ROADMAP "v1.0 definition"

## What + why
Three things in one sitting. First, the two guards 0021 left on its ledger: the animation
clock summed u16 frame delays in u32 without saturation, and the HEIF plane copy trusted
libheif's reported stride. Second - the main event - the tree-panel SPIKE the roadmap had
gated v0.5 on. The owner chose the panel's features in two rounds of questions (navigate,
set cull target N, create a folder, drag images onto a folder; whole-filesystem lazy roots;
a toggle in both modes; load on Enter/click; targets persisted in a state file with a
save-or-forget prompt on exit; digits set targets while the tree has focus; lazy image
counts on visible rows), and the spike had to prove all of that can live inside the vendored
fork's single-`ui()` model without giving up the ~0%-idle bet. It can: idle 0.0% with the
panel, the context menu, a modal or the prompt open; 10k expanded rows flatten in 2 ms and
paint in 0.1 ms. Third, a blunt audit of the research corpus (the owner suspected the
Opus-written research had the same blind spots the code had) and, from it, the owner's
definition of v1.0. The audit's findings are recorded as a "Research gaps" ledger in DESIGN
section 7 rather than fixed: re-doing research was not asked for, and the cheapest fixes are
listed there as a v1.0 gate.

## Concepts explained (Rust / Wayland / GPU / terminal)
- Saturating arithmetic. `u32` addition panics on overflow in a debug build and silently
  wraps in release. `saturating_add` pins at `u32::MAX` instead - the honest answer for "how
  long is this gif's loop" when a hostile file claims 65k frames of 65 s each: a clock that
  stops at 49 days, never a crash or a wrap to 0.
- Trust nothing about a foreign buffer. libheif hands back a plane with a width, height,
  stride and a byte slice. The copy loop indexes `data[y*stride .. +row_bytes]`; if the
  stride is shorter than a row, or the buffer shorter than the last row's end, Rust's bounds
  check panics the worker thread. Checked arithmetic (`checked_mul` / `checked_add`) turns
  the geometry into an `Option`, and a mismatch becomes a decode error on the canvas
  instead.
- A LAZY tree. The folder tree never walks the filesystem. A directory is read (one
  `read_dir`) the first time it is expanded and cached; nothing recurses. That single rule
  is what makes symlink loops (`loop -> ..`), `/proc`, and a NAS safe: the worst case is one
  listing of one directory the user asked for.
- Stable keys, not row indices. The rows the panel paints are rebuilt every time something
  expands or collapses, so a "cursor = row 37" would point at a different folder afterwards.
  The cursor and the expand set are PATHS; a row's position is looked up when needed (the
  music_player library browser taught this pattern; bindu's sidebar uses the same idea with
  a collapse set).
- d_type and mountinfo, not stat. A directory listing tells you each entry's TYPE for free
  (the kernel's `d_type`); asking for anything more (size, owner, device) is a `stat` per
  entry - the exact NAS stat storm R-3 was about. The spike lists 10k subdirectories in 5 ms
  because it never stats a plain directory (only symlinks, to see whether they point at a
  directory), and it learns where other filesystems begin from a single read of
  `/proc/self/mountinfo` rather than from a device id per entry.
- Flatten-then-virtualize. egui has no lazy tree widget; thousands of `CollapsingHeader`s
  would be thousands of widgets. Instead the expanded part of the tree is flattened into a
  `Vec<Row>` (only when something changed) and `ScrollArea::show_rows` paints just the rows
  in view - 68 of 10,522 here.
- Reactive repaint, again. Four egui style settings quietly schedule repaints: widget
  animations (panel slide, popup fade), the text-cursor blink in a text field, animated
  scrolling, and tooltips. With `animation_time = 0`, blink off, scroll animation off and no
  tooltips, a menu, a modal and a focused prompt all sit at 0.0% CPU. The per-folder counts
  run on a condvar-gated worker pool exactly like the thumbnail pool (an unchanged "wanted"
  set wakes nobody).
- Whose Tab is it. egui moves keyboard focus between focusable widgets on Tab. If the app
  also wants Tab (hop between the tree and the content), the two fight: right after a
  context menu closed, egui claimed the Tab and the app never saw it. The spike reads keys
  from the RAW event list, makes every row and cell non-focusable, and surrenders any stray
  focus every frame unless the prompt is open.
- Drag-and-drop in egui is a typed payload: the drag source stores a `Vec<PathBuf>` the
  frame the drag starts; each folder row asks "is a payload hovering me?" (highlight, and a
  0.7 s spring-load timer that expands a collapsed folder) and "was one released on me?"
  (the drop - which CONSUMES the payload, so only the first row that asks gets it).
- Intercepting the window's close button: winit reports "close requested" for ONE frame; the
  app must answer `CancelClose` in that same frame and remember that it now owes the user a
  dialog.
- Driving a Wayland app from a script: `wtype` types keys into the FOCUSED window, `swaymsg`
  warps the pointer and clicks, `wlrctl` moves the pointer with real motion events (a drag
  needs those; a warp does not deliver them while a button is held). And a scripted key must
  never reach the wrong window: a `q` that quit the app sent the rest of the script's keys
  into the terminal running Claude, which read an `Escape` as "cancel the tool". Every
  synthetic input is now behind a focus assertion.

## Key files walked
- crates/blik-core/src/lib.rs - `Frames::total_ms` / `start_ms_of_frame` - saturating clock
  sums + test.
- crates/blik-core/src/decode.rs - `anim::frame_delay_ms` (clamp + floor, unit-tested); the
  HEIF geometry guard before the plane copy (compile-checked with `--features heif`; no
  fixture in the tree).
- spikes/tree_panel/src/tree.rs - `Tree` (lazy children cache, expand set, cursor key),
  `read_children` (d_type + mountinfo), `flatten`, `Nav` + `apply` (pure, 9 tests),
  `natural_cmp`.
- spikes/tree_panel/src/counts.rs - `Counter` - the condvar-gated per-folder counts pool.
- spikes/tree_panel/src/main.rs - `App::ui` - `Panel::left` + `CentralPanel` inside the
  fork's root `Ui`, rows via `show_rows`, `Response::context_menu`, the `dnd_*` payload
  calls, `Modal` prompts, `close_requested` / `CancelClose`, the raw-event key handling,
  DIAG + benches.
- spikes/tree_panel/RUN.md + RESULTS.md - the commands, the budgets, the numbers, the
  gotchas, and the v0.5 build shape ("Decision").
- DESIGN.md sec 7 "Research gaps" + SURVEY.md "Audit note" - the audit, as a ledger.

## Assumptions + risks (the postmortem ledger)
- Assumed: a lazy whole-filesystem tree from `/` (the owner's choice) is safe by
  construction because nothing recurses. Would break if: a single `read_dir` of one
  directory is itself slow - a cold network mount with 100k entries (readdir only, no stat:
  ~1-2 s on the owner's NAS per the v0.3 measurement) - and the app reads it synchronously
  on expand. DESIGN bet: reveal + expand off-thread in the app for network mounts (the spike
  reveals synchronously: 39 ms cold over sshfs at depth 8 was fine).
- Assumed: mount points from /proc/self/mountinfo are the right "other filesystem" boundary.
  Would break if: a bind mount or an autofs trigger appears as a plain directory - the tree
  would descend on click (still one readdir; still lazy). DESIGN bet: cheapness (zero stats)
  over completeness; autofs is a click away, never automatic.
- Assumed: reading app keys from egui's RAW events + non-focusable rows keeps Tab reliable.
  Would break if: a future egui consumes Tab before the raw list is exposed, or a focusable
  widget (a real `Button`) joins the panel. DESIGN bet: the app owns focus explicitly
  (`Focus::{Tree, Content}`); if Tab is ever lost again, the hop key is config-bindable
  (`[keys.tree]`).
- Assumed: counts on VISIBLE rows only, cached for the session, are cheap enough on a NAS.
  Would break if: a folder of visible rows each holding 100k entries sits over a slow
  mount - two workers grind one readdir each in the background (no UI stall, but a busy
  NAS). DESIGN bet: `[tree] counts = false` exists for exactly that, and other-filesystem
  rows are never counted.
- Assumed: the targets state file + an exit prompt (the owner's choice) does not violate
  "blik never writes your config". Would break if: a user expects the config `[targets]` to
  change. DESIGN bet: the state file is `$XDG_STATE_HOME`, loaded OVER config, documented in
  the template; config stays hand- edited only.
- Assumed: the research-gap ledger is enough for now and re-research is a v1.0 gate, not
  this session's work. Would break if: a competitor already fills the intersection (oculante
  is the likeliest). DESIGN bet: the honest position (personal tool, reference design)
  survives that outcome; the stronger claim is explicitly downgraded to a hypothesis in sec
  2 / SURVEY until measured.
- Assumed: the saturating clock is the right contract (vs widening to u64). Would break if:
  someone reads `total_ms == u32::MAX` as a real duration. DESIGN bet: only a hostile file
  reaches it; the doc comment says so.

## How to verify
- `make test` (84 tests: 77 core + 7 bin), `cargo check -p blik-core --features heif`,
  clippy 0, fmt, `make ascii-check`.
- Spike: `cd spikes/tree_panel && cargo test` (9), `cargo build --release`, then RUN.md:
  `gen_tree.sh`, the three headless benches (`--bench-reveal` / `--bench-expand` /
  `--bench-counts`), `--bench-flatten 200`, `measure.sh` idle + `-o` occluded, `sample.sh`
  on the live PID with the menu / modal / prompt open. Numbers in RESULTS.md (verdict PASS).
- GUI proof (fullscreen DP-1, driven by wtype / swaymsg / wlrctl behind a focus guard,
  asserted on the stderr log + grim crops): reveal to the start folder with counts, `l`
  expands with one `READDIR`, `.` toggles `.hidden`, tree `3` = `TARGET 3`, content `2` =
  `WOULD CULL slot 2`, right-click menu -> "Set as target 1" = `TARGET 1`, click a row =
  `LOAD`, drag a cell -> ghost + green drop row + `SPRING-EXPAND` + `WOULD MOVE 1 -> dir12`,
  shift-drop = `WOULD COPY`, a marked pair = `WOULD MOVE 2`, `n` + "keep" = `WOULD MKDIR
  .../keep`, `q` = the exit modal, Esc = cancelled, `f` / `s` = quit (`WOULD SAVE
  targets.toml [...]`).

## Open questions
- Who builds v0.5 (the owner had assigned the spike to Opus 4.8; Fable 5 ran it). Ask before
  starting.
- The research re-check's timing (a v1.0 gate per ROADMAP) - and whether oculante already
  fills blik's intersection is the first thing it should answer.
- The natural sort: the spike's 40-line comparator or a crate (`natord` / `lexical-sort`,
  neither in the local registry) when it becomes the playlist's default order in v0.8.
