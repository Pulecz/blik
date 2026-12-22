# 0204 - a hidden blik on vulkan answers nothing: no frame runs, so it is a written limit (T-163)

- **Date:** 2026-11-03
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-215, D-179, D-212
- **Done when:** T-163's: the cause shown (a stack of the window thread while hidden), and either
  blik answers hidden on vulkan (idle-test's `KNOWN` line becomes a check) or the limit is
  written in DESIGN with the reason.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Journal 0201 found that blik on the vulkan renderer leaves a socket question unanswered while
its window sits on a workspace nobody shows, and guessed why: the frame's present waits for the
compositor. That guess was wrong. blik ran under gdb in the kit's headless sway, was hidden,
asked a question (no answer in 10 s), then interrupted: the window thread was asleep in winit's
event loop, waiting for an event, not stuck in a present.

The real chain: blik answers socket lines once per frame, on the window thread. A line wakes the
window with a repaint request. eframe turns that into winit's "redraw requested", and on Wayland
winit delivers it only when the compositor sends a frame callback, if the renderer announced
its present beforehand (`pre_present_notify`). egui's wgpu renderer announces every present; its
glow renderer does not. A hidden surface gets no frame callbacks, so on vulkan no frame runs and
the line waits until the window is shown. eframe has a path that runs frames for invisible
windows, but it asks winit whether the window is visible, and winit on Wayland answers "unknown".

Fixing it inside blik would take a patched eframe or egui-wgpu (the fork T-017 just removed) or
a second way to answer lines without the window thread, which could serve questions from a
copy of the state but would still hold commands until the window shows. The package's renderer
is glow (D-179), which answers at once, so it stays a written limit (D-215, DESIGN 15).

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Frame callback:** a Wayland compositor tells a window "now is a good time to draw the next
  frame". It sends none to a window no one can see, which saves power, and anything that waits
  for one waits until the window is shown.
- **gdb as the parent:** the box's ptrace setting lets a debugger attach only to its own
  children, so blik was started by gdb (`gdb -batch -ex run --args blik ...`), and a SIGINT to
  blik stopped it for `thread apply all bt`.

## Key files walked
- `scripts/idle-test.py` - the `KNOWN` line names D-215; it still fails as a check once a hidden
  vulkan blik answers.
- eframe 0.36.2 `src/native/run.rs` (repaint -> `request_redraw`), `winit_integration.rs`
  (`is_invisible_or_minimized`), egui-wgpu 0.36.2 `src/winit.rs:761` (`pre_present_notify`),
  winit 0.30.13 Wayland `is_visible` / `is_minimized` (both `None`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** nobody drives a vulkan blik over IPC while it is hidden. **Would break if:** the
  media library organizer or a user picks vulkan and keeps blik on another workspace; commands
  then wait for the window. **DESIGN bet:** D-215.
- **Assumed:** a future eframe keeps this. **Would break if:** eframe learns the Wayland
  suspended state; idle-test's check then fails and the limit is gone.

## The test run (2026-11-03)
`scripts/idle-test.py`'s probe pattern under gdb (scratch script): shown, the answer came; hidden
(sway: not visible), no answer in 10 s; the backtrace of thread 1: `polling::Poller::wait_impl`
<- `calloop::sys::Poll::poll` <- winit's Wayland `loop_dispatch` <- eframe `run_and_return`.

## How to verify
- `just idle-test` - glow answers hidden; vulkan prints the `KNOWN ... (D-215)` line.

## GUI KB feedback
- The candidate in journal 0201 ("0 % CPU on a hidden window can be a blocked thread") resolved
  as something else: the thread is not blocked, it is idle because no frame runs. Lesson written
  in gui_lessons_learned `lessons/egui.md` (its own commit).
