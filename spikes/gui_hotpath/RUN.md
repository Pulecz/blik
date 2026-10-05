# S1 - GUI hot-path: RUN

## Risk this answers
DESIGN D-5: which display stack for blik? Three paths, measured on the SAME single-image
hot-path:
- `softbuffer/` - CPU/software (no GPU). blik's `--no-gpu` fallback + the baseline. BUILT.
- `winit_wgpu/` - winit + wgpu, textured quad. (TODO this build.)
- `egui/`       - eframe + egui, vendored eframe 0.36.1 + PR #8398 patch. (TODO this build.)

## MEASURE RELEASE ONLY
egui/wgpu debug builds are ~5x slower per frame (CLAUDE.md / DESIGN D-5a). Always build
`--release` and run the release binary DIRECTLY (not `cargo run`, so the sampled PID is the
app).

## Prerequisites
A Wayland session (sway/wlroots). An image to open (e.g. a G80 JPEG in ~/tmp/pics, or the
generated ~/tmp/pics/blik_test_4k.png). `swaymsg` for focus assertion.

## Build + run (softbuffer path)
```
cd spikes/gui_hotpath
cargo build --release --manifest-path softbuffer/Cargo.toml
BIN=softbuffer/target/release/blik-s1-softbuffer
IMG=~/tmp/pics/blik_test_4k.png

# interactive sanity: open it, try +/- zoom, arrows pan, [ ] rotate, r reset, q quit
$BIN "$IMG"

# ZOOM cost (bounded benchmark: N zoom steps, prints scale_ms/present_ms mean-min-max, exits).
# MAXIMIZE the window first for a representative present cost at your resolution.
$BIN "$IMG" --bench 30

# IDLE cpu (reactive: no redraws at rest -> expect ~0%)
./measure.sh -s 8 -f '[app_id="BlikSoftbuffer"]' -- $BIN "$IMG"

# OCCLUDED cpu (parked off-screen -> expect ~0%, no frames)
./measure.sh -s 8 -o -f '[app_id="BlikSoftbuffer"]' -- $BIN "$IMG"
```
The binary prints `open-to-pixels <ms>` once at startup and a `DIAG fps=.. mean=..
focused=..` line per second on stderr; measure.sh prints a `RESULT cpu=.. fps=.. rss=..
gpu_busy=..` line.

## Budgets (decide PASS/FAIL per path in RESULTS.md)
- IDLE cpu: ~0% (reactive - a viewer at rest must not burn CPU).
- OCCLUDED cpu: ~0% (proves the eframe #8398 patch on the egui path; trivially true for
  softbuffer/wgpu).
- ZOOM: scale_ms per step small (< ~16ms for 60Hz-feel while holding zoom); present_ms
  small; pan smooth.
- open-to-pixels: consistent with S2 (decode dominates).
- Record RSS (and gpu_busy for the GPU paths) for the memory/VRAM comparison.

Note: a viewer is REACTIVE - it draws only on input, so there is no "sustained fps". The
interaction cost is the per-zoom-step scale_ms/present_ms from `--bench`; idle and occluded
must be ~0% CPU.

## egui path (needs the vendored eframe; gitignored)
The egui spike patches to `vendor/eframe` (eframe 0.36.1 + egui PR #8398). It is gitignored,
so copy it back first:
```
cp -r ../../../../music_player/vendor/eframe ../../vendor/eframe   # from spikes/gui_hotpath/egui/, adjust as needed
cargo build --release --manifest-path egui/Cargo.toml
EBIN=egui/target/release/blik-s1-egui
$EBIN "$IMG" --bench 30                                  # zoom cost: ~0.1ms/frame flat (GPU transform)
./measure.sh -s 5    -f '[app_id="BlikEgui"]' -- $EBIN "$IMG"   # idle ~0%
./measure.sh -s 5 -o -f '[app_id="BlikEgui"]' -- $EBIN "$IMG"   # occluded ~0% (proves the #8398 patch)
```
Measured verdict (provisional): egui primary, softbuffer `--no-gpu` fallback. See
RESULTS.md.

Run all three paths the same way (swap BIN + app_id: BlikSoftbuffer / BlikWgpu / BlikEgui).
