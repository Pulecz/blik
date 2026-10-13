# baseline-public - verdicts

T-054 on the CC0 sets: the repeat check (A, B, C after 10 min), then blik + swayimg + qview over public-camera, public-sizes, public-formats and the gallery; fresh boot, governor performance, swayidle stopped (journal 0142). A FAILED repeat check marks every later number untrusted.

- 2026-10-13 12:48 rel-A: done in 3.7 min (2026-10-13-desktop-public-camera-baseline-public-rel-A.csv) - foreign cores own 0.06 mean, 0.80 peak; other 0.49 mean, 1.00 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 12:52 rel-B: done in 3.7 min (2026-10-13-desktop-public-camera-baseline-public-rel-B.csv) - foreign cores own 0.14 mean, 0.86 peak; other 0.41 mean, 0.92 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 13:06 rel-C: done in 13.7 min (2026-10-13-desktop-public-camera-baseline-public-rel-C.csv) - foreign cores own 0.28 mean, 0.85 peak; other 0.27 mean, 1.06 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 13:06 rel-AvB: PASS - 0 flagged, 31 rows comparable (rel-A vs rel-B)

```
A: 2026-10-13-desktop-public-camera-baseline-public-rel-A.csv
B: 2026-10-13-desktop-public-camera-baseline-public-rel-B.csv
threshold: over max(5 %, 3 ms) for ms metrics, 5 % otherwise, AND over the larger IQR (else `iqr`); flagged only with n >= 5 both sides; deterministic metrics: any difference; tolerance metrics: every value within the bar of every other (D-019); screen times whose probe capture moved over 3 ms: `cap `, not judged (D-025); `p`: Mann-Whitney at n >= 9 both sides, shown only (D-027)

n<5 blik_decode_ms     blik      first-run    A     70.2 (iqr    0.0, p95     70.2, n  1) B     70.7 (iqr    0.0, p95     70.7, n  1)     +0.5   +0.7 %
     blik_decode_ms     blik      warm         A     70.0 (iqr    1.0, p95     70.8, n 15) B     69.8 (iqr    0.6, p95     71.0, n 15)     -0.2   -0.3 %  p~ 0.8
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_app_new     blik      first-run    A     37.0 (iqr    0.0, p95     37.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     +0.0   +0.0 %
     blik_t_app_new     blik      warm         A     38.0 (iqr    0.0, p95     39.0, n 15) B     38.0 (iqr    0.0, p95     39.0, n 15)     +0.0   +0.0 %  p~ 0.59
n<5 blik_t_egui_winit  blik      first-run    A     37.0 (iqr    0.0, p95     37.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     +0.0   +0.0 %
     blik_t_egui_winit  blik      warm         A     38.0 (iqr    0.0, p95     39.0, n 15) B     38.0 (iqr    0.0, p95     39.0, n 15)     +0.0   +0.0 %  p~ 0.59
n<5 blik_t_event_loop  blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     blik_t_event_loop  blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_first_frame blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     39.0 (iqr    0.0, p95     39.0, n  1)     +1.0   +2.6 %
     blik_t_first_frame blik      warm         A     40.0 (iqr    1.0, p95     41.0, n 15) B     40.0 (iqr    1.0, p95     40.0, n 15)     +0.0   +0.0 %  p~ 0.84
n<5 blik_t_integration blik      first-run    A     37.0 (iqr    0.0, p95     37.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     +0.0   +0.0 %
     blik_t_integration blik      warm         A     38.0 (iqr    1.0, p95     39.0, n 15) B     38.0 (iqr    0.0, p95     39.0, n 15)     +0.0   +0.0 %  p~ 0.23
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_wgpu_device blik      first-run    A     37.0 (iqr    0.0, p95     37.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     +0.0   +0.0 %
     blik_t_wgpu_device blik      warm         A     37.0 (iqr    1.0, p95     38.0, n 15) B     38.0 (iqr    1.0, p95     38.0, n 15)     +1.0   +2.7 %  p~ 0.35
n<5 blik_t_wgpu_instance blik      first-run    A     26.0 (iqr    0.0, p95     26.0, n  1) B     25.0 (iqr    0.0, p95     25.0, n  1)     -1.0   -3.8 %
     blik_t_wgpu_instance blik      warm         A     26.0 (iqr    1.0, p95     27.0, n 15) B     27.0 (iqr    0.0, p95     27.0, n 15)     +1.0   +3.8 %  p~ 0.033
n<5 blik_t_window      blik      first-run    A      2.0 (iqr    0.0, p95      2.0, n  1) B      2.0 (iqr    0.0, p95      2.0, n  1)     +0.0   +0.0 %
     blik_t_window      blik      warm         A      2.0 (iqr    0.0, p95      2.0, n 15) B      2.0 (iqr    0.0, p95      2.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_upload_ms     blik      first-run    A      9.9 (iqr    0.0, p95      9.9, n  1) B     12.2 (iqr    0.0, p95     12.2, n  1)     +2.3  +23.2 %
     blik_upload_ms     blik      warm         A      9.6 (iqr    0.3, p95      9.9, n 15) B      9.6 (iqr    0.2, p95     12.4, n 15)     +0.0   +0.0 %  p~ 0.34
n<5 idle_cpu           blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           blik      warm         A   4104.0 (iqr    0.0, p95   4104.0, n  3) B   4104.0 (iqr    0.0, p95   4104.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_rss           blik      warm         A 304448.0 (iqr  832.0, p95 304860.0, n  3) B 304760.0 (iqr  504.0, p95 304856.0, n  3)   +312.0   +0.1 %
n<5 idle_rss           qview     warm         A 394948.0 (iqr  172.0, p95 395108.0, n  3) B 396052.0 (iqr 19032.0, p95 415072.0, n  3)  +1104.0   +0.3 %
n<5 idle_rss           swayimg   warm         A 236812.0 (iqr  536.0, p95 237128.0, n  3) B 237272.0 (iqr  560.0, p95 237276.0, n  3)   +460.0   +0.2 %
n<5 idle_vram          blik      warm         A 147636.0 (iqr   52.0, p95 147684.0, n  3) B 147636.0 (iqr    4.0, p95 147636.0, n  3)     +0.0   +0.0 %
n<5 idle_vram          qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_vram          swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
     idle_vram_dev_delta blik      warm         A  62208.0 (iqr 124444.0, p95 124480.0, n  6) B  62208.0 (iqr 124444.0, p95 124432.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta qview     warm         A  21980.0 (iqr 43936.0, p95  43948.0, n  6) B  21980.0 (iqr 43936.0, p95  43948.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta swayimg   warm         A  10368.0 (iqr 20736.0, p95  20736.0, n  6) B  10368.0 (iqr 20736.0, p95  20736.0, n  6)     +0.0   +0.0 %
n<5 next_t_image       blik      first-run    A     23.3 (iqr    0.0, p95     23.3, n  1) B     22.4 (iqr    0.0, p95     22.4, n  1)     -0.9   -3.9 %  (capture A 5.7 B 6.2 ms)
     next_t_image       blik      warm         A     28.8 (iqr    6.0, p95     31.4, n 15) B     27.5 (iqr    2.8, p95     34.9, n 15)     -1.3   -4.5 %  p~ 0.88  (capture A 6.3 B 6.3 ms)
n<5 next_t_image       qview     first-run    A     32.9 (iqr    0.0, p95     32.9, n  1) B     28.6 (iqr    0.0, p95     28.6, n  1)     -4.3  -13.1 %  (capture A 5.7 B 6.1 ms)
     next_t_image       qview     warm         A     30.9 (iqr    2.5, p95     34.6, n 15) B     32.9 (iqr    2.1, p95     34.6, n 15)     +2.0   +6.5 %  p~ 0.2  (capture A 6.2 B 6.1 ms)
n<5 next_t_image       swayimg   first-run    A     46.7 (iqr    0.0, p95     46.7, n  1) B     42.7 (iqr    0.0, p95     42.7, n  1)     -4.0   -8.6 %  (capture A 5.7 B 6.1 ms)
     next_t_image       swayimg   warm         A     41.8 (iqr    9.5, p95     50.3, n 15) B     43.6 (iqr    5.8, p95     53.6, n 15)     +1.8   +4.3 %  p~ 0.18  (capture A 6.2 B 6.2 ms)
n<5 open_ncc_fit       blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     open_ncc_fit       blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 open_ncc_fit       qview     first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     open_ncc_fit       qview     warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 open_ncc_fit       swayimg   first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     open_ncc_fit       swayimg   warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 open_t_change      blik      first-run    A     58.4 (iqr    0.0, p95     58.4, n  1) B     57.6 (iqr    0.0, p95     57.6, n  1)     -0.8   -1.4 %  (capture A 5.7 B 6.2 ms)
     open_t_change      blik      warm         A     54.6 (iqr    0.7, p95     57.9, n 15) B     54.1 (iqr    0.6, p95     55.4, n 15)     -0.5   -0.9 %  p~ 0.13  (capture A 6.3 B 6.3 ms)
n<5 open_t_change      qview     first-run    A     41.1 (iqr    0.0, p95     41.1, n  1) B     48.6 (iqr    0.0, p95     48.6, n  1)     +7.5  +18.2 %  (capture A 5.7 B 6.1 ms)
     open_t_change      qview     warm         A     37.1 (iqr    0.4, p95     48.0, n 15) B     37.0 (iqr    0.4, p95     42.8, n 15)     -0.1   -0.3 %  p~ 0.44  (capture A 6.2 B 6.1 ms)
n<5 open_t_change      swayimg   first-run    A    143.0 (iqr    0.0, p95    143.0, n  1) B    141.0 (iqr    0.0, p95    141.0, n  1)     -2.0   -1.4 %  (capture A 5.7 B 6.1 ms)
     open_t_change      swayimg   warm         A    141.1 (iqr    8.3, p95    149.2, n 15) B    142.9 (iqr    1.8, p95    148.1, n 15)     +1.8   +1.3 %  p~ 0.85  (capture A 6.2 B 6.2 ms)
n<5 open_t_image       blik      first-run    A    149.4 (iqr    0.0, p95    149.4, n  1) B    151.7 (iqr    0.0, p95    151.7, n  1)     +2.3   +1.5 %  (capture A 5.7 B 6.2 ms)
     open_t_image       blik      warm         A    150.7 (iqr    8.5, p95    161.1, n 15) B    148.1 (iqr    8.4, p95    159.2, n 15)     -2.6   -1.7 %  p~ 0.38  (capture A 6.3 B 6.3 ms)
n<5 open_t_image       qview     first-run    A    116.9 (iqr    0.0, p95    116.9, n  1) B    111.4 (iqr    0.0, p95    111.4, n  1)     -5.5   -4.7 %  (capture A 5.7 B 6.1 ms)
     open_t_image       qview     warm         A    113.0 (iqr    1.8, p95    117.3, n 15) B    115.1 (iqr    5.1, p95    118.9, n 15)     +2.1   +1.9 %  p~ 0.018  (capture A 6.2 B 6.1 ms)
n<5 open_t_image       swayimg   first-run    A    151.1 (iqr    0.0, p95    151.1, n  1) B    149.0 (iqr    0.0, p95    149.0, n  1)     -2.1   -1.4 %  (capture A 5.7 B 6.1 ms)
     open_t_image       swayimg   warm         A    151.3 (iqr    8.6, p95    157.9, n 15) B    151.7 (iqr    2.0, p95    158.4, n 15)     +0.4   +0.3 %  p~ 0.66  (capture A 6.2 B 6.2 ms)
n<5 open_t_map         blik      first-run    A     51.3 (iqr    0.0, p95     51.3, n  1) B     50.4 (iqr    0.0, p95     50.4, n  1)     -0.9   -1.8 %  (capture A 5.7 B 6.2 ms)
     open_t_map         blik      warm         A     49.4 (iqr    0.4, p95     50.6, n 15) B     49.2 (iqr    0.5, p95     50.0, n 15)     -0.2   -0.4 %  p~ 0.14  (capture A 6.3 B 6.3 ms)
n<5 open_t_map         qview     first-run    A     36.8 (iqr    0.0, p95     36.8, n  1) B     31.6 (iqr    0.0, p95     31.6, n  1)     -5.2  -14.1 %  (capture A 5.7 B 6.1 ms)
     open_t_map         qview     warm         A     30.9 (iqr    0.5, p95     32.0, n 15) B     30.8 (iqr    0.6, p95     36.2, n 15)     -0.1   -0.3 %  p~ 0.45  (capture A 6.2 B 6.1 ms)
n<5 open_t_map         swayimg   first-run    A    109.7 (iqr    0.0, p95    109.7, n  1) B    104.7 (iqr    0.0, p95    104.7, n  1)     -5.0   -4.6 %  (capture A 5.7 B 6.1 ms)
     open_t_map         swayimg   warm         A    108.8 (iqr    5.5, p95    114.6, n 15) B    108.2 (iqr    0.8, p95    113.4, n 15)     -0.6   -0.6 %  p~ 0.56  (capture A 6.2 B 6.2 ms)
skip probe_capture_ms   blik      first-run    A      5.7 (iqr    0.0, p95      5.7, n  1) B      6.2 (iqr    0.0, p95      6.2, n  1)     +0.5   +8.8 %
skip probe_capture_ms   blik      warm         A      6.3 (iqr    0.0, p95      6.3, n 15) B      6.3 (iqr    0.1, p95      6.3, n 15)     +0.0   +0.0 %  p~ 0.02
skip probe_capture_ms   qview     first-run    A      5.7 (iqr    0.0, p95      5.7, n  1) B      6.1 (iqr    0.0, p95      6.1, n  1)     +0.4   +7.0 %
skip probe_capture_ms   qview     warm         A      6.2 (iqr    0.0, p95      6.2, n 15) B      6.1 (iqr    0.5, p95      6.2, n 15)     -0.1   -1.6 %  p~ 0.017
skip probe_capture_ms   swayimg   first-run    A      5.7 (iqr    0.0, p95      5.7, n  1) B      6.1 (iqr    0.0, p95      6.1, n  1)     +0.4   +7.0 %
skip probe_capture_ms   swayimg   warm         A      6.2 (iqr    0.0, p95      6.3, n 15) B      6.2 (iqr    0.1, p95      6.2, n 15)     +0.0   +0.0 %  p~ 0.019
n<5 probe_delta_internal blik      first-run    A     24.5 (iqr    0.0, p95     24.5, n  1) B     24.8 (iqr    0.0, p95     24.8, n  1)     +0.3   +1.2 %  (capture A 5.7 B 6.2 ms)
     probe_delta_internal blik      warm         A     26.5 (iqr   10.1, p95     38.0, n 15) B     24.7 (iqr    6.8, p95     36.0, n 15)     -1.8   -6.8 %  p~ 0.11  (capture A 6.3 B 6.3 ms)

controls (qview, swayimg):
  control drift idle_vram_dev_delta: +0.0 %, +0.0 %
  control drift next_t_image: +6.5 %, +4.3 %
  control drift open_ncc_fit: +0.0 %, +0.0 %
  control drift open_t_change: -0.3 %, +1.3 %
  control drift open_t_image: +1.9 %, +0.3 %
  control drift open_t_map: -0.3 %, -0.6 %
  control drift probe_capture_ms: -1.6 %, +0.0 %

rig differences (manifests):
  none

31 of 77 rows comparable (n >= 5 both sides)
0 flagged -> PASS
```

- 2026-10-13 13:06 rel-AvC: PASS - 0 flagged, 31 rows comparable (rel-A vs rel-C)

```
A: 2026-10-13-desktop-public-camera-baseline-public-rel-A.csv
B: 2026-10-13-desktop-public-camera-baseline-public-rel-C.csv
threshold: over max(5 %, 3 ms) for ms metrics, 5 % otherwise, AND over the larger IQR (else `iqr`); flagged only with n >= 5 both sides; deterministic metrics: any difference; tolerance metrics: every value within the bar of every other (D-019); screen times whose probe capture moved over 3 ms: `cap `, not judged (D-025); `p`: Mann-Whitney at n >= 9 both sides, shown only (D-027)

n<5 blik_decode_ms     blik      first-run    A     70.2 (iqr    0.0, p95     70.2, n  1) B     69.2 (iqr    0.0, p95     69.2, n  1)     -1.0   -1.4 %
     blik_decode_ms     blik      warm         A     70.0 (iqr    1.0, p95     70.8, n 15) B     70.1 (iqr    0.3, p95     70.9, n 15)     +0.1   +0.1 %  p~ 0.44
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_app_new     blik      first-run    A     37.0 (iqr    0.0, p95     37.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     +1.0   +2.7 %
     blik_t_app_new     blik      warm         A     38.0 (iqr    0.0, p95     39.0, n 15) B     38.0 (iqr    1.0, p95     38.0, n 15)     +0.0   +0.0 %  p~ 0.091
n<5 blik_t_egui_winit  blik      first-run    A     37.0 (iqr    0.0, p95     37.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     +1.0   +2.7 %
     blik_t_egui_winit  blik      warm         A     38.0 (iqr    0.0, p95     39.0, n 15) B     38.0 (iqr    1.0, p95     38.0, n 15)     +0.0   +0.0 %  p~ 0.091
n<5 blik_t_event_loop  blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     blik_t_event_loop  blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_first_frame blik      first-run    A     38.0 (iqr    0.0, p95     38.0, n  1) B     39.0 (iqr    0.0, p95     39.0, n  1)     +1.0   +2.6 %
     blik_t_first_frame blik      warm         A     40.0 (iqr    1.0, p95     41.0, n 15) B     39.0 (iqr    1.0, p95     40.0, n 15)     -1.0   -2.5 %  p~ 0.091
n<5 blik_t_integration blik      first-run    A     37.0 (iqr    0.0, p95     37.0, n  1) B     38.0 (iqr    0.0, p95     38.0, n  1)     +1.0   +2.7 %
     blik_t_integration blik      warm         A     38.0 (iqr    1.0, p95     39.0, n 15) B     38.0 (iqr    1.0, p95     38.0, n 15)     +0.0   +0.0 %  p~ 0.69
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_t_wgpu_device blik      first-run    A     37.0 (iqr    0.0, p95     37.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     +0.0   +0.0 %
     blik_t_wgpu_device blik      warm         A     37.0 (iqr    1.0, p95     38.0, n 15) B     37.0 (iqr    1.0, p95     38.0, n 15)     +0.0   +0.0 %  p~ 0.59
n<5 blik_t_wgpu_instance blik      first-run    A     26.0 (iqr    0.0, p95     26.0, n  1) B     26.0 (iqr    0.0, p95     26.0, n  1)     +0.0   +0.0 %
     blik_t_wgpu_instance blik      warm         A     26.0 (iqr    1.0, p95     27.0, n 15) B     26.0 (iqr    0.0, p95     27.0, n 15)     +0.0   +0.0 %  p~ 0.43
n<5 blik_t_window      blik      first-run    A      2.0 (iqr    0.0, p95      2.0, n  1) B      2.0 (iqr    0.0, p95      2.0, n  1)     +0.0   +0.0 %
     blik_t_window      blik      warm         A      2.0 (iqr    0.0, p95      2.0, n 15) B      2.0 (iqr    0.0, p95      2.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 blik_upload_ms     blik      first-run    A      9.9 (iqr    0.0, p95      9.9, n  1) B     10.3 (iqr    0.0, p95     10.3, n  1)     +0.4   +4.0 %
     blik_upload_ms     blik      warm         A      9.6 (iqr    0.3, p95      9.9, n 15) B      9.8 (iqr    0.1, p95     10.1, n 15)     +0.2   +2.1 %  p~ 0.065
n<5 idle_cpu           blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           blik      warm         A   4104.0 (iqr    0.0, p95   4104.0, n  3) B   4104.0 (iqr    0.0, p95   4104.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_rss           blik      warm         A 304448.0 (iqr  832.0, p95 304860.0, n  3) B 304336.0 (iqr  228.0, p95 304352.0, n  3)   -112.0   -0.0 %
n<5 idle_rss           qview     warm         A 394948.0 (iqr  172.0, p95 395108.0, n  3) B 395972.0 (iqr  204.0, p95 396116.0, n  3)  +1024.0   +0.3 %
n<5 idle_rss           swayimg   warm         A 236812.0 (iqr  536.0, p95 237128.0, n  3) B 236696.0 (iqr  364.0, p95 237032.0, n  3)   -116.0   -0.0 %
n<5 idle_vram          blik      warm         A 147636.0 (iqr   52.0, p95 147684.0, n  3) B 147632.0 (iqr    0.0, p95 147632.0, n  3)     -4.0   -0.0 %
n<5 idle_vram          qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_vram          swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
     idle_vram_dev_delta blik      warm         A  62208.0 (iqr 124444.0, p95 124480.0, n  6) B  62208.0 (iqr 124440.0, p95 124428.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta qview     warm         A  21980.0 (iqr 43936.0, p95  43948.0, n  6) B  21980.0 (iqr 43936.0, p95  43948.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta swayimg   warm         A  10368.0 (iqr 20736.0, p95  20736.0, n  6) B  10368.0 (iqr 20736.0, p95  20736.0, n  6)     +0.0   +0.0 %
n<5 next_t_image       blik      first-run    A     23.3 (iqr    0.0, p95     23.3, n  1) B     21.4 (iqr    0.0, p95     21.4, n  1)     -1.9   -8.2 %  (capture A 5.7 B 6.3 ms)
     next_t_image       blik      warm         A     28.8 (iqr    6.0, p95     31.4, n 15) B     28.4 (iqr   11.2, p95     34.9, n 15)     -0.4   -1.4 %  p~ 0.51  (capture A 6.3 B 5.7 ms)
n<5 next_t_image       qview     first-run    A     32.9 (iqr    0.0, p95     32.9, n  1) B     32.8 (iqr    0.0, p95     32.8, n  1)     -0.1   -0.3 %  (capture A 5.7 B 5.7 ms)
     next_t_image       qview     warm         A     30.9 (iqr    2.5, p95     34.6, n 15) B     32.8 (iqr    0.9, p95     33.4, n 15)     +1.9   +6.1 %  p~ 0.34  (capture A 6.2 B 5.7 ms)
n<5 next_t_image       swayimg   first-run    A     46.7 (iqr    0.0, p95     46.7, n  1) B     43.0 (iqr    0.0, p95     43.0, n  1)     -3.7   -7.9 %  (capture A 5.7 B 5.7 ms)
     next_t_image       swayimg   warm         A     41.8 (iqr    9.5, p95     50.3, n 15) B     43.4 (iqr    1.8, p95     49.3, n 15)     +1.6   +3.8 %  p~ 0.34  (capture A 6.2 B 5.7 ms)
n<5 open_ncc_fit       blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     open_ncc_fit       blik      warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 open_ncc_fit       qview     first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     open_ncc_fit       qview     warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 open_ncc_fit       swayimg   first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.0   +0.0 %
     open_ncc_fit       swayimg   warm         A      1.0 (iqr    0.0, p95      1.0, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.0   +0.0 %  p~ 1
n<5 open_t_change      blik      first-run    A     58.4 (iqr    0.0, p95     58.4, n  1) B     60.4 (iqr    0.0, p95     60.4, n  1)     +2.0   +3.4 %  (capture A 5.7 B 6.3 ms)
     open_t_change      blik      warm         A     54.6 (iqr    0.7, p95     57.9, n 15) B     54.0 (iqr    0.5, p95     55.1, n 15)     -0.6   -1.1 %  p~ 0.056  (capture A 6.3 B 5.7 ms)
n<5 open_t_change      qview     first-run    A     41.1 (iqr    0.0, p95     41.1, n  1) B     48.9 (iqr    0.0, p95     48.9, n  1)     +7.8  +19.0 %  (capture A 5.7 B 5.7 ms)
     open_t_change      qview     warm         A     37.1 (iqr    0.4, p95     48.0, n 15) B     36.8 (iqr    0.4, p95     41.8, n 15)     -0.3   -0.8 %  p~ 0.067  (capture A 6.2 B 5.7 ms)
n<5 open_t_change      swayimg   first-run    A    143.0 (iqr    0.0, p95    143.0, n  1) B    139.5 (iqr    0.0, p95    139.5, n  1)     -3.5   -2.4 %  (capture A 5.7 B 5.7 ms)
     open_t_change      swayimg   warm         A    141.1 (iqr    8.3, p95    149.2, n 15) B    143.2 (iqr    7.9, p95    150.0, n 15)     +2.1   +1.5 %  p~ 0.82  (capture A 6.2 B 5.7 ms)
n<5 open_t_image       blik      first-run    A    149.4 (iqr    0.0, p95    149.4, n  1) B    158.0 (iqr    0.0, p95    158.0, n  1)     +8.6   +5.8 %  (capture A 5.7 B 6.3 ms)
     open_t_image       blik      warm         A    150.7 (iqr    8.5, p95    161.1, n 15) B    149.1 (iqr    3.2, p95    154.4, n 15)     -1.6   -1.1 %  p~ 0.068  (capture A 6.3 B 5.7 ms)
n<5 open_t_image       qview     first-run    A    116.9 (iqr    0.0, p95    116.9, n  1) B    118.5 (iqr    0.0, p95    118.5, n  1)     +1.6   +1.4 %  (capture A 5.7 B 5.7 ms)
     open_t_image       qview     warm         A    113.0 (iqr    1.8, p95    117.3, n 15) B    117.4 (iqr    5.6, p95    118.9, n 15)     +4.4   +3.9 %  p~ 0.018  (capture A 6.2 B 5.7 ms)
n<5 open_t_image       swayimg   first-run    A    151.1 (iqr    0.0, p95    151.1, n  1) B    147.8 (iqr    0.0, p95    147.8, n  1)     -3.3   -2.2 %  (capture A 5.7 B 5.7 ms)
     open_t_image       swayimg   warm         A    151.3 (iqr    8.6, p95    157.9, n 15) B    151.8 (iqr   10.0, p95    158.2, n 15)     +0.5   +0.3 %  p~ 1  (capture A 6.2 B 5.7 ms)
n<5 open_t_map         blik      first-run    A     51.3 (iqr    0.0, p95     51.3, n  1) B     50.7 (iqr    0.0, p95     50.7, n  1)     -0.6   -1.2 %  (capture A 5.7 B 6.3 ms)
     open_t_map         blik      warm         A     49.4 (iqr    0.4, p95     50.6, n 15) B     49.2 (iqr    0.6, p95     49.9, n 15)     -0.2   -0.4 %  p~ 0.18  (capture A 6.3 B 5.7 ms)
n<5 open_t_map         qview     first-run    A     36.8 (iqr    0.0, p95     36.8, n  1) B     31.6 (iqr    0.0, p95     31.6, n  1)     -5.2  -14.1 %  (capture A 5.7 B 5.7 ms)
     open_t_map         qview     warm         A     30.9 (iqr    0.5, p95     32.0, n 15) B     30.6 (iqr    0.2, p95     35.6, n 15)     -0.3   -1.0 %  p~ 0.4  (capture A 6.2 B 5.7 ms)
n<5 open_t_map         swayimg   first-run    A    109.7 (iqr    0.0, p95    109.7, n  1) B    105.0 (iqr    0.0, p95    105.0, n  1)     -4.7   -4.3 %  (capture A 5.7 B 5.7 ms)
     open_t_map         swayimg   warm         A    108.8 (iqr    5.5, p95    114.6, n 15) B    108.3 (iqr    3.0, p95    117.2, n 15)     -0.5   -0.5 %  p~ 0.98  (capture A 6.2 B 5.7 ms)
skip probe_capture_ms   blik      first-run    A      5.7 (iqr    0.0, p95      5.7, n  1) B      6.3 (iqr    0.0, p95      6.3, n  1)     +0.6  +10.5 %
skip probe_capture_ms   blik      warm         A      6.3 (iqr    0.0, p95      6.3, n 15) B      5.7 (iqr    0.6, p95      6.3, n 15)     -0.6   -9.5 %  p~ 0.00039
skip probe_capture_ms   qview     first-run    A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.7 (iqr    0.0, p95      5.7, n  1)     +0.0   +0.0 %
skip probe_capture_ms   qview     warm         A      6.2 (iqr    0.0, p95      6.2, n 15) B      5.7 (iqr    0.5, p95      6.2, n 15)     -0.5   -8.1 %  p~ 0.0037
skip probe_capture_ms   swayimg   first-run    A      5.7 (iqr    0.0, p95      5.7, n  1) B      5.7 (iqr    0.0, p95      5.7, n  1)     +0.0   +0.0 %
skip probe_capture_ms   swayimg   warm         A      6.2 (iqr    0.0, p95      6.3, n 15) B      5.7 (iqr    0.4, p95      6.2, n 15)     -0.5   -8.1 %  p~ 0.00043
n<5 probe_delta_internal blik      first-run    A     24.5 (iqr    0.0, p95     24.5, n  1) B     34.0 (iqr    0.0, p95     34.0, n  1)     +9.5  +38.8 %  (capture A 5.7 B 6.3 ms)
     probe_delta_internal blik      warm         A     26.5 (iqr   10.1, p95     38.0, n 15) B     25.3 (iqr    3.5, p95     29.7, n 15)     -1.2   -4.5 %  p~ 0.062  (capture A 6.3 B 5.7 ms)

controls (qview, swayimg):
  control drift idle_vram_dev_delta: +0.0 %, +0.0 %
  control drift next_t_image: +6.1 %, +3.8 %
  control drift open_ncc_fit: +0.0 %, +0.0 %
  control drift open_t_change: -0.8 %, +1.5 %
  control drift open_t_image: +3.9 %, +0.3 %
  control drift open_t_map: -1.0 %, -0.5 %
  control drift probe_capture_ms: -8.1 %, -8.1 %

rig differences (manifests):
  owner_canaries.by_comm.claude: 2  ->  1
  owner_canaries.recorded: 3  ->  2

31 of 77 rows comparable (n >= 5 both sides)
0 flagged -> PASS
```

- 2026-10-13 13:10 camera-warm: done in 3.7 min (2026-10-13-desktop-public-camera-baseline-public-camera-warm.csv) - foreign cores own 0.43 mean, 0.87 peak; other 0.36 mean, 0.94 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 13:13 camera-cold-idle: done in 3.4 min (2026-10-13-desktop-public-camera-baseline-public-camera-cold-idle.csv) - foreign cores own 0.03 mean, 1.01 peak; other 0.08 mean, 0.88 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 13:15 sizes-12-24: done in 1.9 min (2026-10-13-desktop-public-sizes-baseline-public-sizes-12-24.csv) - foreign cores own 0.24 mean, 0.78 peak; other 0.20 mean, 0.90 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 13:16 sizes-50-58: done in 0.9 min (2026-10-13-desktop-public-sizes-baseline-public-sizes-50-58.csv) - foreign cores own 0.62 mean, 0.87 peak; other 0.08 mean, 0.46 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 13:17 sizes-pano: done in 1.5 min (2026-10-13-desktop-public-sizes-baseline-public-sizes-pano.csv) - foreign cores own 0.36 mean, 0.81 peak; other 0.31 mean, 0.91 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 13:18 formats-jpeg: done in 0.8 min (2026-10-13-desktop-public-formats-baseline-public-formats-jpeg.csv) - foreign cores own 0.46 mean, 1.17 peak; other 0.04 mean, 0.31 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 13:18 formats-png8: done in 0.3 min (2026-10-13-desktop-public-formats-baseline-public-formats-png8.csv) - foreign cores own 0.43 mean, 0.78 peak; other 0.07 mean, 0.22 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 13:19 formats-webp-lossless: done in 0.8 min (2026-10-13-desktop-public-formats-baseline-public-formats-webp-lossless.csv) - foreign cores own 0.05 mean, 1.21 peak; other 0.49 mean, 0.96 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 13:22 formats-avif: done in 2.9 min (2026-10-13-desktop-public-formats-baseline-public-formats-avif.csv) - foreign cores own 0.37 mean, 0.83 peak; other 0.42 mean, 0.91 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 13:26 formats-heic: done in 3.6 min (2026-10-13-desktop-public-formats-baseline-public-formats-heic.csv) - foreign cores own 0.26 mean, 0.82 peak; other 0.52 mean, 0.90 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 13:29 formats-jxl: done in 3.5 min (2026-10-13-desktop-public-formats-baseline-public-formats-jxl.csv) - foreign cores own 0.41 mean, 0.84 peak; other 0.36 mean, 0.96 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 13:30 formats-gif: done in 0.8 min (2026-10-13-desktop-public-formats-baseline-public-formats-gif.csv) - foreign cores own 0.32 mean, 0.80 peak; other 0.17 mean, 0.39 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 13:31 formats-svg: done in 1.2 min (2026-10-13-desktop-public-formats-baseline-public-formats-svg.csv) - foreign cores own 0.14 mean, 0.77 peak; other 0.57 mean, 0.95 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 13:32 formats-png96: done in 1.1 min (2026-10-13-desktop-public-formats-baseline-public-formats-png96.csv) - foreign cores own 0.39 mean, 1.49 peak; other 0.08 mean, 0.56 peak (own l3 0-7,16-23; other l3 8-15,24-31)
- 2026-10-13 13:33 gallery: done in 0.3 min (2026-10-13-desktop-public-camera-baseline-public-gallery.csv) - foreign cores own 0.10 mean, 0.86 peak; other 0.41 mean, 0.98 peak (own l3 0-7,16-23; other l3 8-15,24-31)
