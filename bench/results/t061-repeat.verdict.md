# t061-repeat - verdicts

T-061 done-when on a fresh boot (journal 0142): the same 3-viewer run three times (A, B right after, C after a 10 min pause); A vs B and A vs C must PASS; the CSVs carry probe_capture_ms (T-076)

- 2026-10-12 10:39 rel-A: done in 3.7 min (2026-10-12-desktop-t061-repeat-rel-A.csv) - foreign cores own 0.20 mean, 0.85 peak; other 0.35 mean, 0.99 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-12 10:43 rel-B: done in 4.2 min (2026-10-12-desktop-t061-repeat-rel-B.csv) - foreign cores own 0.13 mean, 0.79 peak; other 0.42 mean, 1.04 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-12 10:57 rel-C: done in 13.7 min (2026-10-12-desktop-t061-repeat-rel-C.csv) - foreign cores own 0.12 mean, 0.82 peak; other 0.44 mean, 0.95 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-12 10:57 rel-AvB: PASS - 0 flagged, 31 rows comparable (rel-A vs rel-B)

```
A: 2026-10-12-desktop-t061-repeat-rel-A.csv
B: 2026-10-12-desktop-t061-repeat-rel-B.csv
threshold: over max(5 %, 3 ms) for ms metrics, 5 % otherwise, AND over the larger IQR (else `iqr`); flagged only with n >= 5 both sides; deterministic metrics: any difference; tolerance metrics: every value within the bar of every other (D-019); screen times whose probe capture moved over 3 ms: `cap `, not judged (D-025); `p`: Mann-Whitney at n >= 9 both sides, shown only (D-027)

n<5 blik_decode_ms     blik      first-run    A     71.5 (iqr    0.0, p95     71.5, n  1) B     73.9 (iqr    0.0, p95     73.9, n  1)     +2.4   +3.4 %
     blik_decode_ms     blik      warm         A     72.3 (iqr    0.3, p95     88.8, n 15) B     72.3 (iqr    0.4, p95     72.9, n 15)     +0.0   +0.0 %  p~ 0.52
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_app_new     blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -2.0   -5.3 %
     blik_t_app_new     blik      warm         A     38.0 (iqr    1.0, p95     39.0, n 15) B     37.0 (iqr    1.0, p95     38.0, n 15)     -1.0   -2.6 %  p~ 0.32
n<5 blik_t_egui_winit  blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -2.0   -5.3 %
     blik_t_egui_winit  blik      warm         A     38.0 (iqr    1.0, p95     39.0, n 15) B     37.0 (iqr    1.0, p95     38.0, n 15)     -1.0   -2.6 %  p~ 0.32
n<5 blik_t_event_loop  blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     blik_t_event_loop  blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_first_frame blik      first-run    A     40.0 (iqr    0.0, p95     40.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     -2.0   -5.0 %
     blik_t_first_frame blik      warm         A     39.0 (iqr    0.0, p95     40.0, n 15) B     39.0 (iqr    0.0, p95     40.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_integration blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -2.0   -5.3 %
     blik_t_integration blik      warm         A     37.0 (iqr    1.0, p95     39.0, n 15) B     37.0 (iqr    1.0, p95     38.0, n 15)     +0.0   +0.0 %  p~ 0.91
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_wgpu_device blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -2.0   -5.3 %
     blik_t_wgpu_device blik      warm         A     37.0 (iqr    0.0, p95     38.0, n 15) B     37.0 (iqr    0.0, p95     38.0, n 15)     +0.0   +0.0 %  p~ 0.72
n<5 blik_t_wgpu_instance blik      first-run    A     27.0 (iqr    0.0, p95     27.0, n  1) B     24.0 (iqr    0.0, p95     24.0, n  1)     -3.0  -11.1 %
     blik_t_wgpu_instance blik      warm         A     26.0 (iqr    1.0, p95     27.0, n 15) B     26.0 (iqr    0.0, p95     26.0, n 15)     +0.0   +0.0 %  p~ 0.032
n<5 blik_t_window      blik      first-run    A      2.0 (iqr    0.0, p95      2.0, n  1) B      2.0 (iqr    0.0, p95      2.0, n  1)     +0.0   +0.0 %
     blik_t_window      blik      warm         A      2.0 (iqr    0.0, p95      2.0, n 15) B      2.0 (iqr    0.0, p95      2.0, n 15)     +0.0   +0.0 %  p~ 0.58
n<5 blik_upload_ms     blik      first-run    A      8.6 (iqr    0.0, p95      8.6, n  1) B     11.4 (iqr    0.0, p95     11.4, n  1)     +2.8  +32.6 %
     blik_upload_ms     blik      warm         A      9.0 (iqr    0.6, p95     10.0, n 15) B      8.9 (iqr    0.4, p95      9.6, n 15)     -0.1   -1.1 %  p~ 0.59
n<5 idle_cpu           blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           blik      warm         A   4104.0 (iqr    0.0, p95   4104.0, n  3) B   4104.0 (iqr    0.0, p95   4104.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_rss           blik      warm         A 294084.0 (iqr 1156.0, p95 294548.0, n  3) B 294480.0 (iqr  124.0, p95 294540.0, n  3)   +396.0   +0.1 %
n<5 idle_rss           qview     warm         A 423412.0 (iqr  348.0, p95 423580.0, n  3) B 423756.0 (iqr   36.0, p95 423756.0, n  3)   +344.0   +0.1 %
n<5 idle_rss           swayimg   warm         A 219788.0 (iqr  544.0, p95 220056.0, n  3) B 220128.0 (iqr  240.0, p95 220264.0, n  3)   +340.0   +0.2 %
n<5 idle_vram          blik      warm         A 147632.0 (iqr 3988.0, p95 147680.0, n  3) B 147632.0 (iqr    0.0, p95 147632.0, n  3)     +0.0   +0.0 %
n<5 idle_vram          qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_vram          swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
     idle_vram_dev_delta blik      warm         A  60236.0 (iqr 124436.0, p95 124472.0, n  6) B  62206.0 (iqr 124436.0, p95 124424.0, n  6)  +1970.0   +3.3 %
     idle_vram_dev_delta qview     warm         A  21980.0 (iqr 43936.0, p95  43948.0, n  6) B  21980.0 (iqr 43936.0, p95  43948.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta swayimg   warm         A  10370.0 (iqr 20740.0, p95  20740.0, n  6) B  10370.0 (iqr 20740.0, p95  20740.0, n  6)     +0.0   +0.0 %
n<5 next_t_image       blik      first-run    A     21.7 (iqr    0.0, p95     21.7, n  1) B     22.2 (iqr    0.0, p95     22.2, n  1)     +0.5   +2.3 %  (capture A 6.2 B 6.3 ms)
     next_t_image       blik      warm         A     23.5 (iqr    5.7, p95     31.7, n 15) B     23.5 (iqr    4.6, p95     30.0, n 15)     +0.0   +0.0 %  p~ 0.82  (capture A 6.2 B 6.2 ms)
n<5 next_t_image       qview     first-run    A     30.0 (iqr    0.0, p95     30.0, n  1) B     26.4 (iqr    0.0, p95     26.4, n  1)     -3.6  -12.0 %  (capture A 6.2 B 6.1 ms)
     next_t_image       qview     warm         A     27.5 (iqr    2.7, p95     32.7, n 15) B     27.4 (iqr    4.5, p95     31.5, n 15)     -0.1   -0.4 %  p~ 0.62  (capture A 6.1 B 6.2 ms)
n<5 next_t_image       swayimg   first-run    A     39.3 (iqr    0.0, p95     39.3, n  1) B     51.1 (iqr    0.0, p95     51.1, n  1)    +11.8  +30.0 %  (capture A 6.2 B 6.3 ms)
     next_t_image       swayimg   warm         A     42.9 (iqr    3.0, p95     48.4, n 15) B     42.9 (iqr    2.5, p95     49.8, n 15)     +0.0   +0.0 %  p~ 0.36  (capture A 6.1 B 6.2 ms)
n<5 open_ncc_fit       blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     open_ncc_fit       blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 open_ncc_fit       qview     first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     open_ncc_fit       qview     warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 open_ncc_fit       swayimg   first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     open_ncc_fit       swayimg   warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 open_t_change      blik      first-run    A     54.8 (iqr    0.0, p95     54.8, n  1) B     51.8 (iqr    0.0, p95     51.8, n  1)     -3.0   -5.5 %  (capture A 6.2 B 6.3 ms)
     open_t_change      blik      warm         A     54.3 (iqr    1.1, p95     55.8, n 15) B     55.0 (iqr    1.8, p95     57.0, n 15)     +0.7   +1.3 %  p~ 0.39  (capture A 6.2 B 6.2 ms)
n<5 open_t_change      qview     first-run    A     37.6 (iqr    0.0, p95     37.6, n  1) B     38.3 (iqr    0.0, p95     38.3, n  1)     +0.7   +1.9 %  (capture A 6.2 B 6.1 ms)
     open_t_change      qview     warm         A     38.4 (iqr    6.1, p95     45.8, n 15) B     37.7 (iqr    3.6, p95     48.7, n 15)     -0.7   -1.8 %  p~ 0.9  (capture A 6.1 B 6.2 ms)
n<5 open_t_change      swayimg   first-run    A    136.2 (iqr    0.0, p95    136.2, n  1) B    137.8 (iqr    0.0, p95    137.8, n  1)     +1.6   +1.2 %  (capture A 6.2 B 6.3 ms)
     open_t_change      swayimg   warm         A    139.2 (iqr    4.8, p95    143.6, n 15) B    139.4 (iqr    1.7, p95    149.1, n 15)     +0.2   +0.1 %  p~ 1  (capture A 6.1 B 6.2 ms)
n<5 open_t_image       blik      first-run    A    156.0 (iqr    0.0, p95    156.0, n  1) B    151.7 (iqr    0.0, p95    151.7, n  1)     -4.3   -2.8 %  (capture A 6.2 B 6.3 ms)
     open_t_image       blik      warm         A    149.7 (iqr    8.2, p95    166.9, n 15) B    150.8 (iqr    4.8, p95    158.1, n 15)     +1.1   +0.7 %  p~ 0.66  (capture A 6.2 B 6.2 ms)
n<5 open_t_image       qview     first-run    A    108.6 (iqr    0.0, p95    108.6, n  1) B    108.7 (iqr    0.0, p95    108.7, n  1)     +0.1   +0.1 %  (capture A 6.2 B 6.1 ms)
     open_t_image       qview     warm         A    113.2 (iqr    1.9, p95    118.8, n 15) B    112.7 (iqr    2.1, p95    113.7, n 15)     -0.5   -0.4 %  p~ 0.14  (capture A 6.1 B 6.2 ms)
n<5 open_t_image       swayimg   first-run    A    145.2 (iqr    0.0, p95    145.2, n  1) B    146.1 (iqr    0.0, p95    146.1, n  1)     +0.9   +0.6 %  (capture A 6.2 B 6.3 ms)
     open_t_image       swayimg   warm         A    151.4 (iqr    5.0, p95    155.6, n 15) B    148.2 (iqr    6.2, p95    158.8, n 15)     -3.2   -2.1 %  p~ 0.92  (capture A 6.1 B 6.2 ms)
n<5 open_t_map         blik      first-run    A     50.8 (iqr    0.0, p95     50.8, n  1) B     45.8 (iqr    0.0, p95     45.8, n  1)     -5.0   -9.8 %  (capture A 6.2 B 6.3 ms)
     open_t_map         blik      warm         A     49.1 (iqr    1.0, p95     50.3, n 15) B     50.0 (iqr    0.7, p95     50.7, n 15)     +0.9   +1.8 %  p~ 0.077  (capture A 6.2 B 6.2 ms)
n<5 open_t_map         qview     first-run    A     31.3 (iqr    0.0, p95     31.3, n  1) B     32.7 (iqr    0.0, p95     32.7, n  1)     +1.4   +4.5 %  (capture A 6.2 B 6.1 ms)
     open_t_map         qview     warm         A     31.3 (iqr    1.3, p95     37.4, n 15) B     31.6 (iqr    0.5, p95     32.1, n 15)     +0.3   +1.0 %  p~ 0.95  (capture A 6.1 B 6.2 ms)
n<5 open_t_map         swayimg   first-run    A    105.0 (iqr    0.0, p95    105.0, n  1) B    105.2 (iqr    0.0, p95    105.2, n  1)     +0.2   +0.2 %  (capture A 6.2 B 6.3 ms)
     open_t_map         swayimg   warm         A    105.8 (iqr    3.8, p95    110.9, n 15) B    105.4 (iqr    3.5, p95    112.8, n 15)     -0.4   -0.4 %  p~ 0.74  (capture A 6.1 B 6.2 ms)
skip probe_capture_ms   blik      first-run    A      6.2 (iqr    0.0, p95      6.2, n  1) B      6.3 (iqr    0.0, p95      6.3, n  1)     +0.1   +1.6 %
skip probe_capture_ms   blik      warm         A      6.2 (iqr    0.5, p95      6.3, n 15) B      6.2 (iqr    0.5, p95      6.3, n 15)     +0.0   +0.0 %  p~ 0.66
skip probe_capture_ms   qview     first-run    A      6.2 (iqr    0.0, p95      6.2, n  1) B      6.1 (iqr    0.0, p95      6.1, n  1)     -0.1   -1.6 %
skip probe_capture_ms   qview     warm         A      6.1 (iqr    0.5, p95      6.3, n 15) B      6.2 (iqr    0.2, p95      6.3, n 15)     +0.1   +1.6 %  p~ 0.07
skip probe_capture_ms   swayimg   first-run    A      6.2 (iqr    0.0, p95      6.2, n  1) B      6.3 (iqr    0.0, p95      6.3, n  1)     +0.1   +1.6 %
skip probe_capture_ms   swayimg   warm         A      6.1 (iqr    0.5, p95      6.3, n 15) B      6.2 (iqr    0.1, p95      6.3, n 15)     +0.1   +1.6 %  p~ 0.23
n<5 probe_delta_internal blik      first-run    A     32.2 (iqr    0.0, p95     32.2, n  1) B     25.1 (iqr    0.0, p95     25.1, n  1)     -7.1  -22.0 %  (capture A 6.2 B 6.3 ms)
     probe_delta_internal blik      warm         A     25.7 (iqr    5.1, p95     34.2, n 15) B     26.6 (iqr    5.0, p95     33.5, n 15)     +0.9   +3.5 %  p~ 0.69  (capture A 6.2 B 6.2 ms)

controls (qview, swayimg):
  control drift idle_vram_dev_delta: +0.0 %, +0.0 %
  control drift next_t_image: -0.4 %, +0.0 %
  control drift open_ncc_fit: +0.0 %, +0.0 %
  control drift open_t_change: -1.8 %, +0.1 %
  control drift open_t_image: -0.4 %, -2.1 %
  control drift open_t_map: +1.0 %, -0.4 %
  control drift probe_capture_ms: +1.6 %, +1.6 %

rig differences (manifests):
  none

31 of 77 rows comparable (n >= 5 both sides)
0 flagged -> PASS
```

- 2026-10-12 10:57 rel-AvC: PASS - 0 flagged, 31 rows comparable (rel-A vs rel-C)

```
A: 2026-10-12-desktop-t061-repeat-rel-A.csv
B: 2026-10-12-desktop-t061-repeat-rel-C.csv
threshold: over max(5 %, 3 ms) for ms metrics, 5 % otherwise, AND over the larger IQR (else `iqr`); flagged only with n >= 5 both sides; deterministic metrics: any difference; tolerance metrics: every value within the bar of every other (D-019); screen times whose probe capture moved over 3 ms: `cap `, not judged (D-025); `p`: Mann-Whitney at n >= 9 both sides, shown only (D-027)

n<5 blik_decode_ms     blik      first-run    A     71.5 (iqr    0.0, p95     71.5, n  1) B    109.7 (iqr    0.0, p95    109.7, n  1)    +38.2  +53.4 %
     blik_decode_ms     blik      warm         A     72.3 (iqr    0.3, p95     88.8, n 15) B     72.4 (iqr    0.4, p95     73.3, n 15)     +0.1   +0.1 %  p~ 0.97
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_app_new     blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -1.0   -2.6 %
     blik_t_app_new     blik      warm         A     38.0 (iqr    1.0, p95     39.0, n 15) B     38.0 (iqr    1.0, p95     38.0, n 15)     +0.0   +0.0 %  p~ 0.92
n<5 blik_t_egui_winit  blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -1.0   -2.6 %
     blik_t_egui_winit  blik      warm         A     38.0 (iqr    1.0, p95     39.0, n 15) B     38.0 (iqr    1.0, p95     38.0, n 15)     +0.0   +0.0 %  p~ 0.92
n<5 blik_t_event_loop  blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     blik_t_event_loop  blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_first_frame blik      first-run    A     40.0 (iqr    0.0, p95     40.0, n  1) B     39.0 (iqr    0.0, p95     39.0, n  1)     -1.0   -2.5 %
     blik_t_first_frame blik      warm         A     39.0 (iqr    0.0, p95     40.0, n 15) B     39.0 (iqr    0.0, p95     40.0, n 15)     +0.0   +0.0 %  p~ 0.4
n<5 blik_t_integration blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -1.0   -2.6 %
     blik_t_integration blik      warm         A     37.0 (iqr    1.0, p95     39.0, n 15) B     37.0 (iqr    1.0, p95     38.0, n 15)     +0.0   +0.0 %  p~ 0.91
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_wgpu_device blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -1.0   -2.6 %
     blik_t_wgpu_device blik      warm         A     37.0 (iqr    0.0, p95     38.0, n 15) B     37.0 (iqr    0.0, p95     38.0, n 15)     +0.0   +0.0 %  p~ 0.82
n<5 blik_t_wgpu_instance blik      first-run    A     27.0 (iqr    0.0, p95     27.0, n  1) B     26.0 (iqr    0.0, p95     26.0, n  1)     -1.0   -3.7 %
     blik_t_wgpu_instance blik      warm         A     26.0 (iqr    1.0, p95     27.0, n 15) B     26.0 (iqr    1.0, p95     27.0, n 15)     +0.0   +0.0 %  p~ 0.84
n<5 blik_t_window      blik      first-run    A      2.0 (iqr    0.0, p95      2.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     -1.0  -50.0 %
     blik_t_window      blik      warm         A      2.0 (iqr    0.0, p95      2.0, n 15) B      2.0 (iqr    0.0, p95      2.0, n 15)     +0.0   +0.0 %  p~ 0.16
n<5 blik_upload_ms     blik      first-run    A      8.6 (iqr    0.0, p95      8.6, n  1) B      8.3 (iqr    0.0, p95      8.3, n  1)     -0.3   -3.5 %
     blik_upload_ms     blik      warm         A      9.0 (iqr    0.6, p95     10.0, n 15) B      8.7 (iqr    0.3, p95      9.3, n 15)     -0.3   -3.3 %  p~ 0.57
n<5 idle_cpu           blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           blik      warm         A   4104.0 (iqr    0.0, p95   4104.0, n  3) B   4104.0 (iqr    0.0, p95   4104.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_rss           blik      warm         A 294084.0 (iqr 1156.0, p95 294548.0, n  3) B 294432.0 (iqr 1432.0, p95 294552.0, n  3)   +348.0   +0.1 %
n<5 idle_rss           qview     warm         A 423412.0 (iqr  348.0, p95 423580.0, n  3) B 423768.0 (iqr  156.0, p95 423892.0, n  3)   +356.0   +0.1 %
n<5 idle_rss           swayimg   warm         A 219788.0 (iqr  544.0, p95 220056.0, n  3) B 219804.0 (iqr  172.0, p95 219864.0, n  3)    +16.0   +0.0 %
n<5 idle_vram          blik      warm         A 147632.0 (iqr 3988.0, p95 147680.0, n  3) B 147632.0 (iqr 3944.0, p95 147636.0, n  3)     +0.0   +0.0 %
n<5 idle_vram          qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_vram          swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
     idle_vram_dev_delta blik      warm         A  60236.0 (iqr 124436.0, p95 124472.0, n  6) B  60236.0 (iqr 124436.0, p95 124428.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta qview     warm         A  21980.0 (iqr 43936.0, p95  43948.0, n  6) B  21980.0 (iqr 43936.0, p95  43948.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta swayimg   warm         A  10370.0 (iqr 20740.0, p95  20740.0, n  6) B  10370.0 (iqr 20740.0, p95  20740.0, n  6)     +0.0   +0.0 %
n<5 next_t_image       blik      first-run    A     21.7 (iqr    0.0, p95     21.7, n  1) B     23.4 (iqr    0.0, p95     23.4, n  1)     +1.7   +7.8 %  (capture A 6.2 B 5.7 ms)
iqr  next_t_image       blik      warm         A     23.5 (iqr    5.7, p95     31.7, n 15) B     28.3 (iqr    3.1, p95     32.8, n 15)     +4.8  +20.4 %  p~ 0.16  (capture A 6.2 B 6.3 ms)
n<5 next_t_image       qview     first-run    A     30.0 (iqr    0.0, p95     30.0, n  1) B     22.2 (iqr    0.0, p95     22.2, n  1)     -7.8  -26.0 %  (capture A 6.2 B 5.7 ms)
     next_t_image       qview     warm         A     27.5 (iqr    2.7, p95     32.7, n 15) B     29.5 (iqr    1.7, p95     32.0, n 15)     +2.0   +7.3 %  p~ 0.42  (capture A 6.1 B 6.2 ms)
n<5 next_t_image       swayimg   first-run    A     39.3 (iqr    0.0, p95     39.3, n  1) B     43.2 (iqr    0.0, p95     43.2, n  1)     +3.9   +9.9 %  (capture A 6.2 B 5.7 ms)
     next_t_image       swayimg   warm         A     42.9 (iqr    3.0, p95     48.4, n 15) B     43.1 (iqr    6.7, p95     50.8, n 15)     +0.2   +0.5 %  p~ 0.27  (capture A 6.1 B 6.2 ms)
n<5 open_ncc_fit       blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     open_ncc_fit       blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 open_ncc_fit       qview     first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     open_ncc_fit       qview     warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 open_ncc_fit       swayimg   first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     open_ncc_fit       swayimg   warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 open_t_change      blik      first-run    A     54.8 (iqr    0.0, p95     54.8, n  1) B     55.6 (iqr    0.0, p95     55.6, n  1)     +0.8   +1.5 %  (capture A 6.2 B 5.7 ms)
     open_t_change      blik      warm         A     54.3 (iqr    1.1, p95     55.8, n 15) B     54.5 (iqr    0.8, p95     55.6, n 15)     +0.2   +0.4 %  p~ 0.76  (capture A 6.2 B 6.3 ms)
n<5 open_t_change      qview     first-run    A     37.6 (iqr    0.0, p95     37.6, n  1) B     43.8 (iqr    0.0, p95     43.8, n  1)     +6.2  +16.5 %  (capture A 6.2 B 5.7 ms)
     open_t_change      qview     warm         A     38.4 (iqr    6.1, p95     45.8, n 15) B     37.8 (iqr    1.6, p95     45.1, n 15)     -0.6   -1.6 %  p~ 0.87  (capture A 6.1 B 6.2 ms)
n<5 open_t_change      swayimg   first-run    A    136.2 (iqr    0.0, p95    136.2, n  1) B    132.6 (iqr    0.0, p95    132.6, n  1)     -3.6   -2.6 %  (capture A 6.2 B 5.7 ms)
     open_t_change      swayimg   warm         A    139.2 (iqr    4.8, p95    143.6, n 15) B    137.9 (iqr    2.6, p95    148.0, n 15)     -1.3   -0.9 %  p~ 0.19  (capture A 6.1 B 6.2 ms)
n<5 open_t_image       blik      first-run    A    156.0 (iqr    0.0, p95    156.0, n  1) B    189.8 (iqr    0.0, p95    189.8, n  1)    +33.8  +21.7 %  (capture A 6.2 B 5.7 ms)
     open_t_image       blik      warm         A    149.7 (iqr    8.2, p95    166.9, n 15) B    151.0 (iqr    7.2, p95    157.0, n 15)     +1.3   +0.9 %  p~ 0.63  (capture A 6.2 B 6.3 ms)
n<5 open_t_image       qview     first-run    A    108.6 (iqr    0.0, p95    108.6, n  1) B    115.3 (iqr    0.0, p95    115.3, n  1)     +6.7   +6.2 %  (capture A 6.2 B 5.7 ms)
     open_t_image       qview     warm         A    113.2 (iqr    1.9, p95    118.8, n 15) B    110.4 (iqr    5.0, p95    114.7, n 15)     -2.8   -2.5 %  p~ 0.097  (capture A 6.1 B 6.2 ms)
n<5 open_t_image       swayimg   first-run    A    145.2 (iqr    0.0, p95    145.2, n  1) B    141.7 (iqr    0.0, p95    141.7, n  1)     -3.5   -2.4 %  (capture A 6.2 B 5.7 ms)
     open_t_image       swayimg   warm         A    151.4 (iqr    5.0, p95    155.6, n 15) B    147.5 (iqr    1.7, p95    158.0, n 15)     -3.9   -2.6 %  p~ 0.39  (capture A 6.1 B 6.2 ms)
n<5 open_t_map         blik      first-run    A     50.8 (iqr    0.0, p95     50.8, n  1) B     50.4 (iqr    0.0, p95     50.4, n  1)     -0.4   -0.8 %  (capture A 6.2 B 5.7 ms)
     open_t_map         blik      warm         A     49.1 (iqr    1.0, p95     50.3, n 15) B     49.8 (iqr    1.1, p95     50.6, n 15)     +0.7   +1.4 %  p~ 0.25  (capture A 6.2 B 6.3 ms)
n<5 open_t_map         qview     first-run    A     31.3 (iqr    0.0, p95     31.3, n  1) B     37.5 (iqr    0.0, p95     37.5, n  1)     +6.2  +19.8 %  (capture A 6.2 B 5.7 ms)
     open_t_map         qview     warm         A     31.3 (iqr    1.3, p95     37.4, n 15) B     31.3 (iqr    0.6, p95     32.0, n 15)     +0.0   +0.0 %  p~ 0.62  (capture A 6.1 B 6.2 ms)
n<5 open_t_map         swayimg   first-run    A    105.0 (iqr    0.0, p95    105.0, n  1) B    103.6 (iqr    0.0, p95    103.6, n  1)     -1.4   -1.3 %  (capture A 6.2 B 5.7 ms)
     open_t_map         swayimg   warm         A    105.8 (iqr    3.8, p95    110.9, n 15) B    105.9 (iqr    1.7, p95    112.7, n 15)     +0.1   +0.1 %  p~ 0.82  (capture A 6.1 B 6.2 ms)
skip probe_capture_ms   blik      first-run    A      6.2 (iqr    0.0, p95      6.2, n  1) B      5.7 (iqr    0.0, p95      5.7, n  1)     -0.5   -8.1 %
skip probe_capture_ms   blik      warm         A      6.2 (iqr    0.5, p95      6.3, n 15) B      6.3 (iqr    0.1, p95      6.3, n 15)     +0.1   +1.6 %  p~ 0.084
skip probe_capture_ms   qview     first-run    A      6.2 (iqr    0.0, p95      6.2, n  1) B      5.7 (iqr    0.0, p95      5.7, n  1)     -0.5   -8.1 %
skip probe_capture_ms   qview     warm         A      6.1 (iqr    0.5, p95      6.3, n 15) B      6.2 (iqr    0.1, p95      6.3, n 15)     +0.1   +1.6 %  p~ 0.0097
skip probe_capture_ms   swayimg   first-run    A      6.2 (iqr    0.0, p95      6.2, n  1) B      5.7 (iqr    0.0, p95      5.7, n  1)     -0.5   -8.1 %
skip probe_capture_ms   swayimg   warm         A      6.1 (iqr    0.5, p95      6.3, n 15) B      6.2 (iqr    0.1, p95      6.3, n 15)     +0.1   +1.6 %  p~ 0.026
n<5 probe_delta_internal blik      first-run    A     32.2 (iqr    0.0, p95     32.2, n  1) B     29.1 (iqr    0.0, p95     29.1, n  1)     -3.1   -9.6 %  (capture A 6.2 B 5.7 ms)
     probe_delta_internal blik      warm         A     25.7 (iqr    5.1, p95     34.2, n 15) B     27.6 (iqr    5.2, p95     31.4, n 15)     +1.9   +7.4 %  p~ 0.69  (capture A 6.2 B 6.3 ms)

controls (qview, swayimg):
  control drift idle_vram_dev_delta: +0.0 %, +0.0 %
  control drift next_t_image: +7.3 %, +0.5 %
  control drift open_ncc_fit: +0.0 %, +0.0 %
  control drift open_t_change: -1.6 %, -0.9 %
  control drift open_t_image: -2.5 %, -2.6 %
  control drift open_t_map: +0.0 %, +0.1 %
  control drift probe_capture_ms: +1.6 %, +1.6 %

rig differences (manifests):
  none

31 of 77 rows comparable (n >= 5 both sides)
0 flagged -> PASS
```

