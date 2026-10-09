# 0111 - No X11 clipboard on Wayland: blik's start no longer starts Xwayland (T-059)

- **Date:** 2026-10-09
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-118
- **Done when:** (T-059)
  - measured with and without Xwayland running;
  - if real, blik's start on Wayland skips the X11 connection;
  - a repeatable check;
  - copy / paste in blik's text prompts still works (the owner's `h34.sh`, H-44).

> Plain English for an owner who does not read Rust fluently.

## What + why
Spike S14 (journal 0107) saw every blik start in its runner spend ~36-47 ms in one step,
`egui_winit::State::new`. The bench saw it only on the first run.
- **The cause (now measured):** that step builds egui's input state, including the
  clipboard. egui-winit's clipboard sets up two backends: `smithay-clipboard` (Wayland) and
  `arboard`. On Linux arboard opens an X11 connection. Your sway starts Xwayland on demand,
  the first time an X program connects. With no X program running (as on your desktop today:
  `DISPLAY=:0`, no Xwayland process), every blik start made sway start Xwayland, and waited
  for it.
- **Measured** on the headless rig (spikes/wgpu_start/run.py `--blik-only`, 10 starts, 8 s
  apart so the rig's Xwayland can exit in between):

  | build | `egui_winit` step | main() to App::new | rig Xwayland before / while blik ran |
  |---|---|---|---|
  | 0.6.24 code | +36 ms | 73 ms (72-80) | 0 of 10 / 10 of 10 |
  | with D-118 | +0 ms | 37 ms (34-39) | 0 of 10 / 0 of 10 |

- **The fix (D-118, your choice):** arboard has a `wayland-data-control` feature. With it,
  on Wayland, arboard first uses the clipboard protocol sway offers to clipboard tools (wlr
  data-control), and falls back to X11 only if that fails.
  - blik now lists `arboard` as a dependency only to turn that feature on. blik never calls
    it; Cargo merges features, so egui-winit's arboard gets it too.
  - X11 sessions keep their clipboard, and the fix does not depend on the vendored eframe,
    so it survives O-7.
- **Why the bench mostly missed it:** a bench round starts several viewers. Once an X11
  viewer had started Xwayland, it stayed up for blik's next start as well. Only first starts
  paid. A user who starts blik on a desktop with no X program pays every time.
- **What did not change:** blik's own copy commands (`ctrl+c`, `ctrl+shift+c`) run `wl-copy`
  (the `[clipboard]` config). egui's clipboard serves the two text prompts (the tree's new
  folder `n`, the count prompt), and on Wayland those already used `smithay-clipboard`.

## Key files walked
- `crates/blik/Cargo.toml`: the `arboard` line and its comment.
- `Cargo.lock`: wl-clipboard-rs 0.9.2 and its dependencies (all from the local cargo cache,
  no network).
- `spikes/wgpu_start/run.py`:
  - `--blik-only` launches blik alone each round;
  - `xwayland_running` finds the rig's Xwayland by its X display on the command line. sway
    double-forks Xwayland, so its parent is the user's systemd, not sway.
  - The runner's own RUN.md has the command.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** sway keeps offering wlr data-control. **Would break if:** a compositor
  without it. Then arboard falls back to X11 and the old cost returns, with no harm beyond
  that.
- **Assumed:** smithay-clipboard still serves the prompts' paste on Wayland. **Check:**
  `h34.sh` pastes into the tree's new-folder prompt (H-44).
- **Risk:** ten more crates in the build (DESIGN D-118 lists them); the binary grows a
  little. `tree_magic_mini` reads the system's MIME database at run time, only when arboard
  copies.

## How to verify
- `python -I spikes/wgpu_start/run.py --blik-only --probe off --rounds 10 --gap 8 --tag
  <name>` prints `egui_winit +0` and "while blik was up: 0 of 10". Built from `just
  bench-build`.
- `just test` 350 passed, `just test-minimal` 318 passed, clippy for both feature sets
  clean, `just fmt-check`.
- On the installed 0.6.25: `sh h34.sh` (H-44).
- **The owner's run (H-44, 2026-10-09): all checks ok.** Tagged v0.6.25 (2abf27f).
  - Xwayland: 0 processes before blik, and 0 while it ran.
  - `t_integration`, `t_egui_winit` and `t_app_new` were all 50 ms: the clipboard step costs
    0 ms on the real desktop.
  - The paste into the tree's new-folder prompt worked.
- **Two faults in the script, not in blik:**
  - Its y / n question stayed hidden until Enter. The log filter (`sed -u`) passes whole
    lines only, and the question had no newline.
  - It ran ~20 s after "done". The forked `wl-copy` keeps its stderr, which was the log
    pipe, so `tee` waited until the clipboard changed.

  The rules for later scripts are in CLAUDE.md (OWNER TESTS ARE SCRIPTS).
