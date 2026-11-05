# 0220 - What one shift+l costs, key to screen (T-167, B-43)

- **Date:** 2026-11-05
- **Commits:** (this commit)
- **Tier:** 2 (a new bench measurement)
- **Decisions:** D-167 (WASM plugins), D-221 (the LUT's data block); T-166 is journal 0217
- **Done when:** headless, public-camera, 10 warm runs each of 0.6.55 and HEAD (T-166); its B-n
  row.

> Plain English for an owner who does not read Rust fluently.

## What + why
H-90's answer on shift+l was "not super fast, but quick enough, case for bench anyway". That
test opened a folder with one photo, the case T-166 fixed (journal 0217): the LUT went onto the
17.7 MP full decode, 579 ms. This row measures the press from outside, as the owner sees it:
`bench.py --lut` (blik only, the kit's headless rig) writes an inverting 17-point LUT into the
run's config, presses shift+l on the fit copy and waits for the probe square to change; then
turns it off, presses `=` once (the full decode loads), presses shift+l again and waits again.
Next to each it reads blik's own `lut NAME WxH MS ms` lines: one per picture the LUT was put on.

## Measured (B-43; desktop headless, public-camera, 10 warm runs each)
Medians of 10 (min - max); "plugin" is blik's own `lut` stamp, the LUT's work on that picture.

| | 0.6.55 (`/usr/bin/blik`) | HEAD (T-166, T-092) |
|---|---|---|
| fit copy (1888 x 1416), key to screen | 109.4 (105.8-115.6) | 106.4 (100.3-110.4) |
| fit copy, plugin | 93.2 (92.1-96.3) | 92.1 (91.4-92.5) |
| zoomed once, key to screen | 94.4 (91.5-101.0) | 96.2 (93.2-101.0) |
| zoomed: the fit copy first, plugin | 79.3 (78.1-82.2) | 79.2 (77.6-80.4) |
| zoomed: the full decode (4864 x 3648), plugin | 519.4 (517.5-524.8) | 518.2 (515.1-535.2) |

- The two builds are the same here, as they should be: public-camera has ten photos, and T-166
  changed only a folder with one (there 0.6.55 put the LUT on the full decode at once, 578.7 ms;
  HEAD 83-96 ms, journal 0217, single runs).
- About 15 ms of the key to screen is the key, the upload and a frame; the rest is the plugin's
  ~92 ms for 2.7 MP, about 34 ns a pixel through WASM. H-90's "not super fast, but quick
  enough" was the one-photo folder (579 ms); 0.6.56 brings that case to this cost (H-92 asks
  the owner again).
- Zoomed in, the screen changes at the fit copy's cost (96 ms) and the full-size LUT follows half
  a second later (518 ms after the key): the owner sees the colours at once, the detail sharpens
  after.
- Run conditions: desktop headless, load1 1.82 at the HEAD batch's start (heal and another
  session's job paused by the owner; the ds FUSE thread's 1.0 remains), gpu busy 0.15, no foreign
  GPU load, sandbox drift 0. CSVs `bench/results/2026-11-05-desktop-public-camera-headless-
  t167-{0655,head}.csv`.

## Concepts explained
- **Two stamps after one zoomed press.** Zoomed in, blik first puts the LUT on the copy it
  already has (the screen-size one) and shows it at once; the full decode then lands and gets the
  LUT again. The screen therefore changes once at fit cost, and sharpens half a second later.
- **Key to screen vs blik's stamp.** The stamp is the plugin's own time (copying the picture into
  WASM, the lookup, copying it back); key to screen adds the key's way in, the upload and one
  frame of the compositor.

## Key files walked
- `bench/bench.py` - `run_lut`, `lut_stamps`, `key_to_change` (run_zoom now uses it too).
- `bench/README.md` - the `--lut` paragraph.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** an inverting LUT costs what any 17-point LUT costs (the lookup does the same work
  for every table). **Would break if:** blik learns to skip work for an identity-like table.
- **Assumed:** headless numbers stand for the screen's (bench_kit:D-040: headless numbers stand
  in for blik's timers, never screen times). **Would break if:** the owner's screen shows a
  different cost; then a DP-1 chunk on the owner's go.

## How to verify
- `BLIK_BIN=target/release/blik python -I bench/bench.py --rig headless --viewers blik --set
  public-camera --lut --runs 10 --tag t167-head`.

## Open questions
- A faster LUT (about 34 ns a pixel today) is not asked for: the owner called it quick enough.
  If it is, the plugin's per-pixel work (trilinear lookup in f32) is where it goes, not the
  copy in and out.
