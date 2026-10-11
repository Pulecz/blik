# parity - verdicts

bench_kit O-1: each DP-1 chunk and its headless twin take the same args; open_ncc_fit (the headless capture is cleaner) and idle_vram_dev_delta (DP-1's VRAM holds the display's buffers) are shown, never flagged

- 2026-10-11 06:29 p-rel: done in 5.0 min (2026-10-11-desktop-parity-p-rel.csv)
- 2026-10-11 06:34 hl-p-rel: done in 5.0 min (2026-10-11-desktop-headless-parity-hl-p-rel.csv)
- 2026-10-11 06:47 p-g80: done in 13.2 min (2026-10-11-desktop-parity-p-g80.csv)
- 2026-10-11 07:03 hl-p-g80: done in 16.1 min (2026-10-11-desktop-headless-parity-hl-p-g80.csv)
- 2026-10-11 07:03 p-gallery: done in 0.6 min (2026-10-11-desktop-parity-p-gallery.csv)
- 2026-10-11 07:04 hl-p-gallery: done in 1.0 min (2026-10-11-desktop-headless-parity-hl-p-gallery.csv)
- 2026-10-11 07:04 parity-rel: FAIL - 11 flagged, 37 rows comparable (p-rel vs hl-p-rel)

```
A: 2026-10-11-desktop-parity-p-rel.csv
B: 2026-10-11-desktop-headless-parity-hl-p-rel.csv
threshold: over max(5 %, 3 ms) for ms metrics, 5 % otherwise, AND over the larger IQR (else `iqr`); flagged only with n >= 5 both sides; deterministic metrics: any difference; tolerance metrics: every value within the bar of every other (D-019)
never flagged (--skip): idle_vram_dev_delta, open_ncc_fit

n<5 blik_decode_ms     blik      first-run    A     73.7 (iqr    0.0, p95     73.7, n  1) B     72.5 (iqr    0.0, p95     72.5, n  1)     -1.2   -1.6 %
     blik_decode_ms     blik      warm         A     72.3 (iqr    0.4, p95     73.0, n 15) B     72.3 (iqr    0.5, p95     72.8, n 15)     +0.0   +0.0 %
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %
n<5 blik_t_app_new     blik      first-run    A     42.0 (iqr    0.0, p95     42.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -5.0  -11.9 %
     blik_t_app_new     blik      warm         A     40.0 (iqr    1.0, p95     41.0, n 15) B     38.0 (iqr    0.0, p95     39.0, n 15)     -2.0   -5.0 %
n<5 blik_t_egui_winit  blik      first-run    A     42.0 (iqr    0.0, p95     42.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -5.0  -11.9 %
     blik_t_egui_winit  blik      warm         A     40.0 (iqr    1.0, p95     41.0, n 15) B     38.0 (iqr    0.0, p95     39.0, n 15)     -2.0   -5.0 %
n<5 blik_t_event_loop  blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     blik_t_event_loop  blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %
n<5 blik_t_first_frame blik      first-run    A     44.0 (iqr    0.0, p95     44.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     -6.0  -13.6 %
     blik_t_first_frame blik      warm         A     41.0 (iqr    1.0, p95     44.0, n 15) B     40.0 (iqr    1.0, p95     40.0, n 15)     -1.0   -2.4 %
n<5 blik_t_integration blik      first-run    A     42.0 (iqr    0.0, p95     42.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -5.0  -11.9 %
     blik_t_integration blik      warm         A     39.0 (iqr    1.0, p95     41.0, n 15) B     38.0 (iqr    0.0, p95     39.0, n 15)     -1.0   -2.6 %
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %
n<5 blik_t_wgpu_device blik      first-run    A     41.0 (iqr    0.0, p95     41.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -4.0   -9.8 %
     blik_t_wgpu_device blik      warm         A     39.0 (iqr    1.0, p95     41.0, n 15) B     38.0 (iqr    1.0, p95     38.0, n 15)     -1.0   -2.6 %
n<5 blik_t_wgpu_instance blik      first-run    A     30.0 (iqr    0.0, p95     30.0, n  1) B     26.0 (iqr    0.0, p95     26.0, n  1)     -4.0  -13.3 %
     blik_t_wgpu_instance blik      warm         A     27.0 (iqr    0.0, p95     28.0, n 15) B     27.0 (iqr    1.0, p95     27.0, n 15)     +0.0   +0.0 %
n<5 blik_t_window      blik      first-run    A      2.0 (iqr    0.0, p95      2.0, n  1) B      2.0 (iqr    0.0, p95      2.0, n  1)     +0.0   +0.0 %
     blik_t_window      blik      warm         A      2.0 (iqr    0.0, p95      2.0, n 15) B      2.0 (iqr    0.0, p95      2.0, n 15)     +0.0   +0.0 %
n<5 blik_upload_ms     blik      first-run    A      9.5 (iqr    0.0, p95      9.5, n  1) B      8.6 (iqr    0.0, p95      8.6, n  1)     -0.9   -9.5 %
     blik_upload_ms     blik      warm         A      8.6 (iqr    0.7, p95      9.6, n 15) B      8.8 (iqr    0.6, p95     10.5, n 15)     +0.2   +2.3 %
     idle_cpu           blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
     idle_cpu           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
     idle_cpu           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
     idle_gtt           blik      warm         A   4104.0 (iqr    0.0, p95   4104.0, n  5) B   4104.0 (iqr    0.0, p95   4104.0, n  5)     +0.0   +0.0 %
     idle_gtt           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
     idle_gtt           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
     idle_rss           blik      warm         A 273716.0 (iqr   60.0, p95 273824.0, n  5) B 278588.0 (iqr 1212.0, p95 278752.0, n  5)  +4872.0   +1.8 %
     idle_rss           qview     warm         A 425672.0 (iqr 18568.0, p95 444372.0, n  5) B 427072.0 (iqr 18924.0, p95 446292.0, n  5)  +1400.0   +0.3 %
FLAG idle_rss           swayimg   warm         A 192632.0 (iqr  132.0, p95 192764.0, n  5) B 218532.0 (iqr  248.0, p95 218816.0, n  5)  +25900.0  +13.4 %
     idle_vram          blik      warm         A 140716.0 (iqr    0.0, p95 140716.0, n  5) B 147632.0 (iqr 3940.0, p95 147632.0, n  5)  +6916.0   +4.9 %
     idle_vram          qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
     idle_vram          swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
skip idle_vram_dev_delta blik      warm         A  68406.0 (iqr 140756.0, p95 140756.0, n 10) B  49872.0 (iqr 103680.0, p95 103696.0, n 10)  -18534.0  -27.1 %
skip idle_vram_dev_delta qview     warm         A   9510.0 (iqr 19020.0, p95  19020.0, n 10) B  11596.0 (iqr 23212.0, p95  23216.0, n 10)  +2086.0  +21.9 %
skip idle_vram_dev_delta swayimg   warm         A   9520.0 (iqr 19040.0, p95  19040.0, n 10) B      0.0 (iqr    0.0, p95      8.0, n 10)  -9520.0 -100.0 %
n<5 next_t_image       blik      first-run    A     41.3 (iqr    0.0, p95     41.3, n  1) B     24.2 (iqr    0.0, p95     24.2, n  1)    -17.1  -41.4 %
FLAG next_t_image       blik      warm         A     37.7 (iqr    3.5, p95     39.5, n 15) B     21.9 (iqr    1.6, p95     22.5, n 15)    -15.8  -41.9 %
n<5 next_t_image       qview     first-run    A     39.1 (iqr    0.0, p95     39.1, n  1) B     26.6 (iqr    0.0, p95     26.6, n  1)    -12.5  -32.0 %
FLAG next_t_image       qview     warm         A     36.8 (iqr    1.9, p95     37.9, n 15) B     27.9 (iqr    2.3, p95     31.1, n 15)     -8.9  -24.2 %
n<5 next_t_image       swayimg   first-run    A     49.4 (iqr    0.0, p95     49.4, n  1) B     36.9 (iqr    0.0, p95     36.9, n  1)    -12.5  -25.3 %
FLAG next_t_image       swayimg   warm         A     49.2 (iqr    4.1, p95     50.6, n 15) B     42.6 (iqr    3.2, p95     45.2, n 15)     -6.6  -13.4 %
skip open_ncc_fit       blik      first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
skip open_ncc_fit       blik      warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.1  +11.1 %
skip open_ncc_fit       qview     first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
skip open_ncc_fit       qview     warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.1  +11.1 %
skip open_ncc_fit       swayimg   first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
skip open_ncc_fit       swayimg   warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.1  +11.1 %
n<5 open_t_change      blik      first-run    A     75.5 (iqr    0.0, p95     75.5, n  1) B     53.8 (iqr    0.0, p95     53.8, n  1)    -21.7  -28.7 %
FLAG open_t_change      blik      warm         A     65.2 (iqr    3.1, p95     70.2, n 15) B     55.7 (iqr    1.5, p95     57.3, n 15)     -9.5  -14.6 %
n<5 open_t_change      qview     first-run    A     57.8 (iqr    0.0, p95     57.8, n  1) B     48.8 (iqr    0.0, p95     48.8, n  1)     -9.0  -15.6 %
FLAG open_t_change      qview     warm         A     56.4 (iqr    5.8, p95     59.8, n 15) B     47.4 (iqr    4.1, p95     48.8, n 15)     -9.0  -16.0 %
n<5 open_t_change      swayimg   first-run    A    140.0 (iqr    0.0, p95    140.0, n  1) B    144.5 (iqr    0.0, p95    144.5, n  1)     +4.5   +3.2 %
     open_t_change      swayimg   warm         A    140.1 (iqr    3.4, p95    144.1, n 15) B    139.3 (iqr    4.7, p95    148.3, n 15)     -0.8   -0.6 %
n<5 open_t_image       blik      first-run    A    160.7 (iqr    0.0, p95    160.7, n  1) B    146.9 (iqr    0.0, p95    146.9, n  1)    -13.8   -8.6 %
FLAG open_t_image       blik      warm         A    159.8 (iqr    7.5, p95    167.1, n 15) B    148.1 (iqr    1.8, p95    150.8, n 15)    -11.7   -7.3 %
n<5 open_t_image       qview     first-run    A    115.4 (iqr    0.0, p95    115.4, n  1) B    109.3 (iqr    0.0, p95    109.3, n  1)     -6.1   -5.3 %
FLAG open_t_image       qview     warm         A    118.5 (iqr    1.3, p95    121.9, n 15) B    112.2 (iqr    1.1, p95    114.0, n 15)     -6.3   -5.3 %
n<5 open_t_image       swayimg   first-run    A    151.2 (iqr    0.0, p95    151.2, n  1) B    153.8 (iqr    0.0, p95    153.8, n  1)     +2.6   +1.7 %
     open_t_image       swayimg   warm         A    152.3 (iqr    2.1, p95    157.5, n 15) B    148.0 (iqr    3.1, p95    157.0, n 15)     -4.3   -2.8 %
n<5 open_t_map         blik      first-run    A     64.3 (iqr    0.0, p95     64.3, n  1) B     48.4 (iqr    0.0, p95     48.4, n  1)    -15.9  -24.7 %
iqr  open_t_map         blik      warm         A     54.6 (iqr    0.6, p95     63.6, n 15) B     51.4 (iqr    4.2, p95     52.4, n 15)     -3.2   -5.9 %
n<5 open_t_map         qview     first-run    A     51.1 (iqr    0.0, p95     51.1, n  1) B     34.4 (iqr    0.0, p95     34.4, n  1)    -16.7  -32.7 %
FLAG open_t_map         qview     warm         A     50.2 (iqr   10.6, p95     53.0, n 15) B     34.1 (iqr    0.4, p95     34.4, n 15)    -16.1  -32.1 %
n<5 open_t_map         swayimg   first-run    A    107.7 (iqr    0.0, p95    107.7, n  1) B    113.8 (iqr    0.0, p95    113.8, n  1)     +6.1   +5.7 %
FLAG open_t_map         swayimg   warm         A    111.5 (iqr    5.3, p95    118.1, n 15) B    104.7 (iqr    1.2, p95    113.9, n 15)     -6.8   -6.1 %
n<5 probe_delta_internal blik      first-run    A     27.0 (iqr    0.0, p95     27.0, n  1) B     22.0 (iqr    0.0, p95     22.0, n  1)     -5.0  -18.5 %
FLAG probe_delta_internal blik      warm         A     30.7 (iqr    7.4, p95     39.1, n 15) B     22.1 (iqr    0.6, p95     24.0, n 15)     -8.6  -28.0 %

controls (qview, swayimg):
  control drift idle_cpu: +0.0 %, +0.0 %
  control drift idle_gtt: +0.0 %, +0.0 %
  control drift idle_rss: +0.3 %, +13.4 %
  control drift idle_vram: +0.0 %, +0.0 %
  control drift idle_vram_dev_delta: +21.9 %, -100.0 %
  control drift next_t_image: -24.2 %, -13.4 %
  control drift open_ncc_fit: +11.1 %, +11.1 %
  control drift open_t_change: -16.0 %, -0.6 %
  control drift open_t_image: -5.3 %, -2.8 %
  control drift open_t_map: -32.1 %, -6.1 %

rig differences (manifests):
  graphics.open_windows.by_app_id.editor: 1  ->  -
  graphics.open_windows.by_app_id.foot: 59  ->  -
  graphics.open_windows.count: 60  ->  0
  graphics.outputs: [{"name": "DP-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Philips Consumer Electronics Company 34M2C6500"}, {"name": "HDMI-A-1", "active": false, "mode": null, "scale": null, "adaptive_sync": null, "make_model": "HLT hotlotus2456"}]  ->  [{"name": "HEADLESS-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Unknown Unknown"}]
  rig.bench_kit: -  ->  0.2.5 (v0.2.5-5-g46c5f76)
  rig.kind: display  ->  headless
  rig.mode: -  ->  3440x1440@175Hz
  rig.render_node: -  ->  /dev/dri/renderD128
  rig.renderer: -  ->  gles2
  rig.reserved_top_bottom: -  ->  [0, 24]
  rig.swaysock: -  ->  /tmp/bench-kit-blik-1000/sway-ipc.1000.238757.sock
  rig.wayland: -  ->  wayland-1
  rig.x11: -  ->  :1

37 of 71 rows comparable (n >= 5 both sides)
11 flagged -> FAIL
```

- 2026-10-11 07:04 parity-g80: FAIL - 33 flagged, 60 rows comparable (p-g80 vs hl-p-g80)

```
A: 2026-10-11-desktop-parity-p-g80.csv
B: 2026-10-11-desktop-headless-parity-hl-p-g80.csv
threshold: over max(5 %, 3 ms) for ms metrics, 5 % otherwise, AND over the larger IQR (else `iqr`); flagged only with n >= 5 both sides; deterministic metrics: any difference; tolerance metrics: every value within the bar of every other (D-019)
never flagged (--skip): idle_vram_dev_delta, open_ncc_fit

n<5 blik_decode_ms     blik      first-run    A     72.1 (iqr    0.0, p95     72.1, n  1) B     72.7 (iqr    0.0, p95     72.7, n  1)     +0.6   +0.8 %
     blik_decode_ms     blik      warm         A     72.8 (iqr    1.3, p95     76.9, n 20) B     72.6 (iqr    0.5, p95     73.2, n 20)     -0.2   -0.3 %
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 20) B      0.0 (iqr    0.0, p95      0.0, n 20)     +0.0   +0.0 %
n<5 blik_t_app_new     blik      first-run    A     37.0 (iqr    0.0, p95     37.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     +1.0   +2.7 %
     blik_t_app_new     blik      warm         A     40.0 (iqr    2.0, p95     41.0, n 20) B     38.5 (iqr    1.0, p95     40.0, n 20)     -1.5   -3.8 %
n<5 blik_t_egui_winit  blik      first-run    A     37.0 (iqr    0.0, p95     37.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     +1.0   +2.7 %
     blik_t_egui_winit  blik      warm         A     40.0 (iqr    2.0, p95     41.0, n 20) B     38.5 (iqr    1.0, p95     40.0, n 20)     -1.5   -3.8 %
n<5 blik_t_event_loop  blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     blik_t_event_loop  blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 20) B      1.0 (iqr    0.0, p95      1.0, n 20)     +0.0   +0.0 %
n<5 blik_t_first_frame blik      first-run    A     39.0 (iqr    0.0, p95     39.0, n  1) B     39.0 (iqr    0.0, p95     39.0, n  1)     +0.0   +0.0 %
     blik_t_first_frame blik      warm         A     41.0 (iqr    1.0, p95     45.0, n 20) B     40.0 (iqr    1.0, p95     43.0, n 20)     -1.0   -2.4 %
n<5 blik_t_integration blik      first-run    A     37.0 (iqr    0.0, p95     37.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     +1.0   +2.7 %
     blik_t_integration blik      warm         A     39.5 (iqr    1.0, p95     41.0, n 20) B     38.0 (iqr    1.0, p95     40.0, n 20)     -1.5   -3.8 %
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 20) B      0.0 (iqr    0.0, p95      0.0, n 20)     +0.0   +0.0 %
n<5 blik_t_wgpu_device blik      first-run    A     36.0 (iqr    0.0, p95     36.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     +1.0   +2.8 %
     blik_t_wgpu_device blik      warm         A     39.0 (iqr    2.0, p95     41.0, n 20) B     38.0 (iqr    1.0, p95     40.0, n 20)     -1.0   -2.6 %
n<5 blik_t_wgpu_instance blik      first-run    A     25.0 (iqr    0.0, p95     25.0, n  1) B     26.0 (iqr    0.0, p95     26.0, n  1)     +1.0   +4.0 %
     blik_t_wgpu_instance blik      warm         A     27.0 (iqr    1.0, p95     29.0, n 20) B     27.0 (iqr    0.0, p95     28.0, n 20)     +0.0   +0.0 %
n<5 blik_t_window      blik      first-run    A      2.0 (iqr    0.0, p95      2.0, n  1) B      2.0 (iqr    0.0, p95      2.0, n  1)     +0.0   +0.0 %
     blik_t_window      blik      warm         A      2.0 (iqr    0.0, p95      2.0, n 20) B      2.0 (iqr    0.0, p95      2.0, n 20)     +0.0   +0.0 %
n<5 blik_upload_ms     blik      first-run    A      9.0 (iqr    0.0, p95      9.0, n  1) B     10.1 (iqr    0.0, p95     10.1, n  1)     +1.1  +12.2 %
     blik_upload_ms     blik      warm         A      9.0 (iqr    0.5, p95     10.5, n 20) B      9.1 (iqr    1.2, p95     10.8, n 20)     +0.1   +0.6 %
n<5 next_t_image       blik      first-run    A     36.2 (iqr    0.0, p95     36.2, n  1) B     20.6 (iqr    0.0, p95     20.6, n  1)    -15.6  -43.1 %
FLAG next_t_image       blik      warm         A     35.9 (iqr    2.2, p95     38.6, n 20) B     22.0 (iqr    1.2, p95     25.1, n 20)    -13.9  -38.7 %
n<5 next_t_image       feh       first-run    A    150.7 (iqr    0.0, p95    150.7, n  1) B    143.8 (iqr    0.0, p95    143.8, n  1)     -6.9   -4.6 %
     next_t_image       feh       warm         A    147.6 (iqr    2.7, p95    151.2, n 20) B    141.8 (iqr    3.1, p95    144.5, n 20)     -5.8   -3.9 %
n<5 next_t_image       geeqie    first-run    A     85.2 (iqr    0.0, p95     85.2, n  1) B     74.7 (iqr    0.0, p95     74.7, n  1)    -10.5  -12.3 %
FLAG next_t_image       geeqie    warm         A     84.8 (iqr    1.1, p95     87.3, n 20) B     78.0 (iqr    4.6, p95     82.4, n 20)     -6.8   -8.1 %
n<5 next_t_image       imv       first-run    A     76.3 (iqr    0.0, p95     76.3, n  1) B     63.6 (iqr    0.0, p95     63.6, n  1)    -12.7  -16.6 %
FLAG next_t_image       imv       warm         A     73.9 (iqr    2.8, p95     77.0, n 20) B     66.2 (iqr    3.7, p95     72.0, n 20)     -7.7  -10.4 %
n<5 next_t_image       loupe     first-run    A     40.6 (iqr    0.0, p95     40.6, n  1) B     25.8 (iqr    0.0, p95     25.8, n  1)    -14.8  -36.5 %
FLAG next_t_image       loupe     warm         A     40.1 (iqr    3.5, p95     42.8, n 20) B     26.1 (iqr    1.6, p95     29.4, n 20)    -14.0  -35.0 %
n<5 next_t_image       nomacs    first-run    A     45.3 (iqr    0.0, p95     45.3, n  1) B     37.3 (iqr    0.0, p95     37.3, n  1)     -8.0  -17.7 %
FLAG next_t_image       nomacs    warm         A     47.5 (iqr    2.1, p95     50.0, n 20) B     38.8 (iqr    2.8, p95     43.7, n 20)     -8.7  -18.3 %
n<5 next_t_image       nsxiv     first-run    A    127.8 (iqr    0.0, p95    127.8, n  1) B    102.7 (iqr    0.0, p95    102.7, n  1)    -25.1  -19.6 %
     next_t_image       nsxiv     warm         A    107.9 (iqr    3.1, p95    113.5, n 19) B    102.7 (iqr    5.4, p95    106.1, n 20)     -5.2   -4.8 %
n<5 next_t_image       oculante  first-run    A     98.7 (iqr    0.0, p95     98.7, n  1) B     79.9 (iqr    0.0, p95     79.9, n  1)    -18.8  -19.0 %
FLAG next_t_image       oculante  warm         A     98.7 (iqr    6.0, p95    109.5, n 20) B     81.4 (iqr    3.9, p95     90.1, n 20)    -17.3  -17.5 %
  next_t_image       pqiv      first-run    only on side A
  next_t_image       pqiv      warm         only on side A
n<5 next_t_image       qview     first-run    A     36.1 (iqr    0.0, p95     36.1, n  1) B     29.1 (iqr    0.0, p95     29.1, n  1)     -7.0  -19.4 %
FLAG next_t_image       qview     warm         A     37.5 (iqr    1.2, p95     39.3, n 20) B     27.0 (iqr    2.6, p95     31.3, n 20)    -10.5  -28.0 %
n<5 next_t_image       swayimg   first-run    A     52.0 (iqr    0.0, p95     52.0, n  1) B     39.9 (iqr    0.0, p95     39.9, n  1)    -12.1  -23.3 %
FLAG next_t_image       swayimg   warm         A     48.5 (iqr    2.9, p95     51.0, n 20) B     41.0 (iqr    3.1, p95     45.8, n 20)     -7.5  -15.4 %
n<5 next_t_image       xnviewmp  first-run    A    104.5 (iqr    0.0, p95    104.5, n  1) B     92.3 (iqr    0.0, p95     92.3, n  1)    -12.2  -11.7 %
FLAG next_t_image       xnviewmp  warm         A    104.2 (iqr    3.4, p95    106.8, n 20) B     87.8 (iqr    2.4, p95     92.4, n 20)    -16.4  -15.7 %
skip open_ncc_fit       blik      first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
skip open_ncc_fit       blik      warm         A      0.9 (iqr    0.0, p95      0.9, n 20) B      1.0 (iqr    0.0, p95      1.0, n 20)     +0.1  +11.1 %
skip open_ncc_fit       feh       first-run    A      0.1 (iqr    0.0, p95      0.1, n  1) B     -0.0 (iqr    0.0, p95     -0.0, n  1)     -0.1 -100.0 %
skip open_ncc_fit       feh       warm         A      0.1 (iqr    0.0, p95      0.9, n 20) B     -0.0 (iqr    0.0, p95     -0.0, n 20)     -0.1 -100.0 %
skip open_ncc_fit       geeqie    first-run    A      0.4 (iqr    0.0, p95      0.4, n  1) B      0.4 (iqr    0.0, p95      0.4, n  1)     +0.0   +0.0 %
skip open_ncc_fit       geeqie    warm         A      0.4 (iqr    0.0, p95      0.5, n 20) B      0.4 (iqr    0.0, p95      0.4, n 20)     +0.0   +0.0 %
skip open_ncc_fit       imv       first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
skip open_ncc_fit       imv       warm         A      0.9 (iqr    0.0, p95      0.9, n 20) B      1.0 (iqr    0.0, p95      1.0, n 20)     +0.1  +11.1 %
skip open_ncc_fit       loupe     first-run    A      0.5 (iqr    0.0, p95      0.5, n  1) B      0.8 (iqr    0.0, p95      0.8, n  1)     +0.3  +60.0 %
skip open_ncc_fit       loupe     warm         A      0.5 (iqr    0.0, p95      0.5, n 20) B      0.8 (iqr    0.0, p95      0.8, n 20)     +0.3  +60.0 %
skip open_ncc_fit       nomacs    first-run    A      0.4 (iqr    0.0, p95      0.4, n  1) B      0.7 (iqr    0.0, p95      0.7, n  1)     +0.3  +75.0 %
skip open_ncc_fit       nomacs    warm         A      0.4 (iqr    0.0, p95      0.4, n 20) B      0.7 (iqr    0.0, p95      0.7, n 20)     +0.3  +75.0 %
skip open_ncc_fit       nsxiv     first-run    A      0.7 (iqr    0.0, p95      0.7, n  1) B      0.3 (iqr    0.0, p95      0.3, n  1)     -0.4  -57.1 %
skip open_ncc_fit       nsxiv     warm         A      0.7 (iqr    0.0, p95      0.7, n 19) B      0.3 (iqr    0.0, p95      0.3, n 20)     -0.4  -57.1 %
skip open_ncc_fit       oculante  first-run    A      0.6 (iqr    0.0, p95      0.6, n  1) B      0.8 (iqr    0.0, p95      0.8, n  1)     +0.2  +33.3 %
skip open_ncc_fit       oculante  warm         A      0.6 (iqr    0.0, p95      0.6, n 20) B      0.8 (iqr    0.0, p95      0.8, n 20)     +0.2  +33.3 %
skip open_ncc_fit       pqiv      first-run    A      0.3 (iqr    0.0, p95      0.3, n  1) B      0.4 (iqr    0.0, p95      0.4, n  1)     +0.1  +33.3 %
skip open_ncc_fit       pqiv      warm         A      0.3 (iqr    0.0, p95      0.3, n 20) B      0.4 (iqr    0.0, p95      0.4, n 20)     +0.1  +33.3 %
skip open_ncc_fit       qview     first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
skip open_ncc_fit       qview     warm         A      0.9 (iqr    0.0, p95      0.9, n 20) B      1.0 (iqr    0.0, p95      1.0, n 20)     +0.1  +11.1 %
skip open_ncc_fit       swayimg   first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
skip open_ncc_fit       swayimg   warm         A      0.9 (iqr    0.0, p95      0.9, n 20) B      1.0 (iqr    0.0, p95      1.0, n 20)     +0.1  +11.1 %
skip open_ncc_fit       xnviewmp  first-run    A      0.7 (iqr    0.0, p95      0.7, n  1) B      0.7 (iqr    0.0, p95      0.7, n  1)     +0.0   +0.0 %
skip open_ncc_fit       xnviewmp  warm         A      0.7 (iqr    0.0, p95      0.7, n 20) B      0.7 (iqr    0.0, p95      0.7, n 20)     +0.0   +0.0 %
n<5 open_t_change      blik      first-run    A     65.3 (iqr    0.0, p95     65.3, n  1) B     54.6 (iqr    0.0, p95     54.6, n  1)    -10.7  -16.4 %
FLAG open_t_change      blik      warm         A     65.2 (iqr    5.0, p95     99.7, n 20) B     56.2 (iqr    1.0, p95     58.7, n 20)     -9.0  -13.8 %
n<5 open_t_change      feh       first-run    A    127.0 (iqr    0.0, p95    127.0, n  1) B    163.2 (iqr    0.0, p95    163.2, n  1)    +36.2  +28.5 %
FLAG open_t_change      feh       warm         A    126.0 (iqr    1.8, p95    133.7, n 20) B    154.3 (iqr    1.0, p95    155.6, n 20)    +28.3  +22.5 %
n<5 open_t_change      geeqie    first-run    A    305.8 (iqr    0.0, p95    305.8, n  1) B    275.5 (iqr    0.0, p95    275.5, n  1)    -30.3   -9.9 %
FLAG open_t_change      geeqie    warm         A    306.4 (iqr    7.9, p95    487.1, n 20) B    278.1 (iqr    7.8, p95    286.3, n 20)    -28.2   -9.2 %
n<5 open_t_change      imv       first-run    A     52.9 (iqr    0.0, p95     52.9, n  1) B    100.4 (iqr    0.0, p95    100.4, n  1)    +47.5  +89.8 %
FLAG open_t_change      imv       warm         A     57.9 (iqr    1.7, p95     60.3, n 20) B    101.2 (iqr    2.8, p95    104.1, n 20)    +43.4  +74.9 %
n<5 open_t_change      loupe     first-run    A    178.8 (iqr    0.0, p95    178.8, n  1) B    163.1 (iqr    0.0, p95    163.1, n  1)    -15.7   -8.8 %
     open_t_change      loupe     warm         A    168.3 (iqr    8.6, p95    185.3, n 20) B    162.6 (iqr    1.7, p95    167.3, n 20)     -5.8   -3.4 %
n<5 open_t_change      nomacs    first-run    A     86.3 (iqr    0.0, p95     86.3, n  1) B     82.3 (iqr    0.0, p95     82.3, n  1)     -4.0   -4.6 %
iqr  open_t_change      nomacs    warm         A     88.0 (iqr    5.3, p95     96.5, n 20) B     83.0 (iqr    1.1, p95     90.3, n 20)     -5.0   -5.6 %
n<5 open_t_change      nsxiv     first-run    A    101.4 (iqr    0.0, p95    101.4, n  1) B     84.9 (iqr    0.0, p95     84.9, n  1)    -16.5  -16.3 %
FLAG open_t_change      nsxiv     warm         A     95.4 (iqr    4.3, p95    104.4, n 19) B     85.2 (iqr    1.1, p95     86.5, n 20)    -10.2  -10.7 %
n<5 open_t_change      oculante  first-run    A     71.2 (iqr    0.0, p95     71.2, n  1) B     61.9 (iqr    0.0, p95     61.9, n  1)     -9.3  -13.1 %
FLAG open_t_change      oculante  warm         A     72.3 (iqr    1.6, p95     76.1, n 20) B     63.8 (iqr    1.0, p95     66.7, n 20)     -8.5  -11.7 %
n<5 open_t_change      pqiv      first-run    A    207.1 (iqr    0.0, p95    207.1, n  1) B    276.8 (iqr    0.0, p95    276.8, n  1)    +69.7  +33.7 %
FLAG open_t_change      pqiv      warm         A    192.9 (iqr    3.0, p95    377.4, n 20) B    269.8 (iqr    4.2, p95    277.2, n 20)    +76.9  +39.9 %
n<5 open_t_change      qview     first-run    A     58.4 (iqr    0.0, p95     58.4, n  1) B     48.0 (iqr    0.0, p95     48.0, n  1)    -10.4  -17.8 %
FLAG open_t_change      qview     warm         A     54.5 (iqr    5.2, p95     58.8, n 20) B     42.0 (iqr    6.6, p95     48.8, n 20)    -12.5  -22.9 %
n<5 open_t_change      swayimg   first-run    A    137.2 (iqr    0.0, p95    137.2, n  1) B    144.4 (iqr    0.0, p95    144.4, n  1)     +7.2   +5.2 %
     open_t_change      swayimg   warm         A    140.2 (iqr    8.0, p95    146.7, n 20) B    140.7 (iqr    3.3, p95    145.9, n 20)     +0.5   +0.3 %
n<5 open_t_change      xnviewmp  first-run    A    240.4 (iqr    0.0, p95    240.4, n  1) B    173.8 (iqr    0.0, p95    173.8, n  1)    -66.6  -27.7 %
     open_t_change      xnviewmp  warm         A    174.7 (iqr    3.3, p95    177.0, n 20) B    173.9 (iqr    4.1, p95    176.0, n 20)     -0.8   -0.4 %
n<5 open_t_image       blik      first-run    A    158.5 (iqr    0.0, p95    158.5, n  1) B    147.8 (iqr    0.0, p95    147.8, n  1)    -10.7   -6.8 %
FLAG open_t_image       blik      warm         A    162.0 (iqr   11.3, p95    240.6, n 20) B    148.6 (iqr    1.9, p95    152.9, n 20)    -13.4   -8.2 %
n<5 open_t_image       feh       first-run    A    142.2 (iqr    0.0, p95    142.2, n  1) B    170.7 (iqr    0.0, p95    170.7, n  1)    +28.5  +20.0 %
FLAG open_t_image       feh       warm         A    138.5 (iqr    2.5, p95    147.3, n 20) B    161.7 (iqr    1.6, p95    162.5, n 20)    +23.2  +16.8 %
n<5 open_t_image       geeqie    first-run    A    387.3 (iqr    0.0, p95    387.3, n  1) B    373.8 (iqr    0.0, p95    373.8, n  1)    -13.5   -3.5 %
FLAG open_t_image       geeqie    warm         A    396.9 (iqr   13.5, p95    497.2, n 20) B    373.2 (iqr    6.5, p95    378.6, n 20)    -23.6   -6.0 %
n<5 open_t_image       imv       first-run    A    111.9 (iqr    0.0, p95    111.9, n  1) B    107.9 (iqr    0.0, p95    107.9, n  1)     -4.0   -3.6 %
     open_t_image       imv       warm         A    114.2 (iqr    2.4, p95    117.9, n 20) B    109.1 (iqr    2.1, p95    111.8, n 20)     -5.1   -4.5 %
n<5 open_t_image       loupe     first-run    A    246.9 (iqr    0.0, p95    246.9, n  1) B    236.4 (iqr    0.0, p95    236.4, n  1)    -10.5   -4.3 %
     open_t_image       loupe     warm         A    232.4 (iqr   12.7, p95    262.1, n 20) B    229.2 (iqr    6.1, p95    238.5, n 20)     -3.2   -1.4 %
n<5 open_t_image       nomacs    first-run    A    187.2 (iqr    0.0, p95    187.2, n  1) B    204.8 (iqr    0.0, p95    204.8, n  1)    +17.6   +9.4 %
FLAG open_t_image       nomacs    warm         A    211.4 (iqr   24.0, p95    223.7, n 20) B    178.7 (iqr   26.2, p95    208.3, n 20)    -32.7  -15.5 %
n<5 open_t_image       nsxiv     first-run    A    171.3 (iqr    0.0, p95    171.3, n  1) B    134.6 (iqr    0.0, p95    134.6, n  1)    -36.7  -21.4 %
FLAG open_t_image       nsxiv     warm         A    139.3 (iqr    7.6, p95    144.2, n 19) B    131.1 (iqr    6.2, p95    136.2, n 20)     -8.2   -5.9 %
n<5 open_t_image       oculante  first-run    A    134.7 (iqr    0.0, p95    134.7, n  1) B    118.3 (iqr    0.0, p95    118.3, n  1)    -16.4  -12.2 %
iqr  open_t_image       oculante  warm         A    130.2 (iqr    7.7, p95    139.0, n 20) B    122.6 (iqr    4.5, p95    125.4, n 20)     -7.7   -5.9 %
n<5 open_t_image       pqiv      first-run    A    265.8 (iqr    0.0, p95    265.8, n  1) B    285.2 (iqr    0.0, p95    285.2, n  1)    +19.4   +7.3 %
FLAG open_t_image       pqiv      warm         A    253.5 (iqr   12.3, p95    387.3, n 20) B    279.5 (iqr    4.1, p95    285.4, n 20)    +26.0  +10.3 %
n<5 open_t_image       qview     first-run    A    118.6 (iqr    0.0, p95    118.6, n  1) B    111.7 (iqr    0.0, p95    111.7, n  1)     -6.9   -5.8 %
     open_t_image       qview     warm         A    116.8 (iqr    2.8, p95    121.3, n 20) B    112.2 (iqr    1.1, p95    115.0, n 20)     -4.5   -3.9 %
n<5 open_t_image       swayimg   first-run    A    151.0 (iqr    0.0, p95    151.0, n  1) B    153.8 (iqr    0.0, p95    153.8, n  1)     +2.8   +1.9 %
     open_t_image       swayimg   warm         A    150.4 (iqr    7.5, p95    160.5, n 20) B    149.6 (iqr    3.3, p95    154.7, n 20)     -0.8   -0.6 %
n<5 open_t_image       xnviewmp  first-run    A    252.0 (iqr    0.0, p95    252.0, n  1) B    182.7 (iqr    0.0, p95    182.7, n  1)    -69.3  -27.5 %
     open_t_image       xnviewmp  warm         A    189.0 (iqr    4.9, p95    194.1, n 20) B    184.6 (iqr    3.2, p95    186.4, n 20)     -4.4   -2.4 %
n<5 open_t_map         blik      first-run    A     59.4 (iqr    0.0, p95     59.4, n  1) B     48.3 (iqr    0.0, p95     48.3, n  1)    -11.1  -18.7 %
     open_t_map         blik      warm         A     54.7 (iqr    7.5, p95     90.7, n 20) B     52.0 (iqr    0.3, p95     52.7, n 20)     -2.7   -4.9 %
n<5 open_t_map         feh       first-run    A    120.2 (iqr    0.0, p95    120.2, n  1) B    158.1 (iqr    0.0, p95    158.1, n  1)    +37.9  +31.5 %
FLAG open_t_map         feh       warm         A    117.4 (iqr    1.6, p95    124.1, n 20) B    149.9 (iqr    0.8, p95    151.5, n 20)    +32.5  +27.7 %
n<5 open_t_map         geeqie    first-run    A    295.4 (iqr    0.0, p95    295.4, n  1) B    269.7 (iqr    0.0, p95    269.7, n  1)    -25.7   -8.7 %
FLAG open_t_map         geeqie    warm         A    290.8 (iqr    9.9, p95    300.8, n 20) B    271.5 (iqr    5.2, p95    277.0, n 20)    -19.3   -6.7 %
n<5 open_t_map         imv       first-run    A     48.2 (iqr    0.0, p95     48.2, n  1) B     42.4 (iqr    0.0, p95     42.4, n  1)     -5.8  -12.0 %
FLAG open_t_map         imv       warm         A     52.0 (iqr    4.7, p95     54.5, n 20) B     42.9 (iqr    0.2, p95     43.3, n 20)     -9.1  -17.5 %
n<5 open_t_map         loupe     first-run    A    155.2 (iqr    0.0, p95    155.2, n  1) B    150.1 (iqr    0.0, p95    150.1, n  1)     -5.1   -3.3 %
     open_t_map         loupe     warm         A    141.3 (iqr    6.3, p95    167.9, n 20) B    146.3 (iqr    3.8, p95    149.7, n 20)     +5.0   +3.5 %
n<5 open_t_map         nomacs    first-run    A     64.4 (iqr    0.0, p95     64.4, n  1) B     51.8 (iqr    0.0, p95     51.8, n  1)    -12.6  -19.6 %
FLAG open_t_map         nomacs    warm         A     66.3 (iqr   10.3, p95     74.0, n 20) B     52.0 (iqr    0.4, p95     60.8, n 20)    -14.3  -21.6 %
n<5 open_t_map         nsxiv     first-run    A     95.7 (iqr    0.0, p95     95.7, n  1) B     80.0 (iqr    0.0, p95     80.0, n  1)    -15.7  -16.4 %
FLAG open_t_map         nsxiv     warm         A     88.2 (iqr    7.2, p95     97.5, n 19) B     80.7 (iqr    1.1, p95     81.9, n 20)     -7.5   -8.6 %
n<5 open_t_map         oculante  first-run    A     65.9 (iqr    0.0, p95     65.9, n  1) B     56.4 (iqr    0.0, p95     56.4, n  1)     -9.5  -14.4 %
FLAG open_t_map         oculante  warm         A     66.2 (iqr    1.6, p95     68.3, n 20) B     60.2 (iqr    0.8, p95     60.8, n 20)     -6.0   -9.1 %
n<5 open_t_map         pqiv      first-run    A    198.4 (iqr    0.0, p95    198.4, n  1) B    206.1 (iqr    0.0, p95    206.1, n  1)     +7.7   +3.9 %
FLAG open_t_map         pqiv      warm         A    182.4 (iqr    2.3, p95    193.2, n 20) B    203.9 (iqr    3.9, p95    207.3, n 20)    +21.4  +11.7 %
n<5 open_t_map         qview     first-run    A     52.0 (iqr    0.0, p95     52.0, n  1) B     34.0 (iqr    0.0, p95     34.0, n  1)    -18.0  -34.6 %
FLAG open_t_map         qview     warm         A     49.0 (iqr   12.1, p95     51.8, n 20) B     34.0 (iqr    0.4, p95     34.5, n 20)    -15.0  -30.5 %
n<5 open_t_map         swayimg   first-run    A    117.5 (iqr    0.0, p95    117.5, n  1) B    113.9 (iqr    0.0, p95    113.9, n  1)     -3.6   -3.1 %
FLAG open_t_map         swayimg   warm         A    114.7 (iqr    5.0, p95    121.5, n 20) B    105.2 (iqr    3.1, p95    113.3, n 20)     -9.4   -8.2 %
n<5 open_t_map         xnviewmp  first-run    A    215.9 (iqr    0.0, p95    215.9, n  1) B    139.9 (iqr    0.0, p95    139.9, n  1)    -76.0  -35.2 %
     open_t_map         xnviewmp  warm         A    144.8 (iqr    7.7, p95    152.7, n 20) B    139.9 (iqr    4.1, p95    140.6, n 20)     -4.9   -3.4 %
n<5 probe_delta_internal blik      first-run    A     33.1 (iqr    0.0, p95     33.1, n  1) B     21.0 (iqr    0.0, p95     21.0, n  1)    -12.1  -36.6 %
FLAG probe_delta_internal blik      warm         A     33.5 (iqr    9.3, p95     37.9, n 20) B     21.0 (iqr    1.4, p95     24.2, n 20)    -12.5  -37.3 %

controls (qview, swayimg):
  control drift next_t_image: -28.0 %, -15.4 %
  control drift open_ncc_fit: +11.1 %, +11.1 %
  control drift open_t_change: -22.9 %, +0.3 %
  control drift open_t_image: -3.9 %, -0.6 %
  control drift open_t_map: -30.5 %, -8.2 %

invalid rows:
  invalid rows: ('next_t_image', 'pqiv', 'first-run') A 0 B 1
  invalid rows: ('next_t_image', 'pqiv', 'warm') A 2 B 20
  invalid rows: ('open_t_map', 'nsxiv', 'warm') A 1 B 0

rig differences (manifests):
  graphics.open_windows.by_app_id.editor: 1  ->  -
  graphics.open_windows.by_app_id.foot: 59  ->  -
  graphics.open_windows.count: 60  ->  0
  graphics.outputs: [{"name": "DP-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Philips Consumer Electronics Company 34M2C6500"}, {"name": "HDMI-A-1", "active": false, "mode": null, "scale": null, "adaptive_sync": null, "make_model": "HLT hotlotus2456"}]  ->  [{"name": "HEADLESS-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Unknown Unknown"}]
  rig.bench_kit: -  ->  0.2.5 (v0.2.5-5-g46c5f76)
  rig.kind: display  ->  headless
  rig.mode: -  ->  3440x1440@175Hz
  rig.render_node: -  ->  /dev/dri/renderD128
  rig.renderer: -  ->  gles2
  rig.reserved_top_bottom: -  ->  [0, 24]
  rig.swaysock: -  ->  /tmp/bench-kit-blik-1000/sway-ipc.1000.463616.sock
  rig.wayland: -  ->  wayland-1
  rig.x11: -  ->  :1

60 of 144 rows comparable (n >= 5 both sides)
33 flagged -> FAIL
```

- 2026-10-11 07:04 parity-gallery: FAIL - 4 flagged, 19 rows comparable (p-gallery vs hl-p-gallery)

```
A: 2026-10-11-desktop-parity-p-gallery.csv
B: 2026-10-11-desktop-headless-parity-hl-p-gallery.csv
threshold: over max(5 %, 3 ms) for ms metrics, 5 % otherwise, AND over the larger IQR (else `iqr`); flagged only with n >= 5 both sides; deterministic metrics: any difference; tolerance metrics: every value within the bar of every other (D-019)
never flagged (--skip): idle_vram_dev_delta, open_ncc_fit

n<5 blik_decode_ms     blik      first-run    A     74.3 (iqr    0.0, p95     74.3, n  1) B     72.5 (iqr    0.0, p95     72.5, n  1)     -1.8   -2.4 %
n<5 blik_decode_ms     blik      gallery-first-run A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_decode_ms     blik      gallery-warm A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
n<5 blik_decode_ms     blik      warm         A     74.5 (iqr    0.0, p95     74.5, n  1) B     72.6 (iqr    0.0, p95     72.6, n  1)     -1.9   -2.6 %
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
n<5 blik_scale_ms      blik      gallery-first-run A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      gallery-warm A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
n<5 blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
n<5 blik_t_app_new     blik      first-run    A     40.0 (iqr    0.0, p95     40.0, n  1) B     35.0 (iqr    0.0, p95     35.0, n  1)     -5.0  -12.5 %
n<5 blik_t_app_new     blik      gallery-first-run A    120.0 (iqr    0.0, p95    120.0, n  1) B    118.0 (iqr    0.0, p95    118.0, n  1)     -2.0   -1.7 %
     blik_t_app_new     blik      gallery-warm A    124.0 (iqr    1.0, p95    125.0, n  5) B    120.0 (iqr    2.0, p95    121.0, n  5)     -4.0   -3.2 %
n<5 blik_t_app_new     blik      warm         A     39.0 (iqr    0.0, p95     39.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -2.0   -5.1 %
n<5 blik_t_egui_winit  blik      first-run    A     40.0 (iqr    0.0, p95     40.0, n  1) B     35.0 (iqr    0.0, p95     35.0, n  1)     -5.0  -12.5 %
n<5 blik_t_egui_winit  blik      gallery-first-run A    120.0 (iqr    0.0, p95    120.0, n  1) B    118.0 (iqr    0.0, p95    118.0, n  1)     -2.0   -1.7 %
     blik_t_egui_winit  blik      gallery-warm A    124.0 (iqr    1.0, p95    125.0, n  5) B    120.0 (iqr    2.0, p95    121.0, n  5)     -4.0   -3.2 %
n<5 blik_t_egui_winit  blik      warm         A     39.0 (iqr    0.0, p95     39.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -2.0   -5.1 %
n<5 blik_t_event_loop  blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     -1.0 -100.0 %
n<5 blik_t_event_loop  blik      gallery-first-run A     82.0 (iqr    0.0, p95     82.0, n  1) B     81.0 (iqr    0.0, p95     81.0, n  1)     -1.0   -1.2 %
     blik_t_event_loop  blik      gallery-warm A     84.0 (iqr    1.0, p95     86.0, n  5) B     82.0 (iqr    2.0, p95     83.0, n  5)     -2.0   -2.4 %
n<5 blik_t_event_loop  blik      warm         A      1.0 (iqr    0.0, p95      1.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     -1.0 -100.0 %
n<5 blik_t_first_frame blik      first-run    A     43.0 (iqr    0.0, p95     43.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -6.0  -14.0 %
n<5 blik_t_first_frame blik      gallery-first-run A    122.0 (iqr    0.0, p95    122.0, n  1) B    120.0 (iqr    0.0, p95    120.0, n  1)     -2.0   -1.6 %
     blik_t_first_frame blik      gallery-warm A    126.0 (iqr    1.0, p95    127.0, n  5) B    121.0 (iqr    1.0, p95    122.0, n  5)     -5.0   -4.0 %
n<5 blik_t_first_frame blik      warm         A     40.0 (iqr    0.0, p95     40.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     -2.0   -5.0 %
n<5 blik_t_integration blik      first-run    A     40.0 (iqr    0.0, p95     40.0, n  1) B     35.0 (iqr    0.0, p95     35.0, n  1)     -5.0  -12.5 %
n<5 blik_t_integration blik      gallery-first-run A    120.0 (iqr    0.0, p95    120.0, n  1) B    118.0 (iqr    0.0, p95    118.0, n  1)     -2.0   -1.7 %
     blik_t_integration blik      gallery-warm A    124.0 (iqr    1.0, p95    125.0, n  5) B    120.0 (iqr    2.0, p95    121.0, n  5)     -4.0   -3.2 %
n<5 blik_t_integration blik      warm         A     39.0 (iqr    0.0, p95     39.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -2.0   -5.1 %
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
n<5 blik_t_run_native  blik      gallery-first-run A     80.0 (iqr    0.0, p95     80.0, n  1) B     81.0 (iqr    0.0, p95     81.0, n  1)     +1.0   +1.2 %
     blik_t_run_native  blik      gallery-warm A     83.0 (iqr    1.0, p95     84.0, n  5) B     82.0 (iqr    1.0, p95     82.0, n  5)     -1.0   -1.2 %
n<5 blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
n<5 blik_t_wgpu_device blik      first-run    A     39.0 (iqr    0.0, p95     39.0, n  1) B     35.0 (iqr    0.0, p95     35.0, n  1)     -4.0  -10.3 %
n<5 blik_t_wgpu_device blik      gallery-first-run A    119.0 (iqr    0.0, p95    119.0, n  1) B    118.0 (iqr    0.0, p95    118.0, n  1)     -1.0   -0.8 %
     blik_t_wgpu_device blik      gallery-warm A    123.0 (iqr    1.0, p95    125.0, n  5) B    119.0 (iqr    1.0, p95    120.0, n  5)     -4.0   -3.3 %
n<5 blik_t_wgpu_device blik      warm         A     39.0 (iqr    0.0, p95     39.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -2.0   -5.1 %
n<5 blik_t_wgpu_instance blik      first-run    A     27.0 (iqr    0.0, p95     27.0, n  1) B     24.0 (iqr    0.0, p95     24.0, n  1)     -3.0  -11.1 %
n<5 blik_t_wgpu_instance blik      gallery-first-run A    108.0 (iqr    0.0, p95    108.0, n  1) B    107.0 (iqr    0.0, p95    107.0, n  1)     -1.0   -0.9 %
     blik_t_wgpu_instance blik      gallery-warm A    112.0 (iqr    2.0, p95    113.0, n  5) B    108.0 (iqr    1.0, p95    109.0, n  5)     -4.0   -3.6 %
n<5 blik_t_wgpu_instance blik      warm         A     27.0 (iqr    0.0, p95     27.0, n  1) B     26.0 (iqr    0.0, p95     26.0, n  1)     -1.0   -3.7 %
n<5 blik_t_window      blik      first-run    A      2.0 (iqr    0.0, p95      2.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     -2.0 -100.0 %
n<5 blik_t_window      blik      gallery-first-run A     82.0 (iqr    0.0, p95     82.0, n  1) B     81.0 (iqr    0.0, p95     81.0, n  1)     -1.0   -1.2 %
     blik_t_window      blik      gallery-warm A     85.0 (iqr    1.0, p95     87.0, n  5) B     82.0 (iqr    2.0, p95     83.0, n  5)     -3.0   -3.5 %
n<5 blik_t_window      blik      warm         A      2.0 (iqr    0.0, p95      2.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     -2.0 -100.0 %
n<5 blik_upload_ms     blik      first-run    A      9.5 (iqr    0.0, p95      9.5, n  1) B      8.7 (iqr    0.0, p95      8.7, n  1)     -0.8   -8.4 %
n<5 blik_upload_ms     blik      gallery-first-run A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_upload_ms     blik      gallery-warm A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
n<5 blik_upload_ms     blik      warm         A      9.7 (iqr    0.0, p95      9.7, n  1) B      8.7 (iqr    0.0, p95      8.7, n  1)     -1.0  -10.3 %
skip open_ncc_fit       blik      first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
skip open_ncc_fit       blik      gallery-first-run A      0.2 (iqr    0.0, p95      0.2, n  1) B      0.3 (iqr    0.0, p95      0.3, n  1)     +0.1  +50.0 %
skip open_ncc_fit       blik      gallery-warm A      0.2 (iqr    0.0, p95      0.2, n  5) B      0.3 (iqr    0.0, p95      0.3, n  5)     +0.1  +50.0 %
skip open_ncc_fit       blik      warm         A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
skip open_ncc_fit       feh       first-run    A      0.1 (iqr    0.0, p95      0.1, n  1) B     -0.0 (iqr    0.0, p95     -0.0, n  1)     -0.1 -100.0 %
skip open_ncc_fit       feh       warm         A      0.1 (iqr    0.0, p95      0.1, n  1) B     -0.0 (iqr    0.0, p95     -0.0, n  1)     -0.1 -100.0 %
skip open_ncc_fit       geeqie    first-run    A      0.4 (iqr    0.0, p95      0.4, n  1) B      0.4 (iqr    0.0, p95      0.4, n  1)     +0.0   +0.0 %
skip open_ncc_fit       geeqie    warm         A      0.4 (iqr    0.0, p95      0.4, n  1) B      0.4 (iqr    0.0, p95      0.4, n  1)     +0.0   +0.0 %
skip open_ncc_fit       imv       first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
skip open_ncc_fit       imv       warm         A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
skip open_ncc_fit       loupe     first-run    A      0.5 (iqr    0.0, p95      0.5, n  1) B      0.8 (iqr    0.0, p95      0.8, n  1)     +0.3  +60.0 %
skip open_ncc_fit       loupe     warm         A      0.5 (iqr    0.0, p95      0.5, n  1) B      0.8 (iqr    0.0, p95      0.8, n  1)     +0.3  +60.0 %
skip open_ncc_fit       nomacs    first-run    A      0.4 (iqr    0.0, p95      0.4, n  1) B      0.7 (iqr    0.0, p95      0.7, n  1)     +0.3  +75.0 %
skip open_ncc_fit       nomacs    warm         A      0.4 (iqr    0.0, p95      0.4, n  1) B      0.7 (iqr    0.0, p95      0.7, n  1)     +0.3  +75.0 %
skip open_ncc_fit       nsxiv     first-run    A      0.7 (iqr    0.0, p95      0.7, n  1) B      0.3 (iqr    0.0, p95      0.3, n  1)     -0.4  -57.1 %
skip open_ncc_fit       nsxiv     warm         A      0.7 (iqr    0.0, p95      0.7, n  1) B      0.3 (iqr    0.0, p95      0.3, n  1)     -0.4  -57.1 %
skip open_ncc_fit       oculante  first-run    A      0.6 (iqr    0.0, p95      0.6, n  1) B      0.8 (iqr    0.0, p95      0.8, n  1)     +0.2  +33.3 %
skip open_ncc_fit       oculante  warm         A      0.6 (iqr    0.0, p95      0.6, n  1) B      0.8 (iqr    0.0, p95      0.8, n  1)     +0.2  +33.3 %
skip open_ncc_fit       pqiv      first-run    A      0.3 (iqr    0.0, p95      0.3, n  1) B      0.4 (iqr    0.0, p95      0.4, n  1)     +0.1  +33.3 %
skip open_ncc_fit       pqiv      warm         A      0.3 (iqr    0.0, p95      0.3, n  1) B      0.4 (iqr    0.0, p95      0.4, n  1)     +0.1  +33.3 %
skip open_ncc_fit       qview     first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
skip open_ncc_fit       qview     warm         A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
skip open_ncc_fit       swayimg   first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
skip open_ncc_fit       swayimg   gallery-first-run A      0.5 (iqr    0.0, p95      0.5, n  1) B      0.3 (iqr    0.0, p95      0.3, n  1)     -0.2  -40.0 %
skip open_ncc_fit       swayimg   gallery-warm A      0.5 (iqr    0.0, p95      0.5, n  5) B      0.3 (iqr    0.0, p95      0.3, n  5)     -0.2  -40.0 %
skip open_ncc_fit       swayimg   warm         A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
skip open_ncc_fit       xnviewmp  first-run    A      0.7 (iqr    0.0, p95      0.7, n  1) B      0.7 (iqr    0.0, p95      0.7, n  1)     +0.0   +0.0 %
skip open_ncc_fit       xnviewmp  warm         A      0.7 (iqr    0.0, p95      0.7, n  1) B      0.7 (iqr    0.0, p95      0.7, n  1)     +0.0   +0.0 %
n<5 open_t_change      blik      first-run    A     72.4 (iqr    0.0, p95     72.4, n  1) B     54.0 (iqr    0.0, p95     54.0, n  1)    -18.4  -25.4 %
n<5 open_t_change      blik      gallery-first-run A    153.3 (iqr    0.0, p95    153.3, n  1) B    139.8 (iqr    0.0, p95    139.8, n  1)    -13.5   -8.8 %
FLAG open_t_change      blik      gallery-warm A    153.0 (iqr    2.0, p95    158.0, n  5) B    137.5 (iqr    0.1, p95    140.7, n  5)    -15.5  -10.1 %
n<5 open_t_change      blik      warm         A     65.4 (iqr    0.0, p95     65.4, n  1) B     52.4 (iqr    0.0, p95     52.4, n  1)    -13.0  -19.9 %
n<5 open_t_change      feh       first-run    A    124.5 (iqr    0.0, p95    124.5, n  1) B    159.3 (iqr    0.0, p95    159.3, n  1)    +34.8  +28.0 %
n<5 open_t_change      feh       warm         A    132.4 (iqr    0.0, p95    132.4, n  1) B    116.5 (iqr    0.0, p95    116.5, n  1)    -15.9  -12.0 %
n<5 open_t_change      geeqie    first-run    A    306.0 (iqr    0.0, p95    306.0, n  1) B    279.2 (iqr    0.0, p95    279.2, n  1)    -26.8   -8.8 %
n<5 open_t_change      geeqie    warm         A    306.7 (iqr    0.0, p95    306.7, n  1) B    275.1 (iqr    0.0, p95    275.1, n  1)    -31.6  -10.3 %
n<5 open_t_change      imv       first-run    A     59.1 (iqr    0.0, p95     59.1, n  1) B    102.6 (iqr    0.0, p95    102.6, n  1)    +43.5  +73.6 %
n<5 open_t_change      imv       warm         A     53.0 (iqr    0.0, p95     53.0, n  1) B    101.8 (iqr    0.0, p95    101.8, n  1)    +48.8  +92.1 %
n<5 open_t_change      loupe     first-run    A    173.0 (iqr    0.0, p95    173.0, n  1) B    161.8 (iqr    0.0, p95    161.8, n  1)    -11.2   -6.5 %
n<5 open_t_change      loupe     warm         A    172.8 (iqr    0.0, p95    172.8, n  1) B    154.7 (iqr    0.0, p95    154.7, n  1)    -18.1  -10.5 %
n<5 open_t_change      nomacs    first-run    A     86.3 (iqr    0.0, p95     86.3, n  1) B     84.1 (iqr    0.0, p95     84.1, n  1)     -2.2   -2.5 %
n<5 open_t_change      nomacs    warm         A     75.1 (iqr    0.0, p95     75.1, n  1) B     86.0 (iqr    0.0, p95     86.0, n  1)    +10.9  +14.5 %
n<5 open_t_change      nsxiv     first-run    A     99.1 (iqr    0.0, p95     99.1, n  1) B     84.9 (iqr    0.0, p95     84.9, n  1)    -14.2  -14.3 %
n<5 open_t_change      nsxiv     warm         A     96.7 (iqr    0.0, p95     96.7, n  1) B     85.3 (iqr    0.0, p95     85.3, n  1)    -11.4  -11.8 %
n<5 open_t_change      oculante  first-run    A     74.5 (iqr    0.0, p95     74.5, n  1) B     62.0 (iqr    0.0, p95     62.0, n  1)    -12.5  -16.8 %
n<5 open_t_change      oculante  warm         A     74.5 (iqr    0.0, p95     74.5, n  1) B     62.7 (iqr    0.0, p95     62.7, n  1)    -11.8  -15.8 %
n<5 open_t_change      pqiv      first-run    A    195.6 (iqr    0.0, p95    195.6, n  1) B    268.6 (iqr    0.0, p95    268.6, n  1)    +73.0  +37.3 %
n<5 open_t_change      pqiv      warm         A    381.6 (iqr    0.0, p95    381.6, n  1) B    231.3 (iqr    0.0, p95    231.3, n  1)   -150.3  -39.4 %
n<5 open_t_change      qview     first-run    A     59.6 (iqr    0.0, p95     59.6, n  1) B     41.5 (iqr    0.0, p95     41.5, n  1)    -18.1  -30.4 %
n<5 open_t_change      qview     warm         A     56.6 (iqr    0.0, p95     56.6, n  1) B     41.0 (iqr    0.0, p95     41.0, n  1)    -15.6  -27.6 %
n<5 open_t_change      swayimg   first-run    A    149.4 (iqr    0.0, p95    149.4, n  1) B    139.8 (iqr    0.0, p95    139.8, n  1)     -9.6   -6.4 %
n<5 open_t_change      swayimg   gallery-first-run A    382.5 (iqr    0.0, p95    382.5, n  1) B    376.1 (iqr    0.0, p95    376.1, n  1)     -6.4   -1.7 %
     open_t_change      swayimg   gallery-warm A    387.5 (iqr    3.3, p95    389.3, n  5) B    381.3 (iqr    4.6, p95    382.8, n  5)     -6.2   -1.6 %
n<5 open_t_change      swayimg   warm         A    138.7 (iqr    0.0, p95    138.7, n  1) B    140.7 (iqr    0.0, p95    140.7, n  1)     +2.0   +1.4 %
n<5 open_t_change      xnviewmp  first-run    A    172.4 (iqr    0.0, p95    172.4, n  1) B    171.1 (iqr    0.0, p95    171.1, n  1)     -1.3   -0.8 %
n<5 open_t_change      xnviewmp  warm         A    172.1 (iqr    0.0, p95    172.1, n  1) B    171.1 (iqr    0.0, p95    171.1, n  1)     -1.0   -0.6 %
n<5 open_t_image       blik      first-run    A    159.1 (iqr    0.0, p95    159.1, n  1) B    147.7 (iqr    0.0, p95    147.7, n  1)    -11.4   -7.2 %
n<5 open_t_image       blik      gallery-first-run A    176.2 (iqr    0.0, p95    176.2, n  1) B    147.5 (iqr    0.0, p95    147.5, n  1)    -28.7  -16.3 %
FLAG open_t_image       blik      gallery-warm A    170.1 (iqr    3.4, p95    172.0, n  5) B    146.0 (iqr    0.7, p95    152.4, n  5)    -24.1  -14.2 %
n<5 open_t_image       blik      warm         A    167.6 (iqr    0.0, p95    167.6, n  1) B    146.8 (iqr    0.0, p95    146.8, n  1)    -20.8  -12.4 %
n<5 open_t_image       feh       first-run    A    135.6 (iqr    0.0, p95    135.6, n  1) B    166.7 (iqr    0.0, p95    166.7, n  1)    +31.1  +22.9 %
n<5 open_t_image       feh       warm         A    145.0 (iqr    0.0, p95    145.0, n  1) B    124.4 (iqr    0.0, p95    124.4, n  1)    -20.6  -14.2 %
n<5 open_t_image       geeqie    first-run    A    397.5 (iqr    0.0, p95    397.5, n  1) B    371.9 (iqr    0.0, p95    371.9, n  1)    -25.6   -6.4 %
n<5 open_t_image       geeqie    warm         A    409.6 (iqr    0.0, p95    409.6, n  1) B    366.0 (iqr    0.0, p95    366.0, n  1)    -43.6  -10.6 %
n<5 open_t_image       imv       first-run    A    114.9 (iqr    0.0, p95    114.9, n  1) B    114.5 (iqr    0.0, p95    114.5, n  1)     -0.4   -0.3 %
n<5 open_t_image       imv       warm         A    113.8 (iqr    0.0, p95    113.8, n  1) B    109.1 (iqr    0.0, p95    109.1, n  1)     -4.7   -4.1 %
n<5 open_t_image       loupe     first-run    A    234.3 (iqr    0.0, p95    234.3, n  1) B    221.0 (iqr    0.0, p95    221.0, n  1)    -13.3   -5.7 %
n<5 open_t_image       loupe     warm         A    244.2 (iqr    0.0, p95    244.2, n  1) B    206.6 (iqr    0.0, p95    206.6, n  1)    -37.6  -15.4 %
n<5 open_t_image       nomacs    first-run    A    247.3 (iqr    0.0, p95    247.3, n  1) B    177.0 (iqr    0.0, p95    177.0, n  1)    -70.3  -28.4 %
n<5 open_t_image       nomacs    warm         A    190.1 (iqr    0.0, p95    190.1, n  1) B    174.1 (iqr    0.0, p95    174.1, n  1)    -16.0   -8.4 %
n<5 open_t_image       nsxiv     first-run    A    140.2 (iqr    0.0, p95    140.2, n  1) B    132.2 (iqr    0.0, p95    132.2, n  1)     -8.0   -5.7 %
n<5 open_t_image       nsxiv     warm         A    136.5 (iqr    0.0, p95    136.5, n  1) B    127.8 (iqr    0.0, p95    127.8, n  1)     -8.7   -6.4 %
n<5 open_t_image       oculante  first-run    A    132.6 (iqr    0.0, p95    132.6, n  1) B    126.8 (iqr    0.0, p95    126.8, n  1)     -5.8   -4.4 %
n<5 open_t_image       oculante  warm         A    132.3 (iqr    0.0, p95    132.3, n  1) B    119.9 (iqr    0.0, p95    119.9, n  1)    -12.4   -9.4 %
n<5 open_t_image       pqiv      first-run    A    262.0 (iqr    0.0, p95    262.0, n  1) B    277.9 (iqr    0.0, p95    277.9, n  1)    +15.9   +6.1 %
n<5 open_t_image       pqiv      warm         A    392.5 (iqr    0.0, p95    392.5, n  1) B    243.3 (iqr    0.0, p95    243.3, n  1)   -149.2  -38.0 %
n<5 open_t_image       qview     first-run    A    120.7 (iqr    0.0, p95    120.7, n  1) B    112.8 (iqr    0.0, p95    112.8, n  1)     -7.9   -6.5 %
n<5 open_t_image       qview     warm         A    118.0 (iqr    0.0, p95    118.0, n  1) B    115.7 (iqr    0.0, p95    115.7, n  1)     -2.3   -1.9 %
n<5 open_t_image       swayimg   first-run    A    160.6 (iqr    0.0, p95    160.6, n  1) B    148.0 (iqr    0.0, p95    148.0, n  1)    -12.6   -7.8 %
n<5 open_t_image       swayimg   gallery-first-run A    681.3 (iqr    0.0, p95    681.3, n  1) B    663.6 (iqr    0.0, p95    663.6, n  1)    -17.7   -2.6 %
     open_t_image       swayimg   gallery-warm A    666.3 (iqr   22.0, p95    686.8, n  5) B    661.1 (iqr    6.9, p95    663.4, n  5)     -5.2   -0.8 %
n<5 open_t_image       swayimg   warm         A    147.8 (iqr    0.0, p95    147.8, n  1) B    148.9 (iqr    0.0, p95    148.9, n  1)     +1.1   +0.7 %
n<5 open_t_image       xnviewmp  first-run    A    185.4 (iqr    0.0, p95    185.4, n  1) B    182.9 (iqr    0.0, p95    182.9, n  1)     -2.5   -1.3 %
n<5 open_t_image       xnviewmp  warm         A    186.7 (iqr    0.0, p95    186.7, n  1) B    180.5 (iqr    0.0, p95    180.5, n  1)     -6.2   -3.3 %
n<5 open_t_map         blik      first-run    A     63.9 (iqr    0.0, p95     63.9, n  1) B     48.8 (iqr    0.0, p95     48.8, n  1)    -15.1  -23.6 %
n<5 open_t_map         blik      gallery-first-run A    137.2 (iqr    0.0, p95    137.2, n  1) B    134.7 (iqr    0.0, p95    134.7, n  1)     -2.5   -1.8 %
FLAG open_t_map         blik      gallery-warm A    142.6 (iqr    2.5, p95    147.5, n  5) B    131.1 (iqr    0.4, p95    132.2, n  5)    -11.5   -8.1 %
n<5 open_t_map         blik      warm         A     53.8 (iqr    0.0, p95     53.8, n  1) B     47.3 (iqr    0.0, p95     47.3, n  1)     -6.5  -12.1 %
n<5 open_t_map         feh       first-run    A    117.2 (iqr    0.0, p95    117.2, n  1) B    154.8 (iqr    0.0, p95    154.8, n  1)    +37.6  +32.1 %
n<5 open_t_map         feh       warm         A    123.6 (iqr    0.0, p95    123.6, n  1) B    110.7 (iqr    0.0, p95    110.7, n  1)    -12.9  -10.4 %
n<5 open_t_map         geeqie    first-run    A    293.1 (iqr    0.0, p95    293.1, n  1) B    273.3 (iqr    0.0, p95    273.3, n  1)    -19.8   -6.8 %
n<5 open_t_map         geeqie    warm         A    301.0 (iqr    0.0, p95    301.0, n  1) B    268.1 (iqr    0.0, p95    268.1, n  1)    -32.9  -10.9 %
n<5 open_t_map         imv       first-run    A     51.4 (iqr    0.0, p95     51.4, n  1) B     39.1 (iqr    0.0, p95     39.1, n  1)    -12.3  -23.9 %
n<5 open_t_map         imv       warm         A     47.9 (iqr    0.0, p95     47.9, n  1) B     42.7 (iqr    0.0, p95     42.7, n  1)     -5.2  -10.9 %
n<5 open_t_map         loupe     first-run    A    161.0 (iqr    0.0, p95    161.0, n  1) B    144.8 (iqr    0.0, p95    144.8, n  1)    -16.2  -10.1 %
n<5 open_t_map         loupe     warm         A    141.6 (iqr    0.0, p95    141.6, n  1) B    148.0 (iqr    0.0, p95    148.0, n  1)     +6.4   +4.5 %
n<5 open_t_map         nomacs    first-run    A     67.4 (iqr    0.0, p95     67.4, n  1) B     51.9 (iqr    0.0, p95     51.9, n  1)    -15.5  -23.0 %
n<5 open_t_map         nomacs    warm         A     69.3 (iqr    0.0, p95     69.3, n  1) B     52.0 (iqr    0.0, p95     52.0, n  1)    -17.3  -25.0 %
n<5 open_t_map         nsxiv     first-run    A     90.9 (iqr    0.0, p95     90.9, n  1) B     80.3 (iqr    0.0, p95     80.3, n  1)    -10.6  -11.7 %
n<5 open_t_map         nsxiv     warm         A     88.3 (iqr    0.0, p95     88.3, n  1) B     80.7 (iqr    0.0, p95     80.7, n  1)     -7.6   -8.6 %
n<5 open_t_map         oculante  first-run    A     67.8 (iqr    0.0, p95     67.8, n  1) B     55.6 (iqr    0.0, p95     55.6, n  1)    -12.2  -18.0 %
n<5 open_t_map         oculante  warm         A     67.9 (iqr    0.0, p95     67.9, n  1) B     57.0 (iqr    0.0, p95     57.0, n  1)    -10.9  -16.1 %
n<5 open_t_map         pqiv      first-run    A    184.7 (iqr    0.0, p95    184.7, n  1) B    201.2 (iqr    0.0, p95    201.2, n  1)    +16.5   +8.9 %
n<5 open_t_map         pqiv      warm         A    184.9 (iqr    0.0, p95    184.9, n  1) B    169.7 (iqr    0.0, p95    169.7, n  1)    -15.2   -8.2 %
n<5 open_t_map         qview     first-run    A     52.5 (iqr    0.0, p95     52.5, n  1) B     34.3 (iqr    0.0, p95     34.3, n  1)    -18.2  -34.7 %
n<5 open_t_map         qview     warm         A     49.9 (iqr    0.0, p95     49.9, n  1) B     33.8 (iqr    0.0, p95     33.8, n  1)    -16.1  -32.3 %
n<5 open_t_map         swayimg   first-run    A    116.2 (iqr    0.0, p95    116.2, n  1) B    107.5 (iqr    0.0, p95    107.5, n  1)     -8.7   -7.5 %
n<5 open_t_map         swayimg   gallery-first-run A    371.2 (iqr    0.0, p95    371.2, n  1) B    362.7 (iqr    0.0, p95    362.7, n  1)     -8.5   -2.3 %
     open_t_map         swayimg   gallery-warm A    375.4 (iqr    9.2, p95    382.5, n  5) B    367.8 (iqr    4.4, p95    368.3, n  5)     -7.6   -2.0 %
n<5 open_t_map         swayimg   warm         A    113.4 (iqr    0.0, p95    113.4, n  1) B    107.5 (iqr    0.0, p95    107.5, n  1)     -5.9   -5.2 %
n<5 open_t_map         xnviewmp  first-run    A    141.4 (iqr    0.0, p95    141.4, n  1) B    135.5 (iqr    0.0, p95    135.5, n  1)     -5.9   -4.2 %
n<5 open_t_map         xnviewmp  warm         A    141.1 (iqr    0.0, p95    141.1, n  1) B    136.3 (iqr    0.0, p95    136.3, n  1)     -4.8   -3.4 %
n<5 probe_delta_internal blik      first-run    A     26.7 (iqr    0.0, p95     26.7, n  1) B     24.5 (iqr    0.0, p95     24.5, n  1)     -2.2   -8.2 %
n<5 probe_delta_internal blik      gallery-first-run A     40.3 (iqr    0.0, p95     40.3, n  1) B     15.8 (iqr    0.0, p95     15.8, n  1)    -24.5  -60.8 %
FLAG probe_delta_internal blik      gallery-warm A     32.4 (iqr    6.6, p95     35.6, n  5) B     15.3 (iqr    2.1, p95     21.8, n  5)    -17.1  -52.8 %
n<5 probe_delta_internal blik      warm         A     36.6 (iqr    0.0, p95     36.6, n  1) B     21.9 (iqr    0.0, p95     21.9, n  1)    -14.7  -40.2 %

controls (swayimg):
  control drift open_ncc_fit: -40.0 %
  control drift open_t_change: -1.6 %
  control drift open_t_image: -0.8 %
  control drift open_t_map: -2.0 %

rig differences (manifests):
  graphics.open_windows.by_app_id.editor: 1  ->  -
  graphics.open_windows.by_app_id.foot: 59  ->  -
  graphics.open_windows.count: 60  ->  0
  graphics.outputs: [{"name": "DP-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Philips Consumer Electronics Company 34M2C6500"}, {"name": "HDMI-A-1", "active": false, "mode": null, "scale": null, "adaptive_sync": null, "make_model": "HLT hotlotus2456"}]  ->  [{"name": "HEADLESS-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Unknown Unknown"}]
  rig.bench_kit: -  ->  0.2.5 (v0.2.5-5-g46c5f76)
  rig.kind: display  ->  headless
  rig.mode: -  ->  3440x1440@175Hz
  rig.render_node: -  ->  /dev/dri/renderD128
  rig.renderer: -  ->  gles2
  rig.reserved_top_bottom: -  ->  [0, 24]
  rig.swaysock: -  ->  /tmp/bench-kit-blik-1000/sway-ipc.1000.720810.sock
  rig.wayland: -  ->  wayland-1
  rig.x11: -  ->  :1

19 of 164 rows comparable (n >= 5 both sides)
4 flagged -> FAIL
```

