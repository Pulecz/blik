# reliability - verdicts

the same run three times on DP-1 (A, B right after, C after a 10 min pause); compare A vs B and A vs C must PASS before numbers are trusted

- 2026-10-11 06:02 rel-A: done in 3.7 min (2026-10-11-desktop-reliability-rel-A.csv)
- 2026-10-11 06:06 rel-B: done in 4.2 min (2026-10-11-desktop-reliability-rel-B.csv)
- 2026-10-11 06:20 rel-C: done in 13.7 min (2026-10-11-desktop-reliability-rel-C.csv)
- 2026-10-11 06:21 rel-blik-unpinned: done in 1.9 min (2026-10-11-desktop-reliability-rel-blik-unpinned.csv)
- 2026-10-11 06:21 rel-AvB: FAIL - 2 flagged, 31 rows comparable (rel-A vs rel-B)

```
A: 2026-10-11-desktop-reliability-rel-A.csv
B: 2026-10-11-desktop-reliability-rel-B.csv
threshold: over max(5 %, 3 ms) for ms metrics, 5 % otherwise, AND over the larger IQR (else `iqr`); flagged only with n >= 5 both sides; deterministic metrics: any difference; tolerance metrics: every value within the bar of every other (D-019)

n<5 blik_decode_ms     blik      first-run    A     73.2 (iqr    0.0, p95     73.2, n  1) B     72.3 (iqr    0.0, p95     72.3, n  1)     -0.9   -1.2 %
     blik_decode_ms     blik      warm         A     72.5 (iqr    1.1, p95     75.7, n 15) B     72.6 (iqr    0.3, p95     73.2, n 15)     +0.1   +0.1 %
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %
n<5 blik_t_app_new     blik      first-run    A     44.0 (iqr    0.0, p95     44.0, n  1) B     39.0 (iqr    0.0, p95     39.0, n  1)     -5.0  -11.4 %
     blik_t_app_new     blik      warm         A     39.0 (iqr    1.0, p95     41.0, n 15) B     39.0 (iqr    1.0, p95     40.0, n 15)     +0.0   +0.0 %
n<5 blik_t_egui_winit  blik      first-run    A     44.0 (iqr    0.0, p95     44.0, n  1) B     39.0 (iqr    0.0, p95     39.0, n  1)     -5.0  -11.4 %
     blik_t_egui_winit  blik      warm         A     39.0 (iqr    1.0, p95     41.0, n 15) B     39.0 (iqr    1.0, p95     40.0, n 15)     +0.0   +0.0 %
n<5 blik_t_event_loop  blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     blik_t_event_loop  blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %
n<5 blik_t_first_frame blik      first-run    A     45.0 (iqr    0.0, p95     45.0, n  1) B     41.0 (iqr    0.0, p95     41.0, n  1)     -4.0   -8.9 %
     blik_t_first_frame blik      warm         A     41.0 (iqr    1.0, p95     42.0, n 15) B     40.0 (iqr    1.0, p95     42.0, n 15)     -1.0   -2.4 %
n<5 blik_t_integration blik      first-run    A     44.0 (iqr    0.0, p95     44.0, n  1) B     39.0 (iqr    0.0, p95     39.0, n  1)     -5.0  -11.4 %
     blik_t_integration blik      warm         A     39.0 (iqr    1.0, p95     41.0, n 15) B     39.0 (iqr    1.0, p95     40.0, n 15)     +0.0   +0.0 %
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %
n<5 blik_t_wgpu_device blik      first-run    A     43.0 (iqr    0.0, p95     43.0, n  1) B     39.0 (iqr    0.0, p95     39.0, n  1)     -4.0   -9.3 %
     blik_t_wgpu_device blik      warm         A     39.0 (iqr    1.0, p95     40.0, n 15) B     38.0 (iqr    1.0, p95     40.0, n 15)     -1.0   -2.6 %
n<5 blik_t_wgpu_instance blik      first-run    A     26.0 (iqr    0.0, p95     26.0, n  1) B     27.0 (iqr    0.0, p95     27.0, n  1)     +1.0   +3.8 %
     blik_t_wgpu_instance blik      warm         A     27.0 (iqr    0.0, p95     28.0, n 15) B     27.0 (iqr    0.0, p95     27.0, n 15)     +0.0   +0.0 %
n<5 blik_t_window      blik      first-run    A      2.0 (iqr    0.0, p95      2.0, n  1) B      2.0 (iqr    0.0, p95      2.0, n  1)     +0.0   +0.0 %
     blik_t_window      blik      warm         A      2.0 (iqr    0.0, p95      2.0, n 15) B      2.0 (iqr    0.0, p95      2.0, n 15)     +0.0   +0.0 %
n<5 blik_upload_ms     blik      first-run    A      9.8 (iqr    0.0, p95      9.8, n  1) B      8.5 (iqr    0.0, p95      8.5, n  1)     -1.3  -13.3 %
     blik_upload_ms     blik      warm         A      9.0 (iqr    0.4, p95      9.7, n 15) B      9.1 (iqr    0.6, p95      9.7, n 15)     +0.1   +1.1 %
n<5 idle_cpu           blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           blik      warm         A   4104.0 (iqr    0.0, p95   4104.0, n  3) B   4104.0 (iqr    0.0, p95   4104.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_rss           blik      warm         A 273820.0 (iqr 1464.0, p95 273976.0, n  3) B 273804.0 (iqr 1796.0, p95 274248.0, n  3)    -16.0   -0.0 %
n<5 idle_rss           qview     warm         A 425616.0 (iqr  100.0, p95 425648.0, n  3) B 444164.0 (iqr  128.0, p95 444268.0, n  3)  +18548.0   +4.4 %
n<5 idle_rss           swayimg   warm         A 192688.0 (iqr  424.0, p95 192800.0, n  3) B 192540.0 (iqr  296.0, p95 192784.0, n  3)   -148.0   -0.1 %
n<5 idle_vram          blik      warm         A 140716.0 (iqr 3944.0, p95 140716.0, n  3) B 140716.0 (iqr 3944.0, p95 140716.0, n  3)     +0.0   +0.0 %
n<5 idle_vram          qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_vram          swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
     idle_vram_dev_delta blik      warm         A  68406.0 (iqr 140756.0, p95 140756.0, n  6) B  68406.0 (iqr 140756.0, p95 140756.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta qview     warm         A   9510.0 (iqr 19020.0, p95  19020.0, n  6) B   9510.0 (iqr 19020.0, p95  19020.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta swayimg   warm         A   9520.0 (iqr 19040.0, p95  19040.0, n  6) B   9520.0 (iqr 19040.0, p95  19040.0, n  6)     +0.0   +0.0 %
n<5 next_t_image       blik      first-run    A     23.1 (iqr    0.0, p95     23.1, n  1) B     35.9 (iqr    0.0, p95     35.9, n  1)    +12.8  +55.4 %
     next_t_image       blik      warm         A     36.6 (iqr    2.6, p95     40.0, n 15) B     35.8 (iqr    2.1, p95     40.1, n 15)     -0.8   -2.2 %
n<5 next_t_image       qview     first-run    A     39.1 (iqr    0.0, p95     39.1, n  1) B     39.2 (iqr    0.0, p95     39.2, n  1)     +0.1   +0.3 %
     next_t_image       qview     warm         A     37.2 (iqr    2.1, p95     39.0, n 15) B     37.2 (iqr    2.2, p95     40.1, n 15)     +0.0   +0.0 %
n<5 next_t_image       swayimg   first-run    A     54.5 (iqr    0.0, p95     54.5, n  1) B     44.9 (iqr    0.0, p95     44.9, n  1)     -9.6  -17.6 %
     next_t_image       swayimg   warm         A     49.0 (iqr    2.2, p95     51.2, n 15) B     50.1 (iqr    2.4, p95     53.7, n 15)     +1.1   +2.2 %
n<5 open_ncc_fit       blik      first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       blik      warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      0.9 (iqr    0.0, p95      0.9, n 15)     +0.0   +0.0 %
n<5 open_ncc_fit       qview     first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       qview     warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      0.9 (iqr    0.0, p95      0.9, n 15)     +0.0   +0.0 %
n<5 open_ncc_fit       swayimg   first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       swayimg   warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      0.9 (iqr    0.0, p95      0.9, n 15)     +0.0   +0.0 %
n<5 open_t_change      blik      first-run    A     77.4 (iqr    0.0, p95     77.4, n  1) B     65.5 (iqr    0.0, p95     65.5, n  1)    -11.9  -15.4 %
     open_t_change      blik      warm         A     63.6 (iqr    3.7, p95     70.5, n 15) B     64.8 (iqr    3.4, p95     70.4, n 15)     +1.2   +1.9 %
n<5 open_t_change      qview     first-run    A     55.2 (iqr    0.0, p95     55.2, n  1) B     47.4 (iqr    0.0, p95     47.4, n  1)     -7.8  -14.1 %
FLAG open_t_change      qview     warm         A     48.4 (iqr    3.0, p95     56.9, n 15) B     54.5 (iqr    2.2, p95     60.1, n 15)     +6.1  +12.6 %
n<5 open_t_change      swayimg   first-run    A    184.9 (iqr    0.0, p95    184.9, n  1) B    140.4 (iqr    0.0, p95    140.4, n  1)    -44.5  -24.1 %
     open_t_change      swayimg   warm         A    141.4 (iqr    3.5, p95    147.3, n 15) B    142.5 (iqr    4.7, p95    149.5, n 15)     +1.1   +0.8 %
n<5 open_t_image       blik      first-run    A    177.5 (iqr    0.0, p95    177.5, n  1) B    155.7 (iqr    0.0, p95    155.7, n  1)    -21.8  -12.3 %
     open_t_image       blik      warm         A    158.9 (iqr    8.3, p95    167.6, n 15) B    162.1 (iqr    5.4, p95    165.4, n 15)     +3.2   +2.0 %
n<5 open_t_image       qview     first-run    A    127.5 (iqr    0.0, p95    127.5, n  1) B    114.9 (iqr    0.0, p95    114.9, n  1)    -12.6   -9.9 %
     open_t_image       qview     warm         A    116.6 (iqr    1.7, p95    121.4, n 15) B    116.9 (iqr    5.1, p95    123.3, n 15)     +0.3   +0.3 %
n<5 open_t_image       swayimg   first-run    A    199.0 (iqr    0.0, p95    199.0, n  1) B    151.8 (iqr    0.0, p95    151.8, n  1)    -47.2  -23.7 %
     open_t_image       swayimg   warm         A    153.4 (iqr    6.8, p95    160.0, n 15) B    152.4 (iqr    8.1, p95    162.0, n 15)     -1.0   -0.7 %
n<5 open_t_map         blik      first-run    A     70.4 (iqr    0.0, p95     70.4, n  1) B     54.4 (iqr    0.0, p95     54.4, n  1)    -16.0  -22.7 %
     open_t_map         blik      warm         A     54.2 (iqr    1.0, p95     64.0, n 15) B     53.6 (iqr    6.8, p95     62.6, n 15)     -0.6   -1.1 %
n<5 open_t_map         qview     first-run    A     42.7 (iqr    0.0, p95     42.7, n  1) B     35.0 (iqr    0.0, p95     35.0, n  1)     -7.7  -18.0 %
FLAG open_t_map         qview     warm         A     35.2 (iqr    4.9, p95     49.4, n 15) B     48.3 (iqr    4.2, p95     54.8, n 15)    +13.1  +37.2 %
n<5 open_t_map         swayimg   first-run    A    152.3 (iqr    0.0, p95    152.3, n  1) B    107.8 (iqr    0.0, p95    107.8, n  1)    -44.5  -29.2 %
     open_t_map         swayimg   warm         A    112.7 (iqr    3.7, p95    118.5, n 15) B    118.3 (iqr    6.5, p95    121.0, n 15)     +5.6   +5.0 %
n<5 probe_delta_internal blik      first-run    A     37.2 (iqr    0.0, p95     37.2, n  1) B     28.0 (iqr    0.0, p95     28.0, n  1)     -9.2  -24.7 %
     probe_delta_internal blik      warm         A     30.5 (iqr    8.1, p95     35.8, n 15) B     32.4 (iqr    5.8, p95     39.0, n 15)     +1.9   +6.2 %

controls (qview, swayimg):
  control drift idle_vram_dev_delta: +0.0 %, +0.0 %
  control drift next_t_image: +0.0 %, +2.2 %
  control drift open_ncc_fit: +0.0 %, +0.0 %
  control drift open_t_change: +12.6 %, +0.8 %
  control drift open_t_image: +0.3 %, -0.7 %
  control drift open_t_map: +37.2 %, +5.0 %

rig differences (manifests):
  none

31 of 71 rows comparable (n >= 5 both sides)
2 flagged -> FAIL
```

- 2026-10-11 06:21 rel-AvC: PASS - 0 flagged, 31 rows comparable (rel-A vs rel-C)

```
A: 2026-10-11-desktop-reliability-rel-A.csv
B: 2026-10-11-desktop-reliability-rel-C.csv
threshold: over max(5 %, 3 ms) for ms metrics, 5 % otherwise, AND over the larger IQR (else `iqr`); flagged only with n >= 5 both sides; deterministic metrics: any difference; tolerance metrics: every value within the bar of every other (D-019)

n<5 blik_decode_ms     blik      first-run    A     73.2 (iqr    0.0, p95     73.2, n  1) B     72.9 (iqr    0.0, p95     72.9, n  1)     -0.3   -0.4 %
     blik_decode_ms     blik      warm         A     72.5 (iqr    1.1, p95     75.7, n 15) B     72.8 (iqr    1.8, p95     75.7, n 15)     +0.3   +0.4 %
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %
n<5 blik_t_app_new     blik      first-run    A     44.0 (iqr    0.0, p95     44.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     -6.0  -13.6 %
     blik_t_app_new     blik      warm         A     39.0 (iqr    1.0, p95     41.0, n 15) B     39.0 (iqr    0.0, p95     41.0, n 15)     +0.0   +0.0 %
n<5 blik_t_egui_winit  blik      first-run    A     44.0 (iqr    0.0, p95     44.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     -6.0  -13.6 %
     blik_t_egui_winit  blik      warm         A     39.0 (iqr    1.0, p95     41.0, n 15) B     39.0 (iqr    0.0, p95     41.0, n 15)     +0.0   +0.0 %
n<5 blik_t_event_loop  blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     blik_t_event_loop  blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %
n<5 blik_t_first_frame blik      first-run    A     45.0 (iqr    0.0, p95     45.0, n  1) B     40.0 (iqr    0.0, p95     40.0, n  1)     -5.0  -11.1 %
     blik_t_first_frame blik      warm         A     41.0 (iqr    1.0, p95     42.0, n 15) B     40.0 (iqr    1.0, p95     43.0, n 15)     -1.0   -2.4 %
n<5 blik_t_integration blik      first-run    A     44.0 (iqr    0.0, p95     44.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     -6.0  -13.6 %
     blik_t_integration blik      warm         A     39.0 (iqr    1.0, p95     41.0, n 15) B     39.0 (iqr    1.0, p95     41.0, n 15)     +0.0   +0.0 %
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %
n<5 blik_t_wgpu_device blik      first-run    A     43.0 (iqr    0.0, p95     43.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     -5.0  -11.6 %
     blik_t_wgpu_device blik      warm         A     39.0 (iqr    1.0, p95     40.0, n 15) B     38.0 (iqr    1.0, p95     41.0, n 15)     -1.0   -2.6 %
n<5 blik_t_wgpu_instance blik      first-run    A     26.0 (iqr    0.0, p95     26.0, n  1) B     27.0 (iqr    0.0, p95     27.0, n  1)     +1.0   +3.8 %
     blik_t_wgpu_instance blik      warm         A     27.0 (iqr    0.0, p95     28.0, n 15) B     27.0 (iqr    0.0, p95     30.0, n 15)     +0.0   +0.0 %
n<5 blik_t_window      blik      first-run    A      2.0 (iqr    0.0, p95      2.0, n  1) B      2.0 (iqr    0.0, p95      2.0, n  1)     +0.0   +0.0 %
     blik_t_window      blik      warm         A      2.0 (iqr    0.0, p95      2.0, n 15) B      2.0 (iqr    0.0, p95      2.0, n 15)     +0.0   +0.0 %
n<5 blik_upload_ms     blik      first-run    A      9.8 (iqr    0.0, p95      9.8, n  1) B      9.1 (iqr    0.0, p95      9.1, n  1)     -0.7   -7.1 %
     blik_upload_ms     blik      warm         A      9.0 (iqr    0.4, p95      9.7, n 15) B      9.0 (iqr    0.5, p95     10.0, n 15)     +0.0   +0.0 %
n<5 idle_cpu           blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           blik      warm         A   4104.0 (iqr    0.0, p95   4104.0, n  3) B   4104.0 (iqr    0.0, p95   4104.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_rss           blik      warm         A 273820.0 (iqr 1464.0, p95 273976.0, n  3) B 272984.0 (iqr 1356.0, p95 273632.0, n  3)   -836.0   -0.3 %
n<5 idle_rss           qview     warm         A 425616.0 (iqr  100.0, p95 425648.0, n  3) B 425720.0 (iqr 18552.0, p95 444244.0, n  3)   +104.0   +0.0 %
n<5 idle_rss           swayimg   warm         A 192688.0 (iqr  424.0, p95 192800.0, n  3) B 192728.0 (iqr  604.0, p95 192908.0, n  3)    +40.0   +0.0 %
n<5 idle_vram          blik      warm         A 140716.0 (iqr 3944.0, p95 140716.0, n  3) B 136772.0 (iqr 3944.0, p95 140716.0, n  3)  -3944.0   -2.8 %
n<5 idle_vram          qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_vram          swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
     idle_vram_dev_delta blik      warm         A  68406.0 (iqr 140756.0, p95 140756.0, n  6) B  68406.0 (iqr 136812.0, p95 140756.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta qview     warm         A   9510.0 (iqr 19020.0, p95  19020.0, n  6) B   9510.0 (iqr 19020.0, p95  19020.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta swayimg   warm         A   9520.0 (iqr 19040.0, p95  19040.0, n  6) B   9520.0 (iqr 19040.0, p95  19040.0, n  6)     +0.0   +0.0 %
n<5 next_t_image       blik      first-run    A     23.1 (iqr    0.0, p95     23.1, n  1) B     35.6 (iqr    0.0, p95     35.6, n  1)    +12.5  +54.1 %
     next_t_image       blik      warm         A     36.6 (iqr    2.6, p95     40.0, n 15) B     35.8 (iqr    0.4, p95     37.7, n 15)     -0.8   -2.2 %
n<5 next_t_image       qview     first-run    A     39.1 (iqr    0.0, p95     39.1, n  1) B     40.0 (iqr    0.0, p95     40.0, n  1)     +0.9   +2.3 %
     next_t_image       qview     warm         A     37.2 (iqr    2.1, p95     39.0, n 15) B     37.2 (iqr    1.8, p95     39.5, n 15)     +0.0   +0.0 %
n<5 next_t_image       swayimg   first-run    A     54.5 (iqr    0.0, p95     54.5, n  1) B     49.1 (iqr    0.0, p95     49.1, n  1)     -5.4   -9.9 %
     next_t_image       swayimg   warm         A     49.0 (iqr    2.2, p95     51.2, n 15) B     50.1 (iqr    3.4, p95     54.1, n 15)     +1.1   +2.2 %
n<5 open_ncc_fit       blik      first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       blik      warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      0.9 (iqr    0.0, p95      0.9, n 15)     +0.0   +0.0 %
n<5 open_ncc_fit       qview     first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       qview     warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      0.9 (iqr    0.0, p95      0.9, n 15)     +0.0   +0.0 %
n<5 open_ncc_fit       swayimg   first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       swayimg   warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      0.9 (iqr    0.0, p95      0.9, n 15)     +0.0   +0.0 %
n<5 open_t_change      blik      first-run    A     77.4 (iqr    0.0, p95     77.4, n  1) B     65.2 (iqr    0.0, p95     65.2, n  1)    -12.2  -15.8 %
     open_t_change      blik      warm         A     63.6 (iqr    3.7, p95     70.5, n 15) B     62.4 (iqr    1.3, p95     68.2, n 15)     -1.2   -1.9 %
n<5 open_t_change      qview     first-run    A     55.2 (iqr    0.0, p95     55.2, n  1) B     54.6 (iqr    0.0, p95     54.6, n  1)     -0.6   -1.1 %
     open_t_change      qview     warm         A     48.4 (iqr    3.0, p95     56.9, n 15) B     47.7 (iqr    9.6, p95     58.1, n 15)     -0.7   -1.4 %
n<5 open_t_change      swayimg   first-run    A    184.9 (iqr    0.0, p95    184.9, n  1) B    146.1 (iqr    0.0, p95    146.1, n  1)    -38.8  -21.0 %
     open_t_change      swayimg   warm         A    141.4 (iqr    3.5, p95    147.3, n 15) B    141.7 (iqr    4.8, p95    148.3, n 15)     +0.3   +0.2 %
n<5 open_t_image       blik      first-run    A    177.5 (iqr    0.0, p95    177.5, n  1) B    165.5 (iqr    0.0, p95    165.5, n  1)    -12.0   -6.8 %
     open_t_image       blik      warm         A    158.9 (iqr    8.3, p95    167.6, n 15) B    161.6 (iqr    3.5, p95    165.5, n 15)     +2.7   +1.7 %
n<5 open_t_image       qview     first-run    A    127.5 (iqr    0.0, p95    127.5, n  1) B    118.1 (iqr    0.0, p95    118.1, n  1)     -9.4   -7.4 %
     open_t_image       qview     warm         A    116.6 (iqr    1.7, p95    121.4, n 15) B    115.2 (iqr    2.8, p95    123.1, n 15)     -1.4   -1.2 %
n<5 open_t_image       swayimg   first-run    A    199.0 (iqr    0.0, p95    199.0, n  1) B    155.3 (iqr    0.0, p95    155.3, n  1)    -43.7  -22.0 %
     open_t_image       swayimg   warm         A    153.4 (iqr    6.8, p95    160.0, n 15) B    154.0 (iqr    6.2, p95    158.8, n 15)     +0.6   +0.4 %
n<5 open_t_map         blik      first-run    A     70.4 (iqr    0.0, p95     70.4, n  1) B     53.0 (iqr    0.0, p95     53.0, n  1)    -17.4  -24.7 %
     open_t_map         blik      warm         A     54.2 (iqr    1.0, p95     64.0, n 15) B     53.4 (iqr    0.5, p95     61.9, n 15)     -0.8   -1.5 %
n<5 open_t_map         qview     first-run    A     42.7 (iqr    0.0, p95     42.7, n  1) B     47.5 (iqr    0.0, p95     47.5, n  1)     +4.8  +11.2 %
     open_t_map         qview     warm         A     35.2 (iqr    4.9, p95     49.4, n 15) B     36.8 (iqr   14.8, p95     52.6, n 15)     +1.6   +4.5 %
n<5 open_t_map         swayimg   first-run    A    152.3 (iqr    0.0, p95    152.3, n  1) B    117.8 (iqr    0.0, p95    117.8, n  1)    -34.5  -22.7 %
     open_t_map         swayimg   warm         A    112.7 (iqr    3.7, p95    118.5, n 15) B    115.2 (iqr    2.3, p95    120.4, n 15)     +2.5   +2.2 %
n<5 probe_delta_internal blik      first-run    A     37.2 (iqr    0.0, p95     37.2, n  1) B     38.5 (iqr    0.0, p95     38.5, n  1)     +1.3   +3.5 %
     probe_delta_internal blik      warm         A     30.5 (iqr    8.1, p95     35.8, n 15) B     33.4 (iqr    3.3, p95     37.1, n 15)     +2.9   +9.5 %

controls (qview, swayimg):
  control drift idle_vram_dev_delta: +0.0 %, +0.0 %
  control drift next_t_image: +0.0 %, +2.2 %
  control drift open_ncc_fit: +0.0 %, +0.0 %
  control drift open_t_change: -1.4 %, +0.2 %
  control drift open_t_image: -1.2 %, +0.4 %
  control drift open_t_map: +4.5 %, +2.2 %

rig differences (manifests):
  none

31 of 71 rows comparable (n >= 5 both sides)
0 flagged -> PASS
```

