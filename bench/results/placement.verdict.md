# placement - verdicts

T-057, D-116: rel-A's run pinned to the 96 MB CCD, to the 32 MB CCD, and unpinned, on DP-1; blik's eframe start timers (blik_t_*) name the step that holds the ~55 ms of journal 0102's two modes

- 2026-10-09 07:38 pl-big: done in 3.7 min (2026-10-09-desktop-placement-pl-big.csv)
- 2026-10-09 07:42 pl-small: done in 4.2 min (2026-10-09-desktop-placement-pl-small.csv)
- 2026-10-09 07:46 pl-all: done in 4.2 min (2026-10-09-desktop-placement-pl-all.csv)
- 2026-10-09 07:46 pl-big-v-all: FAIL - 11 flagged (pl-big vs pl-all)

```
A: 2026-10-09-desktop-placement-pl-big.csv
B: 2026-10-09-desktop-placement-pl-all.csv
threshold: max(5 %, 3 ms) for time metrics, 5 % otherwise; flagged only with n >= 5 both sides

n<5 blik_decode_ms     blik      first-run    A     72.2 (iqr    0.0, p95     72.2, n  1) B     72.4 (iqr    0.0, p95     72.4, n  1)     +0.2   +0.3 %
     blik_decode_ms     blik      warm         A     73.1 (iqr    0.6, p95     74.8, n 15) B     72.7 (iqr    0.5, p95     73.7, n 15)     -0.4   -0.5 %
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %
n<5 blik_t_app_new     blik      first-run    A    137.0 (iqr    0.0, p95    137.0, n  1) B    218.0 (iqr    0.0, p95    218.0, n  1)    +81.0  +59.1 %
FLAG blik_t_app_new     blik      warm         A     97.0 (iqr   26.0, p95    152.0, n 15) B    106.0 (iqr   52.0, p95    166.0, n 15)     +9.0   +9.3 %
n<5 blik_t_egui_winit  blik      first-run    A    137.0 (iqr    0.0, p95    137.0, n  1) B    218.0 (iqr    0.0, p95    218.0, n  1)    +81.0  +59.1 %
FLAG blik_t_egui_winit  blik      warm         A     97.0 (iqr   26.0, p95    152.0, n 15) B    106.0 (iqr   52.0, p95    166.0, n 15)     +9.0   +9.3 %
n<5 blik_t_event_loop  blik      first-run    A      4.0 (iqr    0.0, p95      4.0, n  1) B      4.0 (iqr    0.0, p95      4.0, n  1)     +0.0   +0.0 %
FLAG blik_t_event_loop  blik      warm         A      5.0 (iqr    3.0, p95      7.0, n 15) B      3.0 (iqr    2.0, p95      9.0, n 15)     -2.0  -40.0 %
n<5 blik_t_first_frame blik      first-run    A    155.0 (iqr    0.0, p95    155.0, n  1) B    241.0 (iqr    0.0, p95    241.0, n  1)    +86.0  +55.5 %
FLAG blik_t_first_frame blik      warm         A    115.0 (iqr   40.0, p95    179.0, n 15) B    129.0 (iqr   67.0, p95    200.0, n 15)    +14.0  +12.2 %
n<5 blik_t_integration blik      first-run    A     95.0 (iqr    0.0, p95     95.0, n  1) B    159.0 (iqr    0.0, p95    159.0, n  1)    +64.0  +67.4 %
FLAG blik_t_integration blik      warm         A     97.0 (iqr   26.0, p95    152.0, n 15) B    106.0 (iqr   51.0, p95    166.0, n 15)     +9.0   +9.3 %
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %
n<5 blik_t_wgpu_device blik      first-run    A     95.0 (iqr    0.0, p95     95.0, n  1) B    159.0 (iqr    0.0, p95    159.0, n  1)    +64.0  +67.4 %
FLAG blik_t_wgpu_device blik      warm         A     96.0 (iqr   25.0, p95    152.0, n 15) B    106.0 (iqr   51.0, p95    165.0, n 15)    +10.0  +10.4 %
n<5 blik_t_wgpu_instance blik      first-run    A     36.0 (iqr    0.0, p95     36.0, n  1) B     41.0 (iqr    0.0, p95     41.0, n  1)     +5.0  +13.9 %
     blik_t_wgpu_instance blik      warm         A     37.0 (iqr    2.0, p95     40.0, n 15) B     38.0 (iqr    6.0, p95     40.0, n 15)     +1.0   +2.7 %
n<5 blik_t_window      blik      first-run    A     10.0 (iqr    0.0, p95     10.0, n  1) B     10.0 (iqr    0.0, p95     10.0, n  1)     +0.0   +0.0 %
FLAG blik_t_window      blik      warm         A      8.0 (iqr    4.0, p95     12.0, n 15) B      7.0 (iqr    2.0, p95     10.0, n 15)     -1.0  -12.5 %
n<5 blik_upload_ms     blik      first-run    A     10.7 (iqr    0.0, p95     10.7, n  1) B     11.4 (iqr    0.0, p95     11.4, n  1)     +0.7   +6.5 %
     blik_upload_ms     blik      warm         A     11.0 (iqr    0.3, p95     11.2, n 15) B     11.0 (iqr    0.5, p95     12.2, n 15)     +0.0   +0.0 %
n<5 idle_cpu           blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           blik      warm         A   4104.0 (iqr    0.0, p95   4104.0, n  3) B   4104.0 (iqr    0.0, p95   4104.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_rss           blik      warm         A 290060.0 (iqr 1964.0, p95 291948.0, n  3) B 291572.0 (iqr 1740.0, p95 291736.0, n  3)  +1512.0   +0.5 %
n<5 idle_rss           qview     warm         A 446520.0 (iqr 18772.0, p95 446536.0, n  3) B 446308.0 (iqr 19052.0, p95 446620.0, n  3)   -212.0   -0.0 %
n<5 idle_rss           swayimg   warm         A 194644.0 (iqr  372.0, p95 194648.0, n  3) B 194752.0 (iqr  444.0, p95 194900.0, n  3)   +108.0   +0.1 %
n<5 idle_vram          blik      warm         A 136772.0 (iqr 3944.0, p95 140716.0, n  3) B 140716.0 (iqr 3944.0, p95 140716.0, n  3)  +3944.0   +2.9 %
n<5 idle_vram          qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_vram          swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
     idle_vram_dev_delta blik      warm         A  68408.0 (iqr 136816.0, p95 140760.0, n  6) B  68408.0 (iqr 140760.0, p95 140760.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta qview     warm         A  21124.0 (iqr 42224.0, p95  42236.0, n  6) B  21124.0 (iqr 42224.0, p95  42236.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta swayimg   warm         A  -2094.0 (iqr 4164.0, p95    -12.0, n  6) B  -2094.0 (iqr 4164.0, p95    -12.0, n  6)     +0.0   -0.0 %
n<5 next_t_image       blik      first-run    A     23.0 (iqr    0.0, p95     23.0, n  1) B     29.1 (iqr    0.0, p95     29.1, n  1)     +6.1  +26.5 %
FLAG next_t_image       blik      warm         A     25.3 (iqr    5.6, p95     30.6, n 15) B     28.5 (iqr    7.0, p95     33.7, n 15)     +3.2  +12.6 %
n<5 next_t_image       qview     first-run    A     28.4 (iqr    0.0, p95     28.4, n  1) B     25.5 (iqr    0.0, p95     25.5, n  1)     -2.9  -10.2 %
     next_t_image       qview     warm         A     29.9 (iqr    1.8, p95     33.0, n 15) B     29.1 (iqr    8.3, p95     35.1, n 15)     -0.8   -2.7 %
n<5 next_t_image       swayimg   first-run    A     37.6 (iqr    0.0, p95     37.6, n  1) B     43.3 (iqr    0.0, p95     43.3, n  1)     +5.7  +15.2 %
     next_t_image       swayimg   warm         A     43.8 (iqr    2.0, p95     48.5, n 15) B     44.7 (iqr    8.5, p95     50.8, n 15)     +0.9   +2.1 %
n<5 open_ncc_fit       blik      first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       blik      warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      0.9 (iqr    0.0, p95      0.9, n 15)     +0.0   +0.0 %
n<5 open_ncc_fit       qview     first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       qview     warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      0.9 (iqr    0.0, p95      0.9, n 15)     +0.0   +0.0 %
n<5 open_ncc_fit       swayimg   first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       swayimg   warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      0.9 (iqr    0.0, p95      0.9, n 15)     +0.0   +0.0 %
n<5 open_t_change      blik      first-run    A    188.9 (iqr    0.0, p95    188.9, n  1) B    263.2 (iqr    0.0, p95    263.2, n  1)    +74.3  +39.3 %
FLAG open_t_change      blik      warm         A    147.1 (iqr   43.4, p95    205.5, n 15) B    155.1 (iqr   68.9, p95    228.0, n 15)     +8.0   +5.4 %
n<5 open_t_change      qview     first-run    A     55.7 (iqr    0.0, p95     55.7, n  1) B     53.6 (iqr    0.0, p95     53.6, n  1)     -2.1   -3.8 %
     open_t_change      qview     warm         A     52.6 (iqr    1.6, p95     56.7, n 15) B     52.8 (iqr    5.7, p95     59.2, n 15)     +0.2   +0.4 %
n<5 open_t_change      swayimg   first-run    A    149.0 (iqr    0.0, p95    149.0, n  1) B    149.1 (iqr    0.0, p95    149.1, n  1)     +0.1   +0.1 %
     open_t_change      swayimg   warm         A    151.5 (iqr    5.0, p95    154.6, n 15) B    152.2 (iqr    4.3, p95    157.3, n 15)     +0.7   +0.5 %
n<5 open_t_image       blik      first-run    A    259.9 (iqr    0.0, p95    259.9, n  1) B    337.7 (iqr    0.0, p95    337.7, n  1)    +77.8  +29.9 %
     open_t_image       blik      warm         A    213.9 (iqr   24.5, p95    266.5, n 15) B    219.7 (iqr   57.0, p95    282.6, n 15)     +5.8   +2.7 %
n<5 open_t_image       qview     first-run    A    120.2 (iqr    0.0, p95    120.2, n  1) B    116.1 (iqr    0.0, p95    116.1, n  1)     -4.1   -3.4 %
     open_t_image       qview     warm         A    118.6 (iqr    4.4, p95    124.1, n 15) B    119.4 (iqr    9.6, p95    123.2, n 15)     +0.8   +0.7 %
n<5 open_t_image       swayimg   first-run    A    157.4 (iqr    0.0, p95    157.4, n  1) B    158.0 (iqr    0.0, p95    158.0, n  1)     +0.6   +0.4 %
     open_t_image       swayimg   warm         A    160.7 (iqr    4.8, p95    163.2, n 15) B    162.0 (iqr    5.8, p95    166.3, n 15)     +1.3   +0.8 %
n<5 open_t_map         blik      first-run    A    171.7 (iqr    0.0, p95    171.7, n  1) B    254.1 (iqr    0.0, p95    254.1, n  1)    +82.4  +48.0 %
FLAG open_t_map         blik      warm         A    130.5 (iqr   39.7, p95    195.0, n 15) B    146.6 (iqr   67.6, p95    214.0, n 15)    +16.1  +12.3 %
n<5 open_t_map         qview     first-run    A     55.0 (iqr    0.0, p95     55.0, n  1) B     40.9 (iqr    0.0, p95     40.9, n  1)    -14.1  -25.6 %
     open_t_map         qview     warm         A     51.3 (iqr    3.0, p95     54.2, n 15) B     51.5 (iqr    7.9, p95     60.3, n 15)     +0.2   +0.4 %
n<5 open_t_map         swayimg   first-run    A    126.0 (iqr    0.0, p95    126.0, n  1) B    127.5 (iqr    0.0, p95    127.5, n  1)     +1.5   +1.2 %
     open_t_map         swayimg   warm         A    122.0 (iqr    3.9, p95    126.6, n 15) B    122.1 (iqr    8.0, p95    129.5, n 15)     +0.1   +0.1 %
n<5 probe_delta_internal blik      first-run    A     32.0 (iqr    0.0, p95     32.0, n  1) B     30.2 (iqr    0.0, p95     30.2, n  1)     -1.8   -5.6 %
FLAG probe_delta_internal blik      warm         A     24.8 (iqr    4.2, p95     27.5, n 15) B     23.4 (iqr    2.8, p95     26.6, n 15)     -1.4   -5.6 %

controls (qview, swayimg):
  control drift idle_vram_dev_delta: +0.0 %, -0.0 %
  control drift next_t_image: -2.7 %, +2.1 %
  control drift open_ncc_fit: +0.0 %, +0.0 %
  control drift open_t_change: +0.4 %, +0.5 %
  control drift open_t_image: +0.7 %, +0.8 %
  control drift open_t_map: +0.4 %, +0.1 %

rig differences (manifests):
  contender_cpus.cpus: big: 0-7,16-23 (L3 96 MB)  ->  all (unpinned)
  contender_cpus.mode: big  ->  all

11 flagged -> FAIL
```

- 2026-10-09 07:46 pl-small-v-all: FAIL - 11 flagged (pl-small vs pl-all)

```
A: 2026-10-09-desktop-placement-pl-small.csv
B: 2026-10-09-desktop-placement-pl-all.csv
threshold: max(5 %, 3 ms) for time metrics, 5 % otherwise; flagged only with n >= 5 both sides

n<5 blik_decode_ms     blik      first-run    A     72.4 (iqr    0.0, p95     72.4, n  1) B     72.4 (iqr    0.0, p95     72.4, n  1)     +0.0   +0.0 %
     blik_decode_ms     blik      warm         A     72.9 (iqr    0.5, p95     73.5, n 15) B     72.7 (iqr    0.5, p95     73.7, n 15)     -0.2   -0.3 %
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %
n<5 blik_t_app_new     blik      first-run    A    219.0 (iqr    0.0, p95    219.0, n  1) B    218.0 (iqr    0.0, p95    218.0, n  1)     -1.0   -0.5 %
FLAG blik_t_app_new     blik      warm         A    139.0 (iqr   53.0, p95    169.0, n 15) B    106.0 (iqr   52.0, p95    166.0, n 15)    -33.0  -23.7 %
n<5 blik_t_egui_winit  blik      first-run    A    219.0 (iqr    0.0, p95    219.0, n  1) B    218.0 (iqr    0.0, p95    218.0, n  1)     -1.0   -0.5 %
FLAG blik_t_egui_winit  blik      warm         A    139.0 (iqr   53.0, p95    169.0, n 15) B    106.0 (iqr   52.0, p95    166.0, n 15)    -33.0  -23.7 %
n<5 blik_t_event_loop  blik      first-run    A      1.0 (iqr    0.0, p95      1.0, n  1) B      4.0 (iqr    0.0, p95      4.0, n  1)     +3.0 +300.0 %
FLAG blik_t_event_loop  blik      warm         A      2.0 (iqr    4.0, p95      8.0, n 15) B      3.0 (iqr    2.0, p95      9.0, n 15)     +1.0  +50.0 %
n<5 blik_t_first_frame blik      first-run    A    254.0 (iqr    0.0, p95    254.0, n  1) B    241.0 (iqr    0.0, p95    241.0, n  1)    -13.0   -5.1 %
FLAG blik_t_first_frame blik      warm         A    159.0 (iqr   51.0, p95    194.0, n 15) B    129.0 (iqr   67.0, p95    200.0, n 15)    -30.0  -18.9 %
n<5 blik_t_integration blik      first-run    A    148.0 (iqr    0.0, p95    148.0, n  1) B    159.0 (iqr    0.0, p95    159.0, n  1)    +11.0   +7.4 %
FLAG blik_t_integration blik      warm         A    138.0 (iqr   53.0, p95    165.0, n 15) B    106.0 (iqr   51.0, p95    166.0, n 15)    -32.0  -23.2 %
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 15) B      0.0 (iqr    0.0, p95      0.0, n 15)     +0.0   +0.0 %
n<5 blik_t_wgpu_device blik      first-run    A    148.0 (iqr    0.0, p95    148.0, n  1) B    159.0 (iqr    0.0, p95    159.0, n  1)    +11.0   +7.4 %
FLAG blik_t_wgpu_device blik      warm         A    138.0 (iqr   53.0, p95    165.0, n 15) B    106.0 (iqr   51.0, p95    165.0, n 15)    -32.0  -23.2 %
n<5 blik_t_wgpu_instance blik      first-run    A     34.0 (iqr    0.0, p95     34.0, n  1) B     41.0 (iqr    0.0, p95     41.0, n  1)     +7.0  +20.6 %
     blik_t_wgpu_instance blik      warm         A     38.0 (iqr    3.0, p95     41.0, n 15) B     38.0 (iqr    6.0, p95     40.0, n 15)     +0.0   +0.0 %
n<5 blik_t_window      blik      first-run    A      7.0 (iqr    0.0, p95      7.0, n  1) B     10.0 (iqr    0.0, p95     10.0, n  1)     +3.0  +42.9 %
     blik_t_window      blik      warm         A      7.0 (iqr    2.0, p95     11.0, n 15) B      7.0 (iqr    2.0, p95     10.0, n 15)     +0.0   +0.0 %
n<5 blik_upload_ms     blik      first-run    A     11.0 (iqr    0.0, p95     11.0, n  1) B     11.4 (iqr    0.0, p95     11.4, n  1)     +0.4   +3.6 %
     blik_upload_ms     blik      warm         A     11.0 (iqr    0.3, p95     11.5, n 15) B     11.0 (iqr    0.5, p95     12.2, n 15)     +0.0   +0.0 %
n<5 idle_cpu           blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           blik      warm         A   4104.0 (iqr    0.0, p95   4104.0, n  3) B   4104.0 (iqr    0.0, p95   4104.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_rss           blik      warm         A 290104.0 (iqr  148.0, p95 290176.0, n  3) B 291572.0 (iqr 1740.0, p95 291736.0, n  3)  +1468.0   +0.5 %
n<5 idle_rss           qview     warm         A 446456.0 (iqr   40.0, p95 446488.0, n  3) B 446308.0 (iqr 19052.0, p95 446620.0, n  3)   -148.0   -0.0 %
n<5 idle_rss           swayimg   warm         A 194780.0 (iqr  652.0, p95 194832.0, n  3) B 194752.0 (iqr  444.0, p95 194900.0, n  3)    -28.0   -0.0 %
n<5 idle_vram          blik      warm         A 136772.0 (iqr    0.0, p95 136772.0, n  3) B 140716.0 (iqr 3944.0, p95 140716.0, n  3)  +3944.0   +2.9 %
n<5 idle_vram          qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_vram          swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
     idle_vram_dev_delta blik      warm         A  68408.0 (iqr 136816.0, p95 136816.0, n  6) B  68408.0 (iqr 140760.0, p95 140760.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta qview     warm         A  21124.0 (iqr 42224.0, p95  42236.0, n  6) B  21124.0 (iqr 42224.0, p95  42236.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta swayimg   warm         A  -2094.0 (iqr 4164.0, p95    -12.0, n  6) B  -2094.0 (iqr 4164.0, p95    -12.0, n  6)     +0.0   -0.0 %
n<5 next_t_image       blik      first-run    A     30.4 (iqr    0.0, p95     30.4, n  1) B     29.1 (iqr    0.0, p95     29.1, n  1)     -1.3   -4.3 %
     next_t_image       blik      warm         A     28.0 (iqr    7.2, p95     32.2, n 15) B     28.5 (iqr    7.0, p95     33.7, n 15)     +0.5   +1.8 %
n<5 next_t_image       qview     first-run    A     35.3 (iqr    0.0, p95     35.3, n  1) B     25.5 (iqr    0.0, p95     25.5, n  1)     -9.8  -27.8 %
     next_t_image       qview     warm         A     27.9 (iqr    6.9, p95     36.4, n 15) B     29.1 (iqr    8.3, p95     35.1, n 15)     +1.2   +4.3 %
n<5 next_t_image       swayimg   first-run    A     45.3 (iqr    0.0, p95     45.3, n  1) B     43.3 (iqr    0.0, p95     43.3, n  1)     -2.0   -4.4 %
     next_t_image       swayimg   warm         A     46.3 (iqr    8.9, p95     51.0, n 15) B     44.7 (iqr    8.5, p95     50.8, n 15)     -1.6   -3.5 %
n<5 open_ncc_fit       blik      first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       blik      warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      0.9 (iqr    0.0, p95      0.9, n 15)     +0.0   +0.0 %
n<5 open_ncc_fit       qview     first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       qview     warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      0.9 (iqr    0.0, p95      0.9, n 15)     +0.0   +0.0 %
n<5 open_ncc_fit       swayimg   first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       swayimg   warm         A      0.9 (iqr    0.0, p95      0.9, n 15) B      0.9 (iqr    0.0, p95      0.9, n 15)     +0.0   +0.0 %
n<5 open_t_change      blik      first-run    A    282.1 (iqr    0.0, p95    282.1, n  1) B    263.2 (iqr    0.0, p95    263.2, n  1)    -18.9   -6.7 %
FLAG open_t_change      blik      warm         A    187.8 (iqr   52.6, p95    228.2, n 15) B    155.1 (iqr   68.9, p95    228.0, n 15)    -32.7  -17.4 %
n<5 open_t_change      qview     first-run    A     53.6 (iqr    0.0, p95     53.6, n  1) B     53.6 (iqr    0.0, p95     53.6, n  1)     +0.0   +0.0 %
     open_t_change      qview     warm         A     53.4 (iqr    2.7, p95     60.1, n 15) B     52.8 (iqr    5.7, p95     59.2, n 15)     -0.6   -1.1 %
n<5 open_t_change      swayimg   first-run    A    159.5 (iqr    0.0, p95    159.5, n  1) B    149.1 (iqr    0.0, p95    149.1, n  1)    -10.4   -6.5 %
     open_t_change      swayimg   warm         A    153.7 (iqr    7.7, p95    159.0, n 15) B    152.2 (iqr    4.3, p95    157.3, n 15)     -1.5   -1.0 %
n<5 open_t_image       blik      first-run    A    340.1 (iqr    0.0, p95    340.1, n  1) B    337.7 (iqr    0.0, p95    337.7, n  1)     -2.4   -0.7 %
FLAG open_t_image       blik      warm         A    258.2 (iqr   59.7, p95    289.2, n 15) B    219.7 (iqr   57.0, p95    282.6, n 15)    -38.5  -14.9 %
n<5 open_t_image       qview     first-run    A    125.2 (iqr    0.0, p95    125.2, n  1) B    116.1 (iqr    0.0, p95    116.1, n  1)     -9.1   -7.3 %
     open_t_image       qview     warm         A    122.1 (iqr    6.1, p95    125.0, n 15) B    119.4 (iqr    9.6, p95    123.2, n 15)     -2.7   -2.2 %
n<5 open_t_image       swayimg   first-run    A    170.6 (iqr    0.0, p95    170.6, n  1) B    158.0 (iqr    0.0, p95    158.0, n  1)    -12.6   -7.4 %
     open_t_image       swayimg   warm         A    162.7 (iqr    6.1, p95    167.9, n 15) B    162.0 (iqr    5.8, p95    166.3, n 15)     -0.7   -0.4 %
n<5 open_t_map         blik      first-run    A    270.8 (iqr    0.0, p95    270.8, n  1) B    254.1 (iqr    0.0, p95    254.1, n  1)    -16.7   -6.2 %
FLAG open_t_map         blik      warm         A    176.9 (iqr   52.5, p95    209.3, n 15) B    146.6 (iqr   67.6, p95    214.0, n 15)    -30.3  -17.1 %
n<5 open_t_map         qview     first-run    A     53.3 (iqr    0.0, p95     53.3, n  1) B     40.9 (iqr    0.0, p95     40.9, n  1)    -12.4  -23.3 %
FLAG open_t_map         qview     warm         A     47.0 (iqr    8.7, p95     55.4, n 15) B     51.5 (iqr    7.9, p95     60.3, n 15)     +4.5   +9.6 %
n<5 open_t_map         swayimg   first-run    A    130.4 (iqr    0.0, p95    130.4, n  1) B    127.5 (iqr    0.0, p95    127.5, n  1)     -2.9   -2.2 %
     open_t_map         swayimg   warm         A    123.7 (iqr    4.9, p95    129.7, n 15) B    122.1 (iqr    8.0, p95    129.5, n 15)     -1.6   -1.3 %
n<5 probe_delta_internal blik      first-run    A     27.6 (iqr    0.0, p95     27.6, n  1) B     30.2 (iqr    0.0, p95     30.2, n  1)     +2.6   +9.4 %
FLAG probe_delta_internal blik      warm         A     26.9 (iqr    5.1, p95     32.7, n 15) B     23.4 (iqr    2.8, p95     26.6, n 15)     -3.5  -13.0 %

controls (qview, swayimg):
  control drift idle_vram_dev_delta: +0.0 %, -0.0 %
  control drift next_t_image: +4.3 %, -3.5 %
  control drift open_ncc_fit: +0.0 %, +0.0 %
  control drift open_t_change: -1.1 %, -1.0 %
  control drift open_t_image: -2.2 %, -0.4 %
  control drift open_t_map: +9.6 %, -1.3 %

rig differences (manifests):
  contender_cpus.cpus: small: 8-15,24-31 (L3 32 MB)  ->  all (unpinned)
  contender_cpus.mode: small  ->  all

11 flagged -> FAIL
```

