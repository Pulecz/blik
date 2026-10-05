# 0007 - extensibility architecture, keymap/palette, roadmap milestones

- Date: 2026-08-27
- Commits / spikes: this commit (docs only, no code)
- DESIGN refs: section 12 (new, Extensibility), O-1 (palette/keymap), 11 (O-9, O-10), 10
  (log); SURVEY (positioning addendum); ROADMAP (milestones)

## What + why
A design/docs consolidation round (owner: "no rush building"). Locked the input UX + the
extensibility architecture + curated the researched features into a build order.

- PALETTE: both ':' (type a known command, vim style) AND Ctrl+P (fuzzy-find commands +
  files, VS Code style), both over the ONE command registry O-1 already established. KEYMAP:
  default binds arrows AND hjkl; the command-indirection + trie architecture means ANY
  custom preset works (vim, mc, emacs chords like `C-x C-s`, or the owner's own combos) -
  blik ships vim + mc examples; discoverable defaults still rule.
- EXTENSIBILITY (new DESIGN section 12), two tiers, plan-the-seam-day-0: Tier 1 = the
  command registry + a state surface, driving the palette AND external-process hooks (any
  language, argv + stdin/stdout + an IPC socket) limited to FILE + CONTROL ops (no pixel
  work - a process boundary is too slow for framebuffers). Tier 2 = in-process image ops as
  cargo features / built-in Rust modules that graduate into blik-core. Post-v1 = WASM
  (wasmtime) as the ONLY runtime in-process plugin path.
- POSITIONING broadened: a fork, a reuse, or a clean-room reimplementation by someone else
  also counts as a win; blik as a 2026 reference-design spike.
- ROADMAP curated: the DESIGN section-5 catalog assigned to product milestones (v0.1
  mpv-viewer -> v0.2 cull -> v0.3 grid+collections -> v0.4 edit+batch -> v0.5+ -> post-v1).

## Concepts explained (WASM - the owner asked)
- WASM ("WebAssembly") is NOT web-only. It started in browsers but is now a portable,
  SANDBOXED bytecode that any host can embed. For blik it goes TWO opposite ways:
- blik RUNS WASM (desktop plugins): blik embeds a runtime (wasmtime, a Rust crate). A plugin
  is a `.wasm` file (compiled from any language) run in a sandbox - it can only do what blik
  grants via "host functions", so a stranger's plugin cannot read your files or crash blik.
  Pixels are passed into the plugin's memory and back at near-native speed (no slow process
  boundary) - the one thing external scripts can't do and cargo-features need a recompile
  for. Example: a custom filter or an exotic-format decoder as one sandboxed file.
- blik IS WASM (a web viewer): blik-core + egui + wgpu + image all compile to wasm32, so the
  SAME Rust code can run in a browser `<canvas>` - a drag-your-photos-in, client-side,
  nothing-uploaded viewer. Viewer-only on the web (no filesystem, no Wayland, no cull). The
  symmetry: one platform-agnostic blik-core -> native GPU / CPU / TUI / WEB builds AND hosts
  WASM plugins; a Rust->wasm filter runs in native (wasmtime) AND web (browser) -
  write-once, run-both.
- Rejected: Rust-DYLIB plugins (Rust has no stable ABI - fragile/unsafe; the nomacs/pqiv
  dlopen trap) and a plugin marketplace.

## Key files walked
- DESIGN.md (section 12 added; O-1 palette/keymap; O-9/O-10; decision log). SURVEY.md
  (positioning addendum). ROADMAP.md (rewritten into milestones). No source touched -
  blik-core is still a stub.

## Assumptions + risks (the postmortem ledger)
- Assumed: external hooks limited to file+control (no pixel) is the right Tier-1 boundary.
  Would break if: users demand fast pixel plugins before the WASM tier exists. DESIGN bet:
  cargo-feature modules cover in-process pixel ops for v1; WASM is the post-v1 answer.
- Assumed: planning the plugin SEAM (registry + state surface) day-0 while deferring the
  WASM RUNTIME + web build is the right split. Would break if: the seam design bakes in an
  assumption WASM can't meet. DESIGN bet: keep the state surface data-only + versioned
  (O-9).
- Assumed: the v0.1..post-v1 milestone order matches the owner's priorities. It is a
  wish-list-with-order, not commitments (ROADMAP charter); the owner reorders freely.

## How to verify
- DESIGN section 12 present with the two tiers + WASM + REJECTs; O-1 has the palette/keymap
  decision; O-9/O-10 added; SURVEY has the fork/reuse addendum; ROADMAP has v0.1..post-v1
  milestones. `make ascii-check` clean.

## Open questions
- O-9 (plugin ABI) + O-10 (web build) - both post-v1. Resume the processing + compression
  sweeps next (inform O-2), per "solve these then keep sweeping." Then the v0.1 app build
  plan.
