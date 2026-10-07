# 0046 - Owner rulings: build tiers (O-15), a `?` key help, 0.6.2 feedback

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2 (decide-session, docs only)
- **Decisions:** D-059, D-060; O-15 resolved
- **Done when:** the rulings are ledger rows with TASKS rows behind them; README matches
  what 0.6.2 ships (docs-sync miss of journals 0043 / 0044); TODO_human current.

> No code changed.

## What + why
**0.6.2 feedback.** Edit undo works in the package. The owner could not find how to trash an
image: it is the Delete key (shift+Delete deletes for good), and moving is `c` then 1-9 or a
drag onto a folder in the tree - but blik has no on-screen list of its keys, so nothing says
so. Ruled: a `?` overlay that lists every key of the LIVE keymap (your config's bindings,
not a fixed list) for the current mode (T-028, v0.7). The owner also found the
undo-after-Delete freeze, fixed in journal 0045 (0.6.3).

**Build tiers (D-059, resolves O-15).** The owner's model, which holds: most people want the
usual set, a few want everything, very few want the bare minimum.
- core: viewer, grid, cull, undo - never optional.
- standard: core plus the folder tree and recent folders, on-disk edits, SVG and animation,
  lossless JPEG (libjpeg-turbo) and HEIF/AVIF (libheif). What most users install.
- full: standard plus the heavier v0.7+ extras (batch encoders, burst grouping, whatever
  T-006 ranks as an extra).
- A pure-Rust switch drops the two C libraries from any tier, for distros without them. One
  package as now; dist/PKGBUILD gets a `_features=` line with the presets written above it,
  default full - the owner runs everything every day, which is the best test. A built-in
  feature gets a config on/off key only if it writes files or costs resources (the defaults
  philosophy); a pure capability such as HEIF decoding does not.

**Testing the tiers (D-060).** `make test` stays the full build; `make test-minimal` builds
and tests core alone; `make test-features` runs `cargo hack --each-feature`, which compiles
every feature on its own so a feature that only builds alongside another one is caught. A
release runs all three. cargo-hack is a developer tool from the Arch repos, never a build
dependency of the package.

**Leaner builds (T-025).** The owner asked whether a minimal build helps old machines.
Honest expectation, to be measured: it shrinks the program file, but memory use barely moves
- most of blik's 155 MB starting memory is the graphics toolkit (DESIGN defect D3); the real
levers are `--no-gpu` (spike S10) and dropping the vendored eframe (O-7).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** gating the tree, edit, SVG and animation behind features costs little code.
  **Would break if:** they are woven through main.rs (the tree panel touches layout and key
  handling) - then T-027 may stop at fewer, larger features. **DESIGN bet:** D-059.
- **Assumed:** cargo-hack's per-feature check stays fast enough to run per release. **Would
  break if:** every feature combination is a full rebuild of the GUI stack - then
  `--each-feature` with `cargo check` (not test) is the bound. **DESIGN bet:** D-060.

## How to verify
- DESIGN D-059, D-060, O-15 resolved, sec 5 "Key help overlay"; TASKS T-025 (rescoped),
  T-027, T-028; README cull + crop lines; TODO_human H-10.