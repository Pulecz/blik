# S6 - folder-tree side panel: RUN

## Risk this answers
ROADMAP v0.5 (tree panel + runtime targets) is gated on this spike; DESIGN sec 6 S6. The
question:

> Can an XnViewMP-style LAZY folder tree live inside the vendored eframe fork's
> single-`ui()` model - a resizable side panel + a context menu + drag-and-drop from the
> content grid onto a folder + a modal exit prompt - while keeping D-5b (idle / occluded
> 0%), staying well under a frame on a 10k-subdir tree, and never stalling on a lazy
> readdir? And is the keyboard focus split (tree keys vs content keys; digits in the tree
> NEVER cull) provable as pure functions?

PASS unlocks the v0.5 app code. See RESULTS.md for the verdict.

## MEASURE RELEASE ONLY
egui/wgpu debug builds are ~5x slower per frame (CLAUDE.md / DESIGN D-5a). Always build
`--release` and run the release binary DIRECTLY (not `cargo run`, so the sampled PID is the
app).

## Prerequisites
- A Wayland session (sway/wlroots); `swaymsg` for focus/occlude, `wtype` for keys, `wlrctl`
  for pointer DRAGS (see the rig gotchas below), `grim` for captures.
- The vendored eframe at `../../vendor/eframe`.
- A synthetic tree on tmpfs (the spike never touches real photos and NEVER writes the
  filesystem):
  ```
  ./gen_tree.sh /tmp/blik_tree 10000 50 12
  ```
  = a depth-12 chain, `wide/` with 10k subdirs x 50 empty `.jpg`, `natural/` (sort check),
  `.hidden/`, `locked/` (chmod 000), `loop -> ..` (symlink loop), `link_to_natural`. Any
  real folder works for feel: every mutation is an `eprintln!("WOULD ...")` line, nothing is
  moved, created, or saved.

## Build
```
cd spikes/tree_panel
cargo test              # the pure model: flatten / nav / natural sort / mountinfo / read_dir (9 tests)
cargo build --release
BIN=target/release/blik-tree-spike
```

## Interactive sanity
```
$BIN --start /tmp/blik_tree/wide/dir5        # panel open, revealed to dir5; --closed starts hidden
```
Expect: the whole filesystem from `/`, ancestors of `dir5` expanded, siblings collapsed,
cursor on `dir5`, lazy image counts on visible rows, `~` on symlinked dirs, `[fs]` on mount
points (never auto-descended), `(unreadable: permission denied)` under `locked`, natural
order (`dir2` before `dir10`). Content = a fake grid of the loaded folder's image names (no
decode).

Keys: `t` panel toggle, Tab hop focus (header tints), `q` quit (exit prompt if targets
changed). Tree: `j`/`k`/arrows, `l`/Right expand-or-child, `h`/Left collapse-or-parent,
Space toggle, Enter load folder (+ focus content), `1-9` set target N = cursor folder, `n`
new-folder prompt, `.` hidden dirs, `c` counts on/off, PageUp/PageDown/Home/End; click =
load, caret click / double-click = expand-collapse, right-click = context menu (Open /
Expand / Set as target 1-9 / New folder...). Content: `h`/`j`/`k`/`l`, `m` mark, `1-9` print
`WOULD CULL` (proves the digit split), drag a cell onto a tree row = `WOULD MOVE n -> dir`
(shift = `WOULD COPY`); hovering a collapsed row ~0.7 s spring-expands it. stderr carries
the assertions: `LOAD`, `READDIR`, `TARGET`, `WOULD MOVE/COPY/MKDIR/SAVE`, `SPRING-EXPAND`,
`EXIT-PROMPT`, `KEY`, `STRAY-FOCUS`, and a `DIAG` line per second while frames flow.

## Headless benches (self-exiting, 60 s watchdog)
```
$BIN --bench-reveal --start /tmp/blik_tree/deep/level1/.../level12   # open-to-reveal ms, readdirs, rows
$BIN --bench-expand /tmp/blik_tree/wide                               # one readdir + natural sort of 10k
$BIN --bench-counts /tmp/blik_tree/wide                               # 10k folder counts, dirs/s
```

## Flatten + paint at 10k rows (GUI, self-exiting)
Expands `wide` (10k rows), then toggles one child per frame so `flatten` runs EVERY frame
(the app only flattens on change): prints flatten_ms + paint_ms mean/min/max. Fullscreen it
for a representative paint.
```
$BIN --bench-flatten 200 --start /tmp/blik_tree/wide
```

## Idle + occluded CPU (the reactive bet with a panel, a menu, a modal)
```
./measure.sh -s 8 -w 4    -f '[app_id="BlikTreeSpike"]' -- $BIN --start /tmp/blik_tree/wide/dir5   # ~0%
./measure.sh -s 8 -w 4 -o -f '[app_id="BlikTreeSpike"]' -- $BIN --start /tmp/blik_tree/wide/dir5   # ~0%
```
With the app running and a UI state held open (right-click menu, `q` exit prompt after
setting a target, `n` prompt, pointer parked on the panel's resize edge or over a row),
sample the live PID:
```
./sample.sh $(pgrep -x blik-tree-spike) 6        # -> SAMPLE cpu=..% rss=..
```

## Budgets (decide PASS/FAIL in RESULTS.md)
| metric | budget |
|--------|--------|
| idle CPU, panel open, counts done | 0.0% |
| occluded CPU | 0.0% |
| idle with menu / modal / prompt open, pointer on edge / row | 0.0% each |
| flatten ms at 10k expanded rows (on change only) | < 5 ms |
| paint ms/frame (visible rows only) | < 1 ms |
| expand a 10k-subdir dir (readdir + natural sort) | < 100 ms tmpfs |
| reveal-to-depth-12 startup | < 50 ms |
| counts 10k dirs x 50 files | record dirs/s; < ~2 s total, no UI stall |
| RSS at rest, 10k expanded | ~ egui/wgpu baseline + O(loaded dirs) |
| click vs drag; ghost; drop highlight; spring-load | interactive + capture |
| symlink loop / chmod 000 / mount point / hidden | no hang; error row; dim `[fs]`; `.` toggles |

## Rig gotchas (how to drive it from a script)
- New windows open on the OTHER output first here; `swaymsg '[app_id="BlikTreeSpike"] move
  container to workspace N'` then `focus` + `fullscreen enable`, then `grim -o DP-1`.
- ASSERT the spike is the focused window before EVERY synthetic key or pointer action. A `q`
  that quits the app mid-script sends the rest of the keys into the terminal that runs the
  script.
- Clicks: `swaymsg 'seat - cursor set X Y'` + `'seat - cursor press button1'` / `release`.
  Drags: `wlrctl pointer move dx dy` while the button is held - `swaymsg cursor set/move`
  WARPS without delivering motion events to the client during a button hold, so egui never
  sees a drag.
- Keys: `wtype j`, `wtype -k Tab`, `wtype -M shift` / `-m shift` to hold a modifier across a
  release.

## Spike caveats (throwaway simplifications - not the app's behavior)
- Counts run for the VISIBLE rows only (no read-ahead) and the cache is never evicted
  (session-lifetime, a few bytes per folder). Real-app policy: same, plus `[tree] counts =
  false`.
- The content pane lists names only; no decode, no thumbnails - the grid is not the risk
  here.
- Reveal loads ancestors SYNCHRONOUSLY at startup (depth-N readdirs, < 10 ms local). On a
  cold network mount that is N round-trips before the first frame; the app should reveal
  off-thread like the scan.
