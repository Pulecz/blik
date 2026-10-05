# S6 - folder-tree side panel: RESULTS

**Verdict: PASS.** A lazy whole-filesystem folder tree (one `read_dir` per expand, never
recursive) lives inside the vendored fork's single-`ui()` model as an `egui::Panel::left` +
`CentralPanel`, with a row context menu, drag-and-drop from the content grid onto folder
rows (spring-load expand, shift = copy), a modal new-folder prompt and a modal exit prompt
intercepting the window close - and D-010 holds: idle 0.0%, occluded 0.0%, and 0.0% with the
menu / a modal / the prompt open or the pointer parked on the resize edge. 10k expanded
subdirs: flatten 2.1 ms (on change only), paint 0.11 ms/frame, expand 5-6 ms, reveal to
depth 20 under 1 ms, 115k folder-counts/s in the background. The keyboard split is pure +
unit-tested (9 tests). Proceed to the v0.5 app code, applying the gotchas below.

## Risk
Can an XnViewMP-style lazy folder tree + context menu + dnd + modal prompts live inside the
fork's root `Ui` (no `CentralPanel` wrapper, `App::ui(&mut Ui)` instead of
`update(&Context)`) while keeping the reactive ~0%-idle bet, staying under a frame on a
10k-subdir tree, and never stalling on a lazy readdir? (ROADMAP v0.5; DESIGN sec 6 S6;
owner's feature choices of 2026-08-28.)

## Environment
- Ryzen 9950X3D, 32 logical cores; Vulkan via radv; sway on DP-1 3440x1440 (fullscreen
  runs); egui/eframe 0.36.1 (vendored fork with PR #8398); RELEASE build run directly.
- Synthetic tree on tmpfs (`gen_tree.sh`, 10k subdirs x 50 empty jpgs + a depth-12 chain +
  symlink loop + chmod-000 dir + dotdir). The scratchpad path itself is 8 deep, so "reveal
  to `wide/dir5`" = depth 9-20.
- One read-only feel run on the owner's real folder over **sshfs** (a 153k-entry subfolder
  among its rows).

## Measurements (RELEASE)
| metric | budget | measured |
|--------|--------|----------|
| idle CPU, panel open, counts done (measure.sh, focused, fullscreen) | 0.0% | **0.0%** (RSS 121 MB) |
| occluded CPU (measure.sh -o) | 0.0% | **0.0%** |
| idle, panel closed | 0.0% | 0.0% (RSS 120 MB) |
| idle with the context menu open, hands off | 0.0% | **0.0%** |
| idle with the exit modal open | 0.0% | **0.0%** |
| idle with the new-folder prompt focused (TextEdit) | 0.0% | **0.0%** (blink off) |
| pointer parked on the panel resize edge / over a row | 0.0% | 0.0% / 0.0% |
| hidden on + counts off, hands off | 0.0% | 0.0% |
| flatten ms, 10,522 rows expanded (`--bench-flatten 200`, every frame) | < 5 | **2.12 mean / 1.86 min / 3.9-4.6 max** |
| paint ms/frame, 68 visible rows + content grid, fullscreen | < 1 | **0.11 mean / 0.07 min / 0.74-0.92 max** |
| expand a 10k-subdir dir (readdir + natural sort, headless) | < 100 ms | **4.7-6.0 ms** tmpfs; /usr/lib 360 dirs 44 ms (cold, symlink stats) |
| open-to-reveal, depth 20, 19 readdirs (headless) | < 50 ms | **0.7-0.9 ms** local; 8-9 ms in the GUI runs (depth 9, incl. the 10k `wide` listing); **39 ms over sshfs** (depth 8, 7 readdirs) |
| counts, 10k dirs x 50 files, 2 workers (headless) | < 2 s | **0.087 s = 115k dirs/s** |
| counts on the real sshfs folder | no UI stall | 68 rows counted in < 6 s; the 153k-entry folder still in flight at 6 s, UI 0.0% / paint 0.10 ms meanwhile |
| RSS at rest, 10.5k rows expanded | baseline + O(dirs) | 120-126 MB (grid spike was 210-270 MB with textures) |
| symlink loop (`loop -> ..`), chmod 000, mount points, dotdirs | no hang etc. | `loop ~` expands one level at a time (laziness = no walk); `(unreadable: permission denied)` row; `[fs]` rows dim, never counted / auto-descended (41 mount points from mountinfo, zero stats); `.` toggles `.hidden` in 3 ms (a re-flatten, no re-read) |

Interaction proof (fullscreen, driven by wtype / swaymsg / wlrctl, asserted on stderr + grim
crops): click = `LOAD dir (n images)`, caret click / double-click = expand-collapse, `l` on
a collapsed row = `READDIR` once (cached after), right-click = menu (Open / Expand / Set as
target 1-9 / New folder...), menu "Set as target 1" = `TARGET 1 -> dir10`, tree `3` =
`TARGET 3`, content `2` = `WOULD CULL slot 2` (the digit split), `m` marks, drag one cell =
`DRAG-START 1 images` -> ghost "1 image" follows the pointer -> hovering collapsed `dir12`
~0.7 s = `SPRING-EXPAND` (one `request_repaint_after`, not a poll) -> release = `WOULD MOVE
1 -> dir12` + the path; shift-release = `WOULD COPY 1 -> dir14`; dragging a MARKED cell =
`DRAG-START 2 images` -> `WOULD MOVE 2 -> dir11`; `n` + "keep" + Enter = `WOULD MKDIR
.../dir5/keep`; window close / `q` with a changed target = `EXIT-PROMPT` modal (Save /
Forget / Stay), Esc = `cancelled`, `f` = `FORGET targets` + exit, `s` = `WOULD SAVE
targets.toml ["1=wide/dir10", "3=wide/dir7"]` + exit.

## Decision
PASS. Write the v0.5 app code fresh (never promote this crate), shaped like this:
- blik-core gains a toolkit-free `tree` module: the lazy model (`children` cache keyed by
  path, `expanded` set of paths, cursor = path key), `read_children` (d_type only; one stat
  per SYMLINK entry, none per plain dir; mount points from `/proc/self/mountinfo` read once,
  so `[fs]` costs no stat), `flatten` on change, the pure `Nav` contract (`apply(nav, &rows)
  -> NavEffect`), natural sort (also the table- stakes sort for the playlist - decide crate
  vs the 40-line local compare when building), and a condvar- gated counts pool (`set_want`
  no-op when unchanged) - all unit-tested like this spike's tree.rs.
- The egui bin gains `tree.rs` (the panel: `Panel::left(..).show(ui, ..)` then
  `CentralPanel` on the same root `ui` - NOT `SidePanel`, gone in 0.36; rows via `show_rows`
  with `item_spacing.y = 0`; stable widget ids `Id::new(&path)`; `Sense::CLICK |
  Sense::DRAG` (non-focusable); `Response::context_menu` with the payload built INSIDE the
  closure; `dnd_set_drag_payload` / `dnd_hover_payload` / `dnd_release_payload`; `Modal` for
  the prompts; `close_requested()` + `CancelClose` for the exit prompt). The viewer's
  `allocate_rect(ui.max_rect())` and the grid's `available_width()` become the
  CentralPanel's `ui`.
- `Mode` stays Viewer/Grid; the panel is a `Focus::{Tree, Content}` flag + `[keys.tree]`
  table; `Playlist` needs `replace(sources)` + cache resets (`Prefetcher`/`Thumbnailer`
  id-keyed caches must be dropped when ids restart); config gains `[tree] counts /
  show_hidden / width`; a `targets.toml` state-file writer + loader
  (`$XDG_STATE_HOME/blik/targets.toml`, over config `[targets]`) + the exit prompt when
  changed.
- Reveal off-thread on a network mount (39 ms cold here is fine; a slower NAS is N
  round-trips).

## Gotchas found (the reason a spike exists - these shape the app code)
1. **egui 0.36 has no `SidePanel`.** It is `egui::Panel::left(Id)` + `.default_size` /
   `.min_size` + `.show(ui, ..)`; `show_inside` is deprecated. Inside the fork's raw root
   `Ui` this works as documented: the panel moves the parent cursor,
   `CentralPanel::default().show(ui, ..)` takes the remainder. No `ctx.available_rect()`
   (gone). HUD anchors that use the content `ui`'s rect move with the panel for free.
2. **Zero-idle needs four style knobs**, else a 2-12 Hz trickle: `animation_time = 0.0`
   (panel slide, popup
   + modal fade-in, scrollbar hover fades), `visuals.text_cursor.blink = false` (the
   prompt's TextEdit repaints twice a second), `scroll_animation =
   ScrollAnimation::none()` + `scroll_to_rect_animation(.., none())`, and no tooltips
   (`on_hover_text` schedules repaints). Measured: menu / modal / prompt open = 0.0%.
3. **egui's focus traversal fights an app-level Tab.** With any focusable widget known to
   egui (a menu button from last frame, a scrollbar), Tab gives it focus and the filtered
   `i.events` may no longer carry the Tab (run 2: Tab swallowed right after a menu closed;
   the digit then hit content focus). Fix that held: read keys from `i.raw.events`, keep
   every row/cell NON-focusable (`Sense::CLICK | DRAG`, never `click_and_drag()` which adds
   FOCUSABLE), and surrender any stray egui focus each frame unless the prompt is open
   (`STRAY-FOCUS` lines in the log show it firing on every Tab). Gate app keys ONLY on
   "prompt open" or `Popup::is_any_open`, never on `memory().focused().is_some()` - that
   gate blocked every key until an Escape in run 1.
4. **`close_requested()` is a one-frame flag**: send `ViewportCommand::CancelClose` in that
   same frame and latch the dialog; your own later `ViewportCommand::Close` raises it again
   next frame, so latch `quit_confirmed` or you cancel your own quit.
5. **`dnd_release_payload` CONSUMES** the payload: iterate drop targets and stop at the
   first `Some`. `hovered()` is false during a drag - `dnd_hover_payload` /
   `contains_pointer` are the drop-highlight test. Click and drag coexist on one widget
   (egui decides after 6 pt / 0.8 s), so a cell can select on click and be a drag source. A
   1-second spring-load timer must be `request_repaint_after(remaining)`, never a per-frame
   poll (idle stayed 0 after the drop).
6. **`show_rows` adds `item_spacing.y` to the row height** - zero it or the hit-test rects
   drift one spacing per row. Row widget ids must be stable across virtualization
   (`Id::new(&path)`): the context menu's popup id derives from the widget id.
7. **No stat per entry.** `read_dir` + `file_type()` (d_type) lists 10k dirs in 5 ms; mount
   boundaries from `/proc/self/mountinfo` (41 entries, octal-escape decoded) cost nothing
   per row. A stat per entry would be the R-3 NAS trap again (`/usr/lib`: 360 dirs took 44
   ms cold mostly on symlink stats).
8. **Rig:** `swaymsg cursor set/move` warps the pointer without delivering motion to the
   client while a button is held - egui never saw a drag; `wlrctl pointer move` does. And
   every scripted key must be guarded by a focus assertion: a `q` that quit the app sent the
   rest of the script's keys into the terminal running it.
9. Header text that wraps (a long target path) shifts every row - the tree header must be
   fixed-height (this spike shows `n=<last two components>`).

## Follow-ups (to fold)
- DESIGN sec 5: tree panel / runtime set-target / context menu / drag-drop cull / folder
  counts / targets state file + exit prompt -> `SPIKE S6 PASS, v0.5`. DESIGN sec 6: this S6
  entry + numbers. O-12: runtime set-target no longer DEFERRED. ROADMAP v0.5 scope. HANDOFF
  self-test Q3 (panels inside the fork's `ui()`).
- journal 0022 (this spike) + journal 0000 S6 line.
