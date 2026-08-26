# S1 - GUI hot-path: RUN

## Risk this answers
DESIGN D-5: which display stack for blik? Three paths, measured on the SAME single-image hot-path:
- `softbuffer/` - CPU/software (no GPU). blik's `--no-gpu` fallback + the baseline. BUILT.
- `winit_wgpu/` - winit + wgpu, textured quad. (TODO this build.)
- `egui/`       - eframe + egui, vendored eframe 0.36.1 + PR #8398 patch. (TODO this build.)

## MEASURE RELEASE ONLY
egui/wgpu debug builds are ~5x slower per frame (CLAUDE.md / DESIGN D-5a). Always build `--release` and
run the release binary DIRECTLY (not `cargo run`, so the sampled PID is the app).

## Prerequisites
A Wayland session (sway/wlroots). An image to open (e.g. a G80 JPEG in ~/tmp/pics, or the generated
~/tmp/pics/blik_test_4k.png). `swaymsg` for focus assertion.

## Build + run (softbuffer path)
```
cd spikes/gui_hotpath
cargo build --release --manifest-path softbuffer/Cargo.toml
BIN=softbuffer/target/release/blik-s1-softbuffer
IMG=~/tmp/pics/blik_test_4k.png

# interactive sanity: open it, try +/- zoom, arrows pan, [ ] rotate, r reset, q quit
$BIN "$IMG"

# IDLE cpu (reactive: no redraws when nothing changes -> expect ~0%)
./measure.sh -s 8 -f '[app_id="BlikSoftbuffer"]' -- $BIN "$IMG"

# LOAD (sustained frames: --pace free renders continuously with a zoom oscillation)
./measure.sh -s 8 -f '[app_id="BlikSoftbuffer"]' -- $BIN "$IMG" --pace free

# OCCLUDED (parked off-screen -> expect ~0%, no frames)
./measure.sh -s 8 -o -f '[app_id="BlikSoftbuffer"]' -- $BIN "$IMG" --pace free
```
The binary prints `open-to-pixels <ms>` once at startup and a `DIAG fps=.. mean=.. focused=..` line per
second on stderr; measure.sh prints a `RESULT cpu=.. fps=.. rss=.. gpu_busy=..` line.

## Budgets (decide PASS/FAIL per path in RESULTS.md)
- IDLE cpu: ~0% (reactive - a viewer at rest must not burn CPU).
- OCCLUDED cpu: ~0% (proves the eframe #8398 patch on the egui path; trivially true for softbuffer/wgpu).
- LOAD: fps at/near the panel rate with a small ms/frame; zoom/pan smooth, no hitching.
- open-to-pixels: consistent with S2 (decode dominates).
- Record RSS (and gpu_busy for the GPU paths) for the memory/VRAM comparison.

Run all three paths the same way (swap BIN + app_id: BlikSoftbuffer / BlikWgpu / BlikEgui).
