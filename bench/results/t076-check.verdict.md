# t076-check - verdicts

T-076: probe_capture_ms per run + the # capture: header, read by bench_kit's compare from the CSV alone

- 2026-10-12 10:33 hl-a: done in 0.8 min (2026-10-12-desktop-headless-t076-check-hl-a.csv) - foreign cores own 0.03 mean, 0.13 peak; other 0.73 mean, 0.96 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-12 10:34 hl-b: done in 0.8 min (2026-10-12-desktop-headless-t076-check-hl-b.csv) - foreign cores own 0.04 mean, 0.18 peak; other 0.74 mean, 0.98 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-12 10:34 hl-ab: PASS - 0 flagged, 23 rows comparable (hl-a vs hl-b)

```
A: 2026-10-12-desktop-headless-t076-check-hl-a.csv
B: 2026-10-12-desktop-headless-t076-check-hl-b.csv
threshold: over max(5 %, 3 ms) for ms metrics, 5 % otherwise, AND over the larger IQR (else `iqr`); flagged only with n >= 5 both sides; deterministic metrics: any difference; tolerance metrics: every value within the bar of every other (D-019); screen times whose probe capture moved over 3 ms: `cap `, not judged (D-025); `p`: Mann-Whitney at n >= 9 both sides, shown only (D-027)

n<5 blik_decode_ms     blik      first-run    A     72.1 (iqr    0.0, p95     72.1, n  1) B     72.2 (iqr    0.0, p95     72.2, n  1)     +0.1   +0.1 %
     blik_decode_ms     blik      warm         A     72.3 (iqr    0.6, p95     72.7, n  5) B     72.5 (iqr    0.1, p95     72.8, n  5)     +0.2   +0.3 %
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
n<5 blik_t_app_new     blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -2.0   -5.3 %
     blik_t_app_new     blik      warm         A     37.0 (iqr    1.0, p95     38.0, n  5) B     37.0 (iqr    0.0, p95     38.0, n  5)     +0.0   +0.0 %
n<5 blik_t_egui_winit  blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -2.0   -5.3 %
     blik_t_egui_winit  blik      warm         A     37.0 (iqr    1.0, p95     38.0, n  5) B     37.0 (iqr    0.0, p95     38.0, n  5)     +0.0   +0.0 %
n<5 blik_t_event_loop  blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     blik_t_event_loop  blik      warm         A      1.0 (iqr    0.0, p95      1.0, n  5) B      1.0 (iqr    0.0, p95      1.0, n  5)     +0.0   +0.0 %
n<5 blik_t_first_frame blik      first-run    A     40.0 (iqr    0.0, p95     40.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -3.0   -7.5 %
     blik_t_first_frame blik      warm         A     39.0 (iqr    0.0, p95     39.0, n  5) B     39.0 (iqr    0.0, p95     39.0, n  5)     +0.0   +0.0 %
n<5 blik_t_integration blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -2.0   -5.3 %
     blik_t_integration blik      warm         A     37.0 (iqr    1.0, p95     38.0, n  5) B     37.0 (iqr    0.0, p95     38.0, n  5)     +0.0   +0.0 %
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
n<5 blik_t_wgpu_device blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     36.0 (iqr    0.0, p95     36.0, n  1)     -2.0   -5.3 %
     blik_t_wgpu_device blik      warm         A     37.0 (iqr    0.0, p95     38.0, n  5) B     37.0 (iqr    0.0, p95     37.0, n  5)     +0.0   +0.0 %
n<5 blik_t_wgpu_instance blik      first-run    A     26.0 (iqr    0.0, p95     26.0, n  1) B     24.0 (iqr    0.0, p95     24.0, n  1)     -2.0   -7.7 %
     blik_t_wgpu_instance blik      warm         A     26.0 (iqr    0.0, p95     26.0, n  5) B     26.0 (iqr    0.0, p95     26.0, n  5)     +0.0   +0.0 %
n<5 blik_t_window      blik      first-run    A      2.0 (iqr    0.0, p95      2.0, n  1) B      2.0 (iqr    0.0, p95      2.0, n  1)     +0.0   +0.0 %
     blik_t_window      blik      warm         A      2.0 (iqr    0.0, p95      2.0, n  5) B      2.0 (iqr    0.0, p95      2.0, n  5)     +0.0   +0.0 %
n<5 blik_upload_ms     blik      first-run    A     10.2 (iqr    0.0, p95     10.2, n  1) B      8.9 (iqr    0.0, p95      8.9, n  1)     -1.3  -12.7 %
     blik_upload_ms     blik      warm         A      9.3 (iqr    1.9, p95     11.7, n  5) B      8.4 (iqr    0.4, p95      8.8, n  5)     -0.9   -9.7 %
n<5 next_t_image       blik      first-run    A     20.7 (iqr    0.0, p95     20.7, n  1) B     28.4 (iqr    0.0, p95     28.4, n  1)     +7.7  +37.2 %  (capture A 5.2 B 5.2 ms)
     next_t_image       blik      warm         A     26.0 (iqr    3.2, p95     26.3, n  5) B     23.1 (iqr    5.3, p95     26.7, n  5)     -2.9  -11.2 %  (capture A 5.1 B 5.2 ms)
n<5 next_t_image       swayimg   first-run    A     44.9 (iqr    0.0, p95     44.9, n  1) B     52.5 (iqr    0.0, p95     52.5, n  1)     +7.6  +16.9 %  (capture A 5.2 B 5.2 ms)
iqr  next_t_image       swayimg   warm         A     44.4 (iqr    3.6, p95     49.6, n  5) B     41.2 (iqr    2.7, p95     42.6, n  5)     -3.2   -7.2 %  (capture A 5.1 B 5.2 ms)
n<5 open_ncc_fit       blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     open_ncc_fit       blik      warm         A      1.0 (iqr    0.0, p95      1.0, n  5) B      1.0 (iqr    0.0, p95      1.0, n  5)     +0.0   +0.0 %
n<5 open_ncc_fit       swayimg   first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     open_ncc_fit       swayimg   warm         A      1.0 (iqr    0.0, p95      1.0, n  5) B      1.0 (iqr    0.0, p95      1.0, n  5)     +0.0   +0.0 %
n<5 open_t_change      blik      first-run    A     54.7 (iqr    0.0, p95     54.7, n  1) B     52.8 (iqr    0.0, p95     52.8, n  1)     -1.9   -3.5 %  (capture A 5.2 B 5.2 ms)
     open_t_change      blik      warm         A     53.8 (iqr    0.6, p95     54.9, n  5) B     52.7 (iqr    0.3, p95     53.1, n  5)     -1.1   -2.0 %  (capture A 5.1 B 5.2 ms)
n<5 open_t_change      swayimg   first-run    A    141.9 (iqr    0.0, p95    141.9, n  1) B    139.4 (iqr    0.0, p95    139.4, n  1)     -2.5   -1.8 %  (capture A 5.2 B 5.2 ms)
     open_t_change      swayimg   warm         A    137.9 (iqr    2.1, p95    140.0, n  5) B    136.3 (iqr    4.5, p95    141.2, n  5)     -1.6   -1.2 %  (capture A 5.1 B 5.2 ms)
n<5 open_t_image       blik      first-run    A    143.6 (iqr    0.0, p95    143.6, n  1) B    145.7 (iqr    0.0, p95    145.7, n  1)     +2.1   +1.5 %  (capture A 5.2 B 5.2 ms)
     open_t_image       blik      warm         A    148.2 (iqr    2.8, p95    150.5, n  5) B    144.6 (iqr    3.0, p95    147.7, n  5)     -3.6   -2.4 %  (capture A 5.1 B 5.2 ms)
n<5 open_t_image       swayimg   first-run    A    151.3 (iqr    0.0, p95    151.3, n  1) B    148.3 (iqr    0.0, p95    148.3, n  1)     -3.0   -2.0 %  (capture A 5.2 B 5.2 ms)
     open_t_image       swayimg   warm         A    147.0 (iqr    2.0, p95    149.0, n  5) B    145.5 (iqr    4.3, p95    151.5, n  5)     -1.5   -1.0 %  (capture A 5.1 B 5.2 ms)
n<5 open_t_map         blik      first-run    A     47.9 (iqr    0.0, p95     47.9, n  1) B     47.3 (iqr    0.0, p95     47.3, n  1)     -0.6   -1.3 %  (capture A 5.2 B 5.2 ms)
     open_t_map         blik      warm         A     48.7 (iqr    0.7, p95     49.5, n  5) B     47.3 (iqr    0.2, p95     48.2, n  5)     -1.4   -2.9 %  (capture A 5.1 B 5.2 ms)
n<5 open_t_map         swayimg   first-run    A    110.6 (iqr    0.0, p95    110.6, n  1) B    105.5 (iqr    0.0, p95    105.5, n  1)     -5.1   -4.6 %  (capture A 5.2 B 5.2 ms)
     open_t_map         swayimg   warm         A    105.8 (iqr    0.7, p95    110.2, n  5) B    104.7 (iqr    0.3, p95    108.8, n  5)     -1.1   -1.0 %  (capture A 5.1 B 5.2 ms)
skip probe_capture_ms   blik      first-run    A      5.2 (iqr    0.0, p95      5.2, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     +0.0   +0.0 %
skip probe_capture_ms   blik      warm         A      5.1 (iqr    0.0, p95      5.1, n  5) B      5.2 (iqr    0.0, p95      5.2, n  5)     +0.1   +2.0 %
skip probe_capture_ms   swayimg   first-run    A      5.2 (iqr    0.0, p95      5.2, n  1) B      5.2 (iqr    0.0, p95      5.2, n  1)     +0.0   +0.0 %
skip probe_capture_ms   swayimg   warm         A      5.1 (iqr    0.1, p95      5.2, n  5) B      5.2 (iqr    0.1, p95      5.2, n  5)     +0.1   +2.0 %
n<5 probe_delta_internal blik      first-run    A     17.7 (iqr    0.0, p95     17.7, n  1) B     23.7 (iqr    0.0, p95     23.7, n  1)     +6.0  +33.9 %  (capture A 5.2 B 5.2 ms)
     probe_delta_internal blik      warm         A     22.6 (iqr    3.2, p95     24.0, n  5) B     21.4 (iqr    3.7, p95     24.7, n  5)     -1.2   -5.3 %  (capture A 5.1 B 5.2 ms)

controls (swayimg):
  control drift next_t_image: -7.2 %
  control drift open_ncc_fit: +0.0 %
  control drift open_t_change: -1.2 %
  control drift open_t_image: -1.0 %
  control drift open_t_map: -1.0 %
  control drift probe_capture_ms: +2.0 %

rig differences (manifests):
  rig.swaysock: /tmp/bench-kit-blik-1000/sway-ipc.1000.111721.sock  ->  /tmp/bench-kit-blik-1000/sway-ipc.1000.120624.sock

23 of 50 rows comparable (n >= 5 both sides)
0 flagged -> PASS
```

