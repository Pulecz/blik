# parity2 - verdicts

H-45 parity day 2 on a fresh boot (journal 0142), the CSVs with probe_capture_ms (T-076); day 1 stays as run parity. bench_kit O-1: each DP-1 chunk and its headless twin take the same args; open_ncc_fit (the headless capture is cleaner) and idle_vram_dev_delta (DP-1's VRAM holds the display's buffers) are shown, never flagged

- 2026-10-12 11:03 p-rel: done in 4.5 min (2026-10-12-desktop-parity2-p-rel.csv) - foreign cores own 0.23 mean, 0.81 peak; other 0.21 mean, 0.97 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-12 11:08 hl-p-rel: done in 5.0 min (2026-10-12-desktop-headless-parity2-hl-p-rel.csv) - foreign cores own 0.12 mean, 0.77 peak; other 0.28 mean, 0.91 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-12 11:24 p-g80: done in 15.7 min (2026-10-12-desktop-parity2-p-g80.csv) - foreign cores own 0.27 mean, 0.89 peak; other 0.56 mean, 0.98 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-12 11:40 hl-p-g80: done in 16.1 min (2026-10-12-desktop-headless-parity2-hl-p-g80.csv) - foreign cores own 0.17 mean, 0.83 peak; other 0.60 mean, 0.89 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-12 11:41 p-gallery: done in 1.1 min (2026-10-12-desktop-parity2-p-gallery.csv) - foreign cores own 0.17 mean, 0.90 peak; other 0.27 mean, 0.85 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-12 11:41 hl-p-gallery: done in 0.5 min (2026-10-12-desktop-headless-parity2-hl-p-gallery.csv) - foreign cores own 0.11 mean, 0.91 peak; other 0.39 mean, 0.78 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-12 11:41 parity-rel: FAIL - 3 flagged, 37 rows comparable (p-rel vs hl-p-rel)

```
A: 2026-10-12-desktop-parity2-p-rel.csv
B: 2026-10-12-desktop-headless-parity2-hl-p-rel.csv
threshold: over max(5 %, 3 ms) for ms metrics, 5 % otherwise, AND over the larger IQR (else `iqr`); flagged only with n >= 5 both sides; deterministic metrics: any difference; tolerance metrics: every value within the bar of every other (D-019); screen times whose probe capture moved over 3 ms: `cap `, not judged (D-025); `p`: Mann-Whitney at n >= 9 both sides, shown only (D-027)
never flagged (--skip): idle_vram_dev_delta, open_ncc_fit

n<5 blik_decode_ms     blik      first-run    A     72.2 (iqr    0.0, p95     72.2, n  1) B     72.0 (iqr    0.0, p95     72.0, n  1)     -0.2   -0.3 %
     blik_decode_ms     blik      warm         A     72.6 (iqr    0.5, p95     73.5, n 15) B     72.3 (iqr    0.4, p95     73.3, n 15)     -0.3   -0.4 %  p~ 0.18
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_app_new     blik      first-run    A     36.0 (iqr    0.0, p95     36.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     +0.0   +0.0 %
     blik_t_app_new     blik      warm         A     37.0 (iqr    1.0, p95     38.0, n 15) B     37.0 (iqr    1.0, p95     38.0, n 15)     +0.0   +0.0 %  p~ 0.92
n<5 blik_t_egui_winit  blik      first-run    A     36.0 (iqr    0.0, p95     36.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     +0.0   +0.0 %
     blik_t_egui_winit  blik      warm         A     37.0 (iqr    1.0, p95     38.0, n 15) B     37.0 (iqr    1.0, p95     38.0, n 15)     +0.0   +0.0 %  p~ 0.92
n<5 blik_t_event_loop  blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     blik_t_event_loop  blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_first_frame blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -1.0   -2.6 %
     blik_t_first_frame blik      warm         A     39.0 (iqr    1.0, p95     40.0, n 15) B     39.0 (iqr    0.0, p95     39.0, n 15)     +0.0   +0.0 %  p~ 0.96
n<5 blik_t_integration blik      first-run    A     36.0 (iqr    0.0, p95     36.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     +0.0   +0.0 %
     blik_t_integration blik      warm         A     37.0 (iqr    1.0, p95     38.0, n 15) B     37.0 (iqr    1.0, p95     38.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_wgpu_device blik      first-run    A     36.0 (iqr    0.0, p95     36.0, n  1) B     35.0 (iqr    0.0, p95     35.0, n  1)     -1.0   -2.8 %
     blik_t_wgpu_device blik      warm         A     37.0 (iqr    0.0, p95     38.0, n 15) B     37.0 (iqr    0.0, p95     38.0, n 15)     +0.0   +0.0 %  p~ 0.77
n<5 blik_t_wgpu_instance blik      first-run    A     25.0 (iqr    0.0, p95     25.0, n  1) B     25.0 (iqr    0.0, p95     25.0, n  1)     +0.0   +0.0 %
     blik_t_wgpu_instance blik      warm         A     26.0 (iqr    0.0, p95     27.0, n 15) B     26.0 (iqr    0.0, p95     27.0, n 15)     +0.0   +0.0 %  p~ 0.55
n<5 blik_t_window      blik      first-run    A      2.0 (iqr    0.0, p95      2.0, n  1) B      2.0 (iqr    0.0, p95      2.0, n  1)     +0.0   +0.0 %
     blik_t_window      blik      warm         A      2.0 (iqr    0.0, p95      2.0, n 15) B      2.0 (iqr    0.0, p95      2.0, n 15)     +0.0   +0.0 %  p~ 0.35
n<5 blik_upload_ms     blik      first-run    A      8.0 (iqr    0.0, p95      8.0, n  1) B      8.7 (iqr    0.0, p95      8.7, n  1)     +0.7   +8.7 %
     blik_upload_ms     blik      warm         A      8.9 (iqr    0.6, p95      9.4, n 15) B      9.0 (iqr    0.8, p95     11.5, n 15)     +0.1   +1.1 %  p~ 0.39
     idle_cpu           blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
     idle_cpu           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
     idle_cpu           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
     idle_gtt           blik      warm         A   4104.0 (iqr    0.0, p95   4104.0, n  5) B   4104.0 (iqr    0.0, p95   4104.0, n  5)     +0.0   +0.0 %
     idle_gtt           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
     idle_gtt           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
     idle_rss           blik      warm         A 293300.0 (iqr 1164.0, p95 294508.0, n  5) B 294136.0 (iqr  808.0, p95 294588.0, n  5)   +836.0   +0.3 %
FLAG idle_rss           qview     warm         A 425312.0 (iqr  700.0, p95 444528.0, n  5) B 447868.0 (iqr  196.0, p95 447916.0, n  5)  +22556.0   +5.3 %
     idle_rss           swayimg   warm         A 220004.0 (iqr  396.0, p95 220192.0, n  5) B 220076.0 (iqr  140.0, p95 220196.0, n  5)    +72.0   +0.0 %
     idle_vram          blik      warm         A 144988.0 (iqr 3940.0, p95 147632.0, n  5) B 147632.0 (iqr 2592.0, p95 147636.0, n  5)  +2644.0   +1.8 %
     idle_vram          qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
     idle_vram          swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
skip idle_vram_dev_delta blik      warm         A  60236.0 (iqr 121792.0, p95 124424.0, n 10) B  49870.0 (iqr 103680.0, p95 103692.0, n 10)  -10366.0  -17.2 %  p~ 1
skip idle_vram_dev_delta qview     warm         A  21980.0 (iqr 43936.0, p95  43948.0, n 10) B  11606.0 (iqr 23216.0, p95  23216.0, n 10)  -10374.0  -47.2 %  p~ 0.057
skip idle_vram_dev_delta swayimg   warm         A  10370.0 (iqr 20740.0, p95  20740.0, n 10) B      0.0 (iqr    0.0, p95      0.0, n 10)  -10370.0 -100.0 %  p~ 0.014
n<5 next_t_image       blik      first-run    A     28.5 (iqr    0.0, p95     28.5, n  1) B     26.5 (iqr    0.0, p95     26.5, n  1)     -2.0   -7.0 %  (capture A 6.1 B 5.1 ms)
     next_t_image       blik      warm         A     23.3 (iqr    1.2, p95     33.4, n 15) B     26.3 (iqr    4.3, p95     27.1, n 15)     +3.0  +12.9 %  p~ 0.97  (capture A 5.7 B 5.1 ms)
n<5 next_t_image       qview     first-run    A     30.3 (iqr    0.0, p95     30.3, n  1) B     30.9 (iqr    0.0, p95     30.9, n  1)     +0.6   +2.0 %  (capture A 6.2 B 5.2 ms)
FLAG next_t_image       qview     warm         A     27.4 (iqr    2.2, p95     32.6, n 15) B     31.4 (iqr    2.6, p95     32.1, n 15)     +4.0  +14.6 %  p~ 0.0019  (capture A 5.7 B 5.2 ms)
n<5 next_t_image       swayimg   first-run    A     32.2 (iqr    0.0, p95     32.2, n  1) B     43.8 (iqr    0.0, p95     43.8, n  1)    +11.6  +36.0 %  (capture A 6.2 B 5.2 ms)
     next_t_image       swayimg   warm         A     43.1 (iqr    0.4, p95     45.1, n 15) B     42.5 (iqr    3.3, p95     48.8, n 15)     -0.6   -1.4 %  p~ 0.38  (capture A 5.7 B 5.2 ms)
skip open_ncc_fit       blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
skip open_ncc_fit       qview     first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       qview     warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
skip open_ncc_fit       swayimg   first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       swayimg   warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 open_t_change      blik      first-run    A     52.9 (iqr    0.0, p95     52.9, n  1) B     53.0 (iqr    0.0, p95     53.0, n  1)     +0.1   +0.2 %  (capture A 6.1 B 5.1 ms)
     open_t_change      blik      warm         A     53.7 (iqr    1.4, p95     56.0, n 15) B     52.2 (iqr    0.6, p95     52.9, n 15)     -1.5   -2.8 %  p~ 2.1e-05  (capture A 5.7 B 5.1 ms)
n<5 open_t_change      qview     first-run    A     40.3 (iqr    0.0, p95     40.3, n  1) B     43.8 (iqr    0.0, p95     43.8, n  1)     +3.5   +8.7 %  (capture A 6.2 B 5.2 ms)
FLAG open_t_change      qview     warm         A     36.7 (iqr    0.3, p95     44.7, n 15) B     45.1 (iqr    4.0, p95     46.6, n 15)     +8.4  +22.9 %  p~ 0.00022  (capture A 5.7 B 5.2 ms)
n<5 open_t_change      swayimg   first-run    A    138.7 (iqr    0.0, p95    138.7, n  1) B    140.4 (iqr    0.0, p95    140.4, n  1)     +1.7   +1.2 %  (capture A 6.2 B 5.2 ms)
     open_t_change      swayimg   warm         A    138.6 (iqr    1.1, p95    146.0, n 15) B    137.7 (iqr    4.8, p95    139.9, n 15)     -0.9   -0.6 %  p~ 0.63  (capture A 5.7 B 5.2 ms)
n<5 open_t_image       blik      first-run    A    149.0 (iqr    0.0, p95    149.0, n  1) B    146.4 (iqr    0.0, p95    146.4, n  1)     -2.6   -1.7 %  (capture A 6.1 B 5.1 ms)
     open_t_image       blik      warm         A    150.1 (iqr    3.8, p95    163.3, n 15) B    146.6 (iqr    2.3, p95    150.3, n 15)     -3.5   -2.3 %  p~ 0.00053  (capture A 5.7 B 5.1 ms)
n<5 open_t_image       qview     first-run    A    106.2 (iqr    0.0, p95    106.2, n  1) B    110.3 (iqr    0.0, p95    110.3, n  1)     +4.1   +3.9 %  (capture A 6.2 B 5.2 ms)
     open_t_image       qview     warm         A    112.9 (iqr    0.8, p95    115.0, n 15) B    108.7 (iqr    2.4, p95    111.7, n 15)     -4.2   -3.7 %  p~ 0.00013  (capture A 5.7 B 5.2 ms)
n<5 open_t_image       swayimg   first-run    A    146.8 (iqr    0.0, p95    146.8, n  1) B    151.0 (iqr    0.0, p95    151.0, n  1)     +4.2   +2.9 %  (capture A 6.2 B 5.2 ms)
     open_t_image       swayimg   warm         A    147.9 (iqr    2.4, p95    158.5, n 15) B    146.0 (iqr    3.7, p95    148.8, n 15)     -1.9   -1.3 %  p~ 0.19  (capture A 5.7 B 5.2 ms)
n<5 open_t_map         blik      first-run    A     45.2 (iqr    0.0, p95     45.2, n  1) B     48.3 (iqr    0.0, p95     48.3, n  1)     +3.1   +6.9 %  (capture A 6.1 B 5.1 ms)
     open_t_map         blik      warm         A     48.9 (iqr    0.5, p95     50.0, n 15) B     46.9 (iqr    0.7, p95     47.5, n 15)     -2.0   -4.1 %  p~ 5.6e-05  (capture A 5.7 B 5.1 ms)
n<5 open_t_map         qview     first-run    A     31.9 (iqr    0.0, p95     31.9, n  1) B     30.5 (iqr    0.0, p95     30.5, n  1)     -1.4   -4.4 %  (capture A 6.2 B 5.2 ms)
     open_t_map         qview     warm         A     30.7 (iqr    0.4, p95     31.6, n 15) B     30.8 (iqr    2.8, p95     33.2, n 15)     +0.1   +0.3 %  p~ 0.63  (capture A 5.7 B 5.2 ms)
n<5 open_t_map         swayimg   first-run    A    105.1 (iqr    0.0, p95    105.1, n  1) B    104.0 (iqr    0.0, p95    104.0, n  1)     -1.1   -1.0 %  (capture A 6.2 B 5.2 ms)
     open_t_map         swayimg   warm         A    105.3 (iqr    2.0, p95    109.3, n 15) B    104.0 (iqr    1.1, p95    106.9, n 15)     -1.3   -1.2 %  p~ 0.15  (capture A 5.7 B 5.2 ms)
skip probe_capture_ms   blik      first-run    A      6.1 (iqr    0.0, p95      6.1, n  1) B      5.1 (iqr    0.0, p95      5.1, n  1)     -1.0  -16.4 %
skip probe_capture_ms   blik      warm         A      5.7 (iqr    0.5, p95      6.3, n 15) B      5.1 (iqr    0.2, p95      5.3, n 15)     -0.6  -10.5 %  p~ 1.9e-06
skip probe_capture_ms   qview     first-run    A      6.2 (iqr    0.0, p95      6.2, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -1.0  -16.1 %
skip probe_capture_ms   qview     warm         A      5.7 (iqr    0.0, p95      6.2, n 15) B      5.2 (iqr    0.2, p95      5.3, n 15)     -0.5   -8.8 %  p~ 1.5e-06
skip probe_capture_ms   swayimg   first-run    A      6.2 (iqr    0.0, p95      6.2, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -1.0  -16.1 %
skip probe_capture_ms   swayimg   warm         A      5.7 (iqr    0.4, p95      6.2, n 15) B      5.2 (iqr    0.2, p95      5.3, n 15)     -0.5   -8.8 %  p~ 2.4e-06
n<5 probe_delta_internal blik      first-run    A     27.7 (iqr    0.0, p95     27.7, n  1) B     23.8 (iqr    0.0, p95     23.8, n  1)     -3.9  -14.1 %  (capture A 6.1 B 5.1 ms)
     probe_delta_internal blik      warm         A     26.9 (iqr    3.1, p95     34.8, n 15) B     24.0 (iqr    1.5, p95     25.7, n 15)     -2.9  -10.8 %  p~ 0.00011  (capture A 5.7 B 5.1 ms)

controls (qview, swayimg):
  control drift idle_cpu: +0.0 %, +0.0 %
  control drift idle_gtt: +0.0 %, +0.0 %
  control drift idle_rss: +5.3 %, +0.0 %
  control drift idle_vram: +0.0 %, +0.0 %
  control drift idle_vram_dev_delta: -47.2 %, -100.0 %
  control drift next_t_image: +14.6 %, -1.4 %
  control drift open_ncc_fit: +0.0 %, +0.0 %
  control drift open_t_change: +22.9 %, -0.6 %
  control drift open_t_image: -3.7 %, -1.3 %
  control drift open_t_map: +0.3 %, -1.2 %
  control drift probe_capture_ms: -8.8 %, -8.8 %

rig differences (manifests):
  graphics.open_windows.by_app_id.foot: 1  ->  -
  graphics.open_windows.count: 1  ->  0
  graphics.outputs: [{"name": "DP-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Philips Consumer Electronics Company 34M2C6500"}, {"name": "HDMI-A-1", "active": false, "mode": null, "scale": null, "adaptive_sync": null, "make_model": "HLT hotlotus2456"}]  ->  [{"name": "HEADLESS-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Unknown Unknown"}]
  rig.bench_kit: -  ->  0.2.10 (v0.2.10-1-g5d8a117)
  rig.kind: display  ->  headless
  rig.mode: -  ->  3440x1440@175Hz
  rig.render_node: -  ->  /dev/dri/renderD128
  rig.renderer: -  ->  gles2
  rig.reserved_top_bottom: -  ->  [0, 24]
  rig.swaysock: -  ->  /tmp/bench-kit-blik-1000/sway-ipc.1000.331727.sock
  rig.titlebar: none (sway default_border none for the batch, D-122)  ->  none (the kit's sway-bench.conf)
  rig.wayland: -  ->  wayland-1
  rig.x11: -  ->  :1

37 of 77 rows comparable (n >= 5 both sides)
3 flagged -> FAIL
```

- 2026-10-12 11:41 parity-g80: FAIL - 7 flagged, 60 rows comparable (p-g80 vs hl-p-g80)

```
A: 2026-10-12-desktop-parity2-p-g80.csv
B: 2026-10-12-desktop-headless-parity2-hl-p-g80.csv
threshold: over max(5 %, 3 ms) for ms metrics, 5 % otherwise, AND over the larger IQR (else `iqr`); flagged only with n >= 5 both sides; deterministic metrics: any difference; tolerance metrics: every value within the bar of every other (D-019); screen times whose probe capture moved over 3 ms: `cap `, not judged (D-025); `p`: Mann-Whitney at n >= 9 both sides, shown only (D-027)
never flagged (--skip): idle_vram_dev_delta, open_ncc_fit

n<5 blik_decode_ms     blik      first-run    A     72.6 (iqr    0.0, p95     72.6, n  1) B     72.1 (iqr    0.0, p95     72.1, n  1)     -0.5   -0.7 %
     blik_decode_ms     blik      warm         A     72.7 (iqr    0.6, p95     73.8, n 20) B     72.6 (iqr    0.5, p95     74.1, n 20)     -0.1   -0.1 %  p~ 0.74
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 20) B      0.0 (iqr    0.0, p95      0.0, n 20)     +0.0   +0.0 %  p~ 1
n<5 blik_t_app_new     blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -2.0   -5.3 %
     blik_t_app_new     blik      warm         A     38.0 (iqr    1.0, p95     38.0, n 20) B     38.0 (iqr    1.0, p95     38.0, n 20)     +0.0   +0.0 %  p~ 1
n<5 blik_t_egui_winit  blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -2.0   -5.3 %
     blik_t_egui_winit  blik      warm         A     38.0 (iqr    1.0, p95     38.0, n 20) B     38.0 (iqr    1.0, p95     38.0, n 20)     +0.0   +0.0 %  p~ 1
n<5 blik_t_event_loop  blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     blik_t_event_loop  blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 20) B      1.0 (iqr    0.0, p95      1.0, n 20)     +0.0   +0.0 %  p~ 1
n<5 blik_t_first_frame blik      first-run    A     39.0 (iqr    0.0, p95     39.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     -1.0   -2.6 %
     blik_t_first_frame blik      warm         A     39.0 (iqr    0.0, p95     40.0, n 20) B     39.0 (iqr    1.0, p95     40.0, n 20)     +0.0   +0.0 %  p~ 0.14
n<5 blik_t_integration blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -2.0   -5.3 %
     blik_t_integration blik      warm         A     38.0 (iqr    1.0, p95     38.0, n 20) B     37.5 (iqr    1.0, p95     38.0, n 20)     -0.5   -1.3 %  p~ 1
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 20) B      0.0 (iqr    0.0, p95      0.0, n 20)     +0.0   +0.0 %  p~ 1
n<5 blik_t_wgpu_device blik      first-run    A     37.0 (iqr    0.0, p95     37.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -1.0   -2.7 %
     blik_t_wgpu_device blik      warm         A     37.0 (iqr    0.0, p95     38.0, n 20) B     37.0 (iqr    0.0, p95     38.0, n 20)     +0.0   +0.0 %  p~ 0.57
n<5 blik_t_wgpu_instance blik      first-run    A     26.0 (iqr    0.0, p95     26.0, n  1) B     25.0 (iqr    0.0, p95     25.0, n  1)     -1.0   -3.8 %
     blik_t_wgpu_instance blik      warm         A     26.0 (iqr    0.0, p95     27.0, n 20) B     26.0 (iqr    0.0, p95     27.0, n 20)     +0.0   +0.0 %  p~ 0.72
n<5 blik_t_window      blik      first-run    A      2.0 (iqr    0.0, p95      2.0, n  1) B      2.0 (iqr    0.0, p95      2.0, n  1)     +0.0   +0.0 %
     blik_t_window      blik      warm         A      2.0 (iqr    0.0, p95      2.0, n 20) B      2.0 (iqr    0.0, p95      2.0, n 20)     +0.0   +0.0 %  p~ 1
n<5 blik_upload_ms     blik      first-run    A      8.4 (iqr    0.0, p95      8.4, n  1) B      8.5 (iqr    0.0, p95      8.5, n  1)     +0.1   +1.2 %
     blik_upload_ms     blik      warm         A      8.6 (iqr    0.4, p95      9.6, n 20) B      8.8 (iqr    0.2, p95      9.1, n 20)     +0.1   +1.2 %  p~ 1
n<5 next_t_image       blik      first-run    A     38.6 (iqr    0.0, p95     38.6, n  1) B     21.3 (iqr    0.0, p95     21.3, n  1)    -17.3  -44.8 %  (capture A 6.3 B 5.0 ms)
     next_t_image       blik      warm         A     24.9 (iqr    5.4, p95     43.3, n 20) B     25.7 (iqr    4.9, p95     26.5, n 20)     +0.8   +3.4 %  p~ 0.12  (capture A 6.2 B 5.1 ms)
n<5 next_t_image       feh       first-run    A    141.1 (iqr    0.0, p95    141.1, n  1) B    133.1 (iqr    0.0, p95    133.1, n  1)     -8.0   -5.7 %  (capture A 6.2 B 5.0 ms)
     next_t_image       feh       warm         A    145.1 (iqr    2.4, p95    148.6, n 20) B    145.5 (iqr    4.9, p95    149.6, n 20)     +0.4   +0.3 %  p~ 0.63  (capture A 6.2 B 5.1 ms)
n<5 next_t_image       geeqie    first-run    A     92.5 (iqr    0.0, p95     92.5, n  1) B     77.3 (iqr    0.0, p95     77.3, n  1)    -15.2  -16.4 %  (capture A 6.0 B 5.0 ms)
     next_t_image       geeqie    warm         A     78.5 (iqr    3.6, p95     84.5, n 20) B     80.7 (iqr    2.6, p95     83.0, n 20)     +2.2   +2.9 %  p~ 0.27  (capture A 6.0 B 5.1 ms)
n<5 next_t_image       imv       first-run    A     69.6 (iqr    0.0, p95     69.6, n  1) B     66.2 (iqr    0.0, p95     66.2, n  1)     -3.4   -4.9 %  (capture A 6.2 B 5.0 ms)
iqr  next_t_image       imv       warm         A     71.0 (iqr    5.5, p95     76.0, n 20) B     67.3 (iqr    4.6, p95     72.4, n 20)     -3.8   -5.3 %  p~ 0.086  (capture A 6.2 B 5.1 ms)
n<5 next_t_image       loupe     first-run    A     41.8 (iqr    0.0, p95     41.8, n  1) B     26.6 (iqr    0.0, p95     26.6, n  1)    -15.2  -36.4 %  (capture A 6.1 B 5.0 ms)
iqr  next_t_image       loupe     warm         A     32.7 (iqr    5.5, p95     39.1, n 20) B     29.4 (iqr    0.4, p95     30.3, n 20)     -3.3  -10.1 %  p~ 0.00043  (capture A 6.2 B 5.1 ms)
n<5 next_t_image       nomacs    first-run    A     36.8 (iqr    0.0, p95     36.8, n  1) B     40.7 (iqr    0.0, p95     40.7, n  1)     +3.9  +10.6 %  (capture A 6.2 B 5.0 ms)
     next_t_image       nomacs    warm         A     37.6 (iqr    4.9, p95     41.6, n 20) B     38.3 (iqr    2.7, p95     44.8, n 20)     +0.8   +2.0 %  p~ 0.32  (capture A 6.2 B 5.2 ms)
n<5 next_t_image       nsxiv     first-run    A    103.8 (iqr    0.0, p95    103.8, n  1) B    104.3 (iqr    0.0, p95    104.3, n  1)     +0.5   +0.5 %  (capture A 6.2 B 5.0 ms)
     next_t_image       nsxiv     warm         A    104.4 (iqr    6.0, p95    111.6, n 20) B    107.2 (iqr    5.3, p95    108.8, n 20)     +2.8   +2.7 %  p~ 0.24  (capture A 6.1 B 5.1 ms)
n<5 next_t_image       oculante  first-run    A     96.9 (iqr    0.0, p95     96.9, n  1) B     86.8 (iqr    0.0, p95     86.8, n  1)    -10.1  -10.4 %  (capture A 6.3 B 5.0 ms)
FLAG next_t_image       oculante  warm         A     88.6 (iqr    2.0, p95    101.3, n 20) B     81.7 (iqr    1.6, p95     87.6, n 20)     -6.9   -7.8 %  p~ 1.6e-06  (capture A 6.2 B 5.1 ms)
n<5 next_t_image       qview     first-run    A     22.1 (iqr    0.0, p95     22.1, n  1) B     28.4 (iqr    0.0, p95     28.4, n  1)     +6.3  +28.5 %  (capture A 5.7 B 5.0 ms)
     next_t_image       qview     warm         A     30.0 (iqr    2.6, p95     33.1, n 20) B     31.2 (iqr    2.6, p95     32.0, n 20)     +1.2   +4.0 %  p~ 0.77  (capture A 6.2 B 5.2 ms)
n<5 next_t_image       swayimg   first-run    A     43.3 (iqr    0.0, p95     43.3, n  1) B     42.2 (iqr    0.0, p95     42.2, n  1)     -1.1   -2.5 %  (capture A 6.2 B 5.0 ms)
iqr  next_t_image       swayimg   warm         A     42.5 (iqr    5.9, p95     48.9, n 20) B     45.8 (iqr    4.3, p95     48.1, n 20)     +3.3   +7.8 %  p~ 0.066  (capture A 6.2 B 5.1 ms)
n<5 next_t_image       xnviewmp  first-run    A     99.9 (iqr    0.0, p95     99.9, n  1) B     91.9 (iqr    0.0, p95     91.9, n  1)     -8.0   -8.0 %  (capture A 6.2 B 5.0 ms)
     next_t_image       xnviewmp  warm         A     94.0 (iqr    4.5, p95     98.6, n 20) B     94.7 (iqr    8.2, p95     99.3, n 20)     +0.7   +0.7 %  p~ 0.58  (capture A 6.2 B 5.1 ms)
skip open_ncc_fit       blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 20) B      1.0 (iqr    0.0, p95      1.0, n 20)     +0.0   +0.0 %  p~ 1
skip open_ncc_fit       feh       first-run    A     -0.0 (iqr    0.0, p95     -0.0, n  1) B     -0.0 (iqr    0.0, p95     -0.0, n  1)     +0.0   +0.0 %
skip open_ncc_fit       feh       warm         A     -0.0 (iqr    0.0, p95     -0.0, n 20) B     -0.0 (iqr    0.0, p95     -0.0, n 20)     +0.0   +0.0 %  p~ 1
skip open_ncc_fit       geeqie    first-run    A      0.4 (iqr    0.0, p95      0.4, n  1) B      0.4 (iqr    0.0, p95      0.4, n  1)     +0.0   +0.0 %
skip open_ncc_fit       geeqie    warm         A      0.4 (iqr    0.0, p95      0.4, n 20) B      0.4 (iqr    0.0, p95      0.5, n 20)     +0.0   +0.0 %  p~ 0.16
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
n<5 open_t_change      blik      first-run    A     59.8 (iqr    0.0, p95     59.8, n  1) B     53.9 (iqr    0.0, p95     53.9, n  1)     -5.9   -9.9 %  (capture A 6.3 B 5.0 ms)
     open_t_change      blik      warm         A     53.8 (iqr    0.7, p95     54.7, n 20) B     52.8 (iqr    1.0, p95     54.0, n 20)     -1.0   -2.0 %  p~ 0.00023  (capture A 6.2 B 5.1 ms)
n<5 open_t_change      feh       first-run    A    169.7 (iqr    0.0, p95    169.7, n  1) B    161.1 (iqr    0.0, p95    161.1, n  1)     -8.6   -5.1 %  (capture A 6.2 B 5.0 ms)
     open_t_change      feh       warm         A    156.0 (iqr    1.1, p95    158.0, n 20) B    153.5 (iqr    1.2, p95    154.6, n 20)     -2.5   -1.6 %  p~ 7.9e-07  (capture A 6.2 B 5.1 ms)
n<5 open_t_change      geeqie    first-run    A    778.2 (iqr    0.0, p95    778.2, n  1) B    279.3 (iqr    0.0, p95    279.3, n  1)   -498.9  -64.1 %  (capture A 6.0 B 5.0 ms)
     open_t_change      geeqie    warm         A    288.7 (iqr    1.2, p95    298.1, n 20) B    277.0 (iqr    9.8, p95    286.5, n 20)    -11.8   -4.1 %  p~ 6.2e-06  (capture A 6.0 B 5.1 ms)
n<5 open_t_change      imv       first-run    A     54.5 (iqr    0.0, p95     54.5, n  1) B    100.4 (iqr    0.0, p95    100.4, n  1)    +45.9  +84.2 %  (capture A 6.2 B 5.0 ms)
FLAG open_t_change      imv       warm         A     47.8 (iqr    6.9, p95     54.1, n 20) B     99.0 (iqr    2.4, p95    104.1, n 20)    +51.2 +106.9 %  p~ 6.6e-08  (capture A 6.2 B 5.1 ms)
n<5 open_t_change      loupe     first-run    A    499.1 (iqr    0.0, p95    499.1, n  1) B    196.0 (iqr    0.0, p95    196.0, n  1)   -303.1  -60.7 %  (capture A 6.1 B 5.0 ms)
FLAG open_t_change      loupe     warm         A    139.1 (iqr    6.4, p95    163.1, n 20) B    157.4 (iqr    5.2, p95    161.9, n 20)    +18.4  +13.2 %  p~ 7.4e-05  (capture A 6.2 B 5.1 ms)
n<5 open_t_change      nomacs    first-run    A    132.5 (iqr    0.0, p95    132.5, n  1) B     84.5 (iqr    0.0, p95     84.5, n  1)    -48.0  -36.2 %  (capture A 6.2 B 5.0 ms)
     open_t_change      nomacs    warm         A     81.6 (iqr    5.3, p95     88.4, n 20) B     81.5 (iqr   10.4, p95     88.8, n 20)     -0.1   -0.1 %  p~ 0.24  (capture A 6.2 B 5.2 ms)
n<5 open_t_change      nsxiv     first-run    A     88.1 (iqr    0.0, p95     88.1, n  1) B     85.3 (iqr    0.0, p95     85.3, n  1)     -2.8   -3.2 %  (capture A 6.2 B 5.0 ms)
     open_t_change      nsxiv     warm         A     82.2 (iqr    4.7, p95     87.1, n 20) B     81.8 (iqr    3.2, p95     85.5, n 20)     -0.4   -0.5 %  p~ 0.15  (capture A 6.1 B 5.1 ms)
n<5 open_t_change      oculante  first-run    A    110.9 (iqr    0.0, p95    110.9, n  1) B     64.5 (iqr    0.0, p95     64.5, n  1)    -46.4  -41.8 %  (capture A 6.3 B 5.0 ms)
     open_t_change      oculante  warm         A     64.2 (iqr    1.4, p95     68.8, n 20) B     61.8 (iqr    2.3, p95     64.3, n 20)     -2.4   -3.7 %  p~ 0.0012  (capture A 6.2 B 5.1 ms)
n<5 open_t_change      pqiv      first-run    A    267.4 (iqr    0.0, p95    267.4, n  1) B    282.4 (iqr    0.0, p95    282.4, n  1)    +15.0   +5.6 %  (capture A 6.9 B 5.3 ms)
FLAG open_t_change      pqiv      warm         A    204.0 (iqr    5.3, p95    213.6, n 20) B    260.9 (iqr    3.1, p95    274.4, n 20)    +56.9  +27.9 %  p~ 6.7e-08  (capture A 6.6 B 5.3 ms)
n<5 open_t_change      qview     first-run    A     37.1 (iqr    0.0, p95     37.1, n  1) B     41.6 (iqr    0.0, p95     41.6, n  1)     +4.5  +12.1 %  (capture A 5.7 B 5.0 ms)
iqr  open_t_change      qview     warm         A     39.0 (iqr    5.0, p95     47.3, n 20) B     43.9 (iqr    3.5, p95     46.5, n 20)     +4.9  +12.6 %  p~ 0.006  (capture A 6.2 B 5.2 ms)
n<5 open_t_change      swayimg   first-run    A    138.6 (iqr    0.0, p95    138.6, n  1) B    144.6 (iqr    0.0, p95    144.6, n  1)     +6.0   +4.3 %  (capture A 6.2 B 5.0 ms)
     open_t_change      swayimg   warm         A    139.9 (iqr    5.7, p95    144.6, n 20) B    138.5 (iqr    5.2, p95    141.5, n 20)     -1.4   -1.0 %  p~ 0.13  (capture A 6.2 B 5.1 ms)
n<5 open_t_change      xnviewmp  first-run    A    909.9 (iqr    0.0, p95    909.9, n  1) B    169.9 (iqr    0.0, p95    169.9, n  1)   -740.0  -81.3 %  (capture A 6.2 B 5.0 ms)
     open_t_change      xnviewmp  warm         A    171.9 (iqr    4.5, p95    183.8, n 20) B    172.2 (iqr    3.9, p95    175.4, n 20)     +0.2   +0.1 %  p~ 0.27  (capture A 6.2 B 5.1 ms)
n<5 open_t_image       blik      first-run    A    155.8 (iqr    0.0, p95    155.8, n  1) B    145.6 (iqr    0.0, p95    145.6, n  1)    -10.2   -6.5 %  (capture A 6.3 B 5.0 ms)
     open_t_image       blik      warm         A    148.1 (iqr    4.6, p95    155.5, n 20) B    146.8 (iqr    1.8, p95    149.0, n 20)     -1.3   -0.8 %  p~ 0.12  (capture A 6.2 B 5.1 ms)
n<5 open_t_image       feh       first-run    A    180.8 (iqr    0.0, p95    180.8, n  1) B    167.7 (iqr    0.0, p95    167.7, n  1)    -13.1   -7.2 %  (capture A 6.2 B 5.0 ms)
     open_t_image       feh       warm         A    166.8 (iqr    1.5, p95    168.8, n 20) B    160.5 (iqr    1.4, p95    162.1, n 20)     -6.3   -3.8 %  p~ 6.7e-08  (capture A 6.2 B 5.1 ms)
n<5 open_t_image       geeqie    first-run    A    797.3 (iqr    0.0, p95    797.3, n  1) B    383.9 (iqr    0.0, p95    383.9, n  1)   -413.4  -51.8 %  (capture A 6.0 B 5.0 ms)
FLAG open_t_image       geeqie    warm         A    403.1 (iqr   15.0, p95    422.6, n 20) B    370.6 (iqr    9.0, p95    380.0, n 20)    -32.6   -8.1 %  p  3e-08  (capture A 6.0 B 5.1 ms)
n<5 open_t_image       imv       first-run    A    116.0 (iqr    0.0, p95    116.0, n  1) B    107.9 (iqr    0.0, p95    107.9, n  1)     -8.1   -7.0 %  (capture A 6.2 B 5.0 ms)
     open_t_image       imv       warm         A    107.3 (iqr    1.4, p95    117.1, n 20) B    106.8 (iqr    2.1, p95    111.6, n 20)     -0.5   -0.5 %  p~ 0.27  (capture A 6.2 B 5.1 ms)
n<5 open_t_image       loupe     first-run    A    577.6 (iqr    0.0, p95    577.6, n  1) B    257.7 (iqr    0.0, p95    257.7, n  1)   -319.9  -55.4 %  (capture A 6.1 B 5.0 ms)
     open_t_image       loupe     warm         A    219.7 (iqr    7.1, p95    229.8, n 20) B    225.4 (iqr    8.7, p95    231.5, n 20)     +5.7   +2.6 %  p~ 0.096  (capture A 6.2 B 5.1 ms)
n<5 open_t_image       nomacs    first-run    A    221.5 (iqr    0.0, p95    221.5, n  1) B    201.4 (iqr    0.0, p95    201.4, n  1)    -20.1   -9.1 %  (capture A 6.2 B 5.0 ms)
     open_t_image       nomacs    warm         A    174.1 (iqr   11.8, p95    197.6, n 20) B    172.5 (iqr   25.9, p95    201.3, n 20)     -1.6   -0.9 %  p~ 0.58  (capture A 6.2 B 5.2 ms)
n<5 open_t_image       nsxiv     first-run    A    140.9 (iqr    0.0, p95    140.9, n  1) B    139.3 (iqr    0.0, p95    139.3, n  1)     -1.6   -1.1 %  (capture A 6.2 B 5.0 ms)
     open_t_image       nsxiv     warm         A    134.0 (iqr    2.6, p95    140.0, n 20) B    130.6 (iqr    4.3, p95    136.6, n 20)     -3.4   -2.6 %  p~ 0.015  (capture A 6.1 B 5.1 ms)
n<5 open_t_image       oculante  first-run    A    180.9 (iqr    0.0, p95    180.9, n  1) B    123.9 (iqr    0.0, p95    123.9, n  1)    -57.0  -31.5 %  (capture A 6.3 B 5.0 ms)
     open_t_image       oculante  warm         A    124.1 (iqr    3.2, p95    129.7, n 20) B    119.2 (iqr    3.8, p95    128.6, n 20)     -4.8   -3.9 %  p~ 0.00019  (capture A 6.2 B 5.1 ms)
n<5 open_t_image       pqiv      first-run    A    342.4 (iqr    0.0, p95    342.4, n  1) B    290.1 (iqr    0.0, p95    290.1, n  1)    -52.3  -15.3 %  (capture A 6.9 B 5.3 ms)
     open_t_image       pqiv      warm         A    275.1 (iqr    6.4, p95    284.4, n 20) B    271.0 (iqr    2.8, p95    283.6, n 20)     -4.1   -1.5 %  p~ 0.024  (capture A 6.6 B 5.3 ms)
n<5 open_t_image       qview     first-run    A    105.4 (iqr    0.0, p95    105.4, n  1) B    112.0 (iqr    0.0, p95    112.0, n  1)     +6.6   +6.3 %  (capture A 5.7 B 5.0 ms)
     open_t_image       qview     warm         A    111.7 (iqr    3.0, p95    118.5, n 20) B    108.4 (iqr    2.7, p95    114.8, n 20)     -3.2   -2.9 %  p~ 0.0041  (capture A 6.2 B 5.2 ms)
n<5 open_t_image       swayimg   first-run    A    149.4 (iqr    0.0, p95    149.4, n  1) B    152.8 (iqr    0.0, p95    152.8, n  1)     +3.4   +2.3 %  (capture A 6.2 B 5.0 ms)
     open_t_image       swayimg   warm         A    151.6 (iqr    5.8, p95    155.4, n 20) B    147.4 (iqr    4.6, p95    150.5, n 20)     -4.2   -2.7 %  p~ 0.015  (capture A 6.2 B 5.1 ms)
n<5 open_t_image       xnviewmp  first-run    A    920.6 (iqr    0.0, p95    920.6, n  1) B    179.0 (iqr    0.0, p95    179.0, n  1)   -741.6  -80.6 %  (capture A 6.2 B 5.0 ms)
     open_t_image       xnviewmp  warm         A    183.0 (iqr    4.3, p95    195.0, n 20) B    181.8 (iqr    2.6, p95    184.6, n 20)     -1.2   -0.7 %  p~ 0.49  (capture A 6.2 B 5.1 ms)
n<5 open_t_map         blik      first-run    A     50.3 (iqr    0.0, p95     50.3, n  1) B     48.1 (iqr    0.0, p95     48.1, n  1)     -2.2   -4.4 %  (capture A 6.3 B 5.0 ms)
     open_t_map         blik      warm         A     49.2 (iqr    0.4, p95     49.9, n 20) B     47.5 (iqr    0.6, p95     48.7, n 20)     -1.8   -3.7 %  p~ 1.4e-05  (capture A 6.2 B 5.1 ms)
n<5 open_t_map         feh       first-run    A    163.1 (iqr    0.0, p95    163.1, n  1) B    157.3 (iqr    0.0, p95    157.3, n  1)     -5.8   -3.6 %  (capture A 6.2 B 5.0 ms)
     open_t_map         feh       warm         A    150.9 (iqr    1.8, p95    152.3, n 20) B    148.9 (iqr    0.8, p95    149.9, n 20)     -2.0   -1.3 %  p~ 0.00011  (capture A 6.2 B 5.1 ms)
n<5 open_t_map         geeqie    first-run    A    576.0 (iqr    0.0, p95    576.0, n  1) B    273.1 (iqr    0.0, p95    273.1, n  1)   -302.9  -52.6 %  (capture A 6.0 B 5.0 ms)
FLAG open_t_map         geeqie    warm         A    283.4 (iqr    1.0, p95    288.3, n 20) B    267.8 (iqr    5.7, p95    276.4, n 20)    -15.7   -5.5 %  p~ 1.1e-07  (capture A 6.0 B 5.1 ms)
n<5 open_t_map         imv       first-run    A     49.8 (iqr    0.0, p95     49.8, n  1) B     43.6 (iqr    0.0, p95     43.6, n  1)     -6.2  -12.4 %  (capture A 6.2 B 5.0 ms)
     open_t_map         imv       warm         A     40.2 (iqr    0.6, p95     44.7, n 20) B     40.9 (iqr    4.2, p95     42.8, n 20)     +0.6   +1.6 %  p~ 0.53  (capture A 6.2 B 5.1 ms)
n<5 open_t_map         loupe     first-run    A    484.4 (iqr    0.0, p95    484.4, n  1) B    176.8 (iqr    0.0, p95    176.8, n  1)   -307.6  -63.5 %  (capture A 6.1 B 5.0 ms)
FLAG open_t_map         loupe     warm         A    131.9 (iqr    1.2, p95    136.4, n 20) B    143.8 (iqr    3.8, p95    145.3, n 20)    +11.9   +9.1 %  p~ 6.7e-08  (capture A 6.2 B 5.1 ms)
n<5 open_t_map         nomacs    first-run    A     97.1 (iqr    0.0, p95     97.1, n  1) B     52.5 (iqr    0.0, p95     52.5, n  1)    -44.6  -45.9 %  (capture A 6.2 B 5.0 ms)
     open_t_map         nomacs    warm         A     50.7 (iqr    3.8, p95     63.3, n 20) B     51.7 (iqr    1.0, p95     61.1, n 20)     +1.0   +2.0 %  p~ 0.19  (capture A 6.2 B 5.2 ms)
n<5 open_t_map         nsxiv     first-run    A     82.9 (iqr    0.0, p95     82.9, n  1) B     80.9 (iqr    0.0, p95     80.9, n  1)     -2.0   -2.4 %  (capture A 6.2 B 5.0 ms)
     open_t_map         nsxiv     warm         A     77.5 (iqr    3.9, p95     81.2, n 20) B     78.1 (iqr    2.2, p95     80.6, n 20)     +0.5   +0.7 %  p~ 0.48  (capture A 6.1 B 5.1 ms)
n<5 open_t_map         oculante  first-run    A    106.7 (iqr    0.0, p95    106.7, n  1) B     60.9 (iqr    0.0, p95     60.9, n  1)    -45.8  -42.9 %  (capture A 6.3 B 5.0 ms)
     open_t_map         oculante  warm         A     57.9 (iqr    0.7, p95     58.6, n 20) B     56.6 (iqr    3.7, p95     60.4, n 20)     -1.3   -2.2 %  p~ 0.6  (capture A 6.2 B 5.1 ms)
n<5 open_t_map         pqiv      first-run    A    263.1 (iqr    0.0, p95    263.1, n  1) B    204.8 (iqr    0.0, p95    204.8, n  1)    -58.3  -22.2 %  (capture A 6.9 B 5.3 ms)
     open_t_map         pqiv      warm         A    198.9 (iqr    4.4, p95    206.4, n 20) B    195.9 (iqr    3.8, p95    206.6, n 20)     -3.0   -1.5 %  p~ 0.027  (capture A 6.6 B 5.3 ms)
n<5 open_t_map         qview     first-run    A     31.6 (iqr    0.0, p95     31.6, n  1) B     34.3 (iqr    0.0, p95     34.3, n  1)     +2.7   +8.5 %  (capture A 5.7 B 5.0 ms)
     open_t_map         qview     warm         A     30.9 (iqr    0.5, p95     34.3, n 20) B     30.4 (iqr    0.8, p95     34.5, n 20)     -0.6   -1.8 %  p~ 0.019  (capture A 6.2 B 5.2 ms)
n<5 open_t_map         swayimg   first-run    A    104.1 (iqr    0.0, p95    104.1, n  1) B    109.6 (iqr    0.0, p95    109.6, n  1)     +5.5   +5.3 %  (capture A 6.2 B 5.0 ms)
     open_t_map         swayimg   warm         A    107.8 (iqr    6.2, p95    112.0, n 20) B    104.2 (iqr    0.8, p95    105.4, n 20)     -3.6   -3.3 %  p~ 0.027  (capture A 6.2 B 5.1 ms)
n<5 open_t_map         xnviewmp  first-run    A    875.8 (iqr    0.0, p95    875.8, n  1) B    136.1 (iqr    0.0, p95    136.1, n  1)   -739.7  -84.5 %  (capture A 6.2 B 5.0 ms)
     open_t_map         xnviewmp  warm         A    137.7 (iqr    3.2, p95    142.0, n 20) B    137.1 (iqr    3.8, p95    140.3, n 20)     -0.6   -0.5 %  p~ 0.12  (capture A 6.2 B 5.1 ms)
skip probe_capture_ms   blik      first-run    A      6.3 (iqr    0.0, p95      6.3, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -1.3  -20.6 %
skip probe_capture_ms   blik      warm         A      6.2 (iqr    0.6, p95      6.3, n 20) B      5.1 (iqr    0.1, p95      5.2, n 20)     -1.1  -17.7 %  p~ 3.9e-08
skip probe_capture_ms   feh       first-run    A      6.2 (iqr    0.0, p95      6.2, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -1.2  -19.4 %
skip probe_capture_ms   feh       warm         A      6.2 (iqr    0.6, p95      6.4, n 20) B      5.1 (iqr    0.1, p95      5.2, n 20)     -1.1  -17.7 %  p~ 4.6e-08
skip probe_capture_ms   geeqie    first-run    A      6.0 (iqr    0.0, p95      6.0, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -1.0  -16.7 %
skip probe_capture_ms   geeqie    warm         A      6.0 (iqr    0.5, p95      6.3, n 20) B      5.1 (iqr    0.1, p95      5.2, n 20)     -1.0  -15.7 %  p~ 4.5e-08
skip probe_capture_ms   imv       first-run    A      6.2 (iqr    0.0, p95      6.2, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -1.2  -19.4 %
skip probe_capture_ms   imv       warm         A      6.2 (iqr    0.2, p95      6.3, n 20) B      5.1 (iqr    0.1, p95      5.2, n 20)     -1.1  -17.7 %  p~ 4.2e-08
skip probe_capture_ms   loupe     first-run    A      6.1 (iqr    0.0, p95      6.1, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -1.1  -18.0 %
skip probe_capture_ms   loupe     warm         A      6.2 (iqr    0.6, p95      6.3, n 20) B      5.1 (iqr    0.1, p95      5.2, n 20)     -1.1  -17.7 %  p~ 3.8e-08
skip probe_capture_ms   nomacs    first-run    A      6.2 (iqr    0.0, p95      6.2, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -1.2  -19.4 %
skip probe_capture_ms   nomacs    warm         A      6.2 (iqr    0.6, p95      6.3, n 20) B      5.2 (iqr    0.1, p95      5.2, n 20)     -1.0  -16.9 %  p~ 4.2e-08
skip probe_capture_ms   nsxiv     first-run    A      6.2 (iqr    0.0, p95      6.2, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -1.2  -19.4 %
skip probe_capture_ms   nsxiv     warm         A      6.1 (iqr    0.5, p95      6.3, n 20) B      5.1 (iqr    0.2, p95      5.2, n 20)     -1.0  -16.4 %  p~ 4.6e-08
skip probe_capture_ms   oculante  first-run    A      6.3 (iqr    0.0, p95      6.3, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -1.3  -20.6 %
skip probe_capture_ms   oculante  warm         A      6.2 (iqr    0.2, p95      6.3, n 20) B      5.1 (iqr    0.1, p95      5.2, n 20)     -1.1  -17.7 %  p~ 4.6e-08
skip probe_capture_ms   pqiv      first-run    A      6.9 (iqr    0.0, p95      6.9, n  1) B      5.3 (iqr    0.0, p95      5.3, n  1)     -1.6  -23.2 %
skip probe_capture_ms   pqiv      warm         A      6.6 (iqr    0.4, p95      6.9, n 20) B      5.3 (iqr    0.1, p95      5.4, n 20)     -1.3  -19.7 %  p~ 4.2e-08
skip probe_capture_ms   qview     first-run    A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -0.7  -12.3 %
skip probe_capture_ms   qview     warm         A      6.2 (iqr    0.1, p95      6.3, n 20) B      5.2 (iqr    0.1, p95      5.2, n 20)     -1.0  -16.1 %  p~ 3.7e-08
skip probe_capture_ms   swayimg   first-run    A      6.2 (iqr    0.0, p95      6.2, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -1.2  -19.4 %
skip probe_capture_ms   swayimg   warm         A      6.2 (iqr    0.5, p95      6.3, n 20) B      5.1 (iqr    0.2, p95      5.2, n 20)     -1.1  -17.1 %  p~ 4.6e-08
skip probe_capture_ms   xnviewmp  first-run    A      6.2 (iqr    0.0, p95      6.2, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -1.2  -19.4 %
skip probe_capture_ms   xnviewmp  warm         A      6.2 (iqr    0.6, p95      6.3, n 20) B      5.1 (iqr    0.1, p95      5.2, n 20)     -1.1  -17.7 %  p~ 4.6e-08
n<5 probe_delta_internal blik      first-run    A     31.0 (iqr    0.0, p95     31.0, n  1) B     23.3 (iqr    0.0, p95     23.3, n  1)     -7.7  -24.8 %  (capture A 6.3 B 5.0 ms)
     probe_delta_internal blik      warm         A     23.8 (iqr    3.6, p95     30.2, n 20) B     23.3 (iqr    1.5, p95     25.6, n 20)     -0.5   -2.1 %  p~ 0.15  (capture A 6.2 B 5.1 ms)

controls (qview, swayimg):
  control drift next_t_image: +4.0 %, +7.8 %
  control drift open_ncc_fit: +0.0 %, +0.0 %
  control drift open_t_change: +12.6 %, -1.0 %
  control drift open_t_image: -2.9 %, -2.7 %
  control drift open_t_map: -1.8 %, -3.3 %
  control drift probe_capture_ms: -16.1 %, -17.1 %

invalid rows:
  invalid rows: ('next_t_image', 'pqiv', 'first-run') A 1 B 1
  invalid rows: ('next_t_image', 'pqiv', 'warm') A 20 B 20

rig differences (manifests):
  graphics.open_windows.by_app_id.foot: 1  ->  -
  graphics.open_windows.count: 1  ->  0
  graphics.outputs: [{"name": "DP-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Philips Consumer Electronics Company 34M2C6500"}, {"name": "HDMI-A-1", "active": false, "mode": null, "scale": null, "adaptive_sync": null, "make_model": "HLT hotlotus2456"}]  ->  [{"name": "HEADLESS-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Unknown Unknown"}]
  rig.bench_kit: -  ->  0.2.10 (v0.2.10-1-g5d8a117)
  rig.kind: display  ->  headless
  rig.mode: -  ->  3440x1440@175Hz
  rig.render_node: -  ->  /dev/dri/renderD128
  rig.renderer: -  ->  gles2
  rig.reserved_top_bottom: -  ->  [0, 24]
  rig.swaysock: -  ->  /tmp/bench-kit-blik-1000/sway-ipc.1000.579744.sock
  rig.titlebar: none (sway default_border none for the batch, D-122)  ->  none (the kit's sway-bench.conf)
  rig.wayland: -  ->  wayland-1
  rig.x11: -  ->  :1

60 of 168 rows comparable (n >= 5 both sides)
7 flagged -> FAIL
```

- 2026-10-12 11:41 parity-gallery: PASS - 0 flagged, 19 rows comparable (p-gallery vs hl-p-gallery)

```
A: 2026-10-12-desktop-parity2-p-gallery.csv
B: 2026-10-12-desktop-headless-parity2-hl-p-gallery.csv
threshold: over max(5 %, 3 ms) for ms metrics, 5 % otherwise, AND over the larger IQR (else `iqr`); flagged only with n >= 5 both sides; deterministic metrics: any difference; tolerance metrics: every value within the bar of every other (D-019); screen times whose probe capture moved over 3 ms: `cap `, not judged (D-025); `p`: Mann-Whitney at n >= 9 both sides, shown only (D-027)
never flagged (--skip): idle_vram_dev_delta, open_ncc_fit

n<5 blik_decode_ms     blik      first-run    A     72.0 (iqr    0.0, p95     72.0, n  1) B     71.8 (iqr    0.0, p95     71.8, n  1)     -0.2   -0.3 %
n<5 blik_decode_ms     blik      gallery-first-run A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_decode_ms     blik      gallery-warm A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
n<5 blik_decode_ms     blik      warm         A     72.5 (iqr    0.0, p95     72.5, n  1) B     72.0 (iqr    0.0, p95     72.0, n  1)     -0.5   -0.7 %
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
n<5 blik_scale_ms      blik      gallery-first-run A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      gallery-warm A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
n<5 blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
n<5 blik_t_app_new     blik      first-run    A     36.0 (iqr    0.0, p95     36.0, n  1) B     35.0 (iqr    0.0, p95     35.0, n  1)     -1.0   -2.8 %
n<5 blik_t_app_new     blik      gallery-first-run A    126.0 (iqr    0.0, p95    126.0, n  1) B    125.0 (iqr    0.0, p95    125.0, n  1)     -1.0   -0.8 %
     blik_t_app_new     blik      gallery-warm A    126.0 (iqr    1.0, p95    129.0, n  5) B    126.0 (iqr    0.0, p95    126.0, n  5)     +0.0   +0.0 %
n<5 blik_t_app_new     blik      warm         A     38.0 (iqr    0.0, p95     38.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -1.0   -2.6 %
n<5 blik_t_egui_winit  blik      first-run    A     36.0 (iqr    0.0, p95     36.0, n  1) B     35.0 (iqr    0.0, p95     35.0, n  1)     -1.0   -2.8 %
n<5 blik_t_egui_winit  blik      gallery-first-run A    126.0 (iqr    0.0, p95    126.0, n  1) B    125.0 (iqr    0.0, p95    125.0, n  1)     -1.0   -0.8 %
     blik_t_egui_winit  blik      gallery-warm A    126.0 (iqr    1.0, p95    129.0, n  5) B    126.0 (iqr    0.0, p95    126.0, n  5)     +0.0   +0.0 %
n<5 blik_t_egui_winit  blik      warm         A     38.0 (iqr    0.0, p95     38.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -1.0   -2.6 %
n<5 blik_t_event_loop  blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     -1.0 -100.0 %
n<5 blik_t_event_loop  blik      gallery-first-run A     89.0 (iqr    0.0, p95     89.0, n  1) B     89.0 (iqr    0.0, p95     89.0, n  1)     +0.0   +0.0 %
     blik_t_event_loop  blik      gallery-warm A     90.0 (iqr    2.0, p95     92.0, n  5) B     89.0 (iqr    0.0, p95     90.0, n  5)     -1.0   -1.1 %
n<5 blik_t_event_loop  blik      warm         A      1.0 (iqr    0.0, p95      1.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     -1.0 -100.0 %
n<5 blik_t_first_frame blik      first-run    A     39.0 (iqr    0.0, p95     39.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -2.0   -5.1 %
n<5 blik_t_first_frame blik      gallery-first-run A    127.0 (iqr    0.0, p95    127.0, n  1) B    126.0 (iqr    0.0, p95    126.0, n  1)     -1.0   -0.8 %
     blik_t_first_frame blik      gallery-warm A    128.0 (iqr    1.0, p95    130.0, n  5) B    127.0 (iqr    0.0, p95    128.0, n  5)     -1.0   -0.8 %
n<5 blik_t_first_frame blik      warm         A     40.0 (iqr    0.0, p95     40.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     -2.0   -5.0 %
n<5 blik_t_integration blik      first-run    A     36.0 (iqr    0.0, p95     36.0, n  1) B     35.0 (iqr    0.0, p95     35.0, n  1)     -1.0   -2.8 %
n<5 blik_t_integration blik      gallery-first-run A    126.0 (iqr    0.0, p95    126.0, n  1) B    125.0 (iqr    0.0, p95    125.0, n  1)     -1.0   -0.8 %
     blik_t_integration blik      gallery-warm A    126.0 (iqr    1.0, p95    129.0, n  5) B    126.0 (iqr    0.0, p95    126.0, n  5)     +0.0   +0.0 %
n<5 blik_t_integration blik      warm         A     38.0 (iqr    0.0, p95     38.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -2.0   -5.3 %
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
n<5 blik_t_run_native  blik      gallery-first-run A     88.0 (iqr    0.0, p95     88.0, n  1) B     88.0 (iqr    0.0, p95     88.0, n  1)     +0.0   +0.0 %
     blik_t_run_native  blik      gallery-warm A     89.0 (iqr    2.0, p95     91.0, n  5) B     88.0 (iqr    1.0, p95     90.0, n  5)     -1.0   -1.1 %
n<5 blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
n<5 blik_t_wgpu_device blik      first-run    A     36.0 (iqr    0.0, p95     36.0, n  1) B     35.0 (iqr    0.0, p95     35.0, n  1)     -1.0   -2.8 %
n<5 blik_t_wgpu_device blik      gallery-first-run A    126.0 (iqr    0.0, p95    126.0, n  1) B    124.0 (iqr    0.0, p95    124.0, n  1)     -2.0   -1.6 %
     blik_t_wgpu_device blik      gallery-warm A    126.0 (iqr    1.0, p95    129.0, n  5) B    125.0 (iqr    0.0, p95    126.0, n  5)     -1.0   -0.8 %
n<5 blik_t_wgpu_device blik      warm         A     38.0 (iqr    0.0, p95     38.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -2.0   -5.3 %
n<5 blik_t_wgpu_instance blik      first-run    A     25.0 (iqr    0.0, p95     25.0, n  1) B     24.0 (iqr    0.0, p95     24.0, n  1)     -1.0   -4.0 %
n<5 blik_t_wgpu_instance blik      gallery-first-run A    115.0 (iqr    0.0, p95    115.0, n  1) B    113.0 (iqr    0.0, p95    113.0, n  1)     -2.0   -1.7 %
     blik_t_wgpu_instance blik      gallery-warm A    115.0 (iqr    1.0, p95    118.0, n  5) B    114.0 (iqr    1.0, p95    115.0, n  5)     -1.0   -0.9 %
n<5 blik_t_wgpu_instance blik      warm         A     26.0 (iqr    0.0, p95     26.0, n  1) B     25.0 (iqr    0.0, p95     25.0, n  1)     -1.0   -3.8 %
n<5 blik_t_window      blik      first-run    A      2.0 (iqr    0.0, p95      2.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     -2.0 -100.0 %
n<5 blik_t_window      blik      gallery-first-run A     89.0 (iqr    0.0, p95     89.0, n  1) B     89.0 (iqr    0.0, p95     89.0, n  1)     +0.0   +0.0 %
     blik_t_window      blik      gallery-warm A     91.0 (iqr    2.0, p95     93.0, n  5) B     89.0 (iqr    1.0, p95     90.0, n  5)     -2.0   -2.2 %
n<5 blik_t_window      blik      warm         A      2.0 (iqr    0.0, p95      2.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     -2.0 -100.0 %
n<5 blik_upload_ms     blik      first-run    A      8.2 (iqr    0.0, p95      8.2, n  1) B      8.9 (iqr    0.0, p95      8.9, n  1)     +0.7   +8.5 %
n<5 blik_upload_ms     blik      gallery-first-run A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_upload_ms     blik      gallery-warm A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
n<5 blik_upload_ms     blik      warm         A      8.8 (iqr    0.0, p95      8.8, n  1) B      8.9 (iqr    0.0, p95      8.9, n  1)     +0.1   +1.1 %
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
n<5 open_t_change      blik      first-run    A     56.2 (iqr    0.0, p95     56.2, n  1) B     52.4 (iqr    0.0, p95     52.4, n  1)     -3.8   -6.8 %  (capture A 7.6 B 5.4 ms)
n<5 open_t_change      blik      gallery-first-run A    155.9 (iqr    0.0, p95    155.9, n  1) B    140.2 (iqr    0.0, p95    140.2, n  1)    -15.7  -10.1 %  (capture A 10.2 B 10.4 ms)
     open_t_change      blik      gallery-warm A    144.6 (iqr    1.6, p95    151.4, n  5) B    142.0 (iqr    0.8, p95    158.3, n  5)     -2.6   -1.8 %  (capture A 10.4 B 10.2 ms)
n<5 open_t_change      blik      warm         A     53.7 (iqr    0.0, p95     53.7, n  1) B     52.3 (iqr    0.0, p95     52.3, n  1)     -1.4   -2.6 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_change      feh       first-run    A    153.1 (iqr    0.0, p95    153.1, n  1) B    158.0 (iqr    0.0, p95    158.0, n  1)     +4.9   +3.2 %  (capture A 6.9 B 7.7 ms)
n<5 open_t_change      feh       warm         A    115.1 (iqr    0.0, p95    115.1, n  1) B    113.2 (iqr    0.0, p95    113.2, n  1)     -1.9   -1.7 %  (capture A 5.7 B 5.1 ms)
n<5 open_t_change      geeqie    first-run    A    296.2 (iqr    0.0, p95    296.2, n  1) B    281.8 (iqr    0.0, p95    281.8, n  1)    -14.4   -4.9 %  (capture A 6.9 B 5.4 ms)
n<5 open_t_change      geeqie    warm         A    289.3 (iqr    0.0, p95    289.3, n  1) B    275.2 (iqr    0.0, p95    275.2, n  1)    -14.1   -4.9 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_change      imv       first-run    A     46.3 (iqr    0.0, p95     46.3, n  1) B     97.6 (iqr    0.0, p95     97.6, n  1)    +51.3 +110.8 %  (capture A 6.9 B 5.2 ms)
n<5 open_t_change      imv       warm         A     55.1 (iqr    0.0, p95     55.1, n  1) B    109.7 (iqr    0.0, p95    109.7, n  1)    +54.6  +99.1 %  (capture A 6.1 B 5.0 ms)
cap  open_t_change      loupe     first-run    A    140.3 (iqr    0.0, p95    140.3, n  1) B    155.6 (iqr    0.0, p95    155.6, n  1)    +15.3  +10.9 %  (capture A 11.3 B 5.6 ms: moved over 3 ms, not judged)
n<5 open_t_change      loupe     warm         A    137.2 (iqr    0.0, p95    137.2, n  1) B    161.9 (iqr    0.0, p95    161.9, n  1)    +24.7  +18.0 %  (capture A 6.2 B 5.0 ms)
n<5 open_t_change      nomacs    first-run    A     86.3 (iqr    0.0, p95     86.3, n  1) B     81.7 (iqr    0.0, p95     81.7, n  1)     -4.6   -5.3 %  (capture A 6.5 B 5.4 ms)
n<5 open_t_change      nomacs    warm         A     81.5 (iqr    0.0, p95     81.5, n  1) B     79.7 (iqr    0.0, p95     79.7, n  1)     -1.8   -2.2 %  (capture A 5.7 B 5.2 ms)
n<5 open_t_change      nsxiv     first-run    A     82.6 (iqr    0.0, p95     82.6, n  1) B     85.4 (iqr    0.0, p95     85.4, n  1)     +2.8   +3.4 %  (capture A 6.1 B 5.2 ms)
n<5 open_t_change      nsxiv     warm         A     82.2 (iqr    0.0, p95     82.2, n  1) B     82.4 (iqr    0.0, p95     82.4, n  1)     +0.2   +0.2 %  (capture A 5.7 B 5.1 ms)
n<5 open_t_change      oculante  first-run    A     67.8 (iqr    0.0, p95     67.8, n  1) B     60.8 (iqr    0.0, p95     60.8, n  1)     -7.0  -10.3 %  (capture A 8.0 B 5.7 ms)
n<5 open_t_change      oculante  warm         A     65.6 (iqr    0.0, p95     65.6, n  1) B     63.7 (iqr    0.0, p95     63.7, n  1)     -1.9   -2.9 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_change      pqiv      first-run    A    202.9 (iqr    0.0, p95    202.9, n  1) B    269.7 (iqr    0.0, p95    269.7, n  1)    +66.8  +32.9 %  (capture A 6.6 B 5.7 ms)
n<5 open_t_change      pqiv      warm         A    181.7 (iqr    0.0, p95    181.7, n  1) B    239.9 (iqr    0.0, p95    239.9, n  1)    +58.2  +32.0 %  (capture A 5.7 B 5.2 ms)
n<5 open_t_change      qview     first-run    A     39.8 (iqr    0.0, p95     39.8, n  1) B     42.0 (iqr    0.0, p95     42.0, n  1)     +2.2   +5.5 %  (capture A 6.5 B 5.3 ms)
n<5 open_t_change      qview     warm         A     39.8 (iqr    0.0, p95     39.8, n  1) B     41.3 (iqr    0.0, p95     41.3, n  1)     +1.5   +3.8 %  (capture A 6.3 B 5.0 ms)
n<5 open_t_change      swayimg   first-run    A    141.4 (iqr    0.0, p95    141.4, n  1) B    142.8 (iqr    0.0, p95    142.8, n  1)     +1.4   +1.0 %  (capture A 7.4 B 5.5 ms)
n<5 open_t_change      swayimg   gallery-first-run A    372.8 (iqr    0.0, p95    372.8, n  1) B    383.2 (iqr    0.0, p95    383.2, n  1)    +10.4   +2.8 %  (capture A 11.2 B 10.7 ms)
     open_t_change      swayimg   gallery-warm A    372.8 (iqr    0.4, p95    373.7, n  5) B    376.5 (iqr    3.0, p95    378.9, n  5)     +3.7   +1.0 %  (capture A 10.9 B 10.7 ms)
n<5 open_t_change      swayimg   warm         A    142.9 (iqr    0.0, p95    142.9, n  1) B    133.9 (iqr    0.0, p95    133.9, n  1)     -9.0   -6.3 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_change      xnviewmp  first-run    A    167.3 (iqr    0.0, p95    167.3, n  1) B    171.6 (iqr    0.0, p95    171.6, n  1)     +4.3   +2.6 %  (capture A 7.8 B 5.7 ms)
n<5 open_t_change      xnviewmp  warm         A    173.6 (iqr    0.0, p95    173.6, n  1) B    170.4 (iqr    0.0, p95    170.4, n  1)     -3.2   -1.8 %  (capture A 6.0 B 5.0 ms)
n<5 open_t_image       blik      first-run    A    146.3 (iqr    0.0, p95    146.3, n  1) B    145.4 (iqr    0.0, p95    145.4, n  1)     -0.9   -0.6 %  (capture A 7.6 B 5.4 ms)
n<5 open_t_image       blik      gallery-first-run A    164.3 (iqr    0.0, p95    164.3, n  1) B    148.3 (iqr    0.0, p95    148.3, n  1)    -16.0   -9.7 %  (capture A 10.2 B 10.4 ms)
     open_t_image       blik      gallery-warm A    155.8 (iqr    1.2, p95    166.9, n  5) B    149.9 (iqr    0.4, p95    166.3, n  5)     -5.9   -3.8 %  (capture A 10.4 B 10.2 ms)
n<5 open_t_image       blik      warm         A    155.4 (iqr    0.0, p95    155.4, n  1) B    140.6 (iqr    0.0, p95    140.6, n  1)    -14.8   -9.5 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_image       feh       first-run    A    162.4 (iqr    0.0, p95    162.4, n  1) B    165.9 (iqr    0.0, p95    165.9, n  1)     +3.5   +2.2 %  (capture A 6.9 B 7.7 ms)
n<5 open_t_image       feh       warm         A    125.8 (iqr    0.0, p95    125.8, n  1) B    120.1 (iqr    0.0, p95    120.1, n  1)     -5.7   -4.5 %  (capture A 5.7 B 5.1 ms)
n<5 open_t_image       geeqie    first-run    A    395.4 (iqr    0.0, p95    395.4, n  1) B    369.2 (iqr    0.0, p95    369.2, n  1)    -26.2   -6.6 %  (capture A 6.9 B 5.4 ms)
n<5 open_t_image       geeqie    warm         A    399.3 (iqr    0.0, p95    399.3, n  1) B    363.8 (iqr    0.0, p95    363.8, n  1)    -35.5   -8.9 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_image       imv       first-run    A    110.5 (iqr    0.0, p95    110.5, n  1) B    105.2 (iqr    0.0, p95    105.2, n  1)     -5.3   -4.8 %  (capture A 6.9 B 5.2 ms)
n<5 open_t_image       imv       warm         A    109.4 (iqr    0.0, p95    109.4, n  1) B    117.5 (iqr    0.0, p95    117.5, n  1)     +8.1   +7.4 %  (capture A 6.1 B 5.0 ms)
cap  open_t_image       loupe     first-run    A    224.7 (iqr    0.0, p95    224.7, n  1) B    217.0 (iqr    0.0, p95    217.0, n  1)     -7.7   -3.4 %  (capture A 11.3 B 5.6 ms: moved over 3 ms, not judged)
n<5 open_t_image       loupe     warm         A    214.7 (iqr    0.0, p95    214.7, n  1) B    231.6 (iqr    0.0, p95    231.6, n  1)    +16.9   +7.9 %  (capture A 6.2 B 5.0 ms)
n<5 open_t_image       nomacs    first-run    A    181.6 (iqr    0.0, p95    181.6, n  1) B    175.1 (iqr    0.0, p95    175.1, n  1)     -6.5   -3.6 %  (capture A 6.5 B 5.4 ms)
n<5 open_t_image       nomacs    warm         A    174.7 (iqr    0.0, p95    174.7, n  1) B    174.9 (iqr    0.0, p95    174.9, n  1)     +0.2   +0.1 %  (capture A 5.7 B 5.2 ms)
n<5 open_t_image       nsxiv     first-run    A    131.0 (iqr    0.0, p95    131.0, n  1) B    134.0 (iqr    0.0, p95    134.0, n  1)     +3.0   +2.3 %  (capture A 6.1 B 5.2 ms)
n<5 open_t_image       nsxiv     warm         A    131.1 (iqr    0.0, p95    131.1, n  1) B    131.6 (iqr    0.0, p95    131.6, n  1)     +0.5   +0.4 %  (capture A 5.7 B 5.1 ms)
n<5 open_t_image       oculante  first-run    A    119.8 (iqr    0.0, p95    119.8, n  1) B    117.1 (iqr    0.0, p95    117.1, n  1)     -2.7   -2.3 %  (capture A 8.0 B 5.7 ms)
n<5 open_t_image       oculante  warm         A    124.4 (iqr    0.0, p95    124.4, n  1) B    118.8 (iqr    0.0, p95    118.8, n  1)     -5.6   -4.5 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_image       pqiv      first-run    A    275.2 (iqr    0.0, p95    275.2, n  1) B    278.0 (iqr    0.0, p95    278.0, n  1)     +2.8   +1.0 %  (capture A 6.6 B 5.7 ms)
n<5 open_t_image       pqiv      warm         A    239.1 (iqr    0.0, p95    239.1, n  1) B    248.0 (iqr    0.0, p95    248.0, n  1)     +8.9   +3.7 %  (capture A 5.7 B 5.2 ms)
n<5 open_t_image       qview     first-run    A    114.3 (iqr    0.0, p95    114.3, n  1) B    110.5 (iqr    0.0, p95    110.5, n  1)     -3.8   -3.3 %  (capture A 6.5 B 5.3 ms)
n<5 open_t_image       qview     warm         A    114.3 (iqr    0.0, p95    114.3, n  1) B    110.9 (iqr    0.0, p95    110.9, n  1)     -3.4   -3.0 %  (capture A 6.3 B 5.0 ms)
n<5 open_t_image       swayimg   first-run    A    150.4 (iqr    0.0, p95    150.4, n  1) B    151.8 (iqr    0.0, p95    151.8, n  1)     +1.4   +0.9 %  (capture A 7.4 B 5.5 ms)
n<5 open_t_image       swayimg   gallery-first-run A    663.8 (iqr    0.0, p95    663.8, n  1) B    653.6 (iqr    0.0, p95    653.6, n  1)    -10.2   -1.5 %  (capture A 11.2 B 10.7 ms)
     open_t_image       swayimg   gallery-warm A    663.9 (iqr    5.3, p95    675.5, n  5) B    655.2 (iqr    5.2, p95    661.2, n  5)     -8.7   -1.3 %  (capture A 10.9 B 10.7 ms)
n<5 open_t_image       swayimg   warm         A    151.8 (iqr    0.0, p95    151.8, n  1) B    142.6 (iqr    0.0, p95    142.6, n  1)     -9.2   -6.1 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_image       xnviewmp  first-run    A    178.2 (iqr    0.0, p95    178.2, n  1) B    181.6 (iqr    0.0, p95    181.6, n  1)     +3.4   +1.9 %  (capture A 7.8 B 5.7 ms)
n<5 open_t_image       xnviewmp  warm         A    184.2 (iqr    0.0, p95    184.2, n  1) B    180.5 (iqr    0.0, p95    180.5, n  1)     -3.7   -2.0 %  (capture A 6.0 B 5.0 ms)
n<5 open_t_map         blik      first-run    A     50.1 (iqr    0.0, p95     50.1, n  1) B     48.0 (iqr    0.0, p95     48.0, n  1)     -2.1   -4.2 %  (capture A 7.6 B 5.4 ms)
n<5 open_t_map         blik      gallery-first-run A    150.6 (iqr    0.0, p95    150.6, n  1) B    134.7 (iqr    0.0, p95    134.7, n  1)    -15.9  -10.6 %  (capture A 10.2 B 10.4 ms)
     open_t_map         blik      gallery-warm A    139.7 (iqr    3.2, p95    140.8, n  5) B    135.9 (iqr    0.3, p95    136.3, n  5)     -3.8   -2.7 %  (capture A 10.4 B 10.2 ms)
n<5 open_t_map         blik      warm         A     49.7 (iqr    0.0, p95     49.7, n  1) B     47.6 (iqr    0.0, p95     47.6, n  1)     -2.1   -4.2 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_map         feh       first-run    A    148.8 (iqr    0.0, p95    148.8, n  1) B    152.2 (iqr    0.0, p95    152.2, n  1)     +3.4   +2.3 %  (capture A 6.9 B 7.7 ms)
n<5 open_t_map         feh       warm         A    109.4 (iqr    0.0, p95    109.4, n  1) B    109.0 (iqr    0.0, p95    109.0, n  1)     -0.4   -0.4 %  (capture A 5.7 B 5.1 ms)
n<5 open_t_map         geeqie    first-run    A    288.1 (iqr    0.0, p95    288.1, n  1) B    271.1 (iqr    0.0, p95    271.1, n  1)    -17.0   -5.9 %  (capture A 6.9 B 5.4 ms)
n<5 open_t_map         geeqie    warm         A    285.0 (iqr    0.0, p95    285.0, n  1) B    269.5 (iqr    0.0, p95    269.5, n  1)    -15.5   -5.4 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_map         imv       first-run    A     41.3 (iqr    0.0, p95     41.3, n  1) B     38.8 (iqr    0.0, p95     38.8, n  1)     -2.5   -6.1 %  (capture A 6.9 B 5.2 ms)
n<5 open_t_map         imv       warm         A     40.1 (iqr    0.0, p95     40.1, n  1) B     38.6 (iqr    0.0, p95     38.6, n  1)     -1.5   -3.7 %  (capture A 6.1 B 5.0 ms)
cap  open_t_map         loupe     first-run    A    132.6 (iqr    0.0, p95    132.6, n  1) B    144.0 (iqr    0.0, p95    144.0, n  1)    +11.4   +8.6 %  (capture A 11.3 B 5.6 ms: moved over 3 ms, not judged)
n<5 open_t_map         loupe     warm         A    132.9 (iqr    0.0, p95    132.9, n  1) B    144.0 (iqr    0.0, p95    144.0, n  1)    +11.1   +8.4 %  (capture A 6.2 B 5.0 ms)
n<5 open_t_map         nomacs    first-run    A     54.1 (iqr    0.0, p95     54.1, n  1) B     61.3 (iqr    0.0, p95     61.3, n  1)     +7.2  +13.3 %  (capture A 6.5 B 5.4 ms)
n<5 open_t_map         nomacs    warm         A     54.2 (iqr    0.0, p95     54.2, n  1) B     60.9 (iqr    0.0, p95     60.9, n  1)     +6.7  +12.4 %  (capture A 5.7 B 5.2 ms)
n<5 open_t_map         nsxiv     first-run    A     78.4 (iqr    0.0, p95     78.4, n  1) B     80.7 (iqr    0.0, p95     80.7, n  1)     +2.3   +2.9 %  (capture A 6.1 B 5.2 ms)
n<5 open_t_map         nsxiv     warm         A     77.1 (iqr    0.0, p95     77.1, n  1) B     78.3 (iqr    0.0, p95     78.3, n  1)     +1.2   +1.6 %  (capture A 5.7 B 5.1 ms)
n<5 open_t_map         oculante  first-run    A     58.6 (iqr    0.0, p95     58.6, n  1) B     56.1 (iqr    0.0, p95     56.1, n  1)     -2.5   -4.3 %  (capture A 8.0 B 5.7 ms)
n<5 open_t_map         oculante  warm         A     59.6 (iqr    0.0, p95     59.6, n  1) B     60.5 (iqr    0.0, p95     60.5, n  1)     +0.9   +1.5 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_map         pqiv      first-run    A    197.0 (iqr    0.0, p95    197.0, n  1) B    199.3 (iqr    0.0, p95    199.3, n  1)     +2.3   +1.2 %  (capture A 6.6 B 5.7 ms)
n<5 open_t_map         pqiv      warm         A    167.9 (iqr    0.0, p95    167.9, n  1) B    169.8 (iqr    0.0, p95    169.8, n  1)     +1.9   +1.1 %  (capture A 5.7 B 5.2 ms)
n<5 open_t_map         qview     first-run    A     31.5 (iqr    0.0, p95     31.5, n  1) B     30.1 (iqr    0.0, p95     30.1, n  1)     -1.4   -4.4 %  (capture A 6.5 B 5.3 ms)
n<5 open_t_map         qview     warm         A     31.9 (iqr    0.0, p95     31.9, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     +4.1  +12.9 %  (capture A 6.3 B 5.0 ms)
n<5 open_t_map         swayimg   first-run    A    108.8 (iqr    0.0, p95    108.8, n  1) B    112.8 (iqr    0.0, p95    112.8, n  1)     +4.0   +3.7 %  (capture A 7.4 B 5.5 ms)
n<5 open_t_map         swayimg   gallery-first-run A    365.5 (iqr    0.0, p95    365.5, n  1) B    369.6 (iqr    0.0, p95    369.6, n  1)     +4.1   +1.1 %  (capture A 11.2 B 10.7 ms)
     open_t_map         swayimg   gallery-warm A    366.4 (iqr    0.9, p95    367.7, n  5) B    363.7 (iqr    3.2, p95    365.7, n  5)     -2.7   -0.7 %  (capture A 10.9 B 10.7 ms)
n<5 open_t_map         swayimg   warm         A    108.6 (iqr    0.0, p95    108.6, n  1) B    104.4 (iqr    0.0, p95    104.4, n  1)     -4.2   -3.9 %  (capture A 5.7 B 5.0 ms)
n<5 open_t_map         xnviewmp  first-run    A    135.8 (iqr    0.0, p95    135.8, n  1) B    135.4 (iqr    0.0, p95    135.4, n  1)     -0.4   -0.3 %  (capture A 7.8 B 5.7 ms)
n<5 open_t_map         xnviewmp  warm         A    137.5 (iqr    0.0, p95    137.5, n  1) B    134.6 (iqr    0.0, p95    134.6, n  1)     -2.9   -2.1 %  (capture A 6.0 B 5.0 ms)
skip probe_capture_ms   blik      first-run    A      7.6 (iqr    0.0, p95      7.6, n  1) B      5.4 (iqr    0.0, p95      5.4, n  1)     -2.2  -28.9 %
skip probe_capture_ms   blik      gallery-first-run A     10.2 (iqr    0.0, p95     10.2, n  1) B     10.4 (iqr    0.0, p95     10.4, n  1)     +0.2   +2.0 %
skip probe_capture_ms   blik      gallery-warm A     10.4 (iqr    1.1, p95     14.8, n  5) B     10.2 (iqr    4.2, p95     10.8, n  5)     -0.2   -1.9 %
skip probe_capture_ms   blik      warm         A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -0.7  -12.3 %
skip probe_capture_ms   feh       first-run    A      6.9 (iqr    0.0, p95      6.9, n  1) B      7.7 (iqr    0.0, p95      7.7, n  1)     +0.8  +11.6 %
skip probe_capture_ms   feh       warm         A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.1 (iqr    0.0, p95      5.1, n  1)     -0.6  -10.5 %
skip probe_capture_ms   geeqie    first-run    A      6.9 (iqr    0.0, p95      6.9, n  1) B      5.4 (iqr    0.0, p95      5.4, n  1)     -1.5  -21.7 %
skip probe_capture_ms   geeqie    warm         A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -0.7  -12.3 %
skip probe_capture_ms   imv       first-run    A      6.9 (iqr    0.0, p95      6.9, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -1.7  -24.6 %
skip probe_capture_ms   imv       warm         A      6.1 (iqr    0.0, p95      6.1, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -1.1  -18.0 %
skip probe_capture_ms   loupe     first-run    A     11.3 (iqr    0.0, p95     11.3, n  1) B      5.6 (iqr    0.0, p95      5.6, n  1)     -5.7  -50.4 %
skip probe_capture_ms   loupe     warm         A      6.2 (iqr    0.0, p95      6.2, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -1.2  -19.4 %
skip probe_capture_ms   nomacs    first-run    A      6.5 (iqr    0.0, p95      6.5, n  1) B      5.4 (iqr    0.0, p95      5.4, n  1)     -1.1  -16.9 %
skip probe_capture_ms   nomacs    warm         A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -0.5   -8.8 %
skip probe_capture_ms   nsxiv     first-run    A      6.1 (iqr    0.0, p95      6.1, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -0.9  -14.8 %
skip probe_capture_ms   nsxiv     warm         A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.1 (iqr    0.0, p95      5.1, n  1)     -0.6  -10.5 %
skip probe_capture_ms   oculante  first-run    A      8.0 (iqr    0.0, p95      8.0, n  1) B      5.7 (iqr    0.0, p95      5.7, n  1)     -2.3  -28.7 %
skip probe_capture_ms   oculante  warm         A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -0.7  -12.3 %
skip probe_capture_ms   pqiv      first-run    A      6.6 (iqr    0.0, p95      6.6, n  1) B      5.7 (iqr    0.0, p95      5.7, n  1)     -0.9  -13.6 %
skip probe_capture_ms   pqiv      warm         A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     -0.5   -8.8 %
skip probe_capture_ms   qview     first-run    A      6.5 (iqr    0.0, p95      6.5, n  1) B      5.3 (iqr    0.0, p95      5.3, n  1)     -1.2  -18.5 %
skip probe_capture_ms   qview     warm         A      6.3 (iqr    0.0, p95      6.3, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -1.3  -20.6 %
skip probe_capture_ms   swayimg   first-run    A      7.4 (iqr    0.0, p95      7.4, n  1) B      5.5 (iqr    0.0, p95      5.5, n  1)     -1.9  -25.7 %
skip probe_capture_ms   swayimg   gallery-first-run A     11.2 (iqr    0.0, p95     11.2, n  1) B     10.7 (iqr    0.0, p95     10.7, n  1)     -0.5   -4.5 %
skip probe_capture_ms   swayimg   gallery-warm A     10.9 (iqr    0.1, p95     11.4, n  5) B     10.7 (iqr    0.0, p95     10.8, n  5)     -0.2   -1.8 %
skip probe_capture_ms   swayimg   warm         A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -0.7  -12.3 %
skip probe_capture_ms   xnviewmp  first-run    A      7.8 (iqr    0.0, p95      7.8, n  1) B      5.7 (iqr    0.0, p95      5.7, n  1)     -2.1  -26.9 %
skip probe_capture_ms   xnviewmp  warm         A      6.0 (iqr    0.0, p95      6.0, n  1) B      5.0 (iqr    0.0, p95      5.0, n  1)     -1.0  -16.7 %
n<5 probe_delta_internal blik      first-run    A     23.4 (iqr    0.0, p95     23.4, n  1) B     24.5 (iqr    0.0, p95     24.5, n  1)     +1.1   +4.7 %  (capture A 7.6 B 5.4 ms)
n<5 probe_delta_internal blik      gallery-first-run A     17.0 (iqr    0.0, p95     17.0, n  1) B     14.2 (iqr    0.0, p95     14.2, n  1)     -2.8  -16.5 %  (capture A 10.2 B 10.4 ms)
     probe_delta_internal blik      gallery-warm A     17.4 (iqr    1.7, p95     28.9, n  5) B     15.2 (iqr    1.9, p95     18.5, n  5)     -2.2  -12.6 %  (capture A 10.4 B 10.2 ms)
n<5 probe_delta_internal blik      warm         A     30.3 (iqr    0.0, p95     30.3, n  1) B     18.6 (iqr    0.0, p95     18.6, n  1)    -11.7  -38.6 %  (capture A 5.7 B 5.0 ms)

controls (swayimg):
  control drift open_ncc_fit: +0.0 %
  control drift open_t_change: +1.0 %
  control drift open_t_image: -1.3 %
  control drift open_t_map: -0.7 %
  control drift probe_capture_ms: -1.8 %

rig differences (manifests):
  graphics.open_windows.by_app_id.foot: 1  ->  -
  graphics.open_windows.count: 1  ->  0
  graphics.outputs: [{"name": "DP-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Philips Consumer Electronics Company 34M2C6500"}, {"name": "HDMI-A-1", "active": false, "mode": null, "scale": null, "adaptive_sync": null, "make_model": "HLT hotlotus2456"}]  ->  [{"name": "HEADLESS-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Unknown Unknown"}]
  rig.bench_kit: -  ->  0.2.10 (v0.2.10-1-g5d8a117)
  rig.kind: display  ->  headless
  rig.mode: -  ->  3440x1440@175Hz
  rig.render_node: -  ->  /dev/dri/renderD128
  rig.renderer: -  ->  gles2
  rig.reserved_top_bottom: -  ->  [0, 24]
  rig.swaysock: -  ->  /tmp/bench-kit-blik-1000/sway-ipc.1000.825568.sock
  rig.titlebar: none (sway default_border none for the batch, D-122)  ->  none (the kit's sway-bench.conf)
  rig.wayland: -  ->  wayland-1
  rig.x11: -  ->  :1

19 of 192 rows comparable (n >= 5 both sides)
0 flagged -> PASS
```

