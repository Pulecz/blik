# 0447 - eframe and egui 0.38.1 (T-464)

- **Date:** 2026-12-19
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-212 (the idle loop, re-measured), D-179 (the video path, read), D-097 (the contact sheet's font)
- **Done when:** blik builds on eframe 0.38, `just test`, `just test-minimal`, both clippy runs with zero
  warnings, `just idle-test` on glow and vulkan, `VIDEO=1 just installed-test` all pass on the package,
  released.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
blik pinned eframe and egui at 0.37.0. 0.38.0 (2026-12-01) and 0.38.1 (2026-12-15) keep the windowing
and drawing crates blik's lock already has (winit 0.30.13, wgpu 30, glow 0.17), and egui-phosphor 0.15.0
asks for egui 0.38, so the move lets T-314 take Phosphor's icons from the crate again.

Read first, as the row asked: nothing in the 0.38 changelogs touches the video path (egui_glow "nothing
new"; egui-wgpu changes only macOS's present and transparent child viewports), and two items help the
idle loop (egui-winit no longer repaints while a text field has focus on Wayland, nor when the window
moves). What blik's code met:
- `ColorImage`'s fields went private (`size`, `pixels`): one test reads them through `resolution()` and
  `pixels()`;
- `TextureHandle::size` is renamed `resolution` (compare and grid);
- egui-file-dialog 0.17.0 is its egui-0.38 release, taken with it;
- egui's glyph reader moved to skrifa 0.49 and its fonts to epaint_default_fonts 0.38.1: blik-core's
  contact sheet (T-037, D-097) and chrome.rs's font test name those crates to share egui's copies, so
  both move too and Cargo keeps one of each;
- the lock re-resolved 28 packages (arboard 3.7.0, wl-clipboard-rs 0.9.5, vello_cpu 0.4, harfrust 0.15
  and others the new egui asks); the fuzz workspace's lock follows (`scripts/lock-follow.py`).

Look changes the owner may notice, egui's own: scroll bars and resize lines fade their hover highlight in
after a short delay; a single-line text field centres its text vertically and snaps it to the pixel grid.
`Grid` now stripes its rows by default, but blik draws no `egui::Grid`.

## Concepts explained (Rust / Wayland / GPU / terminal)
- `=0.38.1` in Cargo.toml pins the exact version: a later 0.38.x does not slip in with `cargo update`
  (D-212's rule: an eframe update is re-measured idle and occluded before it ships).
- `cargo tree -d` lists crates that are in the build twice; egui twice would mean two copies of every
  widget type that cannot talk to each other.

## Key files walked
- `crates/blik/Cargo.toml` - the eframe, egui, egui-file-dialog pins and the test-only skrifa.
- `crates/blik-core/Cargo.toml` - epaint_default_fonts and skrifa for the contact sheet.
- `crates/blik/src/compare.rs`, `grid.rs`, `main.rs` - the renamed and private texture / image fields.
- `Cargo.lock`, `fuzz/Cargo.lock`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the changelogs list every change that matters to the video path. **Would break if:** an
  unlisted change in egui_glow's painter or eframe's frame loop alters when blik's video texture is drawn.
  The release's `VIDEO=1` suites on the package check it.
- **Assumed:** the hover fade-in adds repaints only while the pointer is over a scroll bar or resize line.
  **Would break if:** an animation keeps requesting repaints with the pointer still: idle-test's 0 % idle
  would catch it with the pointer at rest, not a pointer parked on a scroll bar.

## How to verify
- `cargo tree -d -p blik | grep -E '^(egui|epaint|emath|ecolor|eframe|skrifa|epaint_default_fonts) '`
  prints nothing.
- `just test` 799, `just test-minimal` 635, both clippy runs, `just clippy-features` (13 features),
  `just fmt-check`, `just deny` (lock-follow ok, 220 shared packages), `just unsafe-check`: all clean.
- `just idle-test` on the bench build: 14 of 14 PASS (glow and vulkan, idle and hidden under 1 % of a
  thread, the socket answers hidden).
- The release's `VIDEO=1` installed-test on the package (0.6.137).
