# 0469 - a colour made from numbers is refused outside style.rs (T-470)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-324 (one style module); the Rust GUI study's D-074
- **Done when:** the colour tier is in `clippy.toml`, `just clippy` clean in both builds, the scan
  test reads `video_tiles/` and `video/`, and a colour typed there fails both.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
blik's colours and sizes live in one file, `style.rs`, so a theme can change them. A test read the
sources and failed on a colour typed anywhere else. It read only the files directly in
`crates/blik/src`: the two subfolders, `video_tiles/` and `video/`, were never checked, though
blik's newest controls are all there. The test reads every folder now, and clippy (Rust's
linter) refuses the 28 calls that make a colour from numbers. No typed colour was found outside
tests. Nothing blik draws changed.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`disallowed-methods`:** a list in `clippy.toml`. clippy knows which function a call reaches, so
  a renamed import is caught too; a text search is not that sure.
- **`#![expect(...)]`:** switches a warning off for one file and warns when there is nothing left
  to switch off. `style.rs` has it, because colours are made there.
- **Why both:** clippy sees calls, not numbers. A text size (`.size(13.0)`) is a normal call with
  a number, and only the scan test sees that.

## Key files walked
- `clippy.toml`; `crates/blik/src/style.rs` (`rust_files`, `without_tests`, `typed_numbers`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a test module starts at `#[cfg(...test...)]` in column 0 and ends at a `}` in
  column 0, as rustfmt writes it. **Would break if:** a test module sat inside another module; its
  colours would then be reported, never missed.
- **Assumed:** the paths match egui 0.38.1. **Would break if:** an egui upgrade renamed one; clippy
  warns about a path it cannot find.

## How to verify
`just clippy`; `cargo test -p blik style::`. Breakage run 2026-12-22: `Color32::from_gray(77)` put
into `video_tiles/more.rs` failed the scan (the file and line named) and clippy.
