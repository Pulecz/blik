# 0201 - blik on crates.io eframe 0.36.2; the vendored copy is gone (T-017)

- **Date:** 2026-11-03
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-212, O-7 (closed), D-005
- **Done when:** T-017's: vendor/eframe deleted, idle + occluded 0 % re-measured; with the plan
  of 2026-11-02: eframe `=0.36.2` and the egui family 0.36.2 in Cargo.lock, no
  `[patch.crates-io]` in the workspace or the six spikes, the stamps call and the skip entries
  gone, `just idle-test` (NEW) under 1 % of a thread idle and hidden.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Journal 0200 found that eframe 0.36.2 already carries the fix blik kept a private copy of
eframe for. blik now takes eframe straight from crates.io, pinned to exactly 0.36.2, and the
33-file copy is deleted. The six spikes that pointed at the copy point at crates.io too; their
code is untouched and their results stand as measured on the copy (a note in each Cargo.toml).

The copy carried one more blik change: `--verbose` start timers inside eframe (journal 0104):
when the event loop, the window, the wgpu device and egui's state were ready. They existed only
on the vulkan renderer; the package's default, glow (D-179), printed one of them. They are gone.
blik's own stamps stay: `t_run_native` (blik's start done), `t_app_new` (the toolkit's start
done), `t_first_frame` and the first-paint line, and the bench's window-map time measured from
outside. bench.py reads whatever stamps a build prints, so older builds still compare.

Why pin `=0.36.2` and not `0.36`: an eframe update changes how blik waits for the screen, and
that is what the busy-loop bug was. A pinned version moves only when someone re-runs
`just idle-test`.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Idle vs hidden CPU:** an idle viewer should sleep until something happens. On Wayland a
  window on a workspace nobody shows gets no "draw now" signal from the compositor (the frame
  callback); eframe 0.36.1 busy-waited for that signal at a full core. `idle-test` reads blik's
  own CPU time from `/proc/<pid>/stat` across 10 s shown and 10 s hidden.
- **A blocked thread uses no CPU:** 0 % hidden can also mean "stuck". So the test asks blik a
  question over its socket while hidden, and again once shown. That is how T-163 surfaced.

## Key files walked
- `Cargo.toml`, `crates/blik/Cargo.toml` - the patch table gone, eframe pinned.
- `crates/blik/src/main.rs` - the start-stamp hand-off to eframe removed (`run_native`'s caller).
- `scripts/idle-test.py` (NEW, `just idle-test`) - glow and vulkan, each: idle, hidden, a
  question hidden, a question shown again; bench_kit's private headless sway, never the screen.
- `spikes/*/Cargo.toml` + `Cargo.lock` (cull, grid, gui_hotpath/egui, libmpv_embed,
  strip_tiles, tree_panel) - resolved offline to 0.36.2, not rebuilt.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the headless sway behaves like the owner's for a hidden window (no frame
  callbacks). **Would break if:** the owner's sway sends callbacks to hidden windows; then
  0 % there would prove less. S1 measured on the owner's sway (journal 0003). **DESIGN bet:**
  D-212.
- **Assumed:** the spikes resolve but are not rebuilt. **Would break if:** someone reruns a
  spike and compares with its RESULTS.md; the Cargo.toml note says the numbers came from the
  copy.
- **Risk:** the toolkit's inner timers are gone; if T-016 needs them on glow, that is a
  local patch for a measurement, never a fork kept.

## The test run (2026-11-03, box shared with another session's niced jobs, 16 of 32 cores)
- `just test` 467 passed, `just test-minimal` 411, clippy 0 warnings with the package
  features and with `--no-default-features`, `just fmt-check` clean. The two real-trash tests ran
  again (ds removed its stalled mounts, journal 0199's note).
- `just idle-test`: glow idle 0.00 %, hidden 0.00 %; vulkan idle 0.00 %, hidden 0.00 % of one
  thread; 13 of 13. The same script on the installed 0.6.53 (the vendored copy): the same
  numbers, and the same vulkan stall.
- `PARTS=containers just video-test`: 14 of 14 (glow + libmpv on the new eframe).
- `cargo tree -i quick-xml`: only 0.41.0, through wayland-scanner at build time; no
  `accesskit_unix` (eframe's default features are off), so the Rust GUI study's RUSTSEC-2026-0194
  path (quick-xml 0.38.4) is not in blik.

## Found while measuring: T-163
On vulkan, blik on a hidden workspace leaves a socket question unanswered until it is shown
again; glow answers. 0.6.53 does the same, so the copy did not cause it and T-017 did not
fix it. Lead, UNVERIFIED: the question asks for a repaint, the frame's present waits for a
frame callback the hidden surface never gets (Vulkan's FIFO present on Wayland), and the
window thread answers sockets. The package's default is glow, so the media library organizer
on the package does not meet it. T-163 (S) holds it.

## How to verify
- `just idle-test` - 13 checks, plus one `KNOWN ... (T-163)` line for vulkan.
- `cargo tree -i eframe --depth 0` - `eframe v0.36.2` from crates.io.

## GUI KB feedback
- Following journal 0200's section: T-017 has landed; blik's "Held (blik, 0.1 onward)" line in
  `lessons/egui.md` can read "fixed: crates.io eframe 0.36.2 (blik T-017, journal 0201): idle
  and hidden 0.00 % of a thread on glow and vulkan, headless sway".
- A candidate, not yet a lesson (no fix yet): "0 % CPU on a hidden window can be a blocked
  thread; ask the app something while hidden". blik's vulkan renderer leaves IPC unanswered
  while hidden (T-163); a lesson follows if the fix costs real debugging time.
