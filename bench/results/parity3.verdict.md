# parity3 - verdicts

bench_kit O-1 run 3 (bench_kit:D-031): parity day 1 again on a fresh boot, the second clean day for probe_delta_internal; for the kit's night queue. bench_kit O-1: each DP-1 chunk and its headless twin take the same args; open_ncc_fit (the headless capture is cleaner) and idle_vram_dev_delta (DP-1's VRAM holds the display's buffers) are shown, never flagged

- 2026-10-13 12:06 p-rel: done in 4.5 min (2026-10-13-desktop-parity3-p-rel.csv) - foreign cores own 0.17 mean, 0.82 peak; other 0.29 mean, 0.96 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 12:11 hl-p-rel: done in 5.0 min (2026-10-13-desktop-headless-parity3-hl-p-rel.csv) - foreign cores own 0.07 mean, 0.72 peak; other 0.34 mean, 0.91 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 12:27 p-g80: done in 15.6 min (2026-10-13-desktop-parity3-p-g80.csv) - foreign cores own 0.42 mean, 0.91 peak; other 0.39 mean, 0.97 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 12:43 hl-p-g80: done in 16.1 min (2026-10-13-desktop-headless-parity3-hl-p-g80.csv) - foreign cores own 0.17 mean, 0.84 peak; other 0.61 mean, 1.52 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 12:44 p-gallery: done in 0.5 min (2026-10-13-desktop-parity3-p-gallery.csv) - foreign cores own 0.25 mean, 1.09 peak; other 0.35 mean, 0.88 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 12:45 hl-p-gallery: done in 1.0 min (2026-10-13-desktop-headless-parity3-hl-p-gallery.csv) - foreign cores own 0.22 mean, 1.10 peak; other 0.28 mean, 0.72 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 12:45 parity-rel: FAIL - 1 flagged, 37 rows comparable (p-rel vs hl-p-rel)

```
A: 2026-10-13-desktop-parity3-p-rel.csv
B: 2026-10-13-desktop-headless-parity3-hl-p-rel.csv
threshold: over max(5 %, 3 ms) for ms metrics, 5 % otherwise, AND over the larger IQR (else `iqr`); flagged only with n >= 5 both sides; deterministic metrics: any difference; tolerance metrics: every value within the bar of every other (D-019); screen times whose probe capture moved over 3 ms: `cap `, not judged (D-025); `p`: Mann-Whitney at n >= 9 both sides, shown only (D-027)
never flagged (--skip): idle_vram_dev_delta, open_ncc_fit

n<5 blik_decode_ms     blik      first-run    A     71.8 (iqr    0.0, p95     71.8, n  1) B     72.5 (iqr    0.0, p95     72.5, n  1)     +0.7   +1.0 %
     blik_decode_ms     blik      warm         A     72.3 (iqr    0.6, p95     72.7, n 15) B     72.1 (iqr    0.4, p95     72.7, n 15)     -0.2   -0.3 %  p~ 0.2
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_app_new     blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -1.0   -2.6 %
     blik_t_app_new     blik      warm         A     38.0 (iqr    0.0, p95     38.0, n 15) B     38.0 (iqr    1.0, p95     38.0, n 15)     +0.0   +0.0 %  p~ 0.016
n<5 blik_t_egui_winit  blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -1.0   -2.6 %
     blik_t_egui_winit  blik      warm         A     38.0 (iqr    0.0, p95     38.0, n 15) B     38.0 (iqr    1.0, p95     38.0, n 15)     +0.0   +0.0 %  p~ 0.016
n<5 blik_t_event_loop  blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     blik_t_event_loop  blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_first_frame blik      first-run    A     40.0 (iqr    0.0, p95     40.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     -2.0   -5.0 %
     blik_t_first_frame blik      warm         A     39.0 (iqr    1.0, p95     40.0, n 15) B     39.0 (iqr    0.0, p95     39.0, n 15)     +0.0   +0.0 %  p~ 0.011
n<5 blik_t_integration blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -1.0   -2.6 %
     blik_t_integration blik      warm         A     38.0 (iqr    0.0, p95     38.0, n 15) B     37.0 (iqr    1.0, p95     38.0, n 15)     -1.0   -2.6 %  p~ 0.03
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_wgpu_device blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -2.0   -5.3 %
     blik_t_wgpu_device blik      warm         A     38.0 (iqr    1.0, p95     38.0, n 15) B     37.0 (iqr    0.0, p95     38.0, n 15)     -1.0   -2.6 %  p~ 0.15
n<5 blik_t_wgpu_instance blik      first-run    A     26.0 (iqr    0.0, p95     26.0, n  1) B     25.0 (iqr    0.0, p95     25.0, n  1)     -1.0   -3.8 %
     blik_t_wgpu_instance blik      warm         A     27.0 (iqr    1.0, p95     27.0, n 15) B     26.0 (iqr    1.0, p95     27.0, n 15)     -1.0   -3.7 %  p~ 0.49
n<5 blik_t_window      blik      first-run    A      2.0 (iqr    0.0, p95      2.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     -1.0  -50.0 %
     blik_t_window      blik      warm         A      2.0 (iqr    0.0, p95      2.0, n 15) B      2.0 (iqr    0.0, p95      2.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_upload_ms     blik      first-run    A      8.1 (iqr    0.0, p95      8.1, n  1) B      8.1 (iqr    0.0, p95      8.1, n  1)     +0.0   +0.0 %
     blik_upload_ms     blik      warm         A      8.7 (iqr    0.5, p95      9.5, n 15) B      8.7 (iqr    0.4, p95      9.4, n 15)     +0.0   +0.0 %  p~ 0.75
     idle_cpu           blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
     idle_cpu           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
     idle_cpu           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
     idle_gtt           blik      warm         A   4104.0 (iqr    0.0, p95   4104.0, n  5) B   4104.0 (iqr    0.0, p95   4104.0, n  5)     +0.0   +0.0 %
     idle_gtt           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
     idle_gtt           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
     idle_rss           blik      warm         A 299416.0 (iqr  976.0, p95 299872.0, n  5) B 299308.0 (iqr 1268.0, p95 299976.0, n  5)   -108.0   -0.0 %
     idle_rss           qview     warm         A 423368.0 (iqr   48.0, p95 423492.0, n  5) B 439644.0 (iqr 17712.0, p95 442544.0, n  5)  +16276.0   +3.8 %
     idle_rss           swayimg   warm         A 220316.0 (iqr   56.0, p95 220448.0, n  5) B 220512.0 (iqr   88.0, p95 220704.0, n  5)   +196.0   +0.1 %
     idle_vram          blik      warm         A 147632.0 (iqr 2648.0, p95 147636.0, n  5) B 147628.0 (iqr 3940.0, p95 147632.0, n  5)     -4.0   -0.0 %
     idle_vram          qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
     idle_vram          swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
skip idle_vram_dev_delta blik      warm         A  60238.0 (iqr 124440.0, p95 124432.0, n 10) B  49874.0 (iqr 103680.0, p95 103684.0, n 10)  -10364.0  -17.2 %  p~ 1
skip idle_vram_dev_delta qview     warm         A  21980.0 (iqr 43936.0, p95  43948.0, n 10) B  11596.0 (iqr 23216.0, p95  23216.0, n 10)  -10384.0  -47.2 %  p~ 0.058
skip idle_vram_dev_delta swayimg   warm         A  10368.0 (iqr 20736.0, p95  20736.0, n 10) B      0.0 (iqr    0.0, p95      8.0, n 10)  -10368.0 -100.0 %  p~ 0.038
n<5 next_t_image       blik      first-run    A     28.9 (iqr    0.0, p95     28.9, n  1) B     21.1 (iqr    0.0, p95     21.1, n  1)     -7.8  -27.0 %  (capture A 6.2 B 5.2 ms)
iqr  next_t_image       blik      warm         A     23.3 (iqr    4.6, p95     32.3, n 15) B     26.6 (iqr    0.2, p95     28.8, n 15)     +3.3  +14.2 %  p~ 0.32  (capture A 6.1 B 5.2 ms)
n<5 next_t_image       qview     first-run    A     28.8 (iqr    0.0, p95     28.8, n  1) B     32.1 (iqr    0.0, p95     32.1, n  1)     +3.3  +11.5 %  (capture A 6.1 B 5.2 ms)
     next_t_image       qview     warm         A     30.8 (iqr    4.0, p95     32.8, n 15) B     32.1 (iqr    2.6, p95     32.8, n 15)     +1.3   +4.2 %  p~ 0.27  (capture A 6.1 B 5.3 ms)
n<5 next_t_image       swayimg   first-run    A     48.7 (iqr    0.0, p95     48.7, n  1) B     52.9 (iqr    0.0, p95     52.9, n  1)     +4.2   +8.6 %  (capture A 6.1 B 5.2 ms)
     next_t_image       swayimg   warm         A     42.3 (iqr    1.1, p95     43.6, n 15) B     43.3 (iqr    0.6, p95     48.9, n 15)     +1.0   +2.4 %  p~ 0.049  (capture A 5.7 B 5.3 ms)
skip open_ncc_fit       blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
skip open_ncc_fit       qview     first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       qview     warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
skip open_ncc_fit       swayimg   first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       swayimg   warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 open_t_change      blik      first-run    A     58.4 (iqr    0.0, p95     58.4, n  1) B     54.4 (iqr    0.0, p95     54.4, n  1)     -4.0   -6.8 %  (capture A 6.2 B 5.2 ms)
     open_t_change      blik      warm         A     54.7 (iqr    1.6, p95     57.2, n 15) B     53.3 (iqr    0.9, p95     55.7, n 15)     -1.4   -2.6 %  p~ 0.02  (capture A 6.1 B 5.2 ms)
n<5 open_t_change      qview     first-run    A    122.8 (iqr    0.0, p95    122.8, n  1) B     75.2 (iqr    0.0, p95     75.2, n  1)    -47.6  -38.8 %  (capture A 6.1 B 5.2 ms)
FLAG open_t_change      qview     warm         A     37.6 (iqr    4.4, p95     42.3, n 15) B     43.8 (iqr    3.2, p95     46.1, n 15)     +6.2  +16.5 %  p~ 0.00077  (capture A 6.1 B 5.3 ms)
n<5 open_t_change      swayimg   first-run    A    188.9 (iqr    0.0, p95    188.9, n  1) B    142.0 (iqr    0.0, p95    142.0, n  1)    -46.9  -24.8 %  (capture A 6.1 B 5.2 ms)
     open_t_change      swayimg   warm         A    138.6 (iqr    4.8, p95    146.7, n 15) B    139.8 (iqr    3.6, p95    145.9, n 15)     +1.2   +0.9 %  p~ 0.8  (capture A 5.7 B 5.3 ms)
n<5 open_t_image       blik      first-run    A    160.5 (iqr    0.0, p95    160.5, n  1) B    147.7 (iqr    0.0, p95    147.7, n  1)    -12.8   -8.0 %  (capture A 6.2 B 5.2 ms)
     open_t_image       blik      warm         A    152.0 (iqr    6.1, p95    160.6, n 15) B    148.0 (iqr    4.1, p95    150.3, n 15)     -4.0   -2.6 %  p~ 9.6e-05  (capture A 6.1 B 5.2 ms)
n<5 open_t_image       qview     first-run    A    194.7 (iqr    0.0, p95    194.7, n  1) B    112.0 (iqr    0.0, p95    112.0, n  1)    -82.7  -42.5 %  (capture A 6.1 B 5.2 ms)
     open_t_image       qview     warm         A    113.2 (iqr    2.2, p95    118.5, n 15) B    110.7 (iqr    1.9, p95    112.9, n 15)     -2.5   -2.2 %  p~ 0.04  (capture A 6.1 B 5.3 ms)
n<5 open_t_image       swayimg   first-run    A    197.8 (iqr    0.0, p95    197.8, n  1) B    152.0 (iqr    0.0, p95    152.0, n  1)    -45.8  -23.2 %  (capture A 6.1 B 5.2 ms)
     open_t_image       swayimg   warm         A    147.2 (iqr    5.2, p95    155.6, n 15) B    149.0 (iqr    3.2, p95    155.0, n 15)     +1.8   +1.2 %  p~ 0.95  (capture A 5.7 B 5.3 ms)
n<5 open_t_map         blik      first-run    A     53.9 (iqr    0.0, p95     53.9, n  1) B     48.1 (iqr    0.0, p95     48.1, n  1)     -5.8  -10.8 %  (capture A 6.2 B 5.2 ms)
     open_t_map         blik      warm         A     49.3 (iqr    0.8, p95     50.8, n 15) B     46.9 (iqr    1.1, p95     51.2, n 15)     -2.4   -4.9 %  p~ 0.00049  (capture A 6.1 B 5.2 ms)
n<5 open_t_map         qview     first-run    A    116.4 (iqr    0.0, p95    116.4, n  1) B     31.2 (iqr    0.0, p95     31.2, n  1)    -85.2  -73.2 %  (capture A 6.1 B 5.2 ms)
     open_t_map         qview     warm         A     31.2 (iqr    1.2, p95     35.8, n 15) B     32.8 (iqr    3.3, p95     36.4, n 15)     +1.6   +5.1 %  p~ 0.95  (capture A 6.1 B 5.3 ms)
n<5 open_t_map         swayimg   first-run    A    155.6 (iqr    0.0, p95    155.6, n  1) B    104.9 (iqr    0.0, p95    104.9, n  1)    -50.7  -32.6 %  (capture A 6.1 B 5.2 ms)
     open_t_map         swayimg   warm         A    106.5 (iqr    6.4, p95    112.7, n 15) B    104.2 (iqr    4.7, p95    112.4, n 15)     -2.3   -2.2 %  p~ 0.52  (capture A 5.7 B 5.3 ms)
skip probe_capture_ms   blik      first-run    A      6.2 (iqr    0.0, p95      6.2, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -1.0  -16.1 %
skip probe_capture_ms   blik      warm         A      6.1 (iqr    0.5, p95      6.3, n 15) B      5.2 (iqr    0.1, p95      5.3, n 15)     -0.9  -14.8 %  p~ 2.4e-06
skip probe_capture_ms   qview     first-run    A      6.1 (iqr    0.0, p95      6.1, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -0.9  -14.8 %
skip probe_capture_ms   qview     warm         A      6.1 (iqr    0.5, p95      6.2, n 15) B      5.3 (iqr    0.1, p95      5.3, n 15)     -0.8  -13.1 %  p~ 2.2e-06
skip probe_capture_ms   swayimg   first-run    A      6.1 (iqr    0.0, p95      6.1, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -0.9  -14.8 %
skip probe_capture_ms   swayimg   warm         A      5.7 (iqr    0.4, p95      6.2, n 15) B      5.3 (iqr    0.0, p95      5.3, n 15)     -0.4   -7.0 %  p~ 1.4e-06
n<5 probe_delta_internal blik      first-run    A     31.3 (iqr    0.0, p95     31.3, n  1) B     24.3 (iqr    0.0, p95     24.3, n  1)     -7.0  -22.4 %  (capture A 6.2 B 5.2 ms)
iqr  probe_delta_internal blik      warm         A     27.8 (iqr    5.8, p95     34.8, n 15) B     23.6 (iqr    3.1, p95     25.3, n 15)     -4.2  -15.1 %  p~ 0.00011  (capture A 6.1 B 5.2 ms)

controls (qview, swayimg):
  control drift idle_cpu: +0.0 %, +0.0 %
  control drift idle_gtt: +0.0 %, +0.0 %
  control drift idle_rss: +3.8 %, +0.1 %
  control drift idle_vram: +0.0 %, +0.0 %
  control drift idle_vram_dev_delta: -47.2 %, -100.0 %
  control drift next_t_image: +4.2 %, +2.4 %
  control drift open_ncc_fit: +0.0 %, +0.0 %
  control drift open_t_change: +16.5 %, +0.9 %
  control drift open_t_image: -2.2 %, +1.2 %
  control drift open_t_map: +5.1 %, -2.2 %
  control drift probe_capture_ms: -13.1 %, -7.0 %

rig differences (manifests):
  graphics.open_windows.by_app_id.foot: 1  ->  -
  graphics.open_windows.count: 1  ->  0
  graphics.outputs: [{"name": "DP-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Philips Consumer Electronics Company 34M2C6500"}, {"name": "HDMI-A-1", "active": false, "mode": null, "scale": null, "adaptive_sync": null, "make_model": "HLT hotlotus2456"}]  ->  [{"name": "HEADLESS-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Unknown Unknown"}]
  rig.bench_kit: -  ->  0.2.12 (v0.2.12-2-ge34c394)
  rig.kind: display  ->  headless
  rig.mode: -  ->  3440x1440@175Hz
  rig.render_node: -  ->  /dev/dri/renderD128
  rig.renderer: -  ->  gles2
  rig.reserved_top_bottom: -  ->  [0, 24]
  rig.swaysock: -  ->  /tmp/bench-kit-blik-1000/sway-ipc.1000.485137.sock
  rig.titlebar: none (sway default_border none for the batch, D-122)  ->  none (the kit's sway-bench.conf)
  rig.wayland: -  ->  wayland-1
  rig.x11: -  ->  :1

37 of 77 rows comparable (n >= 5 both sides)
1 flagged -> FAIL
```

- 2026-10-13 12:45 parity-g80: FAIL - 8 flagged, 60 rows comparable (p-g80 vs hl-p-g80)

```
A: 2026-10-13-desktop-parity3-p-g80.csv
B: 2026-10-13-desktop-headless-parity3-hl-p-g80.csv
threshold: over max(5 %, 3 ms) for ms metrics, 5 % otherwise, AND over the larger IQR (else `iqr`); flagged only with n >= 5 both sides; deterministic metrics: any difference; tolerance metrics: every value within the bar of every other (D-019); screen times whose probe capture moved over 3 ms: `cap `, not judged (D-025); `p`: Mann-Whitney at n >= 9 both sides, shown only (D-027)
never flagged (--skip): idle_vram_dev_delta, open_ncc_fit

n<5 blik_decode_ms     blik      first-run    A     72.3 (iqr    0.0, p95     72.3, n  1) B     72.0 (iqr    0.0, p95     72.0, n  1)     -0.3   -0.4 %
     blik_decode_ms     blik      warm         A     72.8 (iqr    1.0, p95     84.3, n 20) B     72.2 (iqr    0.3, p95     73.1, n 20)     -0.6   -0.8 %  p~ 0.016
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 20) B      0.0 (iqr    0.0, p95      0.0, n 20)     +0.0   +0.0 %  p~ 1
n<5 blik_t_app_new     blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     +0.0   +0.0 %
     blik_t_app_new     blik      warm         A     38.0 (iqr    1.0, p95     39.0, n 20) B     38.0 (iqr    1.0, p95     38.0, n 20)     +0.0   +0.0 %  p~ 0.0087
n<5 blik_t_egui_winit  blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     +0.0   +0.0 %
     blik_t_egui_winit  blik      warm         A     38.0 (iqr    1.0, p95     39.0, n 20) B     38.0 (iqr    1.0, p95     38.0, n 20)     +0.0   +0.0 %  p~ 0.0087
n<5 blik_t_event_loop  blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     blik_t_event_loop  blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 20) B      1.0 (iqr    0.0, p95      1.0, n 20)     +0.0   +0.0 %  p~ 1
n<5 blik_t_first_frame blik      first-run    A     39.0 (iqr    0.0, p95     39.0, n  1) B     39.0 (iqr    0.0, p95     39.0, n  1)     +0.0   +0.0 %
     blik_t_first_frame blik      warm         A     40.0 (iqr    1.0, p95     40.0, n 20) B     39.0 (iqr    0.0, p95     40.0, n 20)     -1.0   -2.5 %  p~ 0.033
n<5 blik_t_integration blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     +0.0   +0.0 %
     blik_t_integration blik      warm         A     38.0 (iqr    0.0, p95     39.0, n 20) B     38.0 (iqr    1.0, p95     38.0, n 20)     +0.0   +0.0 %  p~ 0.013
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 20) B      0.0 (iqr    0.0, p95      0.0, n 20)     +0.0   +0.0 %  p~ 1
n<5 blik_t_wgpu_device blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -1.0   -2.6 %
     blik_t_wgpu_device blik      warm         A     38.0 (iqr    1.0, p95     39.0, n 20) B     37.0 (iqr    1.0, p95     38.0, n 20)     -1.0   -2.6 %  p~ 0.034
n<5 blik_t_wgpu_instance blik      first-run    A     26.0 (iqr    0.0, p95     26.0, n  1) B     26.0 (iqr    0.0, p95     26.0, n  1)     +0.0   +0.0 %
     blik_t_wgpu_instance blik      warm         A     27.0 (iqr    0.0, p95     27.0, n 20) B     27.0 (iqr    1.0, p95     27.0, n 20)     +0.0   +0.0 %  p~ 0.0067
n<5 blik_t_window      blik      first-run    A      2.0 (iqr    0.0, p95      2.0, n  1) B      2.0 (iqr    0.0, p95      2.0, n  1)     +0.0   +0.0 %
     blik_t_window      blik      warm         A      2.0 (iqr    0.0, p95      2.0, n 20) B      2.0 (iqr    0.0, p95      2.0, n 20)     +0.0   +0.0 %  p~ 1
n<5 blik_upload_ms     blik      first-run    A      9.7 (iqr    0.0, p95      9.7, n  1) B      8.3 (iqr    0.0, p95      8.3, n  1)     -1.4  -14.4 %
     blik_upload_ms     blik      warm         A      9.3 (iqr    0.7, p95     13.0, n 20) B      8.7 (iqr    0.7, p95     11.7, n 20)     -0.6   -6.5 %  p~ 0.061
n<5 next_t_image       blik      first-run    A     23.4 (iqr    0.0, p95     23.4, n  1) B     26.8 (iqr    0.0, p95     26.8, n  1)     +3.4  +14.5 %  (capture A 5.7 B 5.2 ms)
iqr  next_t_image       blik      warm         A     23.4 (iqr    5.4, p95     30.1, n 20) B     26.4 (iqr    0.6, p95     27.5, n 20)     +3.1  +13.3 %  p~ 0.38  (capture A 5.7 B 5.2 ms)
n<5 next_t_image       feh       first-run    A    143.4 (iqr    0.0, p95    143.4, n  1) B    148.5 (iqr    0.0, p95    148.5, n  1)     +5.1   +3.6 %  (capture A 6.3 B 5.2 ms)
     next_t_image       feh       warm         A    145.3 (iqr    3.0, p95    149.9, n 20) B    145.7 (iqr    1.8, p95    147.6, n 20)     +0.4   +0.3 %  p~ 0.53  (capture A 5.7 B 5.2 ms)
n<5 next_t_image       geeqie    first-run    A     83.9 (iqr    0.0, p95     83.9, n  1) B     80.3 (iqr    0.0, p95     80.3, n  1)     -3.6   -4.3 %  (capture A 6.3 B 5.0 ms)
     next_t_image       geeqie    warm         A     78.3 (iqr    4.4, p95     94.3, n 20) B     82.0 (iqr    4.5, p95     84.1, n 20)     +3.7   +4.7 %  p~ 0.32  (capture A 5.7 B 5.2 ms)
n<5 next_t_image       imv       first-run    A     76.5 (iqr    0.0, p95     76.5, n  1) B     67.5 (iqr    0.0, p95     67.5, n  1)     -9.0  -11.8 %  (capture A 6.3 B 5.2 ms)
     next_t_image       imv       warm         A     69.8 (iqr    6.0, p95     74.2, n 20) B     68.2 (iqr    1.9, p95     73.9, n 20)     -1.6   -2.3 %  p~ 0.82  (capture A 6.1 B 5.2 ms)
n<5 next_t_image       loupe     first-run    A     40.6 (iqr    0.0, p95     40.6, n  1) B     29.9 (iqr    0.0, p95     29.9, n  1)    -10.7  -26.4 %  (capture A 6.3 B 5.2 ms)
FLAG next_t_image       loupe     warm         A     34.4 (iqr    4.7, p95     38.3, n 20) B     29.6 (iqr    0.7, p95     30.1, n 20)     -4.8  -14.0 %  p~ 4.2e-06  (capture A 5.8 B 5.1 ms)
n<5 next_t_image       nomacs    first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     37.9 (iqr    0.0, p95     37.9, n  1)     -0.1   -0.3 %  (capture A 5.7 B 5.2 ms)
     next_t_image       nomacs    warm         A     38.4 (iqr    1.2, p95     43.8, n 20) B     38.9 (iqr    2.8, p95     46.0, n 20)     +0.5   +1.3 %  p~ 0.06  (capture A 5.8 B 5.2 ms)
n<5 next_t_image       nsxiv     first-run    A     99.9 (iqr    0.0, p95     99.9, n  1) B    109.8 (iqr    0.0, p95    109.8, n  1)     +9.9   +9.9 %  (capture A 5.7 B 5.2 ms)
FLAG next_t_image       nsxiv     warm         A     99.8 (iqr    1.0, p95    119.7, n 20) B    108.3 (iqr    4.9, p95    111.0, n 20)     +8.5   +8.5 %  p~ 0.003  (capture A 5.7 B 5.2 ms)
n<5 next_t_image       oculante  first-run    A     89.9 (iqr    0.0, p95     89.9, n  1) B     82.8 (iqr    0.0, p95     82.8, n  1)     -7.1   -7.9 %  (capture A 5.7 B 5.2 ms)
FLAG next_t_image       oculante  warm         A     90.0 (iqr    2.4, p95     95.7, n 20) B     82.3 (iqr    1.6, p95     87.1, n 20)     -7.6   -8.5 %  p~ 1.7e-05  (capture A 5.7 B 5.2 ms)
  next_t_image       pqiv      first-run    only on side A
n<5 next_t_image       qview     first-run    A     31.0 (iqr    0.0, p95     31.0, n  1) B     31.8 (iqr    0.0, p95     31.8, n  1)     +0.8   +2.6 %  (capture A 6.2 B 5.2 ms)
     next_t_image       qview     warm         A     32.0 (iqr    3.8, p95     34.0, n 20) B     31.9 (iqr    3.1, p95     32.3, n 20)     -0.1   -0.5 %  p~ 0.5  (capture A 5.8 B 5.2 ms)
n<5 next_t_image       swayimg   first-run    A     42.9 (iqr    0.0, p95     42.9, n  1) B     44.1 (iqr    0.0, p95     44.1, n  1)     +1.2   +2.8 %  (capture A 5.7 B 5.2 ms)
     next_t_image       swayimg   warm         A     42.6 (iqr    5.7, p95     48.5, n 20) B     43.1 (iqr    1.4, p95     47.9, n 20)     +0.5   +1.2 %  p~ 0.12  (capture A 5.7 B 5.2 ms)
n<5 next_t_image       xnviewmp  first-run    A    101.1 (iqr    0.0, p95    101.1, n  1) B     91.4 (iqr    0.0, p95     91.4, n  1)     -9.7   -9.6 %  (capture A 6.2 B 5.2 ms)
     next_t_image       xnviewmp  warm         A     91.9 (iqr    4.2, p95     97.1, n 20) B     91.2 (iqr    4.6, p95     99.6, n 20)     -0.7   -0.7 %  p~ 0.91  (capture A 6.1 B 5.2 ms)
skip open_ncc_fit       blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 20) B      1.0 (iqr    0.0, p95      1.0, n 20)     +0.0   +0.0 %  p~ 1
skip open_ncc_fit       feh       first-run    A     -0.0 (iqr    0.0, p95     -0.0, n  1) B     -0.0 (iqr    0.0, p95     -0.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       feh       warm         A     -0.0 (iqr    0.0, p95     -0.0, n 20) B     -0.0 (iqr    0.0, p95     -0.0, n 20)     +0.0   +0.0 %  p~ 1
skip open_ncc_fit       geeqie    first-run    A      0.4 (iqr    0.0, p95      0.4, n  1) B      0.2 (iqr    0.0, p95      0.2, n  1)     -0.2  -50.0 %
skip open_ncc_fit       geeqie    warm         A      0.4 (iqr    0.0, p95      0.4, n 20) B      0.4 (iqr    0.0, p95      0.7, n 20)     +0.0   +0.0 %  p~ 0.04
skip open_ncc_fit       imv       first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       imv       warm         A      1.0 (iqr    0.0, p95      1.0, n 20) B      1.0 (iqr    0.0, p95      1.0, n 20)     +0.0   +0.0 %  p~ 1
skip open_ncc_fit       loupe     first-run    A      0.8 (iqr    0.0, p95      0.8, n  1) B      0.8 (iqr    0.0, p95      0.8, n  1)     +0.0   +0.0 %
skip open_ncc_fit       loupe     warm         A      0.8 (iqr    0.0, p95      0.8, n 20) B      0.8 (iqr    0.0, p95      0.8, n 20)     +0.0   +0.0 %  p~ 1
skip open_ncc_fit       nomacs    first-run    A      0.7 (iqr    0.0, p95      0.7, n  1) B      0.7 (iqr    0.0, p95      0.7, n  1)     +0.0   +0.0 %
skip open_ncc_fit       nomacs    warm         A      0.7 (iqr    0.0, p95      0.7, n 20) B      0.7 (iqr    0.0, p95      0.7, n 20)     +0.0   +0.0 %  p~ 1
skip open_ncc_fit       nsxiv     first-run    A      0.3 (iqr    0.0, p95      0.3, n  1) B      0.3 (iqr    0.0, p95      0.3, n  1)     +0.0   +0.0 %
skip open_ncc_fit       nsxiv     warm         A      0.3 (iqr    0.0, p95      0.3, n 20) B      0.3 (iqr    0.0, p95      0.3, n 20)     +0.0   +0.0 %  p~ 1
skip open_ncc_fit       oculante  first-run    A      0.8 (iqr    0.0, p95      0.8, n  1) B      0.8 (iqr    0.0, p95      0.8, n  1)     +0.0   +0.0 %
skip open_ncc_fit       oculante  warm         A      0.8 (iqr    0.0, p95      0.8, n 20) B      0.8 (iqr    0.0, p95      0.8, n 20)     +0.0   +0.0 %  p~ 1
skip open_ncc_fit       pqiv      first-run    A      0.4 (iqr    0.0, p95      0.4, n  1) B      0.4 (iqr    0.0, p95      0.4, n  1)     +0.0   +0.0 %
skip open_ncc_fit       pqiv      warm         A      0.4 (iqr    0.0, p95      0.4, n 20) B      0.4 (iqr    0.0, p95      0.4, n 20)     +0.0   +0.0 %  p~ 1
skip open_ncc_fit       qview     first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       qview     warm         A      1.0 (iqr    0.0, p95      1.0, n 20) B      1.0 (iqr    0.0, p95      1.0, n 20)     +0.0   +0.0 %  p~ 1
skip open_ncc_fit       swayimg   first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       swayimg   warm         A      1.0 (iqr    0.0, p95      1.0, n 20) B      1.0 (iqr    0.0, p95      1.0, n 20)     +0.0   +0.0 %  p~ 1
skip open_ncc_fit       xnviewmp  first-run    A      0.7 (iqr    0.0, p95      0.7, n  1) B      0.7 (iqr    0.0, p95      0.7, n  1)     +0.0   +0.0 %
skip open_ncc_fit       xnviewmp  warm         A      0.7 (iqr    0.0, p95      0.7, n 20) B      0.7 (iqr    0.0, p95      0.7, n 20)     +0.0   +0.0 %  p~ 1
n<5 open_t_change      blik      first-run    A     54.5 (iqr    0.0, p95     54.5, n  1) B     54.1 (iqr    0.0, p95     54.1, n  1)     -0.4   -0.7 %  (capture A 5.7 B 5.2 ms)
     open_t_change      blik      warm         A     53.8 (iqr    0.6, p95     54.6, n 20) B     54.9 (iqr    2.3, p95     57.1, n 20)     +1.0   +1.9 %  p~ 0.35  (capture A 5.7 B 5.2 ms)
n<5 open_t_change      feh       first-run    A    169.0 (iqr    0.0, p95    169.0, n  1) B    158.7 (iqr    0.0, p95    158.7, n  1)    -10.3   -6.1 %  (capture A 6.3 B 5.2 ms)
     open_t_change      feh       warm         A    156.9 (iqr    1.1, p95    160.2, n 20) B    152.9 (iqr    0.7, p95    154.4, n 20)     -4.0   -2.5 %  p~ 4.5e-07  (capture A 5.7 B 5.2 ms)
n<5 open_t_change      geeqie    first-run    A    770.5 (iqr    0.0, p95    770.5, n  1) B    414.1 (iqr    0.0, p95    414.1, n  1)   -356.4  -46.3 %  (capture A 6.3 B 5.0 ms)
     open_t_change      geeqie    warm         A    412.6 (iqr   15.7, p95    433.0, n 20) B    410.4 (iqr    4.8, p95    606.2, n 20)     -2.2   -0.5 %  p~ 1  (capture A 5.7 B 5.2 ms)
n<5 open_t_change      imv       first-run    A     64.8 (iqr    0.0, p95     64.8, n  1) B     98.7 (iqr    0.0, p95     98.7, n  1)    +33.9  +52.3 %  (capture A 6.3 B 5.2 ms)
FLAG open_t_change      imv       warm         A     46.4 (iqr    0.5, p95     53.3, n 20) B     99.2 (iqr    1.9, p95    102.3, n 20)    +52.9 +113.9 %  p~ 6.6e-08  (capture A 6.1 B 5.2 ms)
n<5 open_t_change      loupe     first-run    A    497.2 (iqr    0.0, p95    497.2, n  1) B    162.4 (iqr    0.0, p95    162.4, n  1)   -334.8  -67.3 %  (capture A 6.3 B 5.2 ms)
FLAG open_t_change      loupe     warm         A    138.4 (iqr    1.4, p95    144.7, n 20) B    157.9 (iqr    5.3, p95    166.3, n 20)    +19.5  +14.1 %  p~ 6.8e-08  (capture A 5.8 B 5.1 ms)
n<5 open_t_change      nomacs    first-run    A    121.0 (iqr    0.0, p95    121.0, n  1) B     91.3 (iqr    0.0, p95     91.3, n  1)    -29.7  -24.5 %  (capture A 5.7 B 5.2 ms)
     open_t_change      nomacs    warm         A     80.9 (iqr    5.3, p95     87.7, n 20) B     83.0 (iqr    4.0, p95     91.5, n 20)     +2.1   +2.7 %  p~ 0.75  (capture A 5.8 B 5.2 ms)
n<5 open_t_change      nsxiv     first-run    A     87.6 (iqr    0.0, p95     87.6, n  1) B     82.9 (iqr    0.0, p95     82.9, n  1)     -4.7   -5.4 %  (capture A 5.7 B 5.2 ms)
     open_t_change      nsxiv     warm         A     82.4 (iqr    2.2, p95     87.3, n 20) B     84.3 (iqr    3.1, p95     87.5, n 20)     +1.9   +2.4 %  p~ 0.36  (capture A 5.7 B 5.2 ms)
n<5 open_t_change      oculante  first-run    A    111.7 (iqr    0.0, p95    111.7, n  1) B     62.8 (iqr    0.0, p95     62.8, n  1)    -48.9  -43.8 %  (capture A 5.7 B 5.2 ms)
     open_t_change      oculante  warm         A     64.5 (iqr    1.2, p95     67.2, n 20) B     61.6 (iqr    1.7, p95     63.7, n 20)     -2.9   -4.4 %  p~ 2e-05  (capture A 5.7 B 5.2 ms)
n<5 open_t_change      pqiv      first-run    A    266.7 (iqr    0.0, p95    266.7, n  1) B    267.0 (iqr    0.0, p95    267.0, n  1)     +0.3   +0.1 %  (capture A 5.7 B 5.3 ms)
FLAG open_t_change      pqiv      warm         A    207.4 (iqr    6.1, p95    217.7, n 20) B    263.9 (iqr    5.7, p95    273.3, n 20)    +56.5  +27.2 %  p~ 6.7e-08  (capture A 6.7 B 5.4 ms)
n<5 open_t_change      qview     first-run    A     36.9 (iqr    0.0, p95     36.9, n  1) B     46.9 (iqr    0.0, p95     46.9, n  1)    +10.0  +27.1 %  (capture A 6.2 B 5.2 ms)
FLAG open_t_change      qview     warm         A     37.2 (iqr    4.5, p95     47.7, n 20) B     44.5 (iqr    3.1, p95     46.4, n 20)     +7.2  +19.5 %  p~ 0.00053  (capture A 5.8 B 5.2 ms)
n<5 open_t_change      swayimg   first-run    A    138.6 (iqr    0.0, p95    138.6, n  1) B    133.8 (iqr    0.0, p95    133.8, n  1)     -4.8   -3.5 %  (capture A 5.7 B 5.2 ms)
     open_t_change      swayimg   warm         A    141.8 (iqr    4.4, p95    144.4, n 20) B    139.7 (iqr    2.4, p95    142.7, n 20)     -2.1   -1.5 %  p~ 0.35  (capture A 5.7 B 5.2 ms)
n<5 open_t_change      xnviewmp  first-run    A    945.4 (iqr    0.0, p95    945.4, n  1) B    175.6 (iqr    0.0, p95    175.6, n  1)   -769.8  -81.4 %  (capture A 6.2 B 5.2 ms)
     open_t_change      xnviewmp  warm         A    171.9 (iqr    2.3, p95    176.6, n 20) B    171.2 (iqr    2.2, p95    175.7, n 20)     -0.8   -0.4 %  p~ 0.77  (capture A 6.1 B 5.2 ms)
n<5 open_t_image       blik      first-run    A    152.5 (iqr    0.0, p95    152.5, n  1) B    146.5 (iqr    0.0, p95    146.5, n  1)     -6.0   -3.9 %  (capture A 5.7 B 5.2 ms)
     open_t_image       blik      warm         A    151.6 (iqr    3.6, p95    167.2, n 20) B    150.2 (iqr    5.5, p95    152.5, n 20)     -1.3   -0.9 %  p~ 0.18  (capture A 5.7 B 5.2 ms)
n<5 open_t_image       feh       first-run    A    178.8 (iqr    0.0, p95    178.8, n  1) B    166.7 (iqr    0.0, p95    166.7, n  1)    -12.1   -6.8 %  (capture A 6.3 B 5.2 ms)
     open_t_image       feh       warm         A    167.1 (iqr    1.7, p95    172.1, n 20) B    160.1 (iqr    0.6, p95    161.2, n 20)     -6.9   -4.1 %  p~ 6.7e-08  (capture A 5.7 B 5.2 ms)
n<5 open_t_image       geeqie    first-run    A    833.0 (iqr    0.0, p95    833.0, n  1) B    507.4 (iqr    0.0, p95    507.4, n  1)   -325.6  -39.1 %  (capture A 6.3 B 5.0 ms)
     open_t_image       geeqie    warm         A    521.4 (iqr   23.2, p95    557.5, n 20) B    502.8 (iqr    7.0, p95    614.0, n 20)    -18.6   -3.6 %  p~ 2.6e-05  (capture A 5.7 B 5.2 ms)
n<5 open_t_image       imv       first-run    A    122.2 (iqr    0.0, p95    122.2, n  1) B    106.5 (iqr    0.0, p95    106.5, n  1)    -15.7  -12.8 %  (capture A 6.3 B 5.2 ms)
     open_t_image       imv       warm         A    107.5 (iqr    4.1, p95    112.5, n 20) B    107.1 (iqr    1.9, p95    110.0, n 20)     -0.4   -0.4 %  p~ 0.68  (capture A 6.1 B 5.2 ms)
n<5 open_t_image       loupe     first-run    A    566.2 (iqr    0.0, p95    566.2, n  1) B    218.8 (iqr    0.0, p95    218.8, n  1)   -347.4  -61.4 %  (capture A 6.3 B 5.2 ms)
     open_t_image       loupe     warm         A    219.6 (iqr    7.0, p95    225.6, n 20) B    219.2 (iqr   10.8, p95    228.1, n 20)     -0.4   -0.2 %  p~ 0.92  (capture A 5.8 B 5.1 ms)
n<5 open_t_image       nomacs    first-run    A    210.9 (iqr    0.0, p95    210.9, n  1) B    180.7 (iqr    0.0, p95    180.7, n  1)    -30.2  -14.3 %  (capture A 5.7 B 5.2 ms)
     open_t_image       nomacs    warm         A    181.8 (iqr   20.1, p95    204.5, n 20) B    177.9 (iqr   19.4, p95    222.2, n 20)     -3.9   -2.1 %  p~ 0.21  (capture A 5.8 B 5.2 ms)
n<5 open_t_image       nsxiv     first-run    A    139.8 (iqr    0.0, p95    139.8, n  1) B    132.6 (iqr    0.0, p95    132.6, n  1)     -7.2   -5.2 %  (capture A 5.7 B 5.2 ms)
     open_t_image       nsxiv     warm         A    134.1 (iqr    4.4, p95    142.3, n 20) B    135.4 (iqr    5.0, p95    139.2, n 20)     +1.4   +1.0 %  p~ 0.59  (capture A 5.7 B 5.2 ms)
n<5 open_t_image       oculante  first-run    A    175.1 (iqr    0.0, p95    175.1, n  1) B    122.2 (iqr    0.0, p95    122.2, n  1)    -52.9  -30.2 %  (capture A 5.7 B 5.2 ms)
     open_t_image       oculante  warm         A    124.5 (iqr    2.2, p95    129.5, n 20) B    119.5 (iqr    2.0, p95    124.5, n 20)     -5.0   -4.1 %  p~ 3.7e-05  (capture A 5.7 B 5.2 ms)
n<5 open_t_image       pqiv      first-run    A    337.3 (iqr    0.0, p95    337.3, n  1) B    276.6 (iqr    0.0, p95    276.6, n  1)    -60.7  -18.0 %  (capture A 5.7 B 5.3 ms)
     open_t_image       pqiv      warm         A    272.9 (iqr    4.2, p95    289.6, n 20) B    274.6 (iqr    4.7, p95    281.9, n 20)     +1.8   +0.6 %  p~ 0.7  (capture A 6.7 B 5.4 ms)
n<5 open_t_image       qview     first-run    A    111.4 (iqr    0.0, p95    111.4, n  1) B    110.1 (iqr    0.0, p95    110.1, n  1)     -1.3   -1.2 %  (capture A 6.2 B 5.2 ms)
     open_t_image       qview     warm         A    112.8 (iqr    1.4, p95    118.6, n 20) B    109.2 (iqr    3.3, p95    112.8, n 20)     -3.6   -3.2 %  p~ 1.8e-05  (capture A 5.8 B 5.2 ms)
n<5 open_t_image       swayimg   first-run    A    146.6 (iqr    0.0, p95    146.6, n  1) B    143.3 (iqr    0.0, p95    143.3, n  1)     -3.3   -2.3 %  (capture A 5.7 B 5.2 ms)
     open_t_image       swayimg   warm         A    151.6 (iqr    5.3, p95    152.9, n 20) B    148.8 (iqr    2.4, p95    152.8, n 20)     -2.8   -1.9 %  p~ 0.3  (capture A 5.7 B 5.2 ms)
n<5 open_t_image       xnviewmp  first-run    A    958.8 (iqr    0.0, p95    958.8, n  1) B    185.6 (iqr    0.0, p95    185.6, n  1)   -773.2  -80.6 %  (capture A 6.2 B 5.2 ms)
     open_t_image       xnviewmp  warm         A    183.2 (iqr    2.1, p95    188.6, n 20) B    181.3 (iqr    2.5, p95    185.9, n 20)     -1.9   -1.0 %  p~ 0.22  (capture A 6.1 B 5.2 ms)
n<5 open_t_map         blik      first-run    A     50.3 (iqr    0.0, p95     50.3, n  1) B     47.7 (iqr    0.0, p95     47.7, n  1)     -2.6   -5.2 %  (capture A 5.7 B 5.2 ms)
     open_t_map         blik      warm         A     49.5 (iqr    0.6, p95     50.2, n 20) B     48.5 (iqr    4.2, p95     52.0, n 20)     -1.0   -2.0 %  p~ 0.64  (capture A 5.7 B 5.2 ms)
n<5 open_t_map         feh       first-run    A    163.4 (iqr    0.0, p95    163.4, n  1) B    153.3 (iqr    0.0, p95    153.3, n  1)    -10.1   -6.2 %  (capture A 6.3 B 5.2 ms)
     open_t_map         feh       warm         A    152.0 (iqr    1.5, p95    153.2, n 20) B    148.9 (iqr    0.6, p95    149.9, n 20)     -3.1   -2.0 %  p~ 3.7e-06  (capture A 5.7 B 5.2 ms)
n<5 open_t_map         geeqie    first-run    A    754.9 (iqr    0.0, p95    754.9, n  1) B    408.4 (iqr    0.0, p95    408.4, n  1)   -346.5  -45.9 %  (capture A 6.3 B 5.0 ms)
     open_t_map         geeqie    warm         A    404.0 (iqr    8.4, p95    425.1, n 20) B    402.6 (iqr    3.0, p95    408.4, n 20)     -1.4   -0.3 %  p~ 0.57  (capture A 5.7 B 5.2 ms)
n<5 open_t_map         imv       first-run    A     50.7 (iqr    0.0, p95     50.7, n  1) B     43.1 (iqr    0.0, p95     43.1, n  1)     -7.6  -15.0 %  (capture A 6.3 B 5.2 ms)
     open_t_map         imv       warm         A     40.0 (iqr    0.4, p95     40.5, n 20) B     42.4 (iqr    1.1, p95     43.0, n 20)     +2.4   +6.0 %  p~ 0.007  (capture A 6.1 B 5.2 ms)
n<5 open_t_map         loupe     first-run    A    483.7 (iqr    0.0, p95    483.7, n  1) B    144.2 (iqr    0.0, p95    144.2, n  1)   -339.5  -70.2 %  (capture A 6.3 B 5.2 ms)
FLAG open_t_map         loupe     warm         A    131.6 (iqr    0.5, p95    134.4, n 20) B    143.9 (iqr    4.0, p95    148.1, n 20)    +12.3   +9.3 %  p~ 6.7e-08  (capture A 5.8 B 5.1 ms)
n<5 open_t_map         nomacs    first-run    A     88.0 (iqr    0.0, p95     88.0, n  1) B     60.6 (iqr    0.0, p95     60.6, n  1)    -27.4  -31.1 %  (capture A 5.7 B 5.2 ms)
     open_t_map         nomacs    warm         A     53.8 (iqr    0.7, p95     63.0, n 20) B     54.0 (iqr    9.0, p95     60.9, n 20)     +0.2   +0.5 %  p~ 0.42  (capture A 5.8 B 5.2 ms)
n<5 open_t_map         nsxiv     first-run    A     82.2 (iqr    0.0, p95     82.2, n  1) B     78.6 (iqr    0.0, p95     78.6, n  1)     -3.6   -4.4 %  (capture A 5.7 B 5.2 ms)
     open_t_map         nsxiv     warm         A     77.0 (iqr    3.7, p95     81.2, n 20) B     79.4 (iqr    2.6, p95     83.6, n 20)     +2.4   +3.1 %  p~ 0.096  (capture A 5.7 B 5.2 ms)
n<5 open_t_map         oculante  first-run    A    106.0 (iqr    0.0, p95    106.0, n  1) B     56.5 (iqr    0.0, p95     56.5, n  1)    -49.5  -46.7 %  (capture A 5.7 B 5.2 ms)
     open_t_map         oculante  warm         A     58.0 (iqr    0.4, p95     58.6, n 20) B     56.0 (iqr    3.4, p95     60.0, n 20)     -2.0   -3.5 %  p~ 0.031  (capture A 5.7 B 5.2 ms)
n<5 open_t_map         pqiv      first-run    A    259.3 (iqr    0.0, p95    259.3, n  1) B    197.6 (iqr    0.0, p95    197.6, n  1)    -61.7  -23.8 %  (capture A 5.7 B 5.3 ms)
     open_t_map         pqiv      warm         A    199.9 (iqr    3.1, p95    204.8, n 20) B    199.0 (iqr    5.0, p95    206.5, n 20)     -0.9   -0.4 %  p~ 0.78  (capture A 6.7 B 5.4 ms)
n<5 open_t_map         qview     first-run    A     31.5 (iqr    0.0, p95     31.5, n  1) B     30.9 (iqr    0.0, p95     30.9, n  1)     -0.6   -1.9 %  (capture A 6.2 B 5.2 ms)
     open_t_map         qview     warm         A     31.2 (iqr    3.8, p95     36.1, n 20) B     33.2 (iqr    3.2, p95     36.6, n 20)     +1.9   +6.1 %  p~ 0.94  (capture A 5.8 B 5.2 ms)
n<5 open_t_map         swayimg   first-run    A    104.9 (iqr    0.0, p95    104.9, n  1) B    103.3 (iqr    0.0, p95    103.3, n  1)     -1.6   -1.5 %  (capture A 5.7 B 5.2 ms)
     open_t_map         swayimg   warm         A    104.4 (iqr    5.4, p95    113.2, n 20) B    104.1 (iqr    1.3, p95    109.4, n 20)     -0.3   -0.3 %  p~ 0.45  (capture A 5.7 B 5.2 ms)
n<5 open_t_map         xnviewmp  first-run    A    914.1 (iqr    0.0, p95    914.1, n  1) B    139.7 (iqr    0.0, p95    139.7, n  1)   -774.4  -84.7 %  (capture A 6.2 B 5.2 ms)
     open_t_map         xnviewmp  warm         A    136.9 (iqr    3.7, p95    141.2, n 20) B    137.7 (iqr    4.3, p95    140.0, n 20)     +0.8   +0.5 %  p~ 0.59  (capture A 6.1 B 5.2 ms)
skip probe_capture_ms   blik      first-run    A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -0.5   -8.8 %
skip probe_capture_ms   blik      warm         A      5.7 (iqr    0.5, p95      6.3, n 20) B      5.2 (iqr    0.1, p95      5.3, n 20)     -0.5   -8.8 %  p~ 2.7e-08
skip probe_capture_ms   feh       first-run    A      6.3 (iqr    0.0, p95      6.3, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -1.1  -17.5 %
skip probe_capture_ms   feh       warm         A      5.7 (iqr    0.5, p95      6.3, n 20) B      5.2 (iqr    0.1, p95      5.3, n 20)     -0.5   -8.8 %  p~ 3.7e-08
skip probe_capture_ms   geeqie    first-run    A      6.3 (iqr    0.0, p95      6.3, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -1.3  -20.6 %
skip probe_capture_ms   geeqie    warm         A      5.7 (iqr    0.4, p95      6.3, n 20) B      5.2 (iqr    0.0, p95      5.3, n 20)     -0.5   -8.8 %  p~ 1.4e-08
skip probe_capture_ms   imv       first-run    A      6.3 (iqr    0.0, p95      6.3, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -1.1  -17.5 %
skip probe_capture_ms   imv       warm         A      6.1 (iqr    0.5, p95      6.3, n 20) B      5.2 (iqr    0.0, p95      5.3, n 20)     -0.9  -14.8 %  p~ 3.5e-08
skip probe_capture_ms   loupe     first-run    A      6.3 (iqr    0.0, p95      6.3, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -1.1  -17.5 %
skip probe_capture_ms   loupe     warm         A      5.8 (iqr    0.5, p95      6.3, n 20) B      5.1 (iqr    0.2, p95      5.2, n 20)     -0.8  -12.8 %  p~ 4.2e-08
skip probe_capture_ms   nomacs    first-run    A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -0.5   -8.8 %
skip probe_capture_ms   nomacs    warm         A      5.8 (iqr    0.5, p95      6.2, n 20) B      5.2 (iqr    0.1, p95      5.3, n 20)     -0.6  -11.1 %  p~ 4e-08
skip probe_capture_ms   nsxiv     first-run    A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -0.5   -8.8 %
skip probe_capture_ms   nsxiv     warm         A      5.7 (iqr    0.4, p95      6.3, n 20) B      5.2 (iqr    0.3, p95      5.3, n 20)     -0.5   -8.8 %  p~ 3.8e-08
skip probe_capture_ms   oculante  first-run    A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -0.5   -8.8 %
skip probe_capture_ms   oculante  warm         A      5.7 (iqr    0.6, p95      6.3, n 20) B      5.2 (iqr    0.2, p95      5.3, n 20)     -0.5   -8.8 %  p~ 4.2e-08
skip probe_capture_ms   pqiv      first-run    A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.3 (iqr    0.0, p95      5.3, n  1)     -0.4   -7.0 %
skip probe_capture_ms   pqiv      warm         A      6.7 (iqr    0.3, p95      6.9, n 20) B      5.4 (iqr    0.0, p95      5.5, n 20)     -1.2  -18.8 %  p~ 3.5e-08
skip probe_capture_ms   qview     first-run    A      6.2 (iqr    0.0, p95      6.2, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -1.0  -16.1 %
skip probe_capture_ms   qview     warm         A      5.8 (iqr    0.4, p95      6.2, n 20) B      5.2 (iqr    0.1, p95      5.3, n 20)     -0.6  -11.1 %  p~ 3.9e-08
skip probe_capture_ms   swayimg   first-run    A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -0.5   -8.8 %
skip probe_capture_ms   swayimg   warm         A      5.7 (iqr    0.4, p95      6.2, n 20) B      5.2 (iqr    0.1, p95      5.3, n 20)     -0.5   -7.9 %  p~ 2.8e-08
skip probe_capture_ms   xnviewmp  first-run    A      6.2 (iqr    0.0, p95      6.2, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -1.0  -16.1 %
skip probe_capture_ms   xnviewmp  warm         A      6.1 (iqr    0.5, p95      6.2, n 20) B      5.2 (iqr    0.1, p95      5.3, n 20)     -0.9  -14.8 %  p~ 4e-08
n<5 probe_delta_internal blik      first-run    A     26.2 (iqr    0.0, p95     26.2, n  1) B     22.4 (iqr    0.0, p95     22.4, n  1)     -3.8  -14.5 %  (capture A 5.7 B 5.2 ms)
     probe_delta_internal blik      warm         A     24.9 (iqr    3.6, p95     28.5, n 20) B     24.2 (iqr    3.2, p95     27.1, n 20)     -0.7   -2.8 %  p~ 0.42  (capture A 5.7 B 5.2 ms)

controls (qview, swayimg):
  control drift next_t_image: -0.5 %, +1.2 %
  control drift open_ncc_fit: +0.0 %, +0.0 %
  control drift open_t_change: +19.5 %, -1.5 %
  control drift open_t_image: -3.2 %, -1.9 %
  control drift open_t_map: +6.1 %, -0.3 %
  control drift probe_capture_ms: -11.1 %, -7.9 %

invalid rows:
  invalid rows: ('next_t_image', 'pqiv', 'first-run') A 0 B 1
  invalid rows: ('next_t_image', 'pqiv', 'warm') A 20 B 20

rig differences (manifests):
  graphics.open_windows.by_app_id.foot: 1  ->  -
  graphics.open_windows.count: 1  ->  0
  graphics.outputs: [{"name": "DP-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Philips Consumer Electronics Company 34M2C6500"}, {"name": "HDMI-A-1", "active": false, "mode": null, "scale": null, "adaptive_sync": null, "make_model": "HLT hotlotus2456"}]  ->  [{"name": "HEADLESS-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Unknown Unknown"}]
  owner_canaries.dead_after: []  ->  ["claude 450887"]
  rig.bench_kit: -  ->  0.2.12 (v0.2.12-2-ge34c394)
  rig.kind: display  ->  headless
  rig.mode: -  ->  3440x1440@175Hz
  rig.render_node: -  ->  /dev/dri/renderD128
  rig.renderer: -  ->  gles2
  rig.reserved_top_bottom: -  ->  [0, 24]
  rig.swaysock: -  ->  /tmp/bench-kit-blik-1000/sway-ipc.1000.734773.sock
  rig.titlebar: none (sway default_border none for the batch, D-122)  ->  none (the kit's sway-bench.conf)
  rig.wayland: -  ->  wayland-1
  rig.x11: -  ->  :1

60 of 168 rows comparable (n >= 5 both sides)
8 flagged -> FAIL
```

- 2026-10-13 12:45 parity-gallery: PASS - 0 flagged, 15 rows comparable (p-gallery vs hl-p-gallery)

```
A: 2026-10-13-desktop-parity3-p-gallery.csv
B: 2026-10-13-desktop-headless-parity3-hl-p-gallery.csv
threshold: over max(5 %, 3 ms) for ms metrics, 5 % otherwise, AND over the larger IQR (else `iqr`); flagged only with n >= 5 both sides; deterministic metrics: any difference; tolerance metrics: every value within the bar of every other (D-019); screen times whose probe capture moved over 3 ms: `cap `, not judged (D-025); `p`: Mann-Whitney at n >= 9 both sides, shown only (D-027)
never flagged (--skip): idle_vram_dev_delta, open_ncc_fit

n<5 blik_decode_ms     blik      first-run    A     72.2 (iqr    0.0, p95     72.2, n  1) B     72.6 (iqr    0.0, p95     72.6, n  1)     +0.4   +0.6 %
n<5 blik_decode_ms     blik      gallery-first-run A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_decode_ms     blik      gallery-warm A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
n<5 blik_decode_ms     blik      warm         A     72.1 (iqr    0.0, p95     72.1, n  1) B     72.4 (iqr    0.0, p95     72.4, n  1)     +0.3   +0.4 %
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
n<5 blik_scale_ms      blik      gallery-first-run A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      gallery-warm A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
n<5 blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
n<5 blik_t_app_new     blik      first-run    A     36.0 (iqr    0.0, p95     36.0, n  1) B     35.0 (iqr    0.0, p95     35.0, n  1)     -1.0   -2.8 %
n<5 blik_t_app_new     blik      gallery-first-run A    128.0 (iqr    0.0, p95    128.0, n  1) B    127.0 (iqr    0.0, p95    127.0, n  1)     -1.0   -0.8 %
     blik_t_app_new     blik      gallery-warm A    127.0 (iqr    0.0, p95    127.0, n  5) B    125.0 (iqr    0.0, p95    126.0, n  5)     -2.0   -1.6 %
n<5 blik_t_app_new     blik      warm         A     38.0 (iqr    0.0, p95     38.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -2.0   -5.3 %
n<5 blik_t_egui_winit  blik      first-run    A     36.0 (iqr    0.0, p95     36.0, n  1) B     35.0 (iqr    0.0, p95     35.0, n  1)     -1.0   -2.8 %
n<5 blik_t_egui_winit  blik      gallery-first-run A    128.0 (iqr    0.0, p95    128.0, n  1) B    127.0 (iqr    0.0, p95    127.0, n  1)     -1.0   -0.8 %
     blik_t_egui_winit  blik      gallery-warm A    127.0 (iqr    0.0, p95    127.0, n  5) B    125.0 (iqr    0.0, p95    125.0, n  5)     -2.0   -1.6 %
n<5 blik_t_egui_winit  blik      warm         A     38.0 (iqr    0.0, p95     38.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -2.0   -5.3 %
n<5 blik_t_event_loop  blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     -1.0 -100.0 %
n<5 blik_t_event_loop  blik      gallery-first-run A     90.0 (iqr    0.0, p95     90.0, n  1) B     90.0 (iqr    0.0, p95     90.0, n  1)     +0.0   +0.0 %
     blik_t_event_loop  blik      gallery-warm A     90.0 (iqr    0.0, p95     90.0, n  5) B     89.0 (iqr    0.0, p95     89.0, n  5)     -1.0   -1.1 %
n<5 blik_t_event_loop  blik      warm         A      1.0 (iqr    0.0, p95      1.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     -1.0 -100.0 %
n<5 blik_t_first_frame blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -2.0   -5.3 %
n<5 blik_t_first_frame blik      gallery-first-run A    129.0 (iqr    0.0, p95    129.0, n  1) B    128.0 (iqr    0.0, p95    128.0, n  1)     -1.0   -0.8 %
     blik_t_first_frame blik      gallery-warm A    128.0 (iqr    1.0, p95    129.0, n  5) B    126.0 (iqr    0.0, p95    127.0, n  5)     -2.0   -1.6 %
n<5 blik_t_first_frame blik      warm         A     39.0 (iqr    0.0, p95     39.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     -1.0   -2.6 %
n<5 blik_t_integration blik      first-run    A     36.0 (iqr    0.0, p95     36.0, n  1) B     35.0 (iqr    0.0, p95     35.0, n  1)     -1.0   -2.8 %
n<5 blik_t_integration blik      gallery-first-run A    127.0 (iqr    0.0, p95    127.0, n  1) B    127.0 (iqr    0.0, p95    127.0, n  1)     +0.0   +0.0 %
     blik_t_integration blik      gallery-warm A    127.0 (iqr    0.0, p95    127.0, n  5) B    125.0 (iqr    0.0, p95    125.0, n  5)     -2.0   -1.6 %
n<5 blik_t_integration blik      warm         A     38.0 (iqr    0.0, p95     38.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -2.0   -5.3 %
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
n<5 blik_t_run_native  blik      gallery-first-run A     89.0 (iqr    0.0, p95     89.0, n  1) B     90.0 (iqr    0.0, p95     90.0, n  1)     +1.0   +1.1 %
     blik_t_run_native  blik      gallery-warm A     88.0 (iqr    1.0, p95     89.0, n  5) B     89.0 (iqr    1.0, p95     89.0, n  5)     +1.0   +1.1 %
n<5 blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
n<5 blik_t_wgpu_device blik      first-run    A     36.0 (iqr    0.0, p95     36.0, n  1) B     34.0 (iqr    0.0, p95     34.0, n  1)     -2.0   -5.6 %
n<5 blik_t_wgpu_device blik      gallery-first-run A    127.0 (iqr    0.0, p95    127.0, n  1) B    127.0 (iqr    0.0, p95    127.0, n  1)     +0.0   +0.0 %
     blik_t_wgpu_device blik      gallery-warm A    127.0 (iqr    1.0, p95    127.0, n  5) B    125.0 (iqr    0.0, p95    125.0, n  5)     -2.0   -1.6 %
n<5 blik_t_wgpu_device blik      warm         A     37.0 (iqr    0.0, p95     37.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -1.0   -2.7 %
n<5 blik_t_wgpu_instance blik      first-run    A     24.0 (iqr    0.0, p95     24.0, n  1) B     23.0 (iqr    0.0, p95     23.0, n  1)     -1.0   -4.2 %
n<5 blik_t_wgpu_instance blik      gallery-first-run A    116.0 (iqr    0.0, p95    116.0, n  1) B    116.0 (iqr    0.0, p95    116.0, n  1)     +0.0   +0.0 %
     blik_t_wgpu_instance blik      gallery-warm A    115.0 (iqr    0.0, p95    115.0, n  5) B    114.0 (iqr    0.0, p95    114.0, n  5)     -1.0   -0.9 %
n<5 blik_t_wgpu_instance blik      warm         A     27.0 (iqr    0.0, p95     27.0, n  1) B     25.0 (iqr    0.0, p95     25.0, n  1)     -2.0   -7.4 %
n<5 blik_t_window      blik      first-run    A      2.0 (iqr    0.0, p95      2.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     -2.0 -100.0 %
n<5 blik_t_window      blik      gallery-first-run A     91.0 (iqr    0.0, p95     91.0, n  1) B     90.0 (iqr    0.0, p95     90.0, n  1)     -1.0   -1.1 %
     blik_t_window      blik      gallery-warm A     90.0 (iqr    0.0, p95     90.0, n  5) B     89.0 (iqr    0.0, p95     89.0, n  5)     -1.0   -1.1 %
n<5 blik_t_window      blik      warm         A      2.0 (iqr    0.0, p95      2.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     -2.0 -100.0 %
n<5 blik_upload_ms     blik      first-run    A      8.5 (iqr    0.0, p95      8.5, n  1) B     10.5 (iqr    0.0, p95     10.5, n  1)     +2.0  +23.5 %
n<5 blik_upload_ms     blik      gallery-first-run A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_upload_ms     blik      gallery-warm A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
n<5 blik_upload_ms     blik      warm         A      9.0 (iqr    0.0, p95      9.0, n  1) B      8.9 (iqr    0.0, p95      8.9, n  1)     -0.1   -1.1 %
skip open_ncc_fit       blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       blik      gallery-first-run A      0.3 (iqr    0.0, p95      0.3, n  1) B      0.3 (iqr    0.0, p95      0.3, n  1)     +0.0   +0.0 %
skip open_ncc_fit       blik      gallery-warm A      0.3 (iqr    0.0, p95      0.3, n  5) B      0.3 (iqr    0.0, p95      0.3, n  5)     +0.0   +0.0 %
skip open_ncc_fit       blik      warm         A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       feh       first-run    A     -0.0 (iqr    0.0, p95     -0.0, n  1) B     -0.0 (iqr    0.0, p95     -0.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       feh       warm         A     -0.0 (iqr    0.0, p95     -0.0, n  1) B     -0.0 (iqr    0.0, p95     -0.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       geeqie    first-run    A      0.4 (iqr    0.0, p95      0.4, n  1) B      0.4 (iqr    0.0, p95      0.4, n  1)     +0.0   +0.0 %
skip open_ncc_fit       geeqie    warm         A      0.4 (iqr    0.0, p95      0.4, n  1) B      0.4 (iqr    0.0, p95      0.4, n  1)     +0.0   +0.0 %
skip open_ncc_fit       imv       first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       imv       warm         A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       loupe     first-run    A      0.8 (iqr    0.0, p95      0.8, n  1) B      0.8 (iqr    0.0, p95      0.8, n  1)     +0.0   +0.0 %
skip open_ncc_fit       loupe     warm         A      0.8 (iqr    0.0, p95      0.8, n  1) B      0.8 (iqr    0.0, p95      0.8, n  1)     +0.0   +0.0 %
skip open_ncc_fit       nomacs    first-run    A      0.7 (iqr    0.0, p95      0.7, n  1) B      0.7 (iqr    0.0, p95      0.7, n  1)     +0.0   +0.0 %
skip open_ncc_fit       nomacs    warm         A      0.7 (iqr    0.0, p95      0.7, n  1) B      0.7 (iqr    0.0, p95      0.7, n  1)     +0.0   +0.0 %
skip open_ncc_fit       nsxiv     first-run    A      0.3 (iqr    0.0, p95      0.3, n  1) B      0.3 (iqr    0.0, p95      0.3, n  1)     +0.0   +0.0 %
skip open_ncc_fit       nsxiv     warm         A      0.3 (iqr    0.0, p95      0.3, n  1) B      0.3 (iqr    0.0, p95      0.3, n  1)     +0.0   +0.0 %
skip open_ncc_fit       oculante  first-run    A      0.8 (iqr    0.0, p95      0.8, n  1) B      0.8 (iqr    0.0, p95      0.8, n  1)     +0.0   +0.0 %
skip open_ncc_fit       oculante  warm         A      0.8 (iqr    0.0, p95      0.8, n  1) B      0.8 (iqr    0.0, p95      0.8, n  1)     +0.0   +0.0 %
skip open_ncc_fit       pqiv      first-run    A      0.4 (iqr    0.0, p95      0.4, n  1) B      0.4 (iqr    0.0, p95      0.4, n  1)     +0.0   +0.0 %
skip open_ncc_fit       pqiv      warm         A      0.4 (iqr    0.0, p95      0.4, n  1) B      0.4 (iqr    0.0, p95      0.4, n  1)     +0.0   +0.0 %
skip open_ncc_fit       qview     first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       qview     warm         A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       swayimg   first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       swayimg   gallery-first-run A      0.3 (iqr    0.0, p95      0.3, n  1) B      0.3 (iqr    0.0, p95      0.3, n  1)     +0.0   +0.0 %
skip open_ncc_fit       swayimg   gallery-warm A      0.3 (iqr    0.0, p95      0.3, n  5) B      0.3 (iqr    0.0, p95      0.3, n  5)     +0.0   +0.0 %
skip open_ncc_fit       swayimg   warm         A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       xnviewmp  first-run    A      0.7 (iqr    0.0, p95      0.7, n  1) B      0.7 (iqr    0.0, p95      0.7, n  1)     +0.0   +0.0 %
skip open_ncc_fit       xnviewmp  warm         A      0.7 (iqr    0.0, p95      0.7, n  1) B      0.7 (iqr    0.0, p95      0.7, n  1)     +0.0   +0.0 %
n<5 open_t_change      blik      first-run    A     59.0 (iqr    0.0, p95     59.0, n  1) B     52.3 (iqr    0.0, p95     52.3, n  1)     -6.7  -11.4 %  (capture A 8.3 B 5.5 ms)
n<5 open_t_change      blik      gallery-first-run A    144.4 (iqr    0.0, p95    144.4, n  1) B    143.6 (iqr    0.0, p95    143.6, n  1)     -0.8   -0.6 %  (capture A 10.6 B 9.9 ms)
cap  open_t_change      blik      gallery-warm A    145.5 (iqr    1.5, p95    149.6, n  5) B    147.8 (iqr    2.8, p95    152.2, n  5)     +2.3   +1.6 %  (capture A 10.6 B 6.1 ms: moved over 3 ms, not judged)
n<5 open_t_change      blik      warm         A     53.6 (iqr    0.0, p95     53.6, n  1) B     53.0 (iqr    0.0, p95     53.0, n  1)     -0.6   -1.1 %  (capture A 6.7 B 5.2 ms)
n<5 open_t_change      feh       first-run    A    159.8 (iqr    0.0, p95    159.8, n  1) B    156.8 (iqr    0.0, p95    156.8, n  1)     -3.0   -1.9 %  (capture A 6.7 B 6.0 ms)
n<5 open_t_change      feh       warm         A    115.6 (iqr    0.0, p95    115.6, n  1) B    113.9 (iqr    0.0, p95    113.9, n  1)     -1.7   -1.5 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_change      geeqie    first-run    A    406.7 (iqr    0.0, p95    406.7, n  1) B    412.2 (iqr    0.0, p95    412.2, n  1)     +5.5   +1.4 %  (capture A 6.3 B 6.0 ms)
n<5 open_t_change      geeqie    warm         A    417.0 (iqr    0.0, p95    417.0, n  1) B    406.1 (iqr    0.0, p95    406.1, n  1)    -10.9   -2.6 %  (capture A 6.3 B 5.0 ms)
n<5 open_t_change      imv       first-run    A     48.4 (iqr    0.0, p95     48.4, n  1) B     99.1 (iqr    0.0, p95     99.1, n  1)    +50.7 +104.8 %  (capture A 5.8 B 5.8 ms)
n<5 open_t_change      imv       warm         A     46.3 (iqr    0.0, p95     46.3, n  1) B    103.6 (iqr    0.0, p95    103.6, n  1)    +57.3 +123.8 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_change      loupe     first-run    A    139.7 (iqr    0.0, p95    139.7, n  1) B    150.1 (iqr    0.0, p95    150.1, n  1)    +10.4   +7.4 %  (capture A 13.0 B 10.0 ms)
n<5 open_t_change      loupe     warm         A    155.3 (iqr    0.0, p95    155.3, n  1) B    164.4 (iqr    0.0, p95    164.4, n  1)     +9.1   +5.9 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_change      nomacs    first-run    A     81.8 (iqr    0.0, p95     81.8, n  1) B     89.4 (iqr    0.0, p95     89.4, n  1)     +7.6   +9.3 %  (capture A 6.6 B 5.6 ms)
n<5 open_t_change      nomacs    warm         A     81.1 (iqr    0.0, p95     81.1, n  1) B     79.8 (iqr    0.0, p95     79.8, n  1)     -1.3   -1.6 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_change      nsxiv     first-run    A     82.7 (iqr    0.0, p95     82.7, n  1) B     85.2 (iqr    0.0, p95     85.2, n  1)     +2.5   +3.0 %  (capture A 6.2 B 5.5 ms)
n<5 open_t_change      nsxiv     warm         A     84.0 (iqr    0.0, p95     84.0, n  1) B     84.9 (iqr    0.0, p95     84.9, n  1)     +0.9   +1.1 %  (capture A 6.3 B 5.0 ms)
n<5 open_t_change      oculante  first-run    A     65.9 (iqr    0.0, p95     65.9, n  1) B     61.1 (iqr    0.0, p95     61.1, n  1)     -4.8   -7.3 %  (capture A 8.6 B 6.1 ms)
n<5 open_t_change      oculante  warm         A     65.5 (iqr    0.0, p95     65.5, n  1) B     66.8 (iqr    0.0, p95     66.8, n  1)     +1.3   +2.0 %  (capture A 5.7 B 5.0 ms)
cap  open_t_change      pqiv      first-run    A    218.8 (iqr    0.0, p95    218.8, n  1) B    265.6 (iqr    0.0, p95    265.6, n  1)    +46.8  +21.4 %  (capture A 10.4 B 5.8 ms: moved over 3 ms, not judged)
n<5 open_t_change      pqiv      warm         A    175.2 (iqr    0.0, p95    175.2, n  1) B    233.8 (iqr    0.0, p95    233.8, n  1)    +58.6  +33.4 %  (capture A 6.4 B 5.0 ms)
n<5 open_t_change      qview     first-run    A     37.6 (iqr    0.0, p95     37.6, n  1) B     43.5 (iqr    0.0, p95     43.5, n  1)     +5.9  +15.7 %  (capture A 7.4 B 5.8 ms)
n<5 open_t_change      qview     warm         A     41.8 (iqr    0.0, p95     41.8, n  1) B     42.9 (iqr    0.0, p95     42.9, n  1)     +1.1   +2.6 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_change      swayimg   first-run    A    138.9 (iqr    0.0, p95    138.9, n  1) B    139.2 (iqr    0.0, p95    139.2, n  1)     +0.3   +0.2 %  (capture A 6.9 B 5.7 ms)
n<5 open_t_change      swayimg   gallery-first-run A    380.3 (iqr    0.0, p95    380.3, n  1) B    367.6 (iqr    0.0, p95    367.6, n  1)    -12.7   -3.3 %  (capture A 11.3 B 10.6 ms)
     open_t_change      swayimg   gallery-warm A    369.4 (iqr    4.9, p95    377.7, n  5) B    373.8 (iqr    4.0, p95    376.5, n  5)     +4.4   +1.2 %  (capture A 11.3 B 10.7 ms)
n<5 open_t_change      swayimg   warm         A    135.2 (iqr    0.0, p95    135.2, n  1) B    145.2 (iqr    0.0, p95    145.2, n  1)    +10.0   +7.4 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_change      xnviewmp  first-run    A    172.5 (iqr    0.0, p95    172.5, n  1) B    171.2 (iqr    0.0, p95    171.2, n  1)     -1.3   -0.8 %  (capture A 6.4 B 5.5 ms)
n<5 open_t_change      xnviewmp  warm         A    170.9 (iqr    0.0, p95    170.9, n  1) B    172.8 (iqr    0.0, p95    172.8, n  1)     +1.9   +1.1 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_image       blik      first-run    A    147.5 (iqr    0.0, p95    147.5, n  1) B    149.3 (iqr    0.0, p95    149.3, n  1)     +1.8   +1.2 %  (capture A 8.3 B 5.5 ms)
n<5 open_t_image       blik      gallery-first-run A    155.2 (iqr    0.0, p95    155.2, n  1) B    151.9 (iqr    0.0, p95    151.9, n  1)     -3.3   -2.1 %  (capture A 10.6 B 9.9 ms)
cap  open_t_image       blik      gallery-warm A    155.9 (iqr    1.4, p95    166.7, n  5) B    157.0 (iqr    4.7, p95    160.2, n  5)     +1.1   +0.7 %  (capture A 10.6 B 6.1 ms: moved over 3 ms, not judged)
n<5 open_t_image       blik      warm         A    149.9 (iqr    0.0, p95    149.9, n  1) B    144.8 (iqr    0.0, p95    144.8, n  1)     -5.1   -3.4 %  (capture A 6.7 B 5.2 ms)
n<5 open_t_image       feh       first-run    A    170.5 (iqr    0.0, p95    170.5, n  1) B    164.9 (iqr    0.0, p95    164.9, n  1)     -5.6   -3.3 %  (capture A 6.7 B 6.0 ms)
n<5 open_t_image       feh       warm         A    124.8 (iqr    0.0, p95    124.8, n  1) B    121.1 (iqr    0.0, p95    121.1, n  1)     -3.7   -3.0 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_image       geeqie    first-run    A    528.6 (iqr    0.0, p95    528.6, n  1) B    497.3 (iqr    0.0, p95    497.3, n  1)    -31.3   -5.9 %  (capture A 6.3 B 6.0 ms)
n<5 open_t_image       geeqie    warm         A    568.1 (iqr    0.0, p95    568.1, n  1) B    502.3 (iqr    0.0, p95    502.3, n  1)    -65.8  -11.6 %  (capture A 6.3 B 5.0 ms)
n<5 open_t_image       imv       first-run    A    105.6 (iqr    0.0, p95    105.6, n  1) B    107.0 (iqr    0.0, p95    107.0, n  1)     +1.4   +1.3 %  (capture A 5.8 B 5.8 ms)
n<5 open_t_image       imv       warm         A    113.8 (iqr    0.0, p95    113.8, n  1) B    110.7 (iqr    0.0, p95    110.7, n  1)     -3.1   -2.7 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_image       loupe     first-run    A    228.3 (iqr    0.0, p95    228.3, n  1) B    208.0 (iqr    0.0, p95    208.0, n  1)    -20.3   -8.9 %  (capture A 13.0 B 10.0 ms)
n<5 open_t_image       loupe     warm         A    217.2 (iqr    0.0, p95    217.2, n  1) B    216.7 (iqr    0.0, p95    216.7, n  1)     -0.5   -0.2 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_image       nomacs    first-run    A    176.0 (iqr    0.0, p95    176.0, n  1) B    211.5 (iqr    0.0, p95    211.5, n  1)    +35.5  +20.2 %  (capture A 6.6 B 5.6 ms)
n<5 open_t_image       nomacs    warm         A    181.1 (iqr    0.0, p95    181.1, n  1) B    200.5 (iqr    0.0, p95    200.5, n  1)    +19.4  +10.7 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_image       nsxiv     first-run    A    134.2 (iqr    0.0, p95    134.2, n  1) B    136.7 (iqr    0.0, p95    136.7, n  1)     +2.5   +1.9 %  (capture A 6.2 B 5.5 ms)
n<5 open_t_image       nsxiv     warm         A    136.6 (iqr    0.0, p95    136.6, n  1) B    133.3 (iqr    0.0, p95    133.3, n  1)     -3.3   -2.4 %  (capture A 6.3 B 5.0 ms)
n<5 open_t_image       oculante  first-run    A    124.4 (iqr    0.0, p95    124.4, n  1) B    118.4 (iqr    0.0, p95    118.4, n  1)     -6.0   -4.8 %  (capture A 8.6 B 6.1 ms)
n<5 open_t_image       oculante  warm         A    124.0 (iqr    0.0, p95    124.0, n  1) B    128.2 (iqr    0.0, p95    128.2, n  1)     +4.2   +3.4 %  (capture A 5.7 B 5.0 ms)
cap  open_t_image       pqiv      first-run    A    281.6 (iqr    0.0, p95    281.6, n  1) B    273.8 (iqr    0.0, p95    273.8, n  1)     -7.8   -2.8 %  (capture A 10.4 B 5.8 ms: moved over 3 ms, not judged)
n<5 open_t_image       pqiv      warm         A    253.6 (iqr    0.0, p95    253.6, n  1) B    242.9 (iqr    0.0, p95    242.9, n  1)    -10.7   -4.2 %  (capture A 6.4 B 5.0 ms)
n<5 open_t_image       qview     first-run    A    118.7 (iqr    0.0, p95    118.7, n  1) B    108.9 (iqr    0.0, p95    108.9, n  1)     -9.8   -8.3 %  (capture A 7.4 B 5.8 ms)
n<5 open_t_image       qview     warm         A    114.4 (iqr    0.0, p95    114.4, n  1) B    114.0 (iqr    0.0, p95    114.0, n  1)     -0.4   -0.3 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_image       swayimg   first-run    A    149.3 (iqr    0.0, p95    149.3, n  1) B    149.1 (iqr    0.0, p95    149.1, n  1)     -0.2   -0.1 %  (capture A 6.9 B 5.7 ms)
n<5 open_t_image       swayimg   gallery-first-run A    664.0 (iqr    0.0, p95    664.0, n  1) B    664.4 (iqr    0.0, p95    664.4, n  1)     +0.4   +0.1 %  (capture A 11.3 B 10.6 ms)
     open_t_image       swayimg   gallery-warm A    652.4 (iqr    5.3, p95    657.7, n  5) B    659.6 (iqr    2.7, p95    665.3, n  5)     +7.2   +1.1 %  (capture A 11.3 B 10.7 ms)
n<5 open_t_image       swayimg   warm         A    146.5 (iqr    0.0, p95    146.5, n  1) B    153.4 (iqr    0.0, p95    153.4, n  1)     +6.9   +4.7 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_image       xnviewmp  first-run    A    182.9 (iqr    0.0, p95    182.9, n  1) B    180.2 (iqr    0.0, p95    180.2, n  1)     -2.7   -1.5 %  (capture A 6.4 B 5.5 ms)
n<5 open_t_image       xnviewmp  warm         A    182.7 (iqr    0.0, p95    182.7, n  1) B    181.5 (iqr    0.0, p95    181.5, n  1)     -1.2   -0.7 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_map         blik      first-run    A     50.6 (iqr    0.0, p95     50.6, n  1) B     47.5 (iqr    0.0, p95     47.5, n  1)     -3.1   -6.1 %  (capture A 8.3 B 5.5 ms)
n<5 open_t_map         blik      gallery-first-run A    138.4 (iqr    0.0, p95    138.4, n  1) B    137.8 (iqr    0.0, p95    137.8, n  1)     -0.6   -0.4 %  (capture A 10.6 B 9.9 ms)
cap  open_t_map         blik      gallery-warm A    140.4 (iqr    3.0, p95    141.2, n  5) B    135.9 (iqr    3.3, p95    140.2, n  5)     -4.5   -3.2 %  (capture A 10.6 B 6.1 ms: moved over 3 ms, not judged)
n<5 open_t_map         blik      warm         A     48.9 (iqr    0.0, p95     48.9, n  1) B     47.7 (iqr    0.0, p95     47.7, n  1)     -1.2   -2.5 %  (capture A 6.7 B 5.2 ms)
n<5 open_t_map         feh       first-run    A    154.1 (iqr    0.0, p95    154.1, n  1) B    151.4 (iqr    0.0, p95    151.4, n  1)     -2.7   -1.8 %  (capture A 6.7 B 6.0 ms)
n<5 open_t_map         feh       warm         A    109.4 (iqr    0.0, p95    109.4, n  1) B    109.7 (iqr    0.0, p95    109.7, n  1)     +0.3   +0.3 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_map         geeqie    first-run    A    401.6 (iqr    0.0, p95    401.6, n  1) B    399.0 (iqr    0.0, p95    399.0, n  1)     -2.6   -0.6 %  (capture A 6.3 B 6.0 ms)
n<5 open_t_map         geeqie    warm         A    411.4 (iqr    0.0, p95    411.4, n  1) B    400.5 (iqr    0.0, p95    400.5, n  1)    -10.9   -2.6 %  (capture A 6.3 B 5.0 ms)
n<5 open_t_map         imv       first-run    A     44.3 (iqr    0.0, p95     44.3, n  1) B     42.7 (iqr    0.0, p95     42.7, n  1)     -1.6   -3.6 %  (capture A 5.8 B 5.8 ms)
n<5 open_t_map         imv       warm         A     39.6 (iqr    0.0, p95     39.6, n  1) B     42.6 (iqr    0.0, p95     42.6, n  1)     +3.0   +7.6 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_map         loupe     first-run    A    135.2 (iqr    0.0, p95    135.2, n  1) B    143.6 (iqr    0.0, p95    143.6, n  1)     +8.4   +6.2 %  (capture A 13.0 B 10.0 ms)
n<5 open_t_map         loupe     warm         A    138.8 (iqr    0.0, p95    138.8, n  1) B    146.4 (iqr    0.0, p95    146.4, n  1)     +7.6   +5.5 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_map         nomacs    first-run    A     54.4 (iqr    0.0, p95     54.4, n  1) B     60.5 (iqr    0.0, p95     60.5, n  1)     +6.1  +11.2 %  (capture A 6.6 B 5.6 ms)
n<5 open_t_map         nomacs    warm         A     54.4 (iqr    0.0, p95     54.4, n  1) B     51.5 (iqr    0.0, p95     51.5, n  1)     -2.9   -5.3 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_map         nsxiv     first-run    A     78.2 (iqr    0.0, p95     78.2, n  1) B     80.5 (iqr    0.0, p95     80.5, n  1)     +2.3   +2.9 %  (capture A 6.2 B 5.5 ms)
n<5 open_t_map         nsxiv     warm         A     78.8 (iqr    0.0, p95     78.8, n  1) B     80.4 (iqr    0.0, p95     80.4, n  1)     +1.6   +2.0 %  (capture A 6.3 B 5.0 ms)
n<5 open_t_map         oculante  first-run    A     59.2 (iqr    0.0, p95     59.2, n  1) B     55.5 (iqr    0.0, p95     55.5, n  1)     -3.7   -6.3 %  (capture A 8.6 B 6.1 ms)
n<5 open_t_map         oculante  warm         A     59.4 (iqr    0.0, p95     59.4, n  1) B     60.7 (iqr    0.0, p95     60.7, n  1)     +1.3   +2.2 %  (capture A 5.7 B 5.0 ms)
cap  open_t_map         pqiv      first-run    A    207.8 (iqr    0.0, p95    207.8, n  1) B    197.5 (iqr    0.0, p95    197.5, n  1)    -10.3   -5.0 %  (capture A 10.4 B 5.8 ms: moved over 3 ms, not judged)
n<5 open_t_map         pqiv      warm         A    168.7 (iqr    0.0, p95    168.7, n  1) B    168.8 (iqr    0.0, p95    168.8, n  1)     +0.1   +0.1 %  (capture A 6.4 B 5.0 ms)
n<5 open_t_map         qview     first-run    A     31.6 (iqr    0.0, p95     31.6, n  1) B     30.6 (iqr    0.0, p95     30.6, n  1)     -1.0   -3.2 %  (capture A 7.4 B 5.8 ms)
n<5 open_t_map         qview     warm         A     36.4 (iqr    0.0, p95     36.4, n  1) B     30.6 (iqr    0.0, p95     30.6, n  1)     -5.8  -15.9 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_map         swayimg   first-run    A    104.9 (iqr    0.0, p95    104.9, n  1) B    107.0 (iqr    0.0, p95    107.0, n  1)     +2.1   +2.0 %  (capture A 6.9 B 5.7 ms)
n<5 open_t_map         swayimg   gallery-first-run A    374.3 (iqr    0.0, p95    374.3, n  1) B    355.3 (iqr    0.0, p95    355.3, n  1)    -19.0   -5.1 %  (capture A 11.3 B 10.6 ms)
     open_t_map         swayimg   gallery-warm A    361.1 (iqr    3.1, p95    365.5, n  5) B    361.0 (iqr    3.3, p95    364.1, n  5)     -0.1   -0.0 %  (capture A 11.3 B 10.7 ms)
n<5 open_t_map         swayimg   warm         A    106.7 (iqr    0.0, p95    106.7, n  1) B    111.3 (iqr    0.0, p95    111.3, n  1)     +4.6   +4.3 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_map         xnviewmp  first-run    A    127.6 (iqr    0.0, p95    127.6, n  1) B    136.2 (iqr    0.0, p95    136.2, n  1)     +8.6   +6.7 %  (capture A 6.4 B 5.5 ms)
n<5 open_t_map         xnviewmp  warm         A    127.2 (iqr    0.0, p95    127.2, n  1) B    138.9 (iqr    0.0, p95    138.9, n  1)    +11.7   +9.2 %  (capture A 5.7 B 5.0 ms)
skip probe_capture_ms   blik      first-run    A      8.3 (iqr    0.0, p95      8.3, n  1) B      5.5 (iqr    0.0, p95      5.5, n  1)     -2.8  -33.7 %
skip probe_capture_ms   blik      gallery-first-run A     10.6 (iqr    0.0, p95     10.6, n  1) B      9.9 (iqr    0.0, p95      9.9, n  1)     -0.7   -6.6 %
skip probe_capture_ms   blik      gallery-warm A     10.6 (iqr    1.4, p95     11.3, n  5) B      6.1 (iqr    0.6, p95      6.6, n  5)     -4.5  -42.5 %
skip probe_capture_ms   blik      warm         A      6.7 (iqr    0.0, p95      6.7, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -1.5  -22.4 %
skip probe_capture_ms   feh       first-run    A      6.7 (iqr    0.0, p95      6.7, n  1) B      6.0 (iqr    0.0, p95      6.0, n  1)     -0.7  -10.4 %
skip probe_capture_ms   feh       warm         A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -0.7  -12.3 %
skip probe_capture_ms   geeqie    first-run    A      6.3 (iqr    0.0, p95      6.3, n  1) B      6.0 (iqr    0.0, p95      6.0, n  1)     -0.3   -4.8 %
skip probe_capture_ms   geeqie    warm         A      6.3 (iqr    0.0, p95      6.3, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -1.3  -20.6 %
skip probe_capture_ms   imv       first-run    A      5.8 (iqr    0.0, p95      5.8, n  1) B      5.8 (iqr    0.0, p95      5.8, n  1)     +0.0   +0.0 %
skip probe_capture_ms   imv       warm         A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -0.7  -12.3 %
skip probe_capture_ms   loupe     first-run    A     13.0 (iqr    0.0, p95     13.0, n  1) B     10.0 (iqr    0.0, p95     10.0, n  1)     -3.0  -23.1 %
skip probe_capture_ms   loupe     warm         A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -0.7  -12.3 %
skip probe_capture_ms   nomacs    first-run    A      6.6 (iqr    0.0, p95      6.6, n  1) B      5.6 (iqr    0.0, p95      5.6, n  1)     -1.0  -15.2 %
skip probe_capture_ms   nomacs    warm         A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -0.7  -12.3 %
skip probe_capture_ms   nsxiv     first-run    A      6.2 (iqr    0.0, p95      6.2, n  1) B      5.5 (iqr    0.0, p95      5.5, n  1)     -0.7  -11.3 %
skip probe_capture_ms   nsxiv     warm         A      6.3 (iqr    0.0, p95      6.3, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -1.3  -20.6 %
skip probe_capture_ms   oculante  first-run    A      8.6 (iqr    0.0, p95      8.6, n  1) B      6.1 (iqr    0.0, p95      6.1, n  1)     -2.5  -29.1 %
skip probe_capture_ms   oculante  warm         A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -0.7  -12.3 %
skip probe_capture_ms   pqiv      first-run    A     10.4 (iqr    0.0, p95     10.4, n  1) B      5.8 (iqr    0.0, p95      5.8, n  1)     -4.6  -44.2 %
skip probe_capture_ms   pqiv      warm         A      6.4 (iqr    0.0, p95      6.4, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -1.4  -21.9 %
skip probe_capture_ms   qview     first-run    A      7.4 (iqr    0.0, p95      7.4, n  1) B      5.8 (iqr    0.0, p95      5.8, n  1)     -1.6  -21.6 %
skip probe_capture_ms   qview     warm         A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -0.7  -12.3 %
skip probe_capture_ms   swayimg   first-run    A      6.9 (iqr    0.0, p95      6.9, n  1) B      5.7 (iqr    0.0, p95      5.7, n  1)     -1.2  -17.4 %
skip probe_capture_ms   swayimg   gallery-first-run A     11.3 (iqr    0.0, p95     11.3, n  1) B     10.6 (iqr    0.0, p95     10.6, n  1)     -0.7   -6.2 %
skip probe_capture_ms   swayimg   gallery-warm A     11.3 (iqr    0.0, p95     11.3, n  5) B     10.7 (iqr    0.1, p95     10.7, n  5)     -0.6   -5.3 %
skip probe_capture_ms   swayimg   warm         A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -0.7  -12.3 %
skip probe_capture_ms   xnviewmp  first-run    A      6.4 (iqr    0.0, p95      6.4, n  1) B      5.5 (iqr    0.0, p95      5.5, n  1)     -0.9  -14.1 %
skip probe_capture_ms   xnviewmp  warm         A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -0.7  -12.3 %
n<5 probe_delta_internal blik      first-run    A     24.5 (iqr    0.0, p95     24.5, n  1) B     25.7 (iqr    0.0, p95     25.7, n  1)     +1.2   +4.9 %  (capture A 8.3 B 5.5 ms)
n<5 probe_delta_internal blik      gallery-first-run A      5.8 (iqr    0.0, p95      5.8, n  1) B     15.0 (iqr    0.0, p95     15.0, n  1)     +9.2 +158.6 %  (capture A 10.6 B 9.9 ms)
cap  probe_delta_internal blik      gallery-warm A     18.9 (iqr    0.4, p95     28.2, n  5) B     18.9 (iqr    4.7, p95     21.9, n  5)     +0.0   +0.0 %  (capture A 10.6 B 6.1 ms: moved over 3 ms, not judged)
n<5 probe_delta_internal blik      warm         A     24.5 (iqr    0.0, p95     24.5, n  1) B     20.6 (iqr    0.0, p95     20.6, n  1)     -3.9  -15.9 %  (capture A 6.7 B 5.2 ms)

controls (swayimg):
  control drift open_ncc_fit: +0.0 %
  control drift open_t_change: +1.2 %
  control drift open_t_image: +1.1 %
  control drift open_t_map: -0.0 %
  control drift probe_capture_ms: -5.3 %

rig differences (manifests):
  graphics.open_windows.by_app_id.foot: 1  ->  -
  graphics.open_windows.count: 1  ->  0
  graphics.outputs: [{"name": "DP-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Philips Consumer Electronics Company 34M2C6500"}, {"name": "HDMI-A-1", "active": false, "mode": null, "scale": null, "adaptive_sync": null, "make_model": "HLT hotlotus2456"}]  ->  [{"name": "HEADLESS-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Unknown Unknown"}]
  rig.bench_kit: -  ->  0.2.12 (v0.2.12-2-ge34c394)
  rig.kind: display  ->  headless
  rig.mode: -  ->  3440x1440@175Hz
  rig.render_node: -  ->  /dev/dri/renderD128
  rig.renderer: -  ->  gles2
  rig.reserved_top_bottom: -  ->  [0, 24]
  rig.swaysock: -  ->  /tmp/bench-kit-blik-1000/sway-ipc.1000.981176.sock
  rig.titlebar: none (sway default_border none for the batch, D-122)  ->  none (the kit's sway-bench.conf)
  rig.wayland: -  ->  wayland-1
  rig.x11: -  ->  :1

15 of 192 rows comparable (n >= 5 both sides)
0 flagged -> PASS
```

