# gpu - verdicts

H-39 (a), journal 0105: blik's set_window swing vs the RX 9070 XT's DPM level - high (memory clock up, the core still sleeps), profile_peak (fixed clocks, no GFXOFF), auto

- 2026-10-09 08:03 gpu-high: done in 5.9 min (2026-10-09-desktop-gpu-gpu-high.csv)
- 2026-10-09 08:10 gpu-peak: done in 5.9 min (2026-10-09-desktop-gpu-gpu-peak.csv)
- 2026-10-09 08:16 gpu-auto: done in 5.9 min (2026-10-09-desktop-gpu-gpu-auto.csv)
- 2026-10-09 08:16 gpu-high-v-auto: FAIL - 8 flagged (gpu-high vs gpu-auto)

```
A: 2026-10-09-desktop-gpu-gpu-high.csv
B: 2026-10-09-desktop-gpu-gpu-auto.csv
threshold: max(5 %, 3 ms) for time metrics, 5 % otherwise; flagged only with n >= 5 both sides

n<5 blik_decode_ms     blik      first-run    A     74.4 (iqr    0.0, p95     74.4, n  1) B     73.2 (iqr    0.0, p95     73.2, n  1)     -1.2   -1.6 %
     blik_decode_ms     blik      warm         A     73.0 (iqr    0.8, p95     73.7, n 30) B     73.1 (iqr    1.1, p95     74.7, n 30)     +0.1   +0.1 %
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 30) B      0.0 (iqr    0.0, p95      0.0, n 30)     +0.0   +0.0 %
n<5 blik_t_app_new     blik      first-run    A    162.0 (iqr    0.0, p95    162.0, n  1) B    214.0 (iqr    0.0, p95    214.0, n  1)    +52.0  +32.1 %
FLAG blik_t_app_new     blik      warm         A    149.0 (iqr   58.0, p95    164.0, n 30) B    138.5 (iqr   56.0, p95    161.0, n 30)    -10.5   -7.0 %
n<5 blik_t_egui_winit  blik      first-run    A    162.0 (iqr    0.0, p95    162.0, n  1) B    214.0 (iqr    0.0, p95    214.0, n  1)    +52.0  +32.1 %
FLAG blik_t_egui_winit  blik      warm         A    149.0 (iqr   58.0, p95    164.0, n 30) B    138.5 (iqr   56.0, p95    161.0, n 30)    -10.5   -7.0 %
n<5 blik_t_event_loop  blik      first-run    A      4.0 (iqr    0.0, p95      4.0, n  1) B      2.0 (iqr    0.0, p95      2.0, n  1)     -2.0  -50.0 %
FLAG blik_t_event_loop  blik      warm         A      3.0 (iqr    4.0, p95      8.0, n 30) B      5.0 (iqr    5.0, p95      8.0, n 30)     +2.0  +66.7 %
n<5 blik_t_first_frame blik      first-run    A    184.0 (iqr    0.0, p95    184.0, n  1) B    250.0 (iqr    0.0, p95    250.0, n  1)    +66.0  +35.9 %
FLAG blik_t_first_frame blik      warm         A    177.0 (iqr   72.0, p95    197.0, n 30) B    168.0 (iqr   69.0, p95    193.0, n 30)     -9.0   -5.1 %
n<5 blik_t_integration blik      first-run    A    113.0 (iqr    0.0, p95    113.0, n  1) B    162.0 (iqr    0.0, p95    162.0, n  1)    +49.0  +43.4 %
FLAG blik_t_integration blik      warm         A    148.5 (iqr   58.0, p95    164.0, n 30) B    138.0 (iqr   55.0, p95    161.0, n 30)    -10.5   -7.1 %
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 30) B      0.0 (iqr    0.0, p95      0.0, n 30)     +0.0   +0.0 %
n<5 blik_t_wgpu_device blik      first-run    A    112.0 (iqr    0.0, p95    112.0, n  1) B    162.0 (iqr    0.0, p95    162.0, n  1)    +50.0  +44.6 %
FLAG blik_t_wgpu_device blik      warm         A    148.5 (iqr   57.0, p95    164.0, n 30) B    138.0 (iqr   56.0, p95    161.0, n 30)    -10.5   -7.1 %
n<5 blik_t_wgpu_instance blik      first-run    A     42.0 (iqr    0.0, p95     42.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -5.0  -11.9 %
     blik_t_wgpu_instance blik      warm         A     37.0 (iqr    1.0, p95     42.0, n 30) B     37.0 (iqr    1.0, p95     43.0, n 30)     +0.0   +0.0 %
n<5 blik_t_window      blik      first-run    A      5.0 (iqr    0.0, p95      5.0, n  1) B      7.0 (iqr    0.0, p95      7.0, n  1)     +2.0  +40.0 %
FLAG blik_t_window      blik      warm         A      8.0 (iqr    2.0, p95     12.0, n 30) B      7.5 (iqr    2.0, p95     13.0, n 30)     -0.5   -6.2 %
n<5 blik_upload_ms     blik      first-run    A     12.3 (iqr    0.0, p95     12.3, n  1) B     10.8 (iqr    0.0, p95     10.8, n  1)     -1.5  -12.2 %
     blik_upload_ms     blik      warm         A     10.9 (iqr    0.4, p95     11.6, n 30) B     11.1 (iqr    0.5, p95     11.4, n 30)     +0.2   +1.4 %
n<5 idle_cpu           blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           blik      warm         A   4104.0 (iqr    0.0, p95   4104.0, n  3) B   4104.0 (iqr    0.0, p95   4104.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_rss           blik      warm         A 291732.0 (iqr  416.0, p95 291948.0, n  3) B 291604.0 (iqr  408.0, p95 291744.0, n  3)   -128.0   -0.0 %
n<5 idle_rss           qview     warm         A 446432.0 (iqr  108.0, p95 446452.0, n  3) B 427840.0 (iqr 18724.0, p95 446360.0, n  3)  -18592.0   -4.2 %
n<5 idle_rss           swayimg   warm         A 194516.0 (iqr  528.0, p95 194900.0, n  3) B 194772.0 (iqr   52.0, p95 194788.0, n  3)   +256.0   +0.1 %
n<5 idle_vram          blik      warm         A 140716.0 (iqr    0.0, p95 140716.0, n  3) B 140716.0 (iqr    0.0, p95 140716.0, n  3)     +0.0   +0.0 %
n<5 idle_vram          qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_vram          swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
     idle_vram_dev_delta blik      warm         A  70380.0 (iqr 140760.0, p95 140760.0, n  6) B  70380.0 (iqr 140760.0, p95 140760.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta qview     warm         A  21124.0 (iqr 42224.0, p95  42236.0, n  6) B  21124.0 (iqr 42224.0, p95  42236.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta swayimg   warm         A  -2094.0 (iqr 4164.0, p95    -12.0, n  6) B  -2094.0 (iqr 4164.0, p95    -12.0, n  6)     +0.0   -0.0 %
n<5 next_t_image       blik      first-run    A     22.9 (iqr    0.0, p95     22.9, n  1) B     31.5 (iqr    0.0, p95     31.5, n  1)     +8.6  +37.6 %
     next_t_image       blik      warm         A     28.4 (iqr    7.0, p95     33.0, n 30) B     28.5 (iqr    7.0, p95     32.3, n 30)     +0.1   +0.5 %
n<5 next_t_image       qview     first-run    A     24.4 (iqr    0.0, p95     24.4, n  1) B     31.6 (iqr    0.0, p95     31.6, n  1)     +7.2  +29.5 %
     next_t_image       qview     warm         A     31.0 (iqr    2.4, p95     33.3, n 30) B     29.9 (iqr    4.2, p95     32.4, n 30)     -1.1   -3.4 %
n<5 next_t_image       swayimg   first-run    A     35.1 (iqr    0.0, p95     35.1, n  1) B     46.2 (iqr    0.0, p95     46.2, n  1)    +11.1  +31.6 %
     next_t_image       swayimg   warm         A     43.0 (iqr    7.1, p95     48.3, n 30) B     44.0 (iqr    5.8, p95     53.9, n 30)     +1.1   +2.6 %
n<5 open_ncc_fit       blik      first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       blik      warm         A      0.9 (iqr    0.0, p95      0.9, n 30) B      0.9 (iqr    0.0, p95      0.9, n 30)     +0.0   +0.0 %
n<5 open_ncc_fit       qview     first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       qview     warm         A      0.9 (iqr    0.0, p95      0.9, n 30) B      0.9 (iqr    0.0, p95      0.9, n 30)     +0.0   +0.0 %
n<5 open_ncc_fit       swayimg   first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       swayimg   warm         A      0.9 (iqr    0.0, p95      0.9, n 30) B      0.9 (iqr    0.0, p95      0.9, n 30)     +0.0   +0.0 %
n<5 open_t_change      blik      first-run    A    217.8 (iqr    0.0, p95    217.8, n  1) B    287.2 (iqr    0.0, p95    287.2, n  1)    +69.4  +31.9 %
     open_t_change      blik      warm         A    201.7 (iqr   75.6, p95    221.4, n 30) B    200.8 (iqr   70.5, p95    221.3, n 30)     -0.8   -0.4 %
n<5 open_t_change      qview     first-run    A     52.6 (iqr    0.0, p95     52.6, n  1) B     53.4 (iqr    0.0, p95     53.4, n  1)     +0.8   +1.5 %
     open_t_change      qview     warm         A     52.0 (iqr    1.1, p95     53.3, n 30) B     52.5 (iqr    2.1, p95     59.2, n 30)     +0.4   +0.8 %
n<5 open_t_change      swayimg   first-run    A    143.7 (iqr    0.0, p95    143.7, n  1) B    159.0 (iqr    0.0, p95    159.0, n  1)    +15.3  +10.6 %
     open_t_change      swayimg   warm         A    148.6 (iqr    7.4, p95    177.2, n 30) B    151.3 (iqr    8.0, p95    160.4, n 30)     +2.7   +1.8 %
n<5 open_t_image       blik      first-run    A    283.9 (iqr    0.0, p95    283.9, n  1) B    331.4 (iqr    0.0, p95    331.4, n  1)    +47.5  +16.7 %
     open_t_image       blik      warm         A    263.4 (iqr   56.5, p95    281.3, n 30) B    254.2 (iqr   50.3, p95    280.6, n 30)     -9.2   -3.5 %
n<5 open_t_image       qview     first-run    A    112.4 (iqr    0.0, p95    112.4, n  1) B    117.2 (iqr    0.0, p95    117.2, n  1)     +4.8   +4.3 %
     open_t_image       qview     warm         A    115.0 (iqr    2.1, p95    121.5, n 30) B    116.2 (iqr    4.0, p95    124.7, n 30)     +1.2   +1.0 %
n<5 open_t_image       swayimg   first-run    A    152.5 (iqr    0.0, p95    152.5, n  1) B    168.0 (iqr    0.0, p95    168.0, n  1)    +15.5  +10.2 %
     open_t_image       swayimg   warm         A    157.4 (iqr    7.0, p95    186.0, n 30) B    160.3 (iqr    7.8, p95    168.9, n 30)     +2.9   +1.8 %
n<5 open_t_map         blik      first-run    A    201.6 (iqr    0.0, p95    201.6, n  1) B    265.8 (iqr    0.0, p95    265.8, n  1)    +64.2  +31.8 %
     open_t_map         blik      warm         A    191.6 (iqr   72.0, p95    211.1, n 30) B    184.7 (iqr   70.9, p95    209.7, n 30)     -6.9   -3.6 %
n<5 open_t_map         qview     first-run    A     52.7 (iqr    0.0, p95     52.7, n  1) B     51.5 (iqr    0.0, p95     51.5, n  1)     -1.2   -2.3 %
     open_t_map         qview     warm         A     52.0 (iqr    2.8, p95     53.5, n 30) B     51.5 (iqr    7.5, p95     54.4, n 30)     -0.5   -1.0 %
n<5 open_t_map         swayimg   first-run    A    112.9 (iqr    0.0, p95    112.9, n  1) B    126.0 (iqr    0.0, p95    126.0, n  1)    +13.1  +11.6 %
     open_t_map         swayimg   warm         A    120.0 (iqr    8.2, p95    142.7, n 30) B    121.2 (iqr    7.7, p95    130.1, n 30)     +1.2   +1.0 %
n<5 probe_delta_internal blik      first-run    A     24.2 (iqr    0.0, p95     24.2, n  1) B     25.1 (iqr    0.0, p95     25.1, n  1)     +0.9   +3.7 %
FLAG probe_delta_internal blik      warm         A     22.0 (iqr    4.0, p95     28.4, n 30) B     23.9 (iqr    4.0, p95     27.7, n 30)     +1.9   +8.9 %

controls (qview, swayimg):
  control drift idle_vram_dev_delta: +0.0 %, -0.0 %
  control drift next_t_image: -3.4 %, +2.6 %
  control drift open_ncc_fit: +0.0 %, +0.0 %
  control drift open_t_change: +0.8 %, +1.8 %
  control drift open_t_image: +1.0 %, +1.8 %
  control drift open_t_map: -1.0 %, +1.0 %

rig differences (manifests):
  none

8 flagged -> FAIL
```

- 2026-10-09 08:16 gpu-peak-v-auto: FAIL - 4 flagged (gpu-peak vs gpu-auto)

```
A: 2026-10-09-desktop-gpu-gpu-peak.csv
B: 2026-10-09-desktop-gpu-gpu-auto.csv
threshold: max(5 %, 3 ms) for time metrics, 5 % otherwise; flagged only with n >= 5 both sides

n<5 blik_decode_ms     blik      first-run    A     73.6 (iqr    0.0, p95     73.6, n  1) B     73.2 (iqr    0.0, p95     73.2, n  1)     -0.4   -0.5 %
     blik_decode_ms     blik      warm         A     73.3 (iqr    0.8, p95     74.5, n 30) B     73.1 (iqr    1.1, p95     74.7, n 30)     -0.2   -0.3 %
n<5 blik_scale_ms      blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_scale_ms      blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 30) B      0.0 (iqr    0.0, p95      0.0, n 30)     +0.0   +0.0 %
n<5 blik_t_app_new     blik      first-run    A    203.0 (iqr    0.0, p95    203.0, n  1) B    214.0 (iqr    0.0, p95    214.0, n  1)    +11.0   +5.4 %
     blik_t_app_new     blik      warm         A    137.0 (iqr   54.0, p95    161.0, n 30) B    138.5 (iqr   56.0, p95    161.0, n 30)     +1.5   +1.1 %
n<5 blik_t_egui_winit  blik      first-run    A    203.0 (iqr    0.0, p95    203.0, n  1) B    214.0 (iqr    0.0, p95    214.0, n  1)    +11.0   +5.4 %
     blik_t_egui_winit  blik      warm         A    137.0 (iqr   54.0, p95    161.0, n 30) B    138.5 (iqr   56.0, p95    161.0, n 30)     +1.5   +1.1 %
n<5 blik_t_event_loop  blik      first-run    A      8.0 (iqr    0.0, p95      8.0, n  1) B      2.0 (iqr    0.0, p95      2.0, n  1)     -6.0  -75.0 %
FLAG blik_t_event_loop  blik      warm         A      3.0 (iqr    4.0, p95      7.0, n 30) B      5.0 (iqr    5.0, p95      8.0, n 30)     +2.0  +66.7 %
n<5 blik_t_first_frame blik      first-run    A    238.0 (iqr    0.0, p95    238.0, n  1) B    250.0 (iqr    0.0, p95    250.0, n  1)    +12.0   +5.0 %
     blik_t_first_frame blik      warm         A    166.5 (iqr   70.0, p95    194.0, n 30) B    168.0 (iqr   69.0, p95    193.0, n 30)     +1.5   +0.9 %
n<5 blik_t_integration blik      first-run    A    146.0 (iqr    0.0, p95    146.0, n  1) B    162.0 (iqr    0.0, p95    162.0, n  1)    +16.0  +11.0 %
     blik_t_integration blik      warm         A    137.0 (iqr   54.0, p95    161.0, n 30) B    138.0 (iqr   55.0, p95    161.0, n 30)     +1.0   +0.7 %
n<5 blik_t_run_native  blik      first-run    A      0.0 (iqr    0.0, p95      0.0, n  1) B      0.0 (iqr    0.0, p95      0.0, n  1)     +0.0   +0.0 %
     blik_t_run_native  blik      warm         A      0.0 (iqr    0.0, p95      0.0, n 30) B      0.0 (iqr    0.0, p95      0.0, n 30)     +0.0   +0.0 %
n<5 blik_t_wgpu_device blik      first-run    A    146.0 (iqr    0.0, p95    146.0, n  1) B    162.0 (iqr    0.0, p95    162.0, n  1)    +16.0  +11.0 %
     blik_t_wgpu_device blik      warm         A    137.0 (iqr   54.0, p95    161.0, n 30) B    138.0 (iqr   56.0, p95    161.0, n 30)     +1.0   +0.7 %
n<5 blik_t_wgpu_instance blik      first-run    A     39.0 (iqr    0.0, p95     39.0, n  1) B     37.0 (iqr    0.0, p95     37.0, n  1)     -2.0   -5.1 %
     blik_t_wgpu_instance blik      warm         A     36.5 (iqr    3.0, p95     43.0, n 30) B     37.0 (iqr    1.0, p95     43.0, n 30)     +0.5   +1.4 %
n<5 blik_t_window      blik      first-run    A      8.0 (iqr    0.0, p95      8.0, n  1) B      7.0 (iqr    0.0, p95      7.0, n  1)     -1.0  -12.5 %
FLAG blik_t_window      blik      warm         A      7.0 (iqr    4.0, p95     12.0, n 30) B      7.5 (iqr    2.0, p95     13.0, n 30)     +0.5   +7.1 %
n<5 blik_upload_ms     blik      first-run    A     11.8 (iqr    0.0, p95     11.8, n  1) B     10.8 (iqr    0.0, p95     10.8, n  1)     -1.0   -8.5 %
     blik_upload_ms     blik      warm         A     11.1 (iqr    0.5, p95     13.7, n 30) B     11.1 (iqr    0.5, p95     11.4, n 30)     -0.0   -0.5 %
n<5 idle_cpu           blik      warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_cpu           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           blik      warm         A   4104.0 (iqr    0.0, p95   4104.0, n  3) B   4104.0 (iqr    0.0, p95   4104.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_gtt           swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_rss           blik      warm         A 290196.0 (iqr  164.0, p95 290284.0, n  3) B 291604.0 (iqr  408.0, p95 291744.0, n  3)  +1408.0   +0.5 %
n<5 idle_rss           qview     warm         A 446444.0 (iqr  148.0, p95 446528.0, n  3) B 427840.0 (iqr 18724.0, p95 446360.0, n  3)  -18604.0   -4.2 %
n<5 idle_rss           swayimg   warm         A 194696.0 (iqr  308.0, p95 194760.0, n  3) B 194772.0 (iqr   52.0, p95 194788.0, n  3)    +76.0   +0.0 %
n<5 idle_vram          blik      warm         A 136772.0 (iqr    0.0, p95 136772.0, n  3) B 140716.0 (iqr    0.0, p95 140716.0, n  3)  +3944.0   +2.9 %
n<5 idle_vram          qview     warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
n<5 idle_vram          swayimg   warm         A      0.0 (iqr    0.0, p95      0.0, n  3) B      0.0 (iqr    0.0, p95      0.0, n  3)     +0.0   +0.0 %
     idle_vram_dev_delta blik      warm         A  68408.0 (iqr 136816.0, p95 136816.0, n  6) B  70380.0 (iqr 140760.0, p95 140760.0, n  6)  +1972.0   +2.9 %
     idle_vram_dev_delta qview     warm         A  21124.0 (iqr 42224.0, p95  42236.0, n  6) B  21124.0 (iqr 42224.0, p95  42236.0, n  6)     +0.0   +0.0 %
     idle_vram_dev_delta swayimg   warm         A  -2094.0 (iqr 4164.0, p95    -12.0, n  6) B  -2094.0 (iqr 4164.0, p95    -12.0, n  6)     +0.0   -0.0 %
n<5 next_t_image       blik      first-run    A     31.0 (iqr    0.0, p95     31.0, n  1) B     31.5 (iqr    0.0, p95     31.5, n  1)     +0.5   +1.6 %
     next_t_image       blik      warm         A     26.7 (iqr    7.9, p95     32.6, n 30) B     28.5 (iqr    7.0, p95     32.3, n 30)     +1.8   +6.7 %
n<5 next_t_image       qview     first-run    A     31.0 (iqr    0.0, p95     31.0, n  1) B     31.6 (iqr    0.0, p95     31.6, n  1)     +0.6   +1.9 %
FLAG next_t_image       qview     warm         A     25.9 (iqr    5.9, p95     32.7, n 30) B     29.9 (iqr    4.2, p95     32.4, n 30)     +4.0  +15.4 %
n<5 next_t_image       swayimg   first-run    A     47.1 (iqr    0.0, p95     47.1, n  1) B     46.2 (iqr    0.0, p95     46.2, n  1)     -0.9   -1.9 %
     next_t_image       swayimg   warm         A     42.0 (iqr    5.7, p95     46.1, n 30) B     44.0 (iqr    5.8, p95     53.9, n 30)     +2.1   +5.0 %
n<5 open_ncc_fit       blik      first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       blik      warm         A      0.9 (iqr    0.0, p95      0.9, n 30) B      0.9 (iqr    0.0, p95      0.9, n 30)     +0.0   +0.0 %
n<5 open_ncc_fit       qview     first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       qview     warm         A      0.9 (iqr    0.0, p95      0.9, n 30) B      0.9 (iqr    0.0, p95      0.9, n 30)     +0.0   +0.0 %
n<5 open_ncc_fit       swayimg   first-run    A      0.9 (iqr    0.0, p95      0.9, n  1) B      0.9 (iqr    0.0, p95      0.9, n  1)     +0.0   +0.0 %
     open_ncc_fit       swayimg   warm         A      0.9 (iqr    0.0, p95      0.9, n 30) B      0.9 (iqr    0.0, p95      0.9, n 30)     +0.0   +0.0 %
n<5 open_t_change      blik      first-run    A    272.4 (iqr    0.0, p95    272.4, n  1) B    287.2 (iqr    0.0, p95    287.2, n  1)    +14.8   +5.4 %
     open_t_change      blik      warm         A    193.3 (iqr   68.5, p95    225.9, n 30) B    200.8 (iqr   70.5, p95    221.3, n 30)     +7.5   +3.9 %
n<5 open_t_change      qview     first-run    A     52.3 (iqr    0.0, p95     52.3, n  1) B     53.4 (iqr    0.0, p95     53.4, n  1)     +1.1   +2.1 %
     open_t_change      qview     warm         A     51.6 (iqr    1.4, p95     54.6, n 30) B     52.5 (iqr    2.1, p95     59.2, n 30)     +0.9   +1.6 %
n<5 open_t_change      swayimg   first-run    A    148.1 (iqr    0.0, p95    148.1, n  1) B    159.0 (iqr    0.0, p95    159.0, n  1)    +10.9   +7.4 %
     open_t_change      swayimg   warm         A    151.9 (iqr    8.3, p95    160.3, n 30) B    151.3 (iqr    8.0, p95    160.4, n 30)     -0.6   -0.4 %
n<5 open_t_image       blik      first-run    A    321.4 (iqr    0.0, p95    321.4, n  1) B    331.4 (iqr    0.0, p95    331.4, n  1)    +10.0   +3.1 %
     open_t_image       blik      warm         A    254.4 (iqr   48.6, p95    281.9, n 30) B    254.2 (iqr   50.3, p95    280.6, n 30)     -0.2   -0.1 %
n<5 open_t_image       qview     first-run    A    112.9 (iqr    0.0, p95    112.9, n  1) B    117.2 (iqr    0.0, p95    117.2, n  1)     +4.3   +3.8 %
     open_t_image       qview     warm         A    116.5 (iqr    4.5, p95    123.4, n 30) B    116.2 (iqr    4.0, p95    124.7, n 30)     -0.3   -0.3 %
n<5 open_t_image       swayimg   first-run    A    157.2 (iqr    0.0, p95    157.2, n  1) B    168.0 (iqr    0.0, p95    168.0, n  1)    +10.8   +6.9 %
     open_t_image       swayimg   warm         A    160.6 (iqr    7.4, p95    168.7, n 30) B    160.3 (iqr    7.8, p95    168.9, n 30)     -0.2   -0.1 %
n<5 open_t_map         blik      first-run    A    253.6 (iqr    0.0, p95    253.6, n  1) B    265.8 (iqr    0.0, p95    265.8, n  1)    +12.2   +4.8 %
     open_t_map         blik      warm         A    181.9 (iqr   68.8, p95    210.5, n 30) B    184.7 (iqr   70.9, p95    209.7, n 30)     +2.8   +1.5 %
n<5 open_t_map         qview     first-run    A     52.4 (iqr    0.0, p95     52.4, n  1) B     51.5 (iqr    0.0, p95     51.5, n  1)     -0.9   -1.7 %
     open_t_map         qview     warm         A     50.9 (iqr   12.6, p95     53.5, n 30) B     51.5 (iqr    7.5, p95     54.4, n 30)     +0.6   +1.3 %
n<5 open_t_map         swayimg   first-run    A    115.3 (iqr    0.0, p95    115.3, n  1) B    126.0 (iqr    0.0, p95    126.0, n  1)    +10.7   +9.3 %
     open_t_map         swayimg   warm         A    124.9 (iqr    5.6, p95    132.6, n 30) B    121.2 (iqr    7.7, p95    130.1, n 30)     -3.8   -3.0 %
n<5 probe_delta_internal blik      first-run    A     21.8 (iqr    0.0, p95     21.8, n  1) B     25.1 (iqr    0.0, p95     25.1, n  1)     +3.3  +15.1 %
FLAG probe_delta_internal blik      warm         A     21.9 (iqr    2.4, p95     26.2, n 30) B     23.9 (iqr    4.0, p95     27.7, n 30)     +2.1   +9.6 %

controls (qview, swayimg):
  control drift idle_vram_dev_delta: +0.0 %, -0.0 %
  control drift next_t_image: +15.4 %, +5.0 %
  control drift open_ncc_fit: +0.0 %, +0.0 %
  control drift open_t_change: +1.6 %, -0.4 %
  control drift open_t_image: -0.3 %, -0.1 %
  control drift open_t_map: +1.3 %, -3.0 %

rig differences (manifests):
  none

4 flagged -> FAIL
```

