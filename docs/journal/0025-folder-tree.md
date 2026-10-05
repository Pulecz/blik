# 0025 - v0.5 folder tree: lazy tree model, counts pool, folder switching, the panel

- Date: 2026-09-01 (living entry: grows with each v0.5 slice; commit list below is appended
  per slice)
- Commits / spikes: spike S6 (spikes/tree_panel, PASS, journal 0022); slice 2 = blik-core
  `tree` + `counts` (8f1e2c5); slice 3 = `Playlist::replace` + cache `clear`s (3020484);
  slice 4 = `App::load_dir` + the empty-folder state (b7aa971); slice 5 = the panel:
  `Mode::Tree` keymap, `[tree]` config, bin `tree.rs` (0256a08); slice 6 = runtime targets:
  `targets.toml` state file + the Save / Forget / Stay exit prompt (1702783); slice 7 = "New
  folder..." prompt + drag-and-drop from the grid onto a folder (spring-load)
- DESIGN refs: sec 5 "Folder TREE side panel" / "Drag-and-drop cull" / "New folder from the
  tree" / Cull (runtime set-target), sec 6 S6, O-12; ROADMAP v0.5

## What + why
v0.5 adds the XnViewMP-style folder tree the owner chose on 2026-08-28: browse the whole
filesystem lazily, load a folder into the viewer / grid, set cull targets at runtime, make a
folder, drag images onto one. The spike proved every risky part inside the vendored eframe
fork's single `ui()` at 0% idle; this entry is the fresh app code written from the spike's
patterns (the spike crate itself is never promoted).

Slice 2 (this commit): the toolkit-free model in blik-core. `tree.rs` is the lazy tree - a
directory is read once, the first time it is expanded, never recursively - with the
flattened row list the panel paints and the pure keyboard contract (`Nav` -> `NavEffect`).
`counts.rs` is the background pool that counts images per VISIBLE folder row. Both are
unit-tested without a window.

Slices 3-5: a folder load is `Playlist::replace` (fresh ids that never restart, so no cache
can alias an old image onto a new one) plus `clear()` on both decode pools; the panel is
`egui::Panel::left` then `CentralPanel` inside the vendored fork's root `ui()`, the tree's
keys are a THIRD keymap table (`[keys.tree]`, consulted only while the panel has the focus -
a digit there sets a target and can never cull), and keys are read from egui's RAW events
with any stray widget focus surrendered each frame, so egui's own Tab traversal never eats
the app's Tab.

Slice 6: a digit (or "Set as target N" in the row menu) binds slot N to the cursor folder
for this session. Quitting with changed slots - `q` or the window's close button - opens a
modal: Save writes `$XDG_STATE_HOME/blik/targets.toml` (atomically: temp file + rename),
Forget quits without it, Stay returns. At the next start the saved slots are overlaid on the
config `[targets]` one slot at a time, so a slot the file does not name keeps its config
value; the config file itself is never rewritten.

Slice 7: `n` (or the row menu) opens a one-line modal; Enter creates the folder under the
cursor (`fileops::make_dir`: a single name, never over something that exists), the parent is
re-read and the cursor lands on the new folder so a digit makes it a target. Dragging a grid
cell carries its id - or the whole marked set when that cell is marked - as an egui drag
payload; a tree row that receives the drop calls `cull::send_to_dir` (the shared body of the
digit keys, so `u` undoes a drop the same way; shift = copy). Hovering a collapsed folder
for 0.7 s expands it (spring-load) through ONE timed repaint request, never a per-frame
poll. A drop is not gated by the cull arm-lock: the drag is the deliberate gesture.

## Concepts explained (Rust / Wayland / GPU / terminal)
- Lazy tree = a `HashMap<PathBuf, Children>` cache plus a `HashSet<PathBuf>` of expanded
  paths. Nothing walks the disk: `expand(dir)` does exactly one `read_dir` if that directory
  was never read. That is why a symlink loop (`loop -> ..`) or `/proc` cannot hang blik -
  each expand only opens one level.
- `d_type`: `read_dir` entries carry the entry type from the directory listing itself
  (`file_type()`), so classifying 10k entries costs no per-file `stat` syscall. Only a
  symlink needs one `metadata` call to learn whether it points at a directory. The R-3
  lesson (a stat per entry on a NAS = seconds) shapes this.
- Flatten-then-virtualize: egui has no lazy tree widget, so the expanded part of the tree is
  flattened into a `Vec<Row>` (only when something changed) and the panel paints just the
  visible slice of it.
- Condvar-gated pool: the count workers sleep on a condition variable until the wanted set
  changes; an unchanged set is a no-op (no wake, no work). Same shape as the thumbnail
  pool - the anti-spin gate that keeps idle CPU at 0.0% (D-010).

- `egui::Panel` / `CentralPanel` inside a raw `Ui`: the panel reserves its strip and moves
  the parent's cursor; the central panel takes the remainder. Every HUD anchor that used
  `ui.max_rect()` moves with the panel for free because the content now paints into the
  central panel's `ui`.
- RAW input events: egui filters `i.events` after its own widgets consumed some (Tab moves
  egui's focus); `i.raw.events` is the unfiltered list. Rows are `ui.interact` with
  `Sense::CLICK | DRAG` and never focusable, so egui has nothing to give the focus to.
- `close_requested()` is a one-frame flag: the app must send `ViewportCommand::CancelClose`
  in that same frame to keep the window, and its OWN later `Close` raises the flag again -
  hence the `quit_confirmed` latch, or the prompt would cancel its own quit.
- egui drag-and-drop: `dnd_set_drag_payload` stores a typed value on the context while the
  button is held; `dnd_hover_payload` on a row is the drop-highlight test (`hovered()` is
  false during a drag); `dnd_release_payload` CONSUMES the payload, so the first row that
  takes it wins.
- Zero-idle style knobs: `animation_time = 0`, no text-cursor blink, no scroll animation -
  each of those would otherwise schedule repaints (a 2-12 Hz trickle) and break the reactive
  ~0% idle bet (D-010).

## Key files walked
- crates/blik-core/src/tree.rs - `Tree` (expand / collapse / reveal / flatten / apply),
  `read_children` (one readdir, natural-sorted, symlink + mount flags), `mount_points` (one
  `/proc/self/mountinfo` read).
- crates/blik-core/src/counts.rs - `Counter` (set_want / get / forget) and `count_dir`.
- crates/blik-core/src/scan.rs - `natural_cmp`, shared by the playlist sort (journal 0026)
  and the tree.
- crates/blik-core/src/playlist.rs - `Playlist::replace`; prefetch.rs / thumbs.rs -
  `clear()`.
- crates/blik-core/src/input.rs - `Mode::Tree`, the `Tree*` / `SetTarget` / `Recent`
  commands, the default tree table; config.rs - `[keys.tree]`, `[tree]` (`section_integer`
  generalizes `perf_integer`).
- crates/blik/src/tree.rs - `Panel` (show / hide / hop / reveal / nav) and `draw` (header,
  virtualized rows, context menu, counts window); main.rs - `App::load_dir`, `App::content`,
  the layout + focus-by- click in `ui()`, the tree arms of `execute()`.

## Assumptions + risks (the postmortem ledger)
- Assumed: one readdir per expand is always cheap enough to run on the UI thread. Would
  break if: a single folder over a slow mount takes seconds to list (the spike measured 5 ms
  for 10k subdirs on tmpfs, 44 ms for /usr/lib cold, 39 ms for a depth-8 reveal over sshfs).
  DESIGN bet: laziness bounds the cost to the one folder the user asked for; an off-thread
  expand is the follow-up if a real folder stalls.
- Assumed: mount points from `/proc/self/mountinfo` are the right "other filesystem" signal.
  Would break if: autofs / bind mounts appear after start (they are then plain rows and
  descend on click - harmless). DESIGN bet: cheapness over completeness; never a stat per
  row.
- Assumed: the cursor as a PATH key survives every row rebuild. Would break if: a folder is
  renamed under blik (the cursor then points at nothing and the next nav starts from the
  top). DESIGN bet: acceptable for a single-user tool; no inotify watch before post-1.0.
- Assumed: surrendering egui's widget focus every frame breaks nothing else. Would break if:
  a future text field outside the new-folder prompt needs the focus (it would lose it each
  frame). DESIGN bet: the prompt is the only text input; the surrender (and the keymap)
  pause while it is open.
- Assumed: a drop without the arm-lock is safe. Would break if: a slipped drag while
  scrolling the grid lands on a folder row (egui only starts a drag after 6 pt of motion,
  the row highlights green while hovered, and `u` undoes). DESIGN bet: the lock exists for
  the digit row's accident profile, not for a two-handed gesture.
- Assumed: the grid geometry computed before the layout may use LAST frame's panel width.
  Would break if: a resize of the panel changed the column count mid-frame (one frame of
  stale row/page size - harmless). DESIGN bet: keys are handled before layout on purpose (a
  row move on the first grid frame already knows the columns).
- Assumed: the targets state file does not violate "blik never writes your config". Would
  break if: a user expects the config `[targets]` itself to change after "save". DESIGN bet:
  the state file lives in `$XDG_STATE_HOME`, is documented in the template, and is written
  only on an explicit "save".
- Assumed: counts on visible rows only, cached for the session, are cheap on a NAS. Would
  break if: visible rows each hold 100k entries over a slow mount - two workers grind in the
  background (no UI stall, but a busy NAS). DESIGN bet: `[tree] counts = false` exists for
  that; other-filesystem rows are never counted.

## How to verify
- `make test`: 105 core + 7 bin after slice 5 (tree, counts, replace, clear, keymap,
  `[tree]` config).
- Smoke (2026-09-01, slice 5): `BLIK_CONFIG_HOME=<scratch with [tree] open_on_start = true>
  ./target/release/blik --verbose bench/scratch/img-g80-jpeg` printed `tree reveal ... (8
  readdirs, 2.1 ms, 417 rows)`, painted the panel with counts landing beside the image, and
  idled at 0 CPU ticks over 2 s. Keys, drag-drop and the prompts get the focus-guarded GUI
  proof at the end of the slice run.

## Open questions (optional)
- Off-thread reveal on a slow network mount (spike RESULTS.md "Decision" last bullet) - not
  built; the synchronous reveal happens only when the panel opens, on the user's request.
