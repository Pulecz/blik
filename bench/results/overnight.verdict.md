# overnight - verdicts

2026-10-08 night: the repeat check, the 0.6.24 baseline on DP-1 (every viewer, every set), then headless parity chunks compared against their DP-1 twins. A FAILED repeat check marks every later number untrusted.

- 2026-10-09 01:10 rel-A: done in 3.7 min (2026-10-09-desktop-overnight-rel-A.csv)
- 2026-10-09 01:14 rel-B: done in 4.2 min (2026-10-09-desktop-overnight-rel-B.csv)
- 2026-10-09 01:28 rel-C: done in 13.7 min (2026-10-09-desktop-overnight-rel-C.csv)
- 2026-10-09 01:28 rel-AvB: FAIL - 3 flagged (rel-A vs rel-B)

```
A: 2026-10-09-desktop-overnight-rel-A.csv
B: 2026-10-09-desktop-overnight-rel-B.csv
threshold: max(5 %, 3 ms) for time metrics, 5 % otherwise; flagged only with n >= 5 both sides

n<5 blik_decode_ms     blik      first-run    A     82.1 (iqr    0.0, p95     82.1, n  1) B     71.0 (iqr    0.0, p95     71.0, n  1)    -11.1  -13.5 %
     blik_decode_ms     blik      warm         A     72.3 (iqr    1.1, p95     73.7, n 15) B     72.4 (iqr    1.1, p95     73.5, n 15)     +0.1   +0.1 %
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %
n<5 blik_t_app_new     blik      first-run    A    147.0 (iqr    0.0, p95    147.0, n  1) B    161.0 (iqr    0.0, p95    161.0, n  1)    +14.0   +9.5 %
     blik_t_app_new     blik      warm         A    110.0 (iqr   45.0, p95    164.0, n 15) B    112.0 (iqr   54.0, p95    168.0, n 15)     +2.0   +1.8 %
n<5 blik_t_first_frame blik      first-run    A    170.0 (iqr    0.0, p95    170.0, n  1) B    183.0 (iqr    0.0, p95    183.0, n  1)    +13.0   +7.6 %
     blik_t_first_frame blik      warm         A    130.0 (iqr   53.0, p95    199.0, n 15) B    130.0 (iqr   73.0, p95    207.0, n 15)     +0.0   +0.0 %
n<5 blik_upload_ms     blik      first-run    A      8.1 (iqr    0.0, p95      8.1, n  1) B      9.0 (iqr    0.0, p95      9.0, n  1)     +0.9  +11.1 %
     blik_upload_ms     blik      warm         A      8.5 (iqr    0.4, p95      9.5, n 15) B      8.7 (iqr    0.5, p95      9.6, n 15)     +0.2   +2.4 %
n<5 idle_cpu           blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           blik      warm         A   4104.0 (iqr    0.0, p95   4104.0, n  3) B   4104.0 (iqr    0.0, p95   4104.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_rss           blik      warm         A 292760.0 (iqr 1672.0, p95 294072.0, n  3) B 294220.0 (iqr 1540.0, p95 294316.0, n  3)  +1460.0   +0.5 %
n<5 idle_rss           qview     warm         A 427648.0 (iqr 18860.0, p95 446464.0, n  3) B 446128.0 (iqr 18844.0, p95 446484.0, n  3)  +18480.0   +4.3 %
n<5 idle_rss           swayimg   warm         A 194756.0 (iqr   96.0, p95 194804.0, n  3) B 194720.0 (iqr  240.0, p95 194736.0, n  3)    -36.0   -0.0 %
n<5 idle_vram          blik      warm         A 136772.0 (iqr 3944.0, p95 140716.0, n  3) B 140716.0 (iqr 3944.0, p95 140716.0, n  3)  +3944.0   +2.9 %
n<5 idle_vram          qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_vram          swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
     idle_vram_dev_delta blik      warm         A  68408.0 (iqr 136816.0, p95 140760.0, n  6) B  68408.0 (iqr 140760.0, p95 140760.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta qview     warm         A  21126.0 (iqr 42228.0, p95  42240.0, n  6) B  21126.0 (iqr 42228.0, p95  42240.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta swayimg   warm         A  -2096.0 (iqr 4168.0, p95    -12.0, n  6) B  -2096.0 (iqr 4168.0, p95    -12.0, n  6)     +0.0   -0.0 %
n<5 next_t_image       blik      first-run    A     22.8 (iqr    0.0, p95     22.8, n  1) B     22.8 (iqr    0.0, p95     22.8, n  1)     +0.0   +0.0 %
     next_t_image       blik      warm         A     26.6 (iqr    5.7, p95     31.3, n 15) B     28.4 (iqr    6.5, p95     30.6, n 15)     +1.8   +6.8 %
n<5 next_t_image       qview     first-run    A     33.6 (iqr    0.0, p95     33.6, n  1) B     31.2 (iqr    0.0, p95     31.2, n  1)     -2.4   -7.1 %
     next_t_image       qview     warm         A     31.2 (iqr    3.9, p95     34.3, n 15) B     31.3 (iqr    2.9, p95     35.4, n 15)     +0.1   +0.3 %
n<5 next_t_image       swayimg   first-run    A     45.4 (iqr    0.0, p95     45.4, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -8.4  -18.5 %
FLAG next_t_image       swayimg   warm         A     44.1 (iqr    7.1, p95     49.1, n 15) B     38.0 (iqr    6.2, p95     49.7, n 15)     -6.1  -13.8 %
n<5 open_ncc_fit       blik      first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       blik      warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      0.9 (iqr    0.0, p95      0.9, n 15)     +0.0   +0.0 %
n<5 open_ncc_fit       qview     first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       qview     warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      0.9 (iqr    0.0, p95      0.9, n 15)     +0.0   +0.0 %
n<5 open_ncc_fit       swayimg   first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       swayimg   warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      0.9 (iqr    0.0, p95      0.9, n 15)     +0.0   +0.0 %
n<5 open_t_change      blik      first-run    A    199.7 (iqr    0.0, p95    199.7, n  1) B    205.6 (iqr    0.0, p95    205.6, n  1)     +5.9   +3.0 %
     open_t_change      blik      warm         A    158.7 (iqr   61.5, p95    224.9, n 15) B    153.5 (iqr   75.4, p95    233.7, n 15)     -5.2   -3.3 %
n<5 open_t_change      qview     first-run    A     62.5 (iqr    0.0, p95     62.5, n  1) B     51.0 (iqr    0.0, p95     51.0, n  1)    -11.5  -18.4 %
     open_t_change      qview     warm         A     56.3 (iqr    4.3, p95     61.7, n 15) B     53.7 (iqr    4.9, p95     69.6, n 15)     -2.6   -4.6 %
n<5 open_t_change      swayimg   first-run    A    158.1 (iqr    0.0, p95    158.1, n  1) B    143.2 (iqr    0.0, p95    143.2, n  1)    -14.9   -9.4 %
     open_t_change      swayimg   warm         A    148.0 (iqr    8.4, p95    158.7, n 15) B    147.0 (iqr    5.8, p95    160.2, n 15)     -1.0   -0.7 %
n<5 open_t_image       blik      first-run    A    271.3 (iqr    0.0, p95    271.3, n  1) B    265.3 (iqr    0.0, p95    265.3, n  1)     -6.0   -2.2 %
     open_t_image       blik      warm         A    221.6 (iqr   51.1, p95    274.6, n 15) B    219.0 (iqr   63.7, p95    286.5, n 15)     -2.6   -1.2 %
n<5 open_t_image       qview     first-run    A    126.2 (iqr    0.0, p95    126.2, n  1) B    112.4 (iqr    0.0, p95    112.4, n  1)    -13.8  -10.9 %
FLAG open_t_image       qview     warm         A    123.0 (iqr    6.0, p95    124.3, n 15) B    115.8 (iqr   11.3, p95    134.6, n 15)     -7.2   -5.9 %
n<5 open_t_image       swayimg   first-run    A    167.0 (iqr    0.0, p95    167.0, n  1) B    151.7 (iqr    0.0, p95    151.7, n  1)    -15.3   -9.2 %
     open_t_image       swayimg   warm         A    156.6 (iqr    9.2, p95    167.5, n 15) B    156.1 (iqr    5.3, p95    170.7, n 15)     -0.5   -0.3 %
n<5 open_t_map         blik      first-run    A    182.8 (iqr    0.0, p95    182.8, n  1) B    197.1 (iqr    0.0, p95    197.1, n  1)    +14.3   +7.8 %
     open_t_map         blik      warm         A    143.1 (iqr   52.9, p95    213.7, n 15) B    143.7 (iqr   73.1, p95    228.4, n 15)     +0.6   +0.4 %
n<5 open_t_map         qview     first-run    A     47.3 (iqr    0.0, p95     47.3, n  1) B     39.6 (iqr    0.0, p95     39.6, n  1)     -7.7  -16.3 %
FLAG open_t_map         qview     warm         A     48.5 (iqr   11.7, p95     57.4, n 15) B     44.4 (iqr   13.7, p95     69.4, n 15)     -4.1   -8.5 %
n<5 open_t_map         swayimg   first-run    A    128.0 (iqr    0.0, p95    128.0, n  1) B    114.6 (iqr    0.0, p95    114.6, n  1)    -13.4  -10.5 %
     open_t_map         swayimg   warm         A    119.5 (iqr    7.3, p95    128.7, n 15) B    119.4 (iqr    6.9, p95    126.7, n 15)     -0.1   -0.1 %
n<5 probe_delta_internal blik      first-run    A     28.2 (iqr    0.0, p95     28.2, n  1) B     19.4 (iqr    0.0, p95     19.4, n  1)     -8.8  -31.2 %
     probe_delta_internal blik      warm         A     23.8 (iqr    2.8, p95     28.6, n 15) B     24.1 (iqr    1.2, p95     32.0, n 15)     +0.3   +1.3 %

controls (qview, swayimg):
  control drift idle_vram_dev_delta: +0.0 %, -0.0 %
  control drift next_t_image: +0.3 %, -13.8 %
  control drift open_ncc_fit: +0.0 %, +0.0 %
  control drift open_t_change: -4.6 %, -0.7 %
  control drift open_t_image: -5.9 %, -0.3 %
  control drift open_t_map: -8.5 %, -0.1 %

rig differences (manifests):
  none

3 flagged -> FAIL
```

- 2026-10-09 01:28 rel-AvC: FAIL - 7 flagged (rel-A vs rel-C)

```
A: 2026-10-09-desktop-overnight-rel-A.csv
B: 2026-10-09-desktop-overnight-rel-C.csv
threshold: max(5 %, 3 ms) for time metrics, 5 % otherwise; flagged only with n >= 5 both sides

n<5 blik_decode_ms     blik      first-run    A     82.1 (iqr    0.0, p95     82.1, n  1) B     71.8 (iqr    0.0, p95     71.8, n  1)    -10.3  -12.5 %
     blik_decode_ms     blik      warm         A     72.3 (iqr    1.1, p95     73.7, n 15) B     72.2 (iqr    0.6, p95     73.2, n 15)     -0.1   -0.1 %
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %
n<5 blik_t_app_new     blik      first-run    A    147.0 (iqr    0.0, p95    147.0, n  1) B    195.0 (iqr    0.0, p95    195.0, n  1)    +48.0  +32.7 %
FLAG blik_t_app_new     blik      warm         A    110.0 (iqr   45.0, p95    164.0, n 15) B    156.0 (iqr   45.0, p95    170.0, n 15)    +46.0  +41.8 %
n<5 blik_t_first_frame blik      first-run    A    170.0 (iqr    0.0, p95    170.0, n  1) B    220.0 (iqr    0.0, p95    220.0, n  1)    +50.0  +29.4 %
FLAG blik_t_first_frame blik      warm         A    130.0 (iqr   53.0, p95    199.0, n 15) B    187.0 (iqr   46.0, p95    204.0, n 15)    +57.0  +43.8 %
n<5 blik_upload_ms     blik      first-run    A      8.1 (iqr    0.0, p95      8.1, n  1) B      8.6 (iqr    0.0, p95      8.6, n  1)     +0.5   +6.2 %
     blik_upload_ms     blik      warm         A      8.5 (iqr    0.4, p95      9.5, n 15) B      9.0 (iqr    0.7, p95     10.1, n 15)     +0.5   +5.9 %
n<5 idle_cpu           blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           blik      warm         A   4104.0 (iqr    0.0, p95   4104.0, n  3) B   4104.0 (iqr    0.0, p95   4104.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_rss           blik      warm         A 292760.0 (iqr 1672.0, p95 294072.0, n  3) B 294320.0 (iqr 1424.0, p95 294344.0, n  3)  +1560.0   +0.5 %
n<5 idle_rss           qview     warm         A 427648.0 (iqr 18860.0, p95 446464.0, n  3) B 427656.0 (iqr 18888.0, p95 446476.0, n  3)     +8.0   +0.0 %
n<5 idle_rss           swayimg   warm         A 194756.0 (iqr   96.0, p95 194804.0, n  3) B 194508.0 (iqr  720.0, p95 194848.0, n  3)   -248.0   -0.1 %
n<5 idle_vram          blik      warm         A 136772.0 (iqr 3944.0, p95 140716.0, n  3) B 140716.0 (iqr 3944.0, p95 140716.0, n  3)  +3944.0   +2.9 %
n<5 idle_vram          qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_vram          swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
     idle_vram_dev_delta blik      warm         A  68408.0 (iqr 136816.0, p95 140760.0, n  6) B  68408.0 (iqr 140760.0, p95 140760.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta qview     warm         A  21126.0 (iqr 42228.0, p95  42240.0, n  6) B  21126.0 (iqr 42228.0, p95  42240.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta swayimg   warm         A  -2096.0 (iqr 4168.0, p95    -12.0, n  6) B  -2096.0 (iqr 4168.0, p95    -12.0, n  6)     +0.0   -0.0 %
n<5 next_t_image       blik      first-run    A     22.8 (iqr    0.0, p95     22.8, n  1) B     22.9 (iqr    0.0, p95     22.9, n  1)     +0.1   +0.4 %
FLAG next_t_image       blik      warm         A     26.6 (iqr    5.7, p95     31.3, n 15) B     31.8 (iqr   11.2, p95     34.8, n 15)     +5.2  +19.5 %
n<5 next_t_image       qview     first-run    A     33.6 (iqr    0.0, p95     33.6, n  1) B     39.5 (iqr    0.0, p95     39.5, n  1)     +5.9  +17.6 %
     next_t_image       qview     warm         A     31.2 (iqr    3.9, p95     34.3, n 15) B     32.7 (iqr    3.7, p95     34.9, n 15)     +1.5   +4.8 %
n<5 next_t_image       swayimg   first-run    A     45.4 (iqr    0.0, p95     45.4, n  1) B     37.1 (iqr    0.0, p95     37.1, n  1)     -8.3  -18.3 %
     next_t_image       swayimg   warm         A     44.1 (iqr    7.1, p95     49.1, n 15) B     44.1 (iqr    7.9, p95     48.4, n 15)     +0.0   +0.0 %
n<5 open_ncc_fit       blik      first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       blik      warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      0.9 (iqr    0.0, p95      0.9, n 15)     +0.0   +0.0 %
n<5 open_ncc_fit       qview     first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       qview     warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      0.9 (iqr    0.0, p95      0.9, n 15)     +0.0   +0.0 %
n<5 open_ncc_fit       swayimg   first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       swayimg   warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      0.9 (iqr    0.0, p95      0.9, n 15)     +0.0   +0.0 %
n<5 open_t_change      blik      first-run    A    199.7 (iqr    0.0, p95    199.7, n  1) B    241.7 (iqr    0.0, p95    241.7, n  1)    +42.0  +21.0 %
FLAG open_t_change      blik      warm         A    158.7 (iqr   61.5, p95    224.9, n 15) B    211.7 (iqr   44.7, p95    235.2, n 15)    +53.0  +33.4 %
n<5 open_t_change      qview     first-run    A     62.5 (iqr    0.0, p95     62.5, n  1) B     55.9 (iqr    0.0, p95     55.9, n  1)     -6.6  -10.6 %
     open_t_change      qview     warm         A     56.3 (iqr    4.3, p95     61.7, n 15) B     54.2 (iqr    3.6, p95     59.2, n 15)     -2.1   -3.7 %
n<5 open_t_change      swayimg   first-run    A    158.1 (iqr    0.0, p95    158.1, n  1) B    142.4 (iqr    0.0, p95    142.4, n  1)    -15.7   -9.9 %
     open_t_change      swayimg   warm         A    148.0 (iqr    8.4, p95    158.7, n 15) B    149.9 (iqr    4.5, p95    159.3, n 15)     +1.9   +1.3 %
n<5 open_t_image       blik      first-run    A    271.3 (iqr    0.0, p95    271.3, n  1) B    304.6 (iqr    0.0, p95    304.6, n  1)    +33.3  +12.3 %
FLAG open_t_image       blik      warm         A    221.6 (iqr   51.1, p95    274.6, n 15) B    273.8 (iqr   50.6, p95    286.1, n 15)    +52.2  +23.6 %
n<5 open_t_image       qview     first-run    A    126.2 (iqr    0.0, p95    126.2, n  1) B    120.3 (iqr    0.0, p95    120.3, n  1)     -5.9   -4.7 %
     open_t_image       qview     warm         A    123.0 (iqr    6.0, p95    124.3, n 15) B    122.0 (iqr    8.0, p95    128.8, n 15)     -1.0   -0.8 %
n<5 open_t_image       swayimg   first-run    A    167.0 (iqr    0.0, p95    167.0, n  1) B    151.0 (iqr    0.0, p95    151.0, n  1)    -16.0   -9.6 %
     open_t_image       swayimg   warm         A    156.6 (iqr    9.2, p95    167.5, n 15) B    160.3 (iqr    4.5, p95    168.3, n 15)     +3.7   +2.4 %
n<5 open_t_map         blik      first-run    A    182.8 (iqr    0.0, p95    182.8, n  1) B    232.7 (iqr    0.0, p95    232.7, n  1)    +49.9  +27.3 %
FLAG open_t_map         blik      warm         A    143.1 (iqr   52.9, p95    213.7, n 15) B    201.3 (iqr   47.5, p95    218.7, n 15)    +58.2  +40.7 %
n<5 open_t_map         qview     first-run    A     47.3 (iqr    0.0, p95     47.3, n  1) B     57.5 (iqr    0.0, p95     57.5, n  1)    +10.2  +21.6 %
     open_t_map         qview     warm         A     48.5 (iqr   11.7, p95     57.4, n 15) B     47.2 (iqr    7.1, p95     55.1, n 15)     -1.3   -2.7 %
n<5 open_t_map         swayimg   first-run    A    128.0 (iqr    0.0, p95    128.0, n  1) B    113.8 (iqr    0.0, p95    113.8, n  1)    -14.2  -11.1 %
     open_t_map         swayimg   warm         A    119.5 (iqr    7.3, p95    128.7, n 15) B    122.6 (iqr    5.7, p95    129.3, n 15)     +3.1   +2.6 %
n<5 probe_delta_internal blik      first-run    A     28.2 (iqr    0.0, p95     28.2, n  1) B     23.4 (iqr    0.0, p95     23.4, n  1)     -4.8  -17.0 %
FLAG probe_delta_internal blik      warm         A     23.8 (iqr    2.8, p95     28.6, n 15) B     25.9 (iqr    2.3, p95     29.5, n 15)     +2.1   +8.8 %

controls (qview, swayimg):
  control drift idle_vram_dev_delta: +0.0 %, -0.0 %
  control drift next_t_image: +4.8 %, +0.0 %
  control drift open_ncc_fit: +0.0 %, +0.0 %
  control drift open_t_change: -3.7 %, +1.3 %
  control drift open_t_image: -0.8 %, +2.4 %
  control drift open_t_map: -2.7 %, +2.6 %

rig differences (manifests):
  none

7 flagged -> FAIL
```

- 2026-10-09 01:47 g80-warm: done in 18.9 min (2026-10-09-desktop-overnight-g80-warm.csv) - rel-AvB FAILED (3 flagged (rel-A vs rel-B)): numbers after it are not trusted until the noise is found; rel-AvC FAILED (7 flagged (rel-A vs rel-C)): numbers after it are not trusted until the noise is found
- 2026-10-09 02:03 g80-cold-idle: done in 15.7 min (2026-10-09-desktop-overnight-g80-cold-idle.csv) - rel-AvB FAILED (3 flagged (rel-A vs rel-B)): numbers after it are not trusted until the noise is found; rel-AvC FAILED (7 flagged (rel-A vs rel-C)): numbers after it are not trusted until the noise is found
- 2026-10-09 02:19 pics2: done in 16.6 min (2026-10-09-desktop-pics2-overnight-pics2.csv) - rel-AvB FAILED (3 flagged (rel-A vs rel-B)): numbers after it are not trusted until the noise is found; rel-AvC FAILED (7 flagged (rel-A vs rel-C)): numbers after it are not trusted until the noise is found
- 2026-10-09 02:28 jpeg-sizes: done in 8.8 min (2026-10-09-desktop-jpeg-sizes-overnight-jpeg-sizes.csv) - rel-AvB FAILED (3 flagged (rel-A vs rel-B)): numbers after it are not trusted until the noise is found; rel-AvC FAILED (7 flagged (rel-A vs rel-C)): numbers after it are not trusted until the noise is found
- 2026-10-09 02:32 jpeg-sizes-50-60: done in 4.1 min (2026-10-09-desktop-jpeg-sizes-overnight-jpeg-sizes-50-60.csv) - rel-AvB FAILED (3 flagged (rel-A vs rel-B)): numbers after it are not trusted until the noise is found; rel-AvC FAILED (7 flagged (rel-A vs rel-C)): numbers after it are not trusted until the noise is found
- 2026-10-09 02:37 jpeg-sizes-pano: done in 5.0 min (2026-10-09-desktop-jpeg-sizes-overnight-jpeg-sizes-pano.csv) - rel-AvB FAILED (3 flagged (rel-A vs rel-B)): numbers after it are not trusted until the noise is found; rel-AvC FAILED (7 flagged (rel-A vs rel-C)): numbers after it are not trusted until the noise is found
- 2026-10-09 02:40 formats-jpeg: done in 3.4 min (2026-10-09-desktop-formats-overnight-formats-jpeg.csv) - rel-AvB FAILED (3 flagged (rel-A vs rel-B)): numbers after it are not trusted until the noise is found; rel-AvC FAILED (7 flagged (rel-A vs rel-C)): numbers after it are not trusted until the noise is found
- 2026-10-09 02:42 formats-png8: done in 1.9 min (2026-10-09-desktop-formats-overnight-formats-png8.csv) - rel-AvB FAILED (3 flagged (rel-A vs rel-B)): numbers after it are not trusted until the noise is found; rel-AvC FAILED (7 flagged (rel-A vs rel-C)): numbers after it are not trusted until the noise is found
- 2026-10-09 02:45 formats-webp-lossless: done in 2.8 min (2026-10-09-desktop-formats-overnight-formats-webp-lossless.csv) - rel-AvB FAILED (3 flagged (rel-A vs rel-B)): numbers after it are not trusted until the noise is found; rel-AvC FAILED (7 flagged (rel-A vs rel-C)): numbers after it are not trusted until the noise is found
- 2026-10-09 02:54 formats-avif: done in 8.7 min (2026-10-09-desktop-formats-overnight-formats-avif.csv) - rel-AvB FAILED (3 flagged (rel-A vs rel-B)): numbers after it are not trusted until the noise is found; rel-AvC FAILED (7 flagged (rel-A vs rel-C)): numbers after it are not trusted until the noise is found
- 2026-10-09 03:01 formats-heic: done in 7.3 min (2026-10-09-desktop-formats-overnight-formats-heic.csv) - rel-AvB FAILED (3 flagged (rel-A vs rel-B)): numbers after it are not trusted until the noise is found; rel-AvC FAILED (7 flagged (rel-A vs rel-C)): numbers after it are not trusted until the noise is found
- 2026-10-09 03:08 formats-jxl: done in 7.3 min (2026-10-09-desktop-formats-overnight-formats-jxl.csv) - rel-AvB FAILED (3 flagged (rel-A vs rel-B)): numbers after it are not trusted until the noise is found; rel-AvC FAILED (7 flagged (rel-A vs rel-C)): numbers after it are not trusted until the noise is found
- 2026-10-09 03:11 formats-gif: done in 2.1 min (2026-10-09-desktop-formats-overnight-formats-gif.csv) - rel-AvB FAILED (3 flagged (rel-A vs rel-B)): numbers after it are not trusted until the noise is found; rel-AvC FAILED (7 flagged (rel-A vs rel-C)): numbers after it are not trusted until the noise is found
- 2026-10-09 03:18 formats-svg: done in 7.2 min (2026-10-09-desktop-formats-overnight-formats-svg.csv) - rel-AvB FAILED (3 flagged (rel-A vs rel-B)): numbers after it are not trusted until the noise is found; rel-AvC FAILED (7 flagged (rel-A vs rel-C)): numbers after it are not trusted until the noise is found
- 2026-10-09 03:21 formats-png96: done in 3.1 min (2026-10-09-desktop-formats-overnight-formats-png96.csv) - rel-AvB FAILED (3 flagged (rel-A vs rel-B)): numbers after it are not trusted until the noise is found; rel-AvC FAILED (7 flagged (rel-A vs rel-C)): numbers after it are not trusted until the noise is found
- 2026-10-09 03:23 gallery: done in 2.0 min (2026-10-09-desktop-overnight-gallery.csv) - rel-AvB FAILED (3 flagged (rel-A vs rel-B)): numbers after it are not trusted until the noise is found; rel-AvC FAILED (7 flagged (rel-A vs rel-C)): numbers after it are not trusted until the noise is found
- 2026-10-09 03:28 hl-rel-A: done in 4.7 min (2026-10-09-desktop-headless-overnight-hl-rel-A.csv) - rel-AvB FAILED (3 flagged (rel-A vs rel-B)): numbers after it are not trusted until the noise is found; rel-AvC FAILED (7 flagged (rel-A vs rel-C)): numbers after it are not trusted until the noise is found
- 2026-10-09 03:38 hl-g80-warm: done in 10.6 min (2026-10-09-desktop-headless-overnight-hl-g80-warm.csv) - rel-AvB FAILED (3 flagged (rel-A vs rel-B)): numbers after it are not trusted until the noise is found; rel-AvC FAILED (7 flagged (rel-A vs rel-C)): numbers after it are not trusted until the noise is found
- 2026-10-09 03:40 hl-gallery: done in 1.7 min (2026-10-09-desktop-headless-overnight-hl-gallery.csv) - rel-AvB FAILED (3 flagged (rel-A vs rel-B)): numbers after it are not trusted until the noise is found; rel-AvC FAILED (7 flagged (rel-A vs rel-C)): numbers after it are not trusted until the noise is found
- 2026-10-09 03:40 parity-rel: FAIL - 9 flagged (rel-A vs hl-rel-A)

```
A: 2026-10-09-desktop-overnight-rel-A.csv
B: 2026-10-09-desktop-headless-overnight-hl-rel-A.csv
threshold: max(5 %, 3 ms) for time metrics, 5 % otherwise; flagged only with n >= 5 both sides

n<5 blik_decode_ms     blik      first-run    A     82.1 (iqr    0.0, p95     82.1, n  1) B     72.6 (iqr    0.0, p95     72.6, n  1)     -9.5  -11.6 %
     blik_decode_ms     blik      warm         A     72.3 (iqr    1.1, p95     73.7, n 15) B     72.8 (iqr    1.1, p95     74.5, n 15)     +0.5   +0.7 %
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %
n<5 blik_t_app_new     blik      first-run    A    147.0 (iqr    0.0, p95    147.0, n  1) B    176.0 (iqr    0.0, p95    176.0, n  1)    +29.0  +19.7 %
     blik_t_app_new     blik      warm         A    110.0 (iqr   45.0, p95    164.0, n 15) B    111.0 (iqr    6.0, p95    116.0, n 15)     +1.0   +0.9 %
n<5 blik_t_first_frame blik      first-run    A    170.0 (iqr    0.0, p95    170.0, n  1) B    210.0 (iqr    0.0, p95    210.0, n  1)    +40.0  +23.5 %
     blik_t_first_frame blik      warm         A    130.0 (iqr   53.0, p95    199.0, n 15) B    135.0 (iqr    5.0, p95    140.0, n 15)     +5.0   +3.8 %
n<5 blik_upload_ms     blik      first-run    A      8.1 (iqr    0.0, p95      8.1, n  1) B      8.9 (iqr    0.0, p95      8.9, n  1)     +0.8   +9.9 %
     blik_upload_ms     blik      warm         A      8.5 (iqr    0.4, p95      9.5, n 15) B      9.1 (iqr    0.5, p95     10.2, n 15)     +0.6   +7.1 %
n<5 idle_cpu           blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           blik      warm         A   4104.0 (iqr    0.0, p95   4104.0, n  3) B   4104.0 (iqr    0.0, p95   4104.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_rss           blik      warm         A 292760.0 (iqr 1672.0, p95 294072.0, n  3) B 297708.0 (iqr 1708.0, p95 298880.0, n  3)  +4948.0   +1.7 %
n<5 idle_rss           qview     warm         A 427648.0 (iqr 18860.0, p95 446464.0, n  3) B 429124.0 (iqr  248.0, p95 429276.0, n  3)  +1476.0   +0.3 %
n<5 idle_rss           swayimg   warm         A 194756.0 (iqr   96.0, p95 194804.0, n  3) B 220396.0 (iqr  432.0, p95 220740.0, n  3)  +25640.0  +13.2 %
n<5 idle_vram          blik      warm         A 136772.0 (iqr 3944.0, p95 140716.0, n  3) B 143692.0 (iqr 3940.0, p95 147632.0, n  3)  +6920.0   +5.1 %
n<5 idle_vram          qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_vram          swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
FLAG idle_vram_dev_delta blik      warm         A  68408.0 (iqr 136816.0, p95 140760.0, n  6) B  61476.0 (iqr 122964.0, p95 126896.0, n  6)  -6932.0  -10.1 %
FLAG idle_vram_dev_delta qview     warm         A  21126.0 (iqr 42228.0, p95  42240.0, n  6) B  11598.0 (iqr 23204.0, p95  23208.0, n  6)  -9528.0  -45.1 %
FLAG idle_vram_dev_delta swayimg   warm         A  -2096.0 (iqr 4168.0, p95    -12.0, n  6) B -11598.0 (iqr 23196.0, p95      0.0, n  6)  -9502.0 +453.3 %
n<5 next_t_image       blik      first-run    A     22.8 (iqr    0.0, p95     22.8, n  1) B     22.5 (iqr    0.0, p95     22.5, n  1)     -0.3   -1.3 %
FLAG next_t_image       blik      warm         A     26.6 (iqr    5.7, p95     31.3, n 15) B     22.7 (iqr    1.2, p95     26.9, n 15)     -3.9  -14.7 %
n<5 next_t_image       qview     first-run    A     33.6 (iqr    0.0, p95     33.6, n  1) B     30.8 (iqr    0.0, p95     30.8, n  1)     -2.8   -8.3 %
     next_t_image       qview     warm         A     31.2 (iqr    3.9, p95     34.3, n 15) B     30.5 (iqr    3.7, p95     31.7, n 15)     -0.7   -2.2 %
n<5 next_t_image       swayimg   first-run    A     45.4 (iqr    0.0, p95     45.4, n  1) B     42.6 (iqr    0.0, p95     42.6, n  1)     -2.8   -6.2 %
     next_t_image       swayimg   warm         A     44.1 (iqr    7.1, p95     49.1, n 15) B     41.4 (iqr    2.9, p95     45.2, n 15)     -2.7   -6.1 %
n<5 open_ncc_fit       blik      first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
FLAG open_ncc_fit       blik      warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.1  +11.1 %
n<5 open_ncc_fit       qview     first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
FLAG open_ncc_fit       qview     warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.1  +11.1 %
n<5 open_ncc_fit       swayimg   first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
FLAG open_ncc_fit       swayimg   warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      1.0 (iqr    0.0, p95      1.0, n 15)     +0.1  +11.1 %
n<5 open_t_change      blik      first-run    A    199.7 (iqr    0.0, p95    199.7, n  1) B    249.2 (iqr    0.0, p95    249.2, n  1)    +49.5  +24.8 %
FLAG open_t_change      blik      warm         A    158.7 (iqr   61.5, p95    224.9, n 15) B    169.7 (iqr    5.6, p95    177.2, n 15)    +11.0   +6.9 %
n<5 open_t_change      qview     first-run    A     62.5 (iqr    0.0, p95     62.5, n  1) B     46.9 (iqr    0.0, p95     46.9, n  1)    -15.6  -25.0 %
FLAG open_t_change      qview     warm         A     56.3 (iqr    4.3, p95     61.7, n 15) B     47.7 (iqr    4.9, p95     54.0, n 15)     -8.6  -15.3 %
n<5 open_t_change      swayimg   first-run    A    158.1 (iqr    0.0, p95    158.1, n  1) B    153.1 (iqr    0.0, p95    153.1, n  1)     -5.0   -3.2 %
     open_t_change      swayimg   warm         A    148.0 (iqr    8.4, p95    158.7, n 15) B    148.5 (iqr    5.4, p95    160.3, n 15)     +0.5   +0.3 %
n<5 open_t_image       blik      first-run    A    271.3 (iqr    0.0, p95    271.3, n  1) B    290.5 (iqr    0.0, p95    290.5, n  1)    +19.2   +7.1 %
     open_t_image       blik      warm         A    221.6 (iqr   51.1, p95    274.6, n 15) B    223.5 (iqr    4.5, p95    227.3, n 15)     +1.9   +0.9 %
n<5 open_t_image       qview     first-run    A    126.2 (iqr    0.0, p95    126.2, n  1) B    119.0 (iqr    0.0, p95    119.0, n  1)     -7.2   -5.7 %
     open_t_image       qview     warm         A    123.0 (iqr    6.0, p95    124.3, n 15) B    118.9 (iqr    6.0, p95    127.0, n 15)     -4.1   -3.3 %
n<5 open_t_image       swayimg   first-run    A    167.0 (iqr    0.0, p95    167.0, n  1) B    162.0 (iqr    0.0, p95    162.0, n  1)     -5.0   -3.0 %
     open_t_image       swayimg   warm         A    156.6 (iqr    9.2, p95    167.5, n 15) B    157.2 (iqr    4.7, p95    169.1, n 15)     +0.6   +0.4 %
n<5 open_t_map         blik      first-run    A    182.8 (iqr    0.0, p95    182.8, n  1) B    221.4 (iqr    0.0, p95    221.4, n  1)    +38.6  +21.1 %
     open_t_map         blik      warm         A    143.1 (iqr   52.9, p95    213.7, n 15) B    146.8 (iqr    5.8, p95    152.2, n 15)     +3.7   +2.6 %
n<5 open_t_map         qview     first-run    A     47.3 (iqr    0.0, p95     47.3, n  1) B     46.3 (iqr    0.0, p95     46.3, n  1)     -1.0   -2.1 %
     open_t_map         qview     warm         A     48.5 (iqr   11.7, p95     57.4, n 15) B     48.3 (iqr    4.7, p95     53.5, n 15)     -0.2   -0.4 %
n<5 open_t_map         swayimg   first-run    A    128.0 (iqr    0.0, p95    128.0, n  1) B    117.1 (iqr    0.0, p95    117.1, n  1)    -10.9   -8.5 %
     open_t_map         swayimg   warm         A    119.5 (iqr    7.3, p95    128.7, n 15) B    116.6 (iqr    4.5, p95    124.0, n 15)     -2.9   -2.4 %
n<5 probe_delta_internal blik      first-run    A     28.2 (iqr    0.0, p95     28.2, n  1) B     27.0 (iqr    0.0, p95     27.0, n  1)     -1.2   -4.3 %
     probe_delta_internal blik      warm         A     23.8 (iqr    2.8, p95     28.6, n 15) B     23.6 (iqr    3.3, p95     26.8, n 15)     -0.2   -0.8 %

controls (qview, swayimg):
  control drift idle_vram_dev_delta: -45.1 %, +453.3 %
  control drift next_t_image: -2.2 %, -6.1 %
  control drift open_ncc_fit: +11.1 %, +11.1 %
  control drift open_t_change: -15.3 %, +0.3 %
  control drift open_t_image: -3.3 %, +0.4 %
  control drift open_t_map: -0.4 %, -2.4 %

rig differences (manifests):
  graphics.open_windows.by_app_id.foot: 23  ->  -
  graphics.open_windows.by_app_id.another-program: 1  ->  -
  graphics.open_windows.count: 24  ->  0
  graphics.outputs: [{"name": "DP-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Philips Consumer Electronics Company 34M2C6500"}, {"name": "HDMI-A-1", "active": false, "mode": null, "scale": null, "adaptive_sync": null, "make_model": "HLT hotlotus2456"}]  ->  [{"name": "HEADLESS-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Unknown Unknown"}]
  rig.bench_kit: -  ->  0.1.2 (v0.1.0-3-g584c032)
  rig.kind: display  ->  headless
  rig.mode: -  ->  3440x1440@175Hz
  rig.render_node: -  ->  /dev/dri/renderD128
  rig.renderer: -  ->  gles2
  rig.reserved_top_bottom: -  ->  [0, 24]
  rig.swaysock: -  ->  /tmp/bench-kit-blik-1000/sway-ipc.1000.3037234.sock
  rig.wayland: -  ->  wayland-1
  rig.x11: -  ->  :1

9 flagged -> FAIL
```

- 2026-10-09 03:40 parity-g80: FAIL - 28 flagged (g80-warm vs hl-g80-warm)

```
A: 2026-10-09-desktop-overnight-g80-warm.csv
B: 2026-10-09-desktop-headless-overnight-hl-g80-warm.csv
threshold: max(5 %, 3 ms) for time metrics, 5 % otherwise; flagged only with n >= 5 both sides

n<5 blik_decode_ms     blik      first-run    A     72.1 (iqr    0.0, p95     72.1, n  1) B     71.7 (iqr    0.0, p95     71.7, n  1)     -0.4   -0.6 %
     blik_decode_ms     blik      warm         A     72.7 (iqr    0.8, p95     73.9, n 20) B     72.1 (iqr    1.1, p95     73.7, n  5)     -0.6   -0.8 %
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 20) B      0.0 (iqr    0.0, p95      0.0, n  5)     +0.0   +0.0 %
n<5 blik_t_app_new     blik      first-run    A    148.0 (iqr    0.0, p95    148.0, n  1) B    174.0 (iqr    0.0, p95    174.0, n  1)    +26.0  +17.6 %
FLAG blik_t_app_new     blik      warm         A    117.0 (iqr   58.0, p95    166.0, n 20) B    109.0 (iqr   13.0, p95    123.0, n  5)     -8.0   -6.8 %
n<5 blik_t_first_frame blik      first-run    A    172.0 (iqr    0.0, p95    172.0, n  1) B    206.0 (iqr    0.0, p95    206.0, n  1)    +34.0  +19.8 %
     blik_t_first_frame blik      warm         A    137.5 (iqr   73.0, p95    200.0, n 20) B    136.0 (iqr   20.0, p95    150.0, n  5)     -1.5   -1.1 %
n<5 blik_upload_ms     blik      first-run    A      8.4 (iqr    0.0, p95      8.4, n  1) B      9.1 (iqr    0.0, p95      9.1, n  1)     +0.7   +8.3 %
     blik_upload_ms     blik      warm         A      8.6 (iqr    0.5, p95      9.7, n 20) B      9.1 (iqr    1.2, p95     11.4, n  5)     +0.5   +5.2 %
  idle_cpu           blik      warm         only on side B
  idle_cpu           feh       warm         only on side B
  idle_cpu           geeqie    warm         only on side B
  idle_cpu           imv       warm         only on side B
  idle_cpu           loupe     warm         only on side B
  idle_cpu           nomacs    warm         only on side B
  idle_cpu           nsxiv     warm         only on side B
  idle_cpu           oculante  warm         only on side B
  idle_cpu           pqiv      warm         only on side B
  idle_cpu           qview     warm         only on side B
  idle_cpu           swayimg   warm         only on side B
  idle_cpu           xnviewmp  warm         only on side B
  idle_gtt           blik      warm         only on side B
  idle_gtt           feh       warm         only on side B
  idle_gtt           geeqie    warm         only on side B
  idle_gtt           imv       warm         only on side B
  idle_gtt           loupe     warm         only on side B
  idle_gtt           nomacs    warm         only on side B
  idle_gtt           nsxiv     warm         only on side B
  idle_gtt           oculante  warm         only on side B
  idle_gtt           pqiv      warm         only on side B
  idle_gtt           qview     warm         only on side B
  idle_gtt           swayimg   warm         only on side B
  idle_gtt           xnviewmp  warm         only on side B
  idle_rss           blik      warm         only on side B
  idle_rss           feh       warm         only on side B
  idle_rss           geeqie    warm         only on side B
  idle_rss           imv       warm         only on side B
  idle_rss           loupe     warm         only on side B
  idle_rss           nomacs    warm         only on side B
  idle_rss           nsxiv     warm         only on side B
  idle_rss           oculante  warm         only on side B
  idle_rss           pqiv      warm         only on side B
  idle_rss           qview     warm         only on side B
  idle_rss           swayimg   warm         only on side B
  idle_rss           xnviewmp  warm         only on side B
  idle_vram          blik      warm         only on side B
  idle_vram          feh       warm         only on side B
  idle_vram          geeqie    warm         only on side B
  idle_vram          imv       warm         only on side B
  idle_vram          loupe     warm         only on side B
  idle_vram          nomacs    warm         only on side B
  idle_vram          nsxiv     warm         only on side B
  idle_vram          oculante  warm         only on side B
  idle_vram          pqiv      warm         only on side B
  idle_vram          qview     warm         only on side B
  idle_vram          swayimg   warm         only on side B
  idle_vram          xnviewmp  warm         only on side B
  idle_vram_dev_delta blik      warm         only on side B
  idle_vram_dev_delta feh       warm         only on side B
  idle_vram_dev_delta geeqie    warm         only on side B
  idle_vram_dev_delta imv       warm         only on side B
  idle_vram_dev_delta loupe     warm         only on side B
  idle_vram_dev_delta nomacs    warm         only on side B
  idle_vram_dev_delta nsxiv     warm         only on side B
  idle_vram_dev_delta oculante  warm         only on side B
  idle_vram_dev_delta pqiv      warm         only on side B
  idle_vram_dev_delta qview     warm         only on side B
  idle_vram_dev_delta swayimg   warm         only on side B
  idle_vram_dev_delta xnviewmp  warm         only on side B
n<5 next_t_image       blik      first-run    A     31.2 (iqr    0.0, p95     31.2, n  1) B     20.5 (iqr    0.0, p95     20.5, n  1)    -10.7  -34.3 %
FLAG next_t_image       blik      warm         A     28.8 (iqr    9.2, p95     33.8, n 20) B     22.3 (iqr    0.4, p95     25.8, n  5)     -6.4  -22.4 %
n<5 next_t_image       feh       warm         A    145.5 (iqr    6.8, p95    148.9, n 14) B    143.2 (iqr    6.8, p95    145.7, n  3)     -2.3   -1.6 %
n<5 next_t_image       geeqie    first-run    A    151.1 (iqr    0.0, p95    151.1, n  1) B    154.6 (iqr    0.0, p95    154.6, n  1)     +3.5   +2.3 %
FLAG next_t_image       geeqie    warm         A    159.0 (iqr   16.6, p95    180.1, n 20) B    147.1 (iqr    5.5, p95    155.1, n  5)    -11.9   -7.5 %
n<5 next_t_image       imv       first-run    A     71.2 (iqr    0.0, p95     71.2, n  1) B     74.2 (iqr    0.0, p95     74.2, n  1)     +3.0   +4.2 %
     next_t_image       imv       warm         A     75.5 (iqr    7.2, p95     78.8, n 20) B     73.2 (iqr    6.2, p95     75.6, n  5)     -2.2   -3.0 %
n<5 next_t_image       loupe     first-run    A     30.7 (iqr    0.0, p95     30.7, n  1) B     30.4 (iqr    0.0, p95     30.4, n  1)     -0.3   -1.0 %
     next_t_image       loupe     warm         A     32.6 (iqr    7.2, p95     38.9, n 20) B     33.7 (iqr    4.6, p95     35.7, n  5)     +1.1   +3.4 %
n<5 next_t_image       nomacs    first-run    A     43.4 (iqr    0.0, p95     43.4, n  1) B     38.7 (iqr    0.0, p95     38.7, n  1)     -4.7  -10.8 %
FLAG next_t_image       nomacs    warm         A     38.6 (iqr    5.6, p95     45.7, n 20) B     41.9 (iqr    0.2, p95     43.2, n  5)     +3.2   +8.4 %
  next_t_image       nsxiv     first-run    only on side A
n<5 next_t_image       nsxiv     warm         A    104.2 (iqr    6.3, p95    113.5, n 16) B    102.3 (iqr    5.1, p95    111.2, n  4)     -1.9   -1.8 %
n<5 next_t_image       oculante  first-run    A    100.7 (iqr    0.0, p95    100.7, n  1) B     88.3 (iqr    0.0, p95     88.3, n  1)    -12.4  -12.3 %
     next_t_image       oculante  warm         A     91.1 (iqr    4.6, p95    100.7, n 20) B     89.0 (iqr    7.7, p95     98.0, n  5)     -2.1   -2.3 %
  next_t_image       pqiv      first-run    only on side A
  next_t_image       pqiv      warm         only on side A
n<5 next_t_image       qview     first-run    A     26.4 (iqr    0.0, p95     26.4, n  1) B     37.2 (iqr    0.0, p95     37.2, n  1)    +10.8  +40.9 %
     next_t_image       qview     warm         A     31.2 (iqr    6.7, p95     37.0, n 20) B     33.7 (iqr    4.3, p95     36.0, n  5)     +2.5   +8.0 %
n<5 next_t_image       swayimg   first-run    A     47.8 (iqr    0.0, p95     47.8, n  1) B     39.4 (iqr    0.0, p95     39.4, n  1)     -8.4  -17.6 %
     next_t_image       swayimg   warm         A     43.9 (iqr    9.7, p95     52.5, n 20) B     45.5 (iqr    2.2, p95     48.1, n  5)     +1.6   +3.6 %
n<5 next_t_image       xnviewmp  first-run    A     99.6 (iqr    0.0, p95     99.6, n  1) B     95.5 (iqr    0.0, p95     95.5, n  1)     -4.1   -4.1 %
FLAG next_t_image       xnviewmp  warm         A     98.3 (iqr    6.3, p95    103.9, n 20) B     90.7 (iqr    8.5, p95     99.6, n  5)     -7.6   -7.7 %
n<5 open_ncc_fit       blik      first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
FLAG open_ncc_fit       blik      warm         A      0.9 (iqr    0.0, p95      0.9, n 20) B      1.0 (iqr    0.0, p95      1.0, n  5)     +0.1  +11.1 %
n<5 open_ncc_fit       feh       warm         A      0.1 (iqr    0.0, p95      0.1, n 14) B     -0.0 (iqr    0.0, p95     -0.0, n  3)     -0.1 -100.0 %
n<5 open_ncc_fit       geeqie    first-run    A      0.4 (iqr    0.0, p95      0.4, n  1) B      0.4 (iqr    0.0, p95      0.4, n  1)     +0.0   +0.0 %
     open_ncc_fit       geeqie    warm         A      0.4 (iqr    0.0, p95      0.4, n 20) B      0.4 (iqr    0.0, p95      0.4, n  5)     +0.0   +0.0 %
n<5 open_ncc_fit       imv       first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
FLAG open_ncc_fit       imv       warm         A      0.9 (iqr    0.0, p95      0.9, n 20) B      1.0 (iqr    0.0, p95      1.0, n  5)     +0.1  +11.1 %
n<5 open_ncc_fit       loupe     first-run    A      0.5 (iqr    0.0, p95      0.5, n  1) B      0.8 (iqr    0.0, p95      0.8, n  1)     +0.3  +60.0 %
FLAG open_ncc_fit       loupe     warm         A      0.5 (iqr    0.0, p95      0.5, n 20) B      0.8 (iqr    0.0, p95      0.8, n  5)     +0.3  +60.0 %
n<5 open_ncc_fit       nomacs    first-run    A      0.4 (iqr    0.0, p95      0.4, n  1) B      0.7 (iqr    0.0, p95      0.7, n  1)     +0.3  +75.0 %
FLAG open_ncc_fit       nomacs    warm         A      0.4 (iqr    0.0, p95      0.4, n 20) B      0.7 (iqr    0.0, p95      0.7, n  5)     +0.3  +75.0 %
  open_ncc_fit       nsxiv     first-run    only on side A
n<5 open_ncc_fit       nsxiv     warm         A      0.7 (iqr    0.0, p95      0.7, n 16) B      0.3 (iqr    0.0, p95      0.3, n  4)     -0.4  -57.1 %
n<5 open_ncc_fit       oculante  first-run    A      0.6 (iqr    0.0, p95      0.6, n  1) B      0.8 (iqr    0.0, p95      0.8, n  1)     +0.2  +33.3 %
FLAG open_ncc_fit       oculante  warm         A      0.6 (iqr    0.0, p95      0.6, n 20) B      0.8 (iqr    0.0, p95      0.8, n  5)     +0.2  +33.3 %
n<5 open_ncc_fit       pqiv      first-run    A      0.3 (iqr    0.0, p95      0.3, n  1) B      0.4 (iqr    0.0, p95      0.4, n  1)     +0.1  +33.3 %
n<5 open_ncc_fit       pqiv      warm         A      0.3 (iqr    0.0, p95      0.3, n 14) B      0.4 (iqr    0.0, p95      0.4, n  4)     +0.1  +33.3 %
n<5 open_ncc_fit       qview     first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
FLAG open_ncc_fit       qview     warm         A      0.9 (iqr    0.0, p95      0.9, n 20) B      1.0 (iqr    0.0, p95      1.0, n  5)     +0.1  +11.1 %
n<5 open_ncc_fit       swayimg   first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
FLAG open_ncc_fit       swayimg   warm         A      0.9 (iqr    0.0, p95      0.9, n 20) B      1.0 (iqr    0.0, p95      1.0, n  5)     +0.1  +11.1 %
n<5 open_ncc_fit       xnviewmp  first-run    A      0.7 (iqr    0.0, p95      0.7, n  1) B      0.7 (iqr    0.0, p95      0.7, n  1)     +0.0   +0.0 %
     open_ncc_fit       xnviewmp  warm         A      0.7 (iqr    0.0, p95      0.7, n 20) B      0.7 (iqr    0.0, p95      0.7, n  5)     +0.0   +0.0 %
n<5 open_t_change      blik      first-run    A    194.6 (iqr    0.0, p95    194.6, n  1) B    243.2 (iqr    0.0, p95    243.2, n  1)    +48.6  +25.0 %
FLAG open_t_change      blik      warm         A    187.4 (iqr   78.9, p95    234.0, n 20) B    171.9 (iqr   35.2, p95    185.6, n  5)    -15.5   -8.3 %
n<5 open_t_change      feh       warm         A    115.1 (iqr    1.8, p95    118.7, n 14) B    115.7 (iqr   46.5, p95    161.8, n  3)     +0.6   +0.5 %
n<5 open_t_change      geeqie    first-run    A    382.2 (iqr    0.0, p95    382.2, n  1) B    490.2 (iqr    0.0, p95    490.2, n  1)   +108.0  +28.3 %
FLAG open_t_change      geeqie    warm         A    409.1 (iqr   43.3, p95    451.8, n 20) B    461.5 (iqr   35.9, p95    501.6, n  5)    +52.4  +12.8 %
n<5 open_t_change      imv       first-run    A     83.7 (iqr    0.0, p95     83.7, n  1) B    107.9 (iqr    0.0, p95    107.9, n  1)    +24.2  +28.9 %
FLAG open_t_change      imv       warm         A     73.0 (iqr    3.2, p95     79.3, n 20) B    110.1 (iqr    2.6, p95    114.1, n  5)    +37.1  +50.8 %
n<5 open_t_change      loupe     first-run    A    194.7 (iqr    0.0, p95    194.7, n  1) B    202.6 (iqr    0.0, p95    202.6, n  1)     +7.9   +4.1 %
     open_t_change      loupe     warm         A    205.3 (iqr   22.3, p95    222.3, n 20) B    206.1 (iqr    5.2, p95    216.8, n  5)     +0.8   +0.4 %
n<5 open_t_change      nomacs    first-run    A     97.3 (iqr    0.0, p95     97.3, n  1) B     95.5 (iqr    0.0, p95     95.5, n  1)     -1.8   -1.8 %
FLAG open_t_change      nomacs    warm         A     92.0 (iqr    5.0, p95     98.7, n 20) B    100.7 (iqr   10.3, p95    103.3, n  5)     +8.8   +9.5 %
  open_t_change      nsxiv     first-run    only on side A
n<5 open_t_change      nsxiv     warm         A     80.9 (iqr    5.3, p95     88.4, n 16) B     83.5 (iqr    0.6, p95     84.6, n  4)     +2.6   +3.2 %
n<5 open_t_change      oculante  first-run    A     77.5 (iqr    0.0, p95     77.5, n  1) B     81.7 (iqr    0.0, p95     81.7, n  1)     +4.2   +5.4 %
FLAG open_t_change      oculante  warm         A     82.4 (iqr    9.7, p95     88.4, n 20) B     76.3 (iqr    1.6, p95     82.4, n  5)     -6.1   -7.4 %
n<5 open_t_change      pqiv      first-run    A    230.3 (iqr    0.0, p95    230.3, n  1) B    297.9 (iqr    0.0, p95    297.9, n  1)    +67.6  +29.4 %
n<5 open_t_change      pqiv      warm         A    194.8 (iqr    8.0, p95    201.2, n 14) B    286.6 (iqr   65.5, p95    335.4, n  4)    +91.9  +47.2 %
n<5 open_t_change      qview     first-run    A     50.9 (iqr    0.0, p95     50.9, n  1) B     52.7 (iqr    0.0, p95     52.7, n  1)     +1.8   +3.5 %
FLAG open_t_change      qview     warm         A     53.8 (iqr    9.7, p95     63.0, n 20) B     50.2 (iqr    3.4, p95     60.6, n  5)     -3.6   -6.7 %
n<5 open_t_change      swayimg   first-run    A    155.6 (iqr    0.0, p95    155.6, n  1) B    152.0 (iqr    0.0, p95    152.0, n  1)     -3.6   -2.3 %
     open_t_change      swayimg   warm         A    148.2 (iqr    9.2, p95    158.5, n 20) B    150.4 (iqr    4.0, p95    175.5, n  5)     +2.2   +1.5 %
n<5 open_t_change      xnviewmp  first-run    A    189.8 (iqr    0.0, p95    189.8, n  1) B    189.7 (iqr    0.0, p95    189.7, n  1)     -0.1   -0.1 %
     open_t_change      xnviewmp  warm         A    188.8 (iqr    5.8, p95    198.4, n 20) B    186.9 (iqr    6.3, p95    191.9, n  5)     -1.8   -1.0 %
n<5 open_t_image       blik      first-run    A    258.7 (iqr    0.0, p95    258.7, n  1) B    286.0 (iqr    0.0, p95    286.0, n  1)    +27.3  +10.6 %
FLAG open_t_image       blik      warm         A    254.7 (iqr   66.9, p95    281.5, n 20) B    224.1 (iqr   15.3, p95    239.0, n  5)    -30.6  -12.0 %
n<5 open_t_image       feh       warm         A    127.5 (iqr    4.3, p95    129.9, n 14) B    124.3 (iqr   46.8, p95    170.8, n  3)     -3.2   -2.5 %
n<5 open_t_image       geeqie    first-run    A    647.6 (iqr    0.0, p95    647.6, n  1) B    713.6 (iqr    0.0, p95    713.6, n  1)    +66.0  +10.2 %
FLAG open_t_image       geeqie    warm         A    652.5 (iqr   41.1, p95    695.2, n 20) B    697.1 (iqr   25.9, p95    724.9, n  5)    +44.6   +6.8 %
n<5 open_t_image       imv       first-run    A    137.6 (iqr    0.0, p95    137.6, n  1) B    116.3 (iqr    0.0, p95    116.3, n  1)    -21.3  -15.5 %
FLAG open_t_image       imv       warm         A    127.4 (iqr    5.2, p95    134.9, n 20) B    118.0 (iqr    3.0, p95    121.7, n  5)     -9.4   -7.4 %
n<5 open_t_image       loupe     first-run    A    248.4 (iqr    0.0, p95    248.4, n  1) B    254.0 (iqr    0.0, p95    254.0, n  1)     +5.6   +2.3 %
     open_t_image       loupe     warm         A    245.9 (iqr    9.5, p95    257.9, n 20) B    238.8 (iqr   16.0, p95    257.9, n  5)     -7.1   -2.9 %
n<5 open_t_image       nomacs    first-run    A    225.4 (iqr    0.0, p95    225.4, n  1) B    197.1 (iqr    0.0, p95    197.1, n  1)    -28.3  -12.6 %
FLAG open_t_image       nomacs    warm         A    219.1 (iqr   20.3, p95    227.3, n 20) B    199.2 (iqr   22.4, p95    225.8, n  5)    -19.9   -9.1 %
  open_t_image       nsxiv     first-run    only on side A
n<5 open_t_image       nsxiv     warm         A    128.6 (iqr    3.1, p95    136.9, n 16) B    128.3 (iqr    0.5, p95    130.4, n  4)     -0.2   -0.2 %
n<5 open_t_image       oculante  first-run    A    138.3 (iqr    0.0, p95    138.3, n  1) B    140.5 (iqr    0.0, p95    140.5, n  1)     +2.2   +1.6 %
FLAG open_t_image       oculante  warm         A    147.2 (iqr   10.2, p95    152.1, n 20) B    138.0 (iqr    8.4, p95    149.1, n  5)     -9.2   -6.2 %
n<5 open_t_image       pqiv      first-run    A    305.5 (iqr    0.0, p95    305.5, n  1) B    305.8 (iqr    0.0, p95    305.8, n  1)     +0.3   +0.1 %
n<5 open_t_image       pqiv      warm         A    263.1 (iqr   12.3, p95    269.6, n 14) B    294.6 (iqr   59.9, p95    340.5, n  4)    +31.4  +12.0 %
n<5 open_t_image       qview     first-run    A    114.6 (iqr    0.0, p95    114.6, n  1) B    134.0 (iqr    0.0, p95    134.0, n  1)    +19.4  +16.9 %
     open_t_image       qview     warm         A    117.6 (iqr   12.8, p95    129.0, n 20) B    117.8 (iqr    5.9, p95    125.8, n  5)     +0.2   +0.2 %
n<5 open_t_image       swayimg   first-run    A    164.5 (iqr    0.0, p95    164.5, n  1) B    160.9 (iqr    0.0, p95    160.9, n  1)     -3.6   -2.2 %
     open_t_image       swayimg   warm         A    156.6 (iqr    9.4, p95    167.6, n 20) B    159.0 (iqr    4.3, p95    183.6, n  5)     +2.4   +1.6 %
n<5 open_t_image       xnviewmp  first-run    A    204.1 (iqr    0.0, p95    204.1, n  1) B    200.9 (iqr    0.0, p95    200.9, n  1)     -3.2   -1.6 %
     open_t_image       xnviewmp  warm         A    200.4 (iqr    6.6, p95    208.9, n 20) B    199.4 (iqr    5.4, p95    202.7, n  5)     -1.0   -0.5 %
n<5 open_t_map         blik      first-run    A    186.0 (iqr    0.0, p95    186.0, n  1) B    216.9 (iqr    0.0, p95    216.9, n  1)    +30.9  +16.6 %
FLAG open_t_map         blik      warm         A    176.2 (iqr   73.7, p95    217.2, n 20) B    146.4 (iqr   31.5, p95    162.6, n  5)    -29.8  -16.9 %
n<5 open_t_map         feh       warm         A    117.2 (iqr    5.6, p95    123.4, n 14) B    115.3 (iqr   49.6, p95    161.0, n  3)     -1.9   -1.6 %
n<5 open_t_map         geeqie    first-run    A    372.4 (iqr    0.0, p95    372.4, n  1) B    464.6 (iqr    0.0, p95    464.6, n  1)    +92.2  +24.8 %
FLAG open_t_map         geeqie    warm         A    382.9 (iqr   44.1, p95    418.5, n 20) B    443.7 (iqr   29.5, p95    482.3, n  5)    +60.8  +15.9 %
n<5 open_t_map         imv       first-run    A     72.1 (iqr    0.0, p95     72.1, n  1) B     49.5 (iqr    0.0, p95     49.5, n  1)    -22.6  -31.3 %
FLAG open_t_map         imv       warm         A     62.2 (iqr    2.0, p95     69.5, n 20) B     52.8 (iqr    5.6, p95     58.4, n  5)     -9.5  -15.2 %
n<5 open_t_map         loupe     first-run    A    185.6 (iqr    0.0, p95    185.6, n  1) B    187.5 (iqr    0.0, p95    187.5, n  1)     +1.9   +1.0 %
     open_t_map         loupe     warm         A    188.9 (iqr   21.7, p95    204.4, n 20) B    188.9 (iqr    6.1, p95    199.7, n  5)     +0.0   +0.0 %
n<5 open_t_map         nomacs    first-run    A     73.0 (iqr    0.0, p95     73.0, n  1) B     65.9 (iqr    0.0, p95     65.9, n  1)     -7.1   -9.7 %
     open_t_map         nomacs    warm         A     71.3 (iqr    5.7, p95     75.7, n 20) B     71.2 (iqr    6.6, p95     73.1, n  5)     -0.1   -0.1 %
  open_t_map         nsxiv     first-run    only on side A
n<5 open_t_map         nsxiv     warm         A     82.3 (iqr    3.4, p95     88.0, n 16) B     80.0 (iqr    0.1, p95     81.1, n  4)     -2.3   -2.9 %
n<5 open_t_map         oculante  first-run    A     73.8 (iqr    0.0, p95     73.8, n  1) B     77.3 (iqr    0.0, p95     77.3, n  1)     +3.5   +4.7 %
FLAG open_t_map         oculante  warm         A     80.1 (iqr   10.5, p95     86.3, n 20) B     71.9 (iqr    1.6, p95     77.2, n  5)     -8.2  -10.2 %
n<5 open_t_map         pqiv      first-run    A    238.7 (iqr    0.0, p95    238.7, n  1) B    225.8 (iqr    0.0, p95    225.8, n  1)    -12.9   -5.4 %
n<5 open_t_map         pqiv      warm         A    195.0 (iqr   14.2, p95    208.4, n 14) B    228.5 (iqr   67.8, p95    273.6, n  4)    +33.5  +17.2 %
n<5 open_t_map         qview     first-run    A     39.2 (iqr    0.0, p95     39.2, n  1) B     49.6 (iqr    0.0, p95     49.6, n  1)    +10.4  +26.5 %
     open_t_map         qview     warm         A     45.4 (iqr    7.8, p95     48.3, n 20) B     47.6 (iqr    4.2, p95     52.8, n  5)     +2.2   +4.8 %
n<5 open_t_map         swayimg   first-run    A    119.6 (iqr    0.0, p95    119.6, n  1) B    116.6 (iqr    0.0, p95    116.6, n  1)     -3.0   -2.5 %
     open_t_map         swayimg   warm         A    118.9 (iqr   10.3, p95    131.5, n 20) B    120.1 (iqr    7.6, p95    149.4, n  5)     +1.2   +1.0 %
n<5 open_t_map         xnviewmp  first-run    A    156.4 (iqr    0.0, p95    156.4, n  1) B    153.2 (iqr    0.0, p95    153.2, n  1)     -3.2   -2.0 %
     open_t_map         xnviewmp  warm         A    155.6 (iqr    5.5, p95    164.6, n 20) B    154.7 (iqr    3.7, p95    155.0, n  5)     -0.9   -0.6 %
n<5 probe_delta_internal blik      first-run    A     24.7 (iqr    0.0, p95     24.7, n  1) B     25.9 (iqr    0.0, p95     25.9, n  1)     +1.2   +4.9 %
FLAG probe_delta_internal blik      warm         A     26.5 (iqr    3.3, p95     29.1, n 20) B     24.0 (iqr    1.8, p95     26.5, n  5)     -2.5   -9.4 %

controls (qview, swayimg):
  control drift next_t_image: +8.0 %, +3.6 %
  control drift open_ncc_fit: +11.1 %, +11.1 %
  control drift open_t_change: -6.7 %, +1.5 %
  control drift open_t_image: +0.2 %, +1.6 %
  control drift open_t_map: +4.8 %, +1.0 %

invalid rows:
  invalid rows: ('next_t_image', 'pqiv', 'first-run') A 0 B 1
  invalid rows: ('next_t_image', 'pqiv', 'warm') A 1 B 4
  invalid rows: ('open_t_map', 'feh', 'first-run') A 1 B 1
  invalid rows: ('open_t_map', 'feh', 'warm') A 6 B 2
  invalid rows: ('open_t_map', 'nsxiv', 'first-run') A 0 B 1
  invalid rows: ('open_t_map', 'nsxiv', 'warm') A 4 B 1
  invalid rows: ('open_t_map', 'pqiv', 'warm') A 6 B 1

rig differences (manifests):
  graphics.open_windows.by_app_id.foot: 23  ->  -
  graphics.open_windows.by_app_id.another-program: 1  ->  -
  graphics.open_windows.count: 24  ->  0
  graphics.outputs: [{"name": "DP-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Philips Consumer Electronics Company 34M2C6500"}, {"name": "HDMI-A-1", "active": false, "mode": null, "scale": null, "adaptive_sync": null, "make_model": "HLT hotlotus2456"}]  ->  [{"name": "HEADLESS-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Unknown Unknown"}]
  rig.bench_kit: -  ->  0.1.2 (v0.1.0-3-g584c032)
  rig.kind: display  ->  headless
  rig.mode: -  ->  3440x1440@175Hz
  rig.render_node: -  ->  /dev/dri/renderD128
  rig.renderer: -  ->  gles2
  rig.reserved_top_bottom: -  ->  [0, 24]
  rig.swaysock: -  ->  /tmp/bench-kit-blik-1000/sway-ipc.1000.3073900.sock
  rig.wayland: -  ->  wayland-1
  rig.x11: -  ->  :1

28 flagged -> FAIL
```

- 2026-10-09 03:40 parity-gallery: PASS - 0 flagged (gallery vs hl-gallery)

```
A: 2026-10-09-desktop-overnight-gallery.csv
B: 2026-10-09-desktop-headless-overnight-hl-gallery.csv
threshold: max(5 %, 3 ms) for time metrics, 5 % otherwise; flagged only with n >= 5 both sides

n<5 blik_decode_ms     blik      first-run    A     72.9 (iqr    0.0, p95     72.9, n  1) B     72.0 (iqr    0.0, p95     72.0, n  1)     -0.9   -1.2 %
n<5 blik_decode_ms     blik      gallery-first-run A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
n<5 blik_decode_ms     blik      gallery-warm A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 blik_decode_ms     blik      warm         A     72.3 (iqr    0.0, p95     72.3, n  1) B     73.0 (iqr    0.0, p95     73.0, n  1)     +0.7   +1.0 %
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
n<5 blik_scale_ms      blik      gallery-first-run A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
n<5 blik_scale_ms      blik      gallery-warm A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
n<5 blik_t_app_new     blik      first-run    A    159.0 (iqr    0.0, p95    159.0, n  1) B    166.0 (iqr    0.0, p95    166.0, n  1)     +7.0   +4.4 %
n<5 blik_t_app_new     blik      gallery-first-run A    260.0 (iqr    0.0, p95    260.0, n  1) B    141.0 (iqr    0.0, p95    141.0, n  1)   -119.0  -45.8 %
n<5 blik_t_app_new     blik      gallery-warm A    256.0 (iqr   16.0, p95    271.0, n  5) B    141.0 (iqr   42.0, p95    183.0, n  3)   -115.0  -44.9 %
n<5 blik_t_app_new     blik      warm         A    153.0 (iqr    0.0, p95    153.0, n  1) B    116.0 (iqr    0.0, p95    116.0, n  1)    -37.0  -24.2 %
n<5 blik_t_first_frame blik      first-run    A    189.0 (iqr    0.0, p95    189.0, n  1) B    188.0 (iqr    0.0, p95    188.0, n  1)     -1.0   -0.5 %
n<5 blik_t_first_frame blik      gallery-first-run A    294.0 (iqr    0.0, p95    294.0, n  1) B    146.0 (iqr    0.0, p95    146.0, n  1)   -148.0  -50.3 %
n<5 blik_t_first_frame blik      gallery-warm A    294.0 (iqr   20.0, p95    306.0, n  5) B    150.0 (iqr   58.0, p95    204.0, n  3)   -144.0  -49.0 %
n<5 blik_t_first_frame blik      warm         A    181.0 (iqr    0.0, p95    181.0, n  1) B    144.0 (iqr    0.0, p95    144.0, n  1)    -37.0  -20.4 %
n<5 blik_upload_ms     blik      first-run    A      8.3 (iqr    0.0, p95      8.3, n  1) B      8.6 (iqr    0.0, p95      8.6, n  1)     +0.3   +3.6 %
n<5 blik_upload_ms     blik      gallery-first-run A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
n<5 blik_upload_ms     blik      gallery-warm A      0.0 (iqr    0.0, p95      0.0, n  5) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 blik_upload_ms     blik      warm         A      9.2 (iqr    0.0, p95      9.2, n  1) B      9.1 (iqr    0.0, p95      9.1, n  1)     -0.1   -1.1 %
n<5 open_ncc_fit       blik      first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
n<5 open_ncc_fit       blik      gallery-first-run A      0.2 (iqr    0.0, p95      0.2, n  1) B      0.3 (iqr    0.0, p95      0.3, n  1)     +0.1  +50.0 %
n<5 open_ncc_fit       blik      gallery-warm A      0.2 (iqr    0.0, p95      0.2, n  5) B      0.3 (iqr    0.0, p95      0.3, n  3)     +0.1  +50.0 %
n<5 open_ncc_fit       blik      warm         A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
  open_ncc_fit       feh       warm         only on side A
n<5 open_ncc_fit       geeqie    first-run    A      0.4 (iqr    0.0, p95      0.4, n  1) B      0.4 (iqr    0.0, p95      0.4, n  1)     +0.0   +0.0 %
n<5 open_ncc_fit       geeqie    warm         A      0.4 (iqr    0.0, p95      0.4, n  1) B      0.4 (iqr    0.0, p95      0.4, n  1)     +0.0   +0.0 %
n<5 open_ncc_fit       imv       first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
n<5 open_ncc_fit       imv       warm         A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
n<5 open_ncc_fit       loupe     first-run    A      0.5 (iqr    0.0, p95      0.5, n  1) B      0.8 (iqr    0.0, p95      0.8, n  1)     +0.3  +60.0 %
n<5 open_ncc_fit       loupe     warm         A      0.5 (iqr    0.0, p95      0.5, n  1) B      0.8 (iqr    0.0, p95      0.8, n  1)     +0.3  +60.0 %
n<5 open_ncc_fit       nomacs    first-run    A      0.4 (iqr    0.0, p95      0.4, n  1) B      0.7 (iqr    0.0, p95      0.7, n  1)     +0.3  +75.0 %
n<5 open_ncc_fit       nomacs    warm         A      0.4 (iqr    0.0, p95      0.4, n  1) B      0.7 (iqr    0.0, p95      0.7, n  1)     +0.3  +75.0 %
n<5 open_ncc_fit       nsxiv     first-run    A      0.7 (iqr    0.0, p95      0.7, n  1) B      0.3 (iqr    0.0, p95      0.3, n  1)     -0.4  -57.1 %
n<5 open_ncc_fit       nsxiv     warm         A      0.7 (iqr    0.0, p95      0.7, n  1) B      0.3 (iqr    0.0, p95      0.3, n  1)     -0.4  -57.1 %
n<5 open_ncc_fit       oculante  first-run    A      0.6 (iqr    0.0, p95      0.6, n  1) B      0.8 (iqr    0.0, p95      0.8, n  1)     +0.2  +33.3 %
n<5 open_ncc_fit       oculante  warm         A      0.6 (iqr    0.0, p95      0.6, n  1) B      0.8 (iqr    0.0, p95      0.8, n  1)     +0.2  +33.3 %
n<5 open_ncc_fit       pqiv      first-run    A      0.3 (iqr    0.0, p95      0.3, n  1) B      0.4 (iqr    0.0, p95      0.4, n  1)     +0.1  +33.3 %
n<5 open_ncc_fit       pqiv      warm         A      0.3 (iqr    0.0, p95      0.3, n  1) B      0.4 (iqr    0.0, p95      0.4, n  1)     +0.1  +33.3 %
n<5 open_ncc_fit       qview     first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
n<5 open_ncc_fit       qview     warm         A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
n<5 open_ncc_fit       swayimg   first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
n<5 open_ncc_fit       swayimg   gallery-first-run A      0.5 (iqr    0.0, p95      0.5, n  1) B      0.3 (iqr    0.0, p95      0.3, n  1)     -0.2  -40.0 %
n<5 open_ncc_fit       swayimg   gallery-warm A      0.5 (iqr    0.0, p95      0.5, n  5) B      0.3 (iqr    0.0, p95      0.3, n  3)     -0.2  -40.0 %
n<5 open_ncc_fit       swayimg   warm         A      0.9 (iqr    0.0, p95      0.9, n  1) B      1.0 (iqr    0.0, p95      1.0, n  1)     +0.1  +11.1 %
n<5 open_ncc_fit       xnviewmp  first-run    A      0.7 (iqr    0.0, p95      0.7, n  1) B      0.7 (iqr    0.0, p95      0.7, n  1)     +0.0   +0.0 %
n<5 open_ncc_fit       xnviewmp  warm         A      0.7 (iqr    0.0, p95      0.7, n  1) B      0.7 (iqr    0.0, p95      0.7, n  1)     +0.0   +0.0 %
n<5 open_t_change      blik      first-run    A    216.9 (iqr    0.0, p95    216.9, n  1) B    223.9 (iqr    0.0, p95    223.9, n  1)     +7.0   +3.2 %
n<5 open_t_change      blik      gallery-first-run A    329.9 (iqr    0.0, p95    329.9, n  1) B    167.8 (iqr    0.0, p95    167.8, n  1)   -162.1  -49.1 %
n<5 open_t_change      blik      gallery-warm A    330.1 (iqr   25.1, p95    351.3, n  5) B    172.6 (iqr   74.6, p95    242.5, n  3)   -157.5  -47.7 %
n<5 open_t_change      blik      warm         A    204.7 (iqr    0.0, p95    204.7, n  1) B    174.9 (iqr    0.0, p95    174.9, n  1)    -29.8  -14.6 %
  open_t_change      feh       warm         only on side A
n<5 open_t_change      geeqie    first-run    A    534.2 (iqr    0.0, p95    534.2, n  1) B    451.2 (iqr    0.0, p95    451.2, n  1)    -83.0  -15.5 %
n<5 open_t_change      geeqie    warm         A    480.5 (iqr    0.0, p95    480.5, n  1) B    468.5 (iqr    0.0, p95    468.5, n  1)    -12.0   -2.5 %
n<5 open_t_change      imv       first-run    A     75.4 (iqr    0.0, p95     75.4, n  1) B    105.2 (iqr    0.0, p95    105.2, n  1)    +29.8  +39.5 %
n<5 open_t_change      imv       warm         A     77.3 (iqr    0.0, p95     77.3, n  1) B    103.4 (iqr    0.0, p95    103.4, n  1)    +26.1  +33.8 %
n<5 open_t_change      loupe     first-run    A    205.3 (iqr    0.0, p95    205.3, n  1) B    170.6 (iqr    0.0, p95    170.6, n  1)    -34.7  -16.9 %
n<5 open_t_change      loupe     warm         A    228.8 (iqr    0.0, p95    228.8, n  1) B    201.8 (iqr    0.0, p95    201.8, n  1)    -27.0  -11.8 %
n<5 open_t_change      nomacs    first-run    A     99.8 (iqr    0.0, p95     99.8, n  1) B     99.6 (iqr    0.0, p95     99.6, n  1)     -0.2   -0.2 %
n<5 open_t_change      nomacs    warm         A     98.8 (iqr    0.0, p95     98.8, n  1) B     90.5 (iqr    0.0, p95     90.5, n  1)     -8.3   -8.4 %
n<5 open_t_change      nsxiv     first-run    A     89.7 (iqr    0.0, p95     89.7, n  1) B     83.1 (iqr    0.0, p95     83.1, n  1)     -6.6   -7.4 %
n<5 open_t_change      nsxiv     warm         A     78.5 (iqr    0.0, p95     78.5, n  1) B     80.6 (iqr    0.0, p95     80.6, n  1)     +2.1   +2.7 %
n<5 open_t_change      oculante  first-run    A     77.9 (iqr    0.0, p95     77.9, n  1) B     80.0 (iqr    0.0, p95     80.0, n  1)     +2.1   +2.7 %
n<5 open_t_change      oculante  warm         A     84.2 (iqr    0.0, p95     84.2, n  1) B     79.3 (iqr    0.0, p95     79.3, n  1)     -4.9   -5.8 %
n<5 open_t_change      pqiv      first-run    A    232.6 (iqr    0.0, p95    232.6, n  1) B    290.0 (iqr    0.0, p95    290.0, n  1)    +57.4  +24.7 %
n<5 open_t_change      pqiv      warm         A    188.3 (iqr    0.0, p95    188.3, n  1) B    244.1 (iqr    0.0, p95    244.1, n  1)    +55.8  +29.6 %
n<5 open_t_change      qview     first-run    A     55.4 (iqr    0.0, p95     55.4, n  1) B     46.2 (iqr    0.0, p95     46.2, n  1)     -9.2  -16.6 %
n<5 open_t_change      qview     warm         A     53.5 (iqr    0.0, p95     53.5, n  1) B     54.0 (iqr    0.0, p95     54.0, n  1)     +0.5   +0.9 %
n<5 open_t_change      swayimg   first-run    A    146.4 (iqr    0.0, p95    146.4, n  1) B    159.5 (iqr    0.0, p95    159.5, n  1)    +13.1   +8.9 %
n<5 open_t_change      swayimg   gallery-first-run A    450.4 (iqr    0.0, p95    450.4, n  1) B    383.0 (iqr    0.0, p95    383.0, n  1)    -67.4  -15.0 %
n<5 open_t_change      swayimg   gallery-warm A    416.1 (iqr   18.7, p95    431.7, n  5) B    394.1 (iqr   28.7, p95    410.5, n  3)    -22.0   -5.3 %
n<5 open_t_change      swayimg   warm         A    148.6 (iqr    0.0, p95    148.6, n  1) B    140.4 (iqr    0.0, p95    140.4, n  1)     -8.2   -5.5 %
n<5 open_t_change      xnviewmp  first-run    A    190.7 (iqr    0.0, p95    190.7, n  1) B    185.0 (iqr    0.0, p95    185.0, n  1)     -5.7   -3.0 %
n<5 open_t_change      xnviewmp  warm         A    192.8 (iqr    0.0, p95    192.8, n  1) B    175.0 (iqr    0.0, p95    175.0, n  1)    -17.8   -9.2 %
n<5 open_t_image       blik      first-run    A    275.0 (iqr    0.0, p95    275.0, n  1) B    275.9 (iqr    0.0, p95    275.9, n  1)     +0.9   +0.3 %
n<5 open_t_image       blik      gallery-first-run A    338.9 (iqr    0.0, p95    338.9, n  1) B    172.8 (iqr    0.0, p95    172.8, n  1)   -166.1  -49.0 %
n<5 open_t_image       blik      gallery-warm A    341.3 (iqr   22.8, p95    362.3, n  5) B    177.6 (iqr   77.4, p95    250.5, n  3)   -163.7  -48.0 %
n<5 open_t_image       blik      warm         A    265.0 (iqr    0.0, p95    265.0, n  1) B    229.2 (iqr    0.0, p95    229.2, n  1)    -35.8  -13.5 %
  open_t_image       feh       warm         only on side A
n<5 open_t_image       geeqie    first-run    A    793.4 (iqr    0.0, p95    793.4, n  1) B    666.2 (iqr    0.0, p95    666.2, n  1)   -127.2  -16.0 %
n<5 open_t_image       geeqie    warm         A    715.8 (iqr    0.0, p95    715.8, n  1) B    691.7 (iqr    0.0, p95    691.7, n  1)    -24.1   -3.4 %
n<5 open_t_image       imv       first-run    A    131.1 (iqr    0.0, p95    131.1, n  1) B    112.5 (iqr    0.0, p95    112.5, n  1)    -18.6  -14.2 %
n<5 open_t_image       imv       warm         A    127.1 (iqr    0.0, p95    127.1, n  1) B    108.3 (iqr    0.0, p95    108.3, n  1)    -18.8  -14.8 %
n<5 open_t_image       loupe     first-run    A    238.4 (iqr    0.0, p95    238.4, n  1) B    218.2 (iqr    0.0, p95    218.2, n  1)    -20.2   -8.5 %
n<5 open_t_image       loupe     warm         A    263.3 (iqr    0.0, p95    263.3, n  1) B    230.8 (iqr    0.0, p95    230.8, n  1)    -32.5  -12.3 %
n<5 open_t_image       nomacs    first-run    A    186.9 (iqr    0.0, p95    186.9, n  1) B    205.8 (iqr    0.0, p95    205.8, n  1)    +18.9  +10.1 %
n<5 open_t_image       nomacs    warm         A    205.0 (iqr    0.0, p95    205.0, n  1) B    186.0 (iqr    0.0, p95    186.0, n  1)    -19.0   -9.3 %
n<5 open_t_image       nsxiv     first-run    A    132.7 (iqr    0.0, p95    132.7, n  1) B    128.9 (iqr    0.0, p95    128.9, n  1)     -3.8   -2.9 %
n<5 open_t_image       nsxiv     warm         A    129.6 (iqr    0.0, p95    129.6, n  1) B    120.8 (iqr    0.0, p95    120.8, n  1)     -8.8   -6.8 %
n<5 open_t_image       oculante  first-run    A    138.5 (iqr    0.0, p95    138.5, n  1) B    143.8 (iqr    0.0, p95    143.8, n  1)     +5.3   +3.8 %
n<5 open_t_image       oculante  warm         A    151.5 (iqr    0.0, p95    151.5, n  1) B    138.8 (iqr    0.0, p95    138.8, n  1)    -12.7   -8.4 %
n<5 open_t_image       pqiv      first-run    A    303.6 (iqr    0.0, p95    303.6, n  1) B    299.6 (iqr    0.0, p95    299.6, n  1)     -4.0   -1.3 %
n<5 open_t_image       pqiv      warm         A    255.4 (iqr    0.0, p95    255.4, n  1) B    249.2 (iqr    0.0, p95    249.2, n  1)     -6.2   -2.4 %
n<5 open_t_image       qview     first-run    A    128.0 (iqr    0.0, p95    128.0, n  1) B    117.6 (iqr    0.0, p95    117.6, n  1)    -10.4   -8.1 %
n<5 open_t_image       qview     warm         A    122.8 (iqr    0.0, p95    122.8, n  1) B    124.1 (iqr    0.0, p95    124.1, n  1)     +1.3   +1.1 %
n<5 open_t_image       swayimg   first-run    A    155.1 (iqr    0.0, p95    155.1, n  1) B    168.4 (iqr    0.0, p95    168.4, n  1)    +13.3   +8.6 %
n<5 open_t_image       swayimg   gallery-first-run A    725.3 (iqr    0.0, p95    725.3, n  1) B    670.5 (iqr    0.0, p95    670.5, n  1)    -54.8   -7.6 %
n<5 open_t_image       swayimg   gallery-warm A    686.1 (iqr   12.5, p95    700.5, n  5) B    691.7 (iqr   30.0, p95    695.0, n  3)     +5.6   +0.8 %
n<5 open_t_image       swayimg   warm         A    158.0 (iqr    0.0, p95    158.0, n  1) B    149.2 (iqr    0.0, p95    149.2, n  1)     -8.8   -5.6 %
n<5 open_t_image       xnviewmp  first-run    A    201.1 (iqr    0.0, p95    201.1, n  1) B    194.4 (iqr    0.0, p95    194.4, n  1)     -6.7   -3.3 %
n<5 open_t_image       xnviewmp  warm         A    204.1 (iqr    0.0, p95    204.1, n  1) B    186.2 (iqr    0.0, p95    186.2, n  1)    -17.9   -8.8 %
n<5 open_t_map         blik      first-run    A    204.6 (iqr    0.0, p95    204.6, n  1) B    203.1 (iqr    0.0, p95    203.1, n  1)     -1.5   -0.7 %
n<5 open_t_map         blik      gallery-first-run A    308.6 (iqr    0.0, p95    308.6, n  1) B    156.0 (iqr    0.0, p95    156.0, n  1)   -152.6  -49.4 %
n<5 open_t_map         blik      gallery-warm A    309.1 (iqr   26.2, p95    319.5, n  5) B    160.9 (iqr   59.7, p95    215.8, n  3)   -148.2  -47.9 %
n<5 open_t_map         blik      warm         A    194.8 (iqr    0.0, p95    194.8, n  1) B    154.3 (iqr    0.0, p95    154.3, n  1)    -40.5  -20.8 %
  open_t_map         feh       warm         only on side A
n<5 open_t_map         geeqie    first-run    A    509.2 (iqr    0.0, p95    509.2, n  1) B    433.3 (iqr    0.0, p95    433.3, n  1)    -75.9  -14.9 %
n<5 open_t_map         geeqie    warm         A    458.0 (iqr    0.0, p95    458.0, n  1) B    450.5 (iqr    0.0, p95    450.5, n  1)     -7.5   -1.6 %
n<5 open_t_map         imv       first-run    A     62.3 (iqr    0.0, p95     62.3, n  1) B     45.9 (iqr    0.0, p95     45.9, n  1)    -16.4  -26.3 %
n<5 open_t_map         imv       warm         A     64.6 (iqr    0.0, p95     64.6, n  1) B     46.0 (iqr    0.0, p95     46.0, n  1)    -18.6  -28.8 %
n<5 open_t_map         loupe     first-run    A    195.5 (iqr    0.0, p95    195.5, n  1) B    158.7 (iqr    0.0, p95    158.7, n  1)    -36.8  -18.8 %
n<5 open_t_map         loupe     warm         A    217.6 (iqr    0.0, p95    217.6, n  1) B    185.8 (iqr    0.0, p95    185.8, n  1)    -31.8  -14.6 %
n<5 open_t_map         nomacs    first-run    A     71.7 (iqr    0.0, p95     71.7, n  1) B     71.2 (iqr    0.0, p95     71.2, n  1)     -0.5   -0.7 %
n<5 open_t_map         nomacs    warm         A     74.2 (iqr    0.0, p95     74.2, n  1) B     61.7 (iqr    0.0, p95     61.7, n  1)    -12.5  -16.8 %
n<5 open_t_map         nsxiv     first-run    A     86.9 (iqr    0.0, p95     86.9, n  1) B     78.6 (iqr    0.0, p95     78.6, n  1)     -8.3   -9.6 %
n<5 open_t_map         nsxiv     warm         A     87.5 (iqr    0.0, p95     87.5, n  1) B     78.8 (iqr    0.0, p95     78.8, n  1)     -8.7   -9.9 %
n<5 open_t_map         oculante  first-run    A     74.7 (iqr    0.0, p95     74.7, n  1) B     75.5 (iqr    0.0, p95     75.5, n  1)     +0.8   +1.1 %
n<5 open_t_map         oculante  warm         A     81.9 (iqr    0.0, p95     81.9, n  1) B     74.9 (iqr    0.0, p95     74.9, n  1)     -7.0   -8.5 %
n<5 open_t_map         pqiv      first-run    A    233.6 (iqr    0.0, p95    233.6, n  1) B    220.6 (iqr    0.0, p95    220.6, n  1)    -13.0   -5.6 %
n<5 open_t_map         pqiv      warm         A    198.3 (iqr    0.0, p95    198.3, n  1) B    186.5 (iqr    0.0, p95    186.5, n  1)    -11.8   -6.0 %
n<5 open_t_map         qview     first-run    A     54.8 (iqr    0.0, p95     54.8, n  1) B     43.0 (iqr    0.0, p95     43.0, n  1)    -11.8  -21.5 %
n<5 open_t_map         qview     warm         A     55.5 (iqr    0.0, p95     55.5, n  1) B     53.7 (iqr    0.0, p95     53.7, n  1)     -1.8   -3.2 %
n<5 open_t_map         swayimg   first-run    A    114.1 (iqr    0.0, p95    114.1, n  1) B    121.2 (iqr    0.0, p95    121.2, n  1)     +7.1   +6.2 %
n<5 open_t_map         swayimg   gallery-first-run A    437.9 (iqr    0.0, p95    437.9, n  1) B    367.4 (iqr    0.0, p95    367.4, n  1)    -70.5  -16.1 %
n<5 open_t_map         swayimg   gallery-warm A    402.2 (iqr   30.5, p95    420.8, n  5) B    390.7 (iqr   24.7, p95    394.7, n  3)    -11.5   -2.9 %
n<5 open_t_map         swayimg   warm         A    119.7 (iqr    0.0, p95    119.7, n  1) B    110.2 (iqr    0.0, p95    110.2, n  1)     -9.5   -7.9 %
n<5 open_t_map         xnviewmp  first-run    A    162.5 (iqr    0.0, p95    162.5, n  1) B    149.2 (iqr    0.0, p95    149.2, n  1)    -13.3   -8.2 %
n<5 open_t_map         xnviewmp  warm         A    157.1 (iqr    0.0, p95    157.1, n  1) B    144.7 (iqr    0.0, p95    144.7, n  1)    -12.4   -7.9 %
n<5 probe_delta_internal blik      first-run    A     18.8 (iqr    0.0, p95     18.8, n  1) B     20.2 (iqr    0.0, p95     20.2, n  1)     +1.4   +7.4 %
n<5 probe_delta_internal blik      gallery-first-run A     22.6 (iqr    0.0, p95     22.6, n  1) B     13.7 (iqr    0.0, p95     13.7, n  1)     -8.9  -39.4 %
n<5 probe_delta_internal blik      gallery-warm A     24.3 (iqr    1.4, p95     25.9, n  5) B     12.2 (iqr    6.3, p95     18.5, n  3)    -12.1  -49.8 %
n<5 probe_delta_internal blik      warm         A     24.7 (iqr    0.0, p95     24.7, n  1) B     26.3 (iqr    0.0, p95     26.3, n  1)     +1.6   +6.5 %

controls (swayimg):
  none with n >= 5

invalid rows:
  invalid rows: ('open_t_map', 'feh', 'first-run') A 1 B 1
  invalid rows: ('open_t_map', 'feh', 'warm') A 0 B 1

rig differences (manifests):
  graphics.open_windows.by_app_id.foot: 23  ->  -
  graphics.open_windows.by_app_id.another-program: 1  ->  -
  graphics.open_windows.count: 24  ->  0
  graphics.outputs: [{"name": "DP-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Philips Consumer Electronics Company 34M2C6500"}, {"name": "HDMI-A-1", "active": false, "mode": null, "scale": null, "adaptive_sync": null, "make_model": "HLT hotlotus2456"}]  ->  [{"name": "HEADLESS-1", "active": true, "mode": "3440x1440@175.000Hz", "scale": 1.0, "adaptive_sync": "disabled", "make_model": "Unknown Unknown"}]
  rig.bench_kit: -  ->  0.1.2 (v0.1.0-3-g584c032)
  rig.kind: display  ->  headless
  rig.mode: -  ->  3440x1440@175Hz
  rig.render_node: -  ->  /dev/dri/renderD128
  rig.renderer: -  ->  gles2
  rig.reserved_top_bottom: -  ->  [0, 24]
  rig.swaysock: -  ->  /tmp/bench-kit-blik-1000/sway-ipc.1000.3231284.sock
  rig.wayland: -  ->  wayland-1
  rig.x11: -  ->  :1

0 flagged -> PASS
```

