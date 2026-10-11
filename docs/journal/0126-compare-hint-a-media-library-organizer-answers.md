# 0126 - compare's hint above the strips; a media library organizer's answers and kit 0.2.7 applied

- **Date:** 2026-10-11
- **Commits:** this commit
- **Tier:** 1 (a drawing fix and two handoffs applied)
- **Decisions:** D-136 (compare), D-133 (collage), a media library organizer:D-105

> Plain English for an owner who does not read Rust fluently.

## What + why
Your H-52 run of 0.6.27: "the tooltip 'compare: d / Esc closes x swaps' is overlapping the
ACTIVE line". The status line (and the damaged-JPEG line, the marked count, the line at the
bottom centre) are drawn at the window's bottom edge, and compare draws its strips there
too. While comparing, those lines now sit above the strips, and the marked dot sits in the
active pane's corner instead of the window's (that corner belongs to the reference). A
headless shot of the installed 0.6.27 after `d` showed the overlap; the same shot of the fix
shows the hint one line higher. `just compare-test` gained a check for it (36 checks): it
reads 0 light pixels above the strips on 0.6.27 and passes on the fix.

a media library organizer answered blik's handoff the same evening (a media library organizer 284e3f8, its journal 0221, a media library organizer:D-105):
- a media library organizer routes picture-only lists to blik when `blik_bin = "blik"` is set in its config
  (off by default; videos, mixed lists and marker sessions stay on mpv; a blik that does
  not start within 5 s falls back to mpv);
- it sends `osd-overlay 42 none ""` with an empty fourth argument to hide its panel; blik
  accepts that since 0124 (unit test in `crates/blik-core/src/ipc.rs`), so nothing changes
  on either side;
- the collage (T-065): a cursor cell its keys act on, `playlist-pos` = the cursor's picture;
  written into DESIGN 16 and the T-065 row.

bench_kit 0.2.7 (kit D-026, D-027): every chunk now records how many foreign CPU cores were
busy while it ran, and compare lines show a Mann-Whitney `p` from 15 runs a side; both shown,
never deciding. Recording the monitor per run in `bench/bench.py` is optional; it joins T-076.

## Key files walked
- `crates/blik/src/main.rs` - the bottom overlays anchor to `overlay` (the window minus the
  strip while comparing); the marked dot to the active pane.
- `crates/blik/src/compare.rs` - `STRIP_H` shared with main.
- `scripts/compare-test.py` - the hint check.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** one strip height (22 points) covers both strips. **Would break if:** the
  stacked split, where the active strip sits mid-window: the bottom overlays then sit above
  the reference's strip, over the reference picture, as they sit over the picture outside
  compare.

## How to verify
`just compare-test` (36), `just ipc-test` (108), `just test`, clippy both sets; your H-52.
