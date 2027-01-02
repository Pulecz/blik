# blik - BENCHMARKS

Measured, not claimed. Every number here comes from `bench/` (an external screen probe that
times all viewers the same way), the raw CSV is committed, and `plot.py` regenerates the
tables and charts from it. Re-run on every release; the history stays in `bench/results/`.

**Own stamps on a real screen read high (bench_kit D-147, 2026-12-22).** On testpc's screen blik's own
first-paint stamp came 137 ms later while the screen probe (`probes.region`, grim in a loop) sampled:
216.8 ms against 80.2 without a probe, 24 runs each. bench.py's probe samples from the window's map on,
so every display batch here carries some of it, in the stamp and in the screen time after it: B-1 to B-11,
B-13, B-14, B-18, B-19, B-22, B-39, the fleet's display batches, and each "probe - stamp" figure (marked
[probe] below). Its size on DP-1 is not measured. Viewers were compared under the same probe. Headless
numbers are untouched, and so are the runs without a screen probe (the Toshiba's table).

## Benchmarks by id
Every recorded bench run, oldest first (standard rule 16; numbered 2026-10-24, journal 0177).
Cited `image_viewer_organizator:B-n` outside this repo. Spikes keep their S-n (owner
2026-10-24). Several runs of one day are ordered by their verdict times where they have
them, UNVERIFIED where not. Machines: desktop is the owner's desktop (DP-1 its screen),
testpc, z20 and yoga3050 are bench_kit's fleet boxes.

| id | date | builds compared | machines | result | journal |
|---|---|---|---|---|---|
| B-1 | 2026-08-29 | blik 0.4.1 vs 6 viewers | desktop DP-1 | blik last of seven to the screen (269 ms warm); g80-jpeg | 0023 |
| B-2 | 2026-09-01 | blik 0.4.1 vs 11 viewers | desktop DP-1 | blik 9th of twelve (241 ms warm), startup not decode; pics2 too. Section "Verdict (2026-09-01)" | 0023 (UNVERIFIED) |
| B-3 | 2026-10-06 | blik 0.6.0 | desktop DP-1 | quick bench (H-2) | 0037 |
| B-4 | 2026-10-08 | blik 0.6.24, every viewer | desktop DP-1 + headless | overnight: repeat check FAIL, recorded, NOT a baseline (`overnight.verdict.md`) | 0102 |
| B-5 | 2026-10-09 | blik, placements | desktop DP-1 | `placement.verdict.md`: the ~50 ms swing is wgpu's `set_window` at every `--cpus` | 0105 |
| B-6 | 2026-10-09 | blik, GPU power states | desktop DP-1 | `gpu.verdict.md`: the GPU's power state ruled out | 0106 |
| B-7 | 2026-10-09 | blik, the probe waiting for the map (D-117) | desktop DP-1 | `probecheck.verdict.md`: blik's image 254 -> 152 ms, no swing | 0109 |
| B-8 | 2026-10-11 | blik + 2 viewers, A / B / C | desktop DP-1 | `reliability.verdict.md`: repeat check FAIL on sway's titlebar | 0114 |
| B-9 | 2026-10-11 | pics2 calibrate, XnViewMP 50 -> 60 MP | desktop DP-1 | `t058-dp1.verdict.md`: pics2 met; XnViewMP flat in its chrome | 0114 |
| B-10 | 2026-10-11 | DP-1 vs headless twins | desktop | `parity.verdict.md`: parity day 1 FAIL on window metrics, blik's timers PASS | 0114 |
| B-11 | 2026-10-11 | 3 viewers, no titlebar | desktop DP-1 | `t060-dp1.verdict.md`: A/B PASS, A/C FAIL on the probe's delay (T-061) | 0117 |
| B-12 | 2026-10-12 | headless A vs B | desktop headless | `t076-check.verdict.md`: PASS | 0143 |
| B-13 | 2026-10-12 | 3 viewers after a fresh boot | desktop DP-1 | `t061-repeat.verdict.md`: repeat check PASS | 0144 |
| B-14 | 2026-10-12 | DP-1 vs headless twins | desktop | `parity2.verdict.md`: parity day 2, 3 flagged | 0145 |
| B-15 | 2026-10-12 | blik 0.6.31 vs mpv 0.41 (IPC) | desktop headless | section "T-067: the media library organizer's commands" | 0134 (order in the day UNVERIFIED) |
| B-16 | 2026-10-12 | blik 0.6.31 vs magick / vips / jpegoptim / oxipng / exiftool | desktop, no display | section "T-067: blik's batch commands"; rename rerun 2026-10-16 | 0134 (order in the day UNVERIFIED) |
| B-17 | 2026-10-12 | blik + controls, public-* sets | desktop headless | `t068-check.verdict.md` | 0147 |
| B-18 | 2026-10-13 | DP-1 vs headless twins | desktop | `parity3.verdict.md`: 1 flagged | 0149 |
| B-19 | 2026-10-13 | blik 0.6.36 + swayimg + qview, CC0 sets | desktop DP-1 | `baseline-public.verdict.md`: the baseline, repeat check PASS; section "Baseline on the CC0 sets" | 0149 |
| B-20 | 2026-10-13 | blik 0.6.38 | z20 vs desktop | section "R-7: a slow laptop": a 15.8 MP open paints in 228 ms | 0153 |
| B-21 | 2026-10-13 | blik (libwebp) + controls | desktop headless | `t083-webp.verdict.md`; section "T-083" | 0154 |
| B-22 | 2026-10-15 | blik 0.6.38 | desktop DP-1 | `t081-dp1.verdict.md`: big JPEGs; section "T-081" | 0151 |
| B-23 | 2026-10-16 | blik (libjxl) | desktop headless | section "T-105" | 0161 (order in the day UNVERIFIED) |
| B-24 | 2026-10-16 | blik + controls, public-strips | desktop headless | `t084-strips.verdict.md` | 0162 (order in the day UNVERIFIED) |
| B-25 | 2026-10-16 | blik 0.6.39 alone | testpc OLED, z20 panel | section "Other screens" | 0160 (order in the day UNVERIFIED) |
| B-26 | 2026-10-16 | blik 0.6.41 / 0.6.42 (system libjxl) | z20, testpc | JPEG XL on each box's screen (section "Other screens") | 0166, 0168 |
| B-27 | 2026-10-16 | blik on glow vs wgpu | desktop headless | section "T-117": the 5 % bar missed on VRAM | 0170 (order in the day UNVERIFIED) |
| B-28 | 2026-10-17 | blik 0.6.45 vs mpv 0.41, 24 clips | z20, testpc, yoga3050 | `2026-10-17-videos-fleet.verdict.md`; section "Videos ... batch 1" | 0176 |
| B-29 | 2026-10-25 | blik 0.6.50 vs mpv 0.41, 24 clips (batch 1 again) | testpc, z20, laptop | `2026-10-25-videos-b29.verdict.md`; section "Videos ... B-29": B-28 repeats, no playback regression; laptop 48 PASS | 0181 |
| B-30 | 2026-10-26 | blik 0.6.51 (817c4fd's crates) vs swayimg 5.6 (and xnviewmp on z20), public formats / camera / sizes, `--next` on camera and sizes: the four T-123 rows (peak memory, CPU per open and next) | testpc, z20, laptop (yoga3050 retired) | section "Peak memory and CPU per open and next ... B-30"; display only (bench_kit:D-091); swayimg's sizes next unseen on z20 (T-152); its public-sizes next was a-1mp -> b-12mp, one photo (T-186) | 0190 |
| B-31 | 2026-10-25 | blik 817c4fd (A', one RGBA buffer) vs its parent's decode (6bf0475), `just memcap-test`: a 216 MP picture in 7 files under 512 / 1024 / 1536 / 2048 MiB caps | desktop (headless) | PNG peak 1868 -> 1250 MB, shown at 1.5 GiB where the parent is killed; TIFF 1745 -> 1540, the same; JPEG 924 both; turned JPEG 1749, HEIF 1862, JPEG XL 1801 (killed even at 512), lossless WebP 1727 unchanged (T-148 .. T-151); filed late, 2026-10-29 | 0188 |
| B-32 | 2026-10-29 | blik with T-149 (JPEG XL by session) vs 817c4fd, `just memcap-test ref=PATH jxl`: the 216 MP JPEG XL under 512 / 1024 / 1536 / 2048 MiB caps | desktop (headless) | refused at 512 (85 MB; was killed), killed at 1024 in both, shown at 1536 (1484 MB; was killed), 2048: 1800 -> 1483 MB; times not results (load1 5 after the build) | 0193 |
| B-33 | 2026-10-29 | blik with T-151 (EXIF flips in place) vs 817c4fd, `scripts/memcap-test.py --formats jpg,jpg-turned` plus the 216 MP JPEG tagged orientation 3 and 5 (`--extra`) | desktop (headless) | orientation 3: 1748 -> 926 MB, shown at 1 GiB (was killed); 5: shown at 2 GiB with 1750 MB (was killed, three buffers); upright and 6 unchanged; times not results (another project's podman load, load1 8-12) | 0194 |
| B-34 | 2026-10-29 | blik at 894e58d vs 817c4fd, `scripts/memcap-test.py --formats webp,webp-lossy`: a 12000 x 16383 WebP lossless and lossy | desktop (headless) | lossless 1728 MiB (about 2 x its 750 MiB RGBA plus the 168 MiB file), shown only at 2 GiB; lossy 821 MiB, shown at 1 GiB; both builds equal: libwebp's lossless decoder keeps its own ARGB picture (T-150 closed, stays) | - (TASKS T-150) |
| B-35 | 2026-10-29 | blik with T-154 (quarter turns in strips) vs aff241a, `scripts/memcap-test.py --formats jpg-turned` plus the 216 MP JPEG at orientations 5 / 7 / 8 and a 17.7 MP camera photo at 6 (`--extra`), caps 512 .. 2048 MiB | desktop (headless) | 216 MP at 5 / 6 / 7 / 8: 1748 -> 1133 MiB, shown at 1.5 GiB where aff241a is killed, 1057-1071 ms against 653-709 (load1 9 -> 7 from the build before it: times indicative); the camera photo unchanged (203 vs 201 MiB, 67 ms): the whole decode below 100 MP | 0196 |
| B-36 | 2026-10-30 | blik 0.6.52 vs 0.6.51 (tags), B-30's suite: public formats / camera / sizes, `--next` on camera and sizes, the four T-123 rows; ABBA, n = 20 a side | testpc, z20, laptop; desktop headless 2026-11-03 (bench_kit:D-092) | section "0.6.52 against 0.6.51 ... B-36": 8 of 9 display compares PASS, desktop headless 3 of 3 PASS, laptop formats FAIL on a lower open peak (311 -> 289 MiB); every time and CPU row unflagged; testpc's formats peak bimodal (T-156); its public-sizes next was a-1mp -> b-12mp, one photo (T-186) | 0197 |
| B-37 | 2026-11-03 | blik 0.6.53 (vendored eframe) vs e180ea7 (T-017, crates.io eframe 0.36.2) vs the same + libmpv loaded at the first video (D-214); glow, and vulkan for the last two | desktop headless | section "T-016: blik's start ... B-37": T-017 0 flagged PASS; the libmpv cut 7 flagged, all gains: window map 66.4 -> 29.9 ms, image 121.8 -> 81.6, open CPU 130 -> 90 ms, peak 196.8 -> 157.5 MB | 0202 |
| B-38 | 2026-11-03 | bench.py as of a59a44a vs T-055's (bench_kit's probes, manifest version 2), the same blik a59a44a, glow | desktop headless | section "T-055: bench.py on bench_kit's probes ... B-38": 0 flagged PASS; its before batch against B-37's dlopen2 FAILs on the probe's delay only (image +7 ms, blik's stamps equal) | 0203 |
| B-39 | 2026-11-03 | blik a59a44a through bench.py f4e3e83 + the strip seed; DP-1 `--quick` and the pics2 calibrate against 2026-10-11 | desktop DP-1 | section "T-016 + T-055 on DP-1 ... B-39": blik map 33.0 ms warm (T-016's bar 100 PASS); calibrate 12 of 12 found once blik's seed turns strip detection off | 0203 |
| B-40 | 2026-11-03 | blik 0.6.54 (809ad50, T-156's stamps), public-formats set, blik alone, n = 20 (+ a warm run), the open peak split by `open_ahead_done` (bench_kit, its journal 0112) | testpc display (bench_kit) | one mode: `open_vmhwm` median 307.9 MiB (306.4-309.8); all 21 runs `open_ahead_done` = 1, none near B-36's 340 MiB high mode: the read-ahead race lead ruled out; base about 320 -> 308 MiB since 0.6.51 / 0.6.52 (lead UNVERIFIED: D-214); foreign busy cores 0.65 mean | 0205, 0209 |
| B-41 | 2026-11-03 | blik with T-148 (HEIF grids tile by tile, D-216) vs 0.6.53's package: `scripts/memcap-test.py --formats heif` (the 216 MP grid HEIF, 2048 px tiles) under 1024 / 1536 / 2048 MiB caps, and a 12 MP grid HEIC (8 x 6 tiles of 512 px) through `--selftest-decode`, 20 rounds alternating | desktop (headless) | 216 MP: 0.6.53 killed at 1024 and 1536, 1857 MiB at 2048; T-148 1052-1054 MiB (1.28x RGBA) shown at 1536 and 2048, killed at 1024 (1040), 0.81x the time; 12 MP: 138 -> 114.5 ms (0.83x; tile rows per worker had been 1.109x) | 0206 |
| B-42 | 2026-11-05 | blik e275e7f (0.6.54 + the plugin rows) vs the same with T-165 (the fit copy wakes the app), bench.py with T-153's stamps (`next_p2_*`, `next_p3_start_ms`), `--next --runs 10` on public-sizes and public-camera, blik alone | desktop (headless) | section "T-153: when blik's next picture is decoded ... B-42": picture 2 read ahead in 50 of 50 warm runs, its decode done 1.53-1.57 s before the key (median), next 23.3 ms (sizes) / 27.2 ms (camera); picture 3's decode started 9.9 ms after the key (median), 8 decodes waited for it; with T-165 1420 ms before it, 1 decode after it; the next's CPU 50 -> 60 ms (10 ms steps, unchanged); its public-sizes next was a-1mp -> b-12mp, one photo (T-186) | 0216 |
| B-43 | 2026-11-05 | blik 0.6.55 (`/usr/bin/blik`) vs HEAD d9359ef (T-166, T-092), `bench.py --lut --runs 10` on public-camera, blik alone | desktop (headless) | section "T-167: what one shift+l costs ... B-43": the same on a ten-photo folder; fit copy key to screen 109.4 / 106.4 ms (plugin 93.2 / 92.1 ms, 1888 x 1416); zoomed once 94.4 / 96.2 ms (the fit copy first), the full decode's LUT 519.4 / 518.2 ms after the key | 0220 |
| B-44 | 2026-11-05 | blik HEAD (0.6.55 + T-166, T-092), swayimg 5.7, qView 7.1, `bench.py --riffle --runs 10` on public-riffle (300 pictures; first 200, kept as `t146-set200`) | desktop (headless) | section "T-146: the held-key riffle ... B-44": Right held 10 s = 236 keys (600 ms delay, 25 a second); 23.4 / 23.4 / 23.5 pictures a second, "skipped" 2 / 1 / 1 (probe misses: blik's own count 236 of 236); gap p95 44.0 / 61.0 / 44.7 ms; settle 0 / 23.2 / 0 ms; CPU 5.4 / 15.0 / 6.8 s; VmHWM growth 184 / 143 / 345 MB | 0221 |
| B-45 | 2026-11-05 | blik 0.6.37 and 0.6.39 (rebuilt from their tags, that era's bench-build features) vs HEAD (0.6.55 + T-166, T-092), `bench.py --next --runs 10` on public-camera, blik alone | desktop (headless) | section "T-110: the next picture's one-frame step ... B-45": next_t_image median 22.2 / 21.7 / 25.9 ms (11 runs each); DP-1's 0.6.37 -> 0.6.39 step does not show headless; HEAD 10 of 11 runs in the probe's upper group (T-168; the glow renderer, not a release, B-52); next_vmhwm 331 / 293 / 269 MB | 0222 |
| B-46 | 2026-11-05 | blik HEAD (ef0e0d1) vs swayimg vs qView, `bench.py --riffle --runs 10` on public-riffle (300 pictures) | testpc, z20, laptop | section "The fleet's runs of 2026-11-06 ... B-54, B-47, B-46, B-48": blik 0091d6e (0.6.58); pictures a second testpc 17.9 / 16.6 / 10.9, laptop 18.6 / 22.1 / 16.1 (swayimg rerun 4.5 h later: bench.py's preflight, fixed); blik's own count 182 / 190 of 236 (B-44 headless 236); z20 blik 1.5-1.8 a second, 16-19 shown, ended by a grim timeout (T-174, T-175); laptop's session ran geoclue's demo agent from its boot (bench_kit's handoff 2026-11-07; its effect UNVERIFIED). T-414 (2026-12-14): testpc's column may come from a 2560x60 window (bench_kit's handoff 2026-12-10, its rig to 0.2.62); whether a fullscreen window filled the output was asked of bench_kit, whose answer (2026-12-19, kit journals 0156 and 0189) keeps this column: a screen-on run on testpc's own sway (`--rig display`, `fleet --display on`), never the private rig that drew the 60 px strip; z20 and laptop stand. | journal 0231 |
| B-47 | 2026-11-05 | blik HEAD (ef0e0d1) vs mpv, `video-bench.py --set public-videos-2` (5 pairs, both conditions) | testpc, z20, laptop | same section: blik 0091d6e (0.6.58); PASS / FAIL / BOTH-DROP of 24: laptop 24 / 0 / 0 (1.19-1.37x), testpc 16 / 0 / 8 (the 60 fps clip on a 57.7 Hz panel), z20 13 / 2 / 9 (puerta-drone h264 / source fullscreen: blik drops 8 / 5, 1.58 / 1.63x, T-172); the re-mux sanity 8 of 8 PASS on each box; laptop's session ran geoclue's demo agent from its boot (bench_kit's handoff 2026-11-07; its effect UNVERIFIED). T-414 (2026-12-14): testpc's column may come from a 2560x60 window (bench_kit's handoff 2026-12-10, its rig to 0.2.62); whether a fullscreen window filled the output was asked of bench_kit, whose answer (2026-12-19, kit journals 0156 and 0189) keeps this column: a screen-on run on testpc's own sway (`--rig display`, `fleet --display on`), never the private rig that drew the 60 px strip; z20 and laptop stand. | journal 0231 |
| B-48 | 2026-11-05 | swayimg, `bench.py --set public-sizes --next --runs 15 --probe-trace`, sway's debug log | z20 | same section: one run; the probe sampled every 18-20 ms to 12.3 s and the region never changed; sway toggled direct scan-out at each grab (623), `Failed to get DMA-BUF from buffer` at 5.1 s; the 15 runs refused after a grim timeout (T-174); cause still open, next `WAYLAND_DEBUG=1` on swayimg (T-152); its public-sizes next was a-1mp -> b-12mp, one photo (T-186) | journal 0231 |
| B-49 | 2026-11-05 | blik 0.6.56 (the package) vs swayimg 5.7 vs qView 7.1, `bench.py --full-cold --full-cold-sudo --full-cold-runs 5 --runs 0` on public-camera (the owner's run, page cache dropped and an empty cache folder before each open) | desktop (headless) | section "T-145: a cold start ... B-49": picture on screen first-run 90.7 / 148.7 / 176.6 ms, full-cold 187.4 / 247.7 / 235.2 ms (median of 5; +97 / +99 / +59); window mapped cold 125.1 / 211.3 / 148.5 ms; blik's `t_app_new` 19 -> 69 ms, decode 41.3 -> 52.2 ms; CPU 110 / 310 / 180 ms; VmHWM 124 / 230 / 308 MiB | 0223 |
| B-50 | 2026-11-05 | Celluloid 0.30 vs Haruna 1.9 vs VLC 3.0.24 (with vlc-plugin-ffmpeg), `video-bench.py --players celluloid,haruna,vlc --pairs 1 --conditions fullscreen --no-grid` on public-videos-1 (24 clips) | desktop (headless) | section "T-147: videos in Celluloid, Haruna and VLC ... B-50": 72 of 72 valid, 0 drops everywhere; CPU 20.7 / 3.1 / 2.6 % (VLC 13-78 % on AV1 and 1080p HEVC 10-bit); first frame 990 / 607 / 319 ms; seek 10 s 177 / 150 ms, VLC no seek rows | 0224 |
| B-51 | 2026-11-05 | blik vs mpv vs Celluloid vs Haruna vs VLC, `video-bench.py --players blik,mpv,celluloid,haruna,vlc --pairs 1 --no-grid` on public-videos-1, both conditions | testpc, z20, laptop | section "The fleet's runs of 2026-11-07 ... B-55, B-56, B-57, B-58, B-51": blik e6ea68b (0.6.63); testpc 24 PASS / 24 BOTH-DROP (three 60 fps clips on its 57.7 Hz panel, every player drops), blik / mpv CPU 1.19x fullscreen, 1.21x window; laptop 22 PASS / 26 FAIL in one pair (fullscreen 1.52-2.34x against B-55's 1.27x over five pairs: B-28 / B-29 stand for CPU); the desktop players' CPU fullscreen testpc Celluloid 84.6 / Haruna 5.0 / VLC 3.5 %, laptop 8.2 / 10.1 / 5.9 %; blik's 6 seek rows with no number are its socket's (T-188); z20 not run, then not wanted (the owner, 2026-11-07). T-414 (2026-12-14): testpc's column may come from a 2560x60 window (bench_kit's handoff 2026-12-10, its rig to 0.2.62); whether a fullscreen window filled the output was asked of bench_kit, whose answer (2026-12-19, kit journals 0156 and 0189) keeps this column: a screen-on run on testpc's own sway (`--rig display`, `fleet --display on`), never the private rig that drew the 60 px strip; z20 and laptop stand. | 0239 |
| B-52 | 2026-11-06 | blik HEAD (7e649ce) built without `video` (vulkan) vs with it (glow, D-179), `bench.py --next --runs 10` on public-camera, blik alone | desktop (headless) | section "T-168: HEAD's next picture on vulkan and on glow ... B-52": next_t_image median 22.2 / 27.0 ms, 4 / 7 of 11 runs in the probe's upper group; vulkan lands with 0.6.37 / 0.6.39 (B-45), so B-45's later HEAD is the renderer, not a release; next_vmhwm 325 / 313 MB | 0225 |
| B-53 | 2026-11-06 | blik 7e649ce vs the fix (one frame per video frame, T-126), each against mpv, `video-bench.py --players blik,mpv --pairs 1 --conditions fullscreen --no-grid` on public-videos-1, and `PARTS=load just video-test` | desktop (headless) | section "T-126: one frame per video frame ... B-53": frames a second 120 -> 60 on a 60 fps clip; video-test load 1.81 / 1.41 / 1.37x -> 1.28 / 1.33 / 0.88x mpv's CPU; video-bench blik median 3.7 -> 3.7 %, ratio median 1.49 -> 1.30, D-187 fails 3 -> 0 of 24, 0 drops (single pairs, within the run spread) | 0226 |
| B-54 | 2026-11-06 | blik at the T-126 fix vs mpv, `video-bench.py --tag b54` on public-videos-1 (5 pairs, both conditions) | testpc, z20, laptop | same section: blik 0091d6e (0.6.58); PASS / FAIL / BOTH-DROP of 48: testpc 24 / 0 / 24, z20 4 / 3 / 41, laptop 47 / 1 / 0; T-126's bar met: laptop 24 of 24 4K PASS (1.13-1.32x), testpc 16 PASS (1.03-1.39x) and 8 BOTH-DROP, z20 no 4K verdict (software decode for both); FAILs: z20 1080p H.264 fullscreen 1.53-1.62x (T-172), laptop granvia-snow-av1 fullscreen drops 11-12 when blik plays first (T-173); laptop's session ran geoclue's demo agent from its boot (bench_kit's handoff 2026-11-07; its effect UNVERIFIED). T-414 (2026-12-14): testpc's column may come from a 2560x60 window (bench_kit's handoff 2026-12-10, its rig to 0.2.62); whether a fullscreen window filled the output was asked of bench_kit, whose answer (2026-12-19, kit journals 0156 and 0189) keeps this column: a screen-on run on testpc's own sway (`--rig display`, `fleet --display on`), never the private rig that drew the 60 px strip; z20 and laptop stand. | journal 0231 |
| B-55 | 2026-11-06 | blik HEAD vs mpv, `video-bench.py --players mpv,blik --clips 'vhd-granvia-snow-av1*' --conditions fullscreen --pairs 5 --no-grid` after one unrecorded warm-up pair (mpv first in pairs 1, 3, 5) | laptop | same section: blik e6ea68b (0.6.63); `--judge` PASS on the 5 pairs, drops 0 / 0, CPU 9.2 / 7.2 % = 1.27x; blik dropped 11 in the warm-up and 12 in pair 5, both while playing second (B-54: only while first), mpv 0: blik's, not the order (T-173 -> T-184) | 0239 |
| B-56 | 2026-11-06 | blik HEAD (the bench build), `perf record -g` on blik's window thread while it plays each 1080p H.264 clip of public-videos-1 fullscreen, `perf report --sort dso,symbol` | z20 | same section: blik e6ea68b; `perf record -g --user-callchains -F 499` (z20's paranoid 2; user space), flat reports; blik 13.4 / 11.4 / 13.3 %, 0 drops, vaapi; samples granvia-snow blik's window thread 30.9 %, the harness's python 18.6 % and pacman 17.1 %, mpv's core 11.2 %, lua/osc 6.7 %; flat symbols (top 1.26 %); every thread about half of B-54's (window 12.2 -> 5.5 %, core 4.7 -> 2.9, lua/osc 2.5 -> 1.5), libmpv's too: T-172 not named, B-59 | 0239 |
| B-57 | 2026-11-06 | blik HEAD vs swayimg vs qView, `bench.py --set public-riffle --riffle --runs 10` with `<csv>.riffle.jsonl` (T-175's per-picture record) | testpc, z20, laptop | same section: blik e6ea68b; pictures a second blik / qView / swayimg testpc 17.9 / 16.6 / 10.9, laptop 18.7 / 22.4 / 16.2, z20 1.7 / 7.3 / 0.1; blik showed 182 / 190 of 236 in every run, in order, none skipped, about one per three refreshes (T-187); z20 17-21 shown, then nothing: the centre's decodes landed after the cursor had left (T-185); z20 and laptop batches ended by `probe died` (bench_kit T-129). T-414 (2026-12-14): testpc's column may come from a 2560x60 window (bench_kit's handoff 2026-12-10, its rig to 0.2.62); whether a fullscreen window filled the output was asked of bench_kit, whose answer (2026-12-19, kit journals 0156 and 0189) keeps this column: a screen-on run on testpc's own sway (`--rig display`, `fleet --display on`), never the private rig that drew the 60 px strip; z20 and laptop stand. | 0239 |
| B-58 | 2026-11-06 | swayimg, `bench.py --set public-sizes --viewers swayimg --next --runs 15 --probe-trace` with sway's debug log, then one swayimg run by hand with `WAYLAND_DEBUG=1` (bench.py drops a contender's stderr) | z20 | same section: 2 of 15 runs (next not detected, then `probe died`); swayimg commits the next picture 85 ms after the key (WAYLAND_DEBUG); public-sizes' a-1mp and b-12mp are one photo at two sizes (mean difference 1.1 of 255 at 64x48), the failure shot the same: the next is invisible at fit size, the bench's set (T-152 -> T-186); its public-sizes next was a-1mp -> b-12mp, one photo (T-186) | 0239 |
| B-59 | 2026-11-07 | blik 0.6.66 (ef8bb31, the bench build) vs mpv 0.41.0, `video-bench.py --players blik,mpv --clips 'vhd-*-h264*' --pairs 5 --no-grid --tag b59` (both conditions) after one unrecorded warm-up pair | z20 | section "B-59, z20: blik vs mpv on 1080p H.264 again": `--judge` 5 PASS / 1 FAIL, 0 drops; fullscreen blik / mpv 1.11 / 1.26 / 1.18x (B-54 1.63 / 1.59 / 1.54x): T-172's FAIL does not repeat; mpv fell by up to 30 % since B-54 too (the box, which state UNVERIFIED: the ratio compares, the CPU does not); window 1.19 / 1.53 / 1.48x, leningradskaya-aerial the FAIL (T-190); first frame 918 / 527 ms, seek 10 s 294 / 98 ms | journal 0241 |
| B-60 | 2026-11-07 | blik 0.6.70 (6557358, the bench build, not stripped, binary sha256 77a06dd2...), `bench.py --rig display --no-net --set public-riffle --riffle --runs 10 --viewers blik --tag b60` after a `--runs 2` sanity | testpc, laptop, z20 | section "B-60 and B-61, the fleet's screens on 0.6.70": pictures a second testpc 17.9 / laptop 18.7 (B-57 the same), z20 13.1 (B-57 1.7; 105-111 shown a run, every run to the end: T-185 done); no egui frame got two key events; the repeats reach blik one per three refreshes (52.0 ms at 57.7 Hz, 50.0 at 60 Hz, never sway's 40): winit's repeat timer counts the next from its late service (T-187). T-414 (2026-12-14): testpc's column may come from a 2560x60 window (bench_kit's handoff 2026-12-10, its rig to 0.2.62); whether a fullscreen window filled the output was asked of bench_kit, whose answer (2026-12-19, kit journals 0156 and 0189) keeps this column: a screen-on run on testpc's own sway (`--rig display`, `fleet --display on`), never the private rig that drew the 60 px strip; z20 and laptop stand. | 0258 |
| B-61 | 2026-11-07 | blik 0.6.70 (B-60's build) vs mpv 0.41.0, `video-bench.py --players mpv,blik --clips 'vhd-granvia-snow-av1*' --conditions fullscreen --pairs 5 --no-grid --frame-lines --tag b61` after one unrecorded warm-up pair; then `--clips 'vhd-granvia-snow-h264*' --pairs 3 --no-grid --mpv-log --tag b61-seeks` after one unrecorded sanity pair | laptop | same section: AV1 0 drops for both in all 5 pairs and the warm-up (B-55: 12 and 11), the longest video-frame gap 33 ms (T-184 done, not repeated); CPU blik / mpv 12.4 / 6.8 % = 1.82x, `--judge` FAIL, with `--frame-lines` on, not compared with B-55's 1.27x (T-198); H.264 seeks: no vo wait in 6 of 6 blik seeks, seek 10 s 114.9 / 96.9 ms, 2 s 74.2 / 75.4 (T-192 on a screen) | 0258 |
| B-62 | 2026-11-07 | blik 0.6.67 + T-188 (3fb55a3's tree with the seeking count, binary sha256 e54329f8...; the manifest's head f355c90 is the repository's at the run's end, T-186's bench-only commit landed during it) vs mpv 0.41.0, `video-bench.py --rig headless --players blik,mpv --clips 'vhd-*-h264*' --pairs 3 --no-grid --tag b62` (both conditions) | desktop (headless) | section "B-62, desktop headless: 1080p H.264 in both conditions": `--judge` 6 PASS, 0 drops; blik / mpv fullscreen 1.44 / 1.44 / 1.50x, window 1.52 / 1.85 / 1.66x, +1.2 to +1.5 points of a core in both: the window's ratio is mpv's smaller draw, blik's extra is flat (T-190 closed); seek rows 18 / 18 valid a player (T-188); seek 10 s 308 / 101 ms (T-191) | 0245 |
| B-64 | 2026-11-07 | blik HEAD with T-192 (the bench build of bb13d93's tree with the fix, uncommitted then, binary sha256 ed5dfb85...) vs mpv 0.41.0, B-63's command with `--tag b64`; before it the cause run, blik alone with the `blik: mpv wait` lines (`--players blik --pairs 1 --tag b64-cause`), and a first run on the fix that read a fake seek end (`b64-first.csv`, not the result) | desktop (headless) | section "B-64, desktop headless: the seek without the wait": 0 vo waits and 0 window-thread waits in 18 of 18 blik seeks; seek 10 s median blik 107 / mpv 104 ms, 2 s 105 / 104 (B-63: 314 / 114, 303 / 113); `--judge` 3 PASS, 0 drops; one video frame drawn per clip frame (T-126 holds); the cause run: every seek a 200-216 ms window-thread call into the core (T-192 done) | 0250 |
| B-63 | 2026-11-07 | blik 0.6.68 (the bench build of c4f50fe, binary sha256 055ecf4b...; the manifests' head 4924eee is the docs commit after it) vs mpv 0.41.0, `video-bench.py --rig headless --players blik,mpv --clips 'vhd-*-h264*' --conditions fullscreen --pairs 3 --no-grid --frame-lines --mpv-log --tag b63`, then blik alone `--pairs 1 ... --tag b63-passes` with the egui passes in the seek records | desktop (headless) | section "B-63, desktop headless: where blik's seek time goes": 18 of 18 blik seeks wait out libmpv's vo 200 ms for a render (13 once, 5 twice), mpv's 0 of 18; blik = mpv's time + 200 ms a wait; blik runs no egui pass from 0-22 ms after the send until the wait ends; the render call 0.14 ms median (T-191 done, T-192) | 0249 |
| B-65 | 2026-11-07 | blik 0.6.70 (B-60's build 6557358, `target/b60/blik` on desktop) vs mpv 0.41.0, `video-bench.py --players mpv,blik --clips 'vhd-granvia-snow-av1*' --conditions fullscreen --pairs 5 --no-grid --tag b65` after one unrecorded warm-up pair (`--tag b65-warmup`): B-61's AV1 step without `--frame-lines` | laptop | section "B-65, laptop's AV1 without the frame lines": CPU blik / mpv 12.2 / 7.0 % = 1.75x, `--judge` FAIL (B-61 with the lines 12.4 / 6.8; B-55 on 0.6.63 9.2 / 7.2): the lines cost no CPU that shows, T-198 done; blik's main thread 5.8 % (B-55 4.0) and its `lua/osc` thread 2.3 % (mpv's own 1.0) carry the growth (T-201); 0 drops for both | 0260 |
| B-69 | 2026-11-10 | blik 0.6.77 (the package, /usr/bin/blik) against the T-210 build (the tree before its commit, `just bench-build`), the `i` overlay off and on | desktop headless rig | section "B-69, the `i` overlay's plugins on worker lanes": the frame that shows a new picture with `i` on 99.1 ms median (56-105) on 0.6.77, 3.0 ms median (max 4.8) on T-210, `i` off 2.5 / 3.0; the lines after the key on T-210: shake and phone 3, histogram 4, screenshot 8, colours 13, assess 28, tilt 81 ms (medians) | 0274 |
| B-70 | 2026-11-10 | blik at HEAD 4558123 (`just bench-build`, its version string still 0.6.81) vs mpv 0.41.0 (`--vo=gpu --gpu-api=opengl`), `video-bench.py --rig headless --players mpv,blik --clips 'vhd-granvia-snow-av1*' --conditions fullscreen --pairs 5 --no-grid --tag t201`, one blik pair with `--frame-lines` (`--tag t201f`), one pair of `v4k-crewe-train-hevc10` with `--mpv-log` (`--tag t206`) | desktop headless rig | section "B-70, the AV1 CPU per thread and the HLG clip's log": AV1 CPU blik / mpv 2.6 / 2.1 % = 1.28x (laptop's B-65 1.75x); `lua/osc` 0.2 / 0.2, blik's window thread 1.3 against mpv's `vo` 1.0, core 0.8 / 0.7; 64.9 window frames a second for 59.94 video frames, render 0.23 ms; 0 drops; HLG 5.2 / 4.8 %, peak detection runs (T-206) | 0283 |
| B-71 | 2026-11-15 | blik 0.6.82 (v0.6.82 c0bcd56 rebuilt on desktop as its PKGBUILD builds it, frame pointers, sha256 c5d9e542..., not the package's 75d81a2d...) vs mpv 0.41.0, B-65's step (`video-bench.py --players mpv,blik --clips 'vhd-granvia-snow-av1*' --conditions fullscreen --pairs 5 --no-grid --tag b71` after one unrecorded warm-up pair) | laptop | section "B-71, laptop's AV1 on 0.6.82": CPU blik / mpv 12.7 / 7.0 % = 1.80x, `--judge` FAIL (B-65 on 0.6.70 12.2 / 7.0, 1.75x); blik's `lua/osc` 2.3 % again against mpv's 0.9 (headless B-70 0.2 / 0.2): the OSC's extra comes with the screen, T-322; blik's main thread 6.2 (B-65 5.8, the frame pointers UNVERIFIED); 0 drops | 0362 |
| B-73 | 2026-11-10 | blik at dbef128 (`just bench-build`, it prints 0.6.83), `[view] colour_management` on and off, a 24 MP JPEG (6000 x 4000) untagged, sRGB-tagged and Display P3-tagged, the scaled first paint and the full decode, three runs each | desktop headless rig | section "B-73, colour management's cost per open": the scaled first paint 33.1 ms for P3 against 29.8 off (+3.3), the full decode 67.8 against 45.9 (+21.9); untagged and sRGB-tagged files within 1 ms of off | 0292 |
| B-72 | 2026-11-10 | blik 0.6.83 (the package's binary, sha256 4df3be84...) with `[plugins]` screenshot and colours on (the default) and off, against 0.6.82 (/usr/bin/blik), shift+o's folder pass, three runs each | desktop headless rig | section "B-72, shift+o's pass with the screenshot and colour plugins": 10 photos (4864 x 3648) in 224 ms with the extras (117 ms a file on its worker), 163 ms without (82 ms) and 163 ms on 0.6.82 (82 ms); the window's longest frame 1.3 ms in every run | 0288 |
| B-68 | 2026-11-08 | blik 0.6.73 (the package, /usr/bin/blik, sha256 bc18bd09...), the `i` overlay off, on, and on with `[plugins] wasm = false` | desktop headless rig | section "B-68, the `i` overlay's plugins on the window thread": 52-105 ms of the window thread per new picture with `i` on (tilt 33-85, assess 11-16, colours 5, screenshot 1-3, histogram 1-3), 0 with `i` off or `wasm = false` | 0263 |
| B-67 | 2026-11-08 | blik with T-208 (bff4905's code, built from its tree before the commit, `just bench-build`), one window against a tiles window with four view tiles | desktop headless rig | section "B-67, four view tiles against one window": ten CC0 photos in each; VmRSS 206 MB one window, 208 and 212 MB four view tiles (1.01x, 1.03x; the four helpers 50 MB more), 0.0 % CPU at rest both | 0267 |
| B-66 | 2026-11-08 | blik with T-164 (259ccf4's code, built from its tree before the commit, `just bench-build`), shift+o's folder pass, one worker against six (`[perf] thumb_workers` default) | desktop headless rig | section "B-66, the sharpness pass on the CC0 camera set": 10 photos (4864 x 3648) in 162 ms on six workers (705 on one), about 16 ms of wall time a photo, the page cache cold or warm alike; the window thread's work at most 1.1 ms a frame meanwhile; the pass's number within 0.989-1.034 of the full decode's 512 px copy, the same order | 0263 |
| B-74 | 2026-11-13 | blik 0.6.92 (the package, /usr/bin/blik) vs mpv 0.41.0 vs Celluloid vs Haruna, `video-bench.py --rig headless --players blik,mpv,celluloid,haruna --pairs 1 --conditions fullscreen --no-grid --tag t257-0692` on public-videos-1 (24 clips) | desktop (headless; rig-preflight CHECK ok at the start) | section "B-74, B-75: blik 0.6.92 against mpv, Celluloid and Haruna": 96 of 96 valid; first frame median 503 / 137 / 1097 / 605 ms; seek 10 s 143 / 136 / 102 / 146 ms; 0 drops but Haruna's 2 of 719 on one clip | 0318 |
| B-75 | 2026-11-13 | blik 0.6.92 vs mpv 0.41.0, B-74's command with `--clips 'vhd-*' --mpv-log --tag t257-firstframe` (12 Full HD clips, libmpv's log per run) | desktop (headless) | section "B-74, B-75": first frame median 502 / 132 ms; blik's 296-707 ms fall in 200 ms steps, every blik start logs 1-3 vo_libmpv "not being called or stuck" waits (mpv none): no render for ~0.6 s after `VO:`; T-264 | 0318 |
| B-77 | 2026-11-13 | blik with T-267's fix (target/release/blik at 20eecff plus the `vpass` lines) vs installed 0.6.95 (the 12 AV1 and HEVC 10-bit clips, blik alone), then B-76's command on the fix (blik and mpv 0.41.0): `video-bench.py --rig headless --players blik[,mpv] --pairs 1 --conditions fullscreen --no-grid --mpv-log [--clips '*-av1.mkv' / '*-hevc10.mkv'] --tag t268-...` | desktop (headless; rig-preflight CHECK ok at the start) | section "B-77: T-268 placed": 0.6.95 6 of 12 runs with one vo wait, 249-644 ms after the last seek, each 1-2 ms before the core's `quit` (the close's free, T-267); the fix 0 of 12; B-76's command 0 of 24 blik runs (B-76: 6), mpv 0 of 24; first frame 114 / 137 ms, seek 10 s 144 / 141, 2 s 149 / 145; AV1 seeks ~205 ms for both players (the decoder); D-190's CPU verdict 2 FAIL of 24 at +2.6 / +2.9 points (B-76: 3) | 0326 |
| B-76 | 2026-11-13 | blik with T-264's fix (target/release/blik, `just bench-build` at the commit) vs mpv 0.41.0, `video-bench.py --rig headless --players blik,mpv --pairs 1 --conditions fullscreen --no-grid --mpv-log --tag t264-fix` (B-74's 24 clips, libmpv's log per run) | desktop (headless; rig-preflight CHECK ok at the start) | section "B-76: T-264's fix": first frame median 118 / 142 ms (B-74: 503 / 137); 0 vo waits before the first frame shown in 24 of 24 blik starts (B-75: every start of 12); seek 10 s 141 / 135 ms; 0 drops; 6 of 24 blik runs wait once after a seek, AV1 and HEVC 10-bit only (T-268; 2 of 12 before the fix); D-190's CPU verdict 3 FAIL of 24 at 2-6 % of a core (B-74: 4) | 0319 |
| B-78 | 2026-11-14 | blik 0.6.97 (the package, /usr/bin/blik), its own hwdec (vaapi) against `hwdec=no` (an mpv profile, `--mpv-config DIR --mpv-profile cv`), a scratch script on video-test's helpers: the process's CPU (utime + stime) over 10 s after the first frames, and the socket's frame-drop-count / decoder-frame-drop-count; the collage of T-209's page (six 1080p cells) and the single view of bench/scratch/s22/clips' av1-2160p60.mkv and hevc-2160p60.mkv, two runs each | desktop (headless; rig-preflight CHECK ok at the start) | journal 0334, D-316: six cells 0.15 cores on vaapi against 1.41-1.50 on software; 4K60 AV1 0.04 / 0.68-0.75; 4K60 HEVC 0.04-0.07 / 1.13-1.23; no frame dropped by the vo or the decoder in any run | 0334 |
| B-79 | 2026-11-14 | T-291: libjpeg-turbo's fast integer IDCT (`TJPARAM_FASTDCT`, as imv decodes) against its accurate one, in one experiment build of HEAD a3340d5 (never committed: a scratch turbojpeg 1.5.1 with a `set_fast_dct`, `BLIK_FASTDCT=0|1`, set on both full-size paths, the crate's and jpeg_turn's); `blik --selftest-decode` over a tmpfs copy of public-camera (10 CC0 photos, 4864 x 3648), 10 runs a mode, interleaved, `taskset -c 4`; the same build's pass that decodes each photo both ways and compares the RGBA | desktop (headless; rig-preflight CHECK ok at the start) | journal 0348: per photo the fast DCT is 0.8-1.6 % shorter (0.5-1.1 ms on medians of 52.5-101.7 ms; every fast median under its accurate one), all 100 opens 77.8 against 77.6 ms; its pixels move up to 10-19 levels (mean 0.64-1.03 a sample, 3.6-12.3 % of the samples more than 2 levels off) | 0348 |
| B-80 | 2026-11-14 | T-067 part 3, the cull loop: bench.py `--cull` (DESIGN 33) on blik built from 4ab0e90 (`just bench-build`, 0.6.101 + T-299), `--rig headless --set public-camera --viewers blik --runs 10 --cull`: on each warm run the `1` key with `[cull] arm_on_start = true` and `[targets] 1` = an empty folder under the bench's scratch (one filesystem, so a rename); the driver moves the file back before the sandbox check | desktop (headless; rig-preflight CHECK ok, bench.py's own preflight ok once load1 fell under 2) | journal 0350: `cull_moved_ms` (key -> the file gone and in the target) median 25.1 ms (24.7-27.6), `cull_t_image` (key -> the next picture on screen) 27.2 ms (22.4-28.1), `cull_cpu_ms` 50 ms (40-60, 10 ms steps); the open's `open_t_image` 90.4 ms beside it. The next picture can be on screen before the rename (22.4 < 24.7): the move runs off the window thread (D-107). Sandbox drift 0 in 10 culls. Headless numbers stand in for blik's timers, never screen times (bench_kit:D-040); other viewers join with their own cull keys (DESIGN 33) | 0350 |
| B-81 | 2026-11-14 | T-110's DP-1 chunk: 0.6.37 and 0.6.39 rebuilt from their tags (their bench-build features, journal 0222) and the 0.6.102 package's binary, `BLIK_BIN=<build> python -I bench/bench.py --rig display --viewers blik --set public-camera --next --runs 10 --tag t110-v<version>`, one after another 15:48-15:53, each after load1 < 1.5 | desktop (DP-1 3440x1440 175 Hz; up 6.3 days, 3.4 GB swapped: one uptime band, compare only among these three) | journal 0354: warm `next_t_image` median 33.1 / 29.5 / 34.5 ms (0.6.39 faster than 0.6.37 by 3.6, p 0.036; 0.6.102 slower than 0.6.39 by 5.0, p 0.011, matching B-52's glow cost; 0.6.37 vs 0.6.102 p 0.28); `open_t_image` 157.6 / 112.0 / 90.2 ms; T-081's step (journal 0151) not reproduced | 0354 |
| B-83 | 2026-11-24 | blik HEAD (T-327, `just bench-build`), plugin-test's TB case: `[plugins] assess = false`, shift+o on `bench/images/public-camera` (10 CC0 JPEGs, 4864 x 3648, about 10 MB each, on sshfs), the time pass's `--verbose` line, one run | desktop (headless rig, preflight CHECK ok) | 10 read, 10 by EXIF, 1527 ms, while the read-ahead decoded the shown picture's neighbours from the same mount; TI's six local files 1 ms | 0375 |
| B-84 | 2026-11-24 | blik HEAD (T-332, `just bench-build`), chrome-test's palette case: each typed key's match (`palette::order` over the 200 rows) timed by blik's `--verbose` line `blik: palette 'Q' N of M rows in X us`, 34 keys over the queries zoom in, fit, compare swap, 3, theme black | desktop (headless rig, preflight CHECK ok) | median 10 us, max 47 us a key: the match runs on the window thread, under a thousandth of a 175 Hz frame | 0384 |
| B-85 | 2026-11-24 | blik HEAD (T-336, `just bench-build`, a688687), `PALETTE_BENCH=1 python -I scripts/chrome-test.py` through the fleet: a folder of 100000 names in four families (IMG_, DSC_, holiday-2019-, scan-; hard links to one PNG), five queries typed a key at a time (img_, 0042, holiday-2019-1, dsc_2499, nothing), blik's `--verbose` lines `palette files read`, `lowered`, `palette files 'Q' ... in X us` and `palette frames N longest X us`, one run | testpc (headless rig, the fleet) | the names read on the window thread once an opening: 8658 us; lowered once on the worker: 6065 us; the worker's match a key: median 2618 us, max 3893 us over 37 keys; the window thread's longest palette frame per opening 8937, 6811, 5708, 5687, 5746 us, the frame that reads the names (58 names: 1951 us). The match is off the window thread; the reading costs one 175 Hz frame (5.7 ms) at the first letter of an opening, under a 60 Hz one. T-414 (2026-12-14): redone by B-93 on testpc with bench_kit 0.2.62; the verdict stands. | 0389 |
| B-87 | 2026-11-24 | T-067 part 4, the NAS: blik HEAD (48d2816, T-362; `just bench-build`, its version line still 0.6.122) vs swayimg vs qView, `bench.py --rig headless --set public-camera --viewers blik,swayimg,qview --runs 10 --cold --cold-runs 5 --next --gallery`, once from the local scratch (17:40, load1 1.77) and once with `--nas /mnt/nas/blik_test/bench/nas-scratch` (D-357, 17:59, load1 1.83): the set's copies and the 10000-file many-10k gallery on the NAS (fuse.sshfs without `kernel_cache`, so FUSE drops this PC's page cache at each open and a warm open reads over the network) | desktop (headless; rig-preflight CHECK ok both times; up 3.6 days) | journal 0405, medians local -> NAS: picture on screen warm blik 91.1 -> 123.3 ms, qView 116.8 -> 125.7, swayimg 140.5 -> 145.4; file-cold blik 102.2 -> 123.3, qView 119.6 -> 124.4, swayimg 140.3 -> 146.0; next warm blik 28.6 -> 22.6, qView 34.7 -> 33.4, swayimg 35.8 -> 35.3; grid (10000 files, first screen of cells) blik 233.3 -> 402.1, swayimg 403.2 -> 401.6; blik's own decode stamp warm 42.7 -> 76.4 ms and its CPU per open 100 -> 70 ms (it waits, it does not work more): blik loses most on the NAS, T-371 |
| B-90 | 2026-11-25 | T-386, the shown file read from `main()` (D-370): 0.6.126's package binary (0011486, bench/scratch/pkg-0.6.126) against HEAD's `just bench-build` with the early read, `python -I scripts/nas-open-stamps.py bench/scratch/pkg-0.6.126/usr/bin/blik,target/release/blik 10`, twice: blik alone on B-89's photo (cc0-camera-01.jpg, 7.5 MB) from bench/scratch/img-public-camera and from B-87's NAS copy (fuse.sshfs), each round every place with both binaries, their order turned each round, fresh scratch XDG dirs | desktop (headless rig; rig-preflight CHECK ok, load1 9-13) | journal 0414: NAS read_ms (the wait at the decode) 34.8 -> 4.3 and 35.0 -> 9.2 ms (median), the first paint 102 -> 80 and 101 -> 79 ms (-22.0 both runs); local first paint 68 -> 68 and 67 -> 66 ms; `preread=taken` 40 of 40 launches; the NAS decode starts 5-7 ms later with the early read (24 -> 31, 22 -> 27 ms); this day's NAS read is 35 ms, B-89's was 46-49 |
| B-89 | 2026-11-25 | T-371, where blik's open loses on the NAS: HEAD's `just bench-build` with the new `read_ms` stamp (the read inside `decode_ms`), `python -I scripts/nas-open-stamps.py target/release/blik 10`: blik alone on public-camera's first photo (cc0-camera-01.jpg, 7.5 MB), ten opens each from bench/scratch/img-public-camera and from B-87's NAS copy (fuse.sshfs, no `kernel_cache`), taken in turn, fresh scratch XDG dirs; beside it a Python read probe (whole read, 64 KB and 1 MB streamed reads, 1-8 parallel range reads) and 100-file reads of B-87's gallery with 1 / 6 / 12 readers | desktop (headless rig; rig-preflight CHECK ok, load1 4-5 from a browser, so bench.py's screen-time gate refused and only blik's own in-process split was taken) | journal 0413: decode_ms local 42.7 / NAS 87.7, of which read_ms 1.7 / 46.0; the decode without the read 41.0 / 41.6; no read-ahead landed before the first paint (0 of 20); the decode starts 23-24 ms after main() in both; a repeat 43.0 / 90.8 with read 1.7 / 49.2. The NAS file reads 41-67 ms whole, its first 64 KB streamed in 2.6 ms; 2-8 range reads 28-34 ms (no gain). Gallery: 100 files (490 KB mean) in 1.25 / 1.04 / 0.99 s (about 10 ms a file) |
| B-88 | 2026-11-25 | T-378, a URL picture's body held once: blik 0.6.124's package (bench/scratch/pkg-0.6.124, the body copied into the kept `Arc` while the read `Vec` lived on) vs HEAD's `just bench-build` (the body moved into the `Arc` first; its version line still 0.6.124, no `chrome-icons`), `python -I scripts/url-peak.py OLD NEW`: one 3600 x 3600 noise PNG (37.1 MB) over http from 127.0.0.1 under `[http] max_mb = 40`, VmHWM read at `picture drawn`, 3 runs each, fresh scratch XDG dirs | desktop (headless rig; auditer's fuzz run on the box, a memory measure, not a time) | journal 0411: median VmHWM 303 -> 265 MB (302 / 303 / 303 against 282 / 265 / 264): 38 MB less, the body's own size, so the second copy is gone |
| B-86 | 2026-11-24 | blik 0.6.119's package (bench/scratch/pkg-0.6.119), `python -I scripts/tile-coldstart.py` through the fleet, RUNS=3: one tile helper as the media library organizer starts a video list (`--tile-into` with no window yet, so the helper starts it; `--tile-view --keys=mpv --tile-sound=all --image-display-duration=inf`, its own socket) on the suites' 1080p60 H.264 clip; cold = an empty `MESA_SHADER_CACHE_DIR` and fresh scratch homes each run, warm = one shader cache reused; no page cache drop (root) | testpc (headless rig) | cold: socket median 0.123 s (max 0.125), playing median 0.185 s (max 0.279, the first run); warm: socket 0.123 s, playing 0.182 s (max 0.184); each cold run wrote 30 shader-cache files; 0 misses of 6. An empty shader cache costs about 0.1 s once, so it does not explain the organizer's 12 s and 15 s hangs on 0.6.113's first start; their cause stays unpinned (the page cache, or the organizer's own start, untested; T-354 done). T-414 (2026-12-14): redone by B-94 on testpc with bench_kit 0.2.62 (0.6.119's package gone, so 0.6.133); the verdict stands. | 0397 |
| B-82 | 2026-11-15 | blik 0.6.111 (the package) vs mpv 0.41.0, B-71's step twice the same day: `video-bench.py --players mpv,blik --clips 'vhd-granvia-snow-av1*' --conditions fullscreen --pairs 5 --no-grid --osc no --tag b82-oscno`, then the same with `--osc yes --tag b82-oscyes` (one unrecorded warm-up pair first) | laptop | OSC off: blik 9.0 / mpv 5.9 %, 1.53x, +3.1 points; OSC on: 13.5 / 7.0 %, 1.95x, +6.6; the OSC carries 3.5 of the 6.6 (its script 2.4 against mpv's 1.0, blik's main thread +1.8); 0 drops (bench_kit journal 0124) | 0362, 0373 |
| B-91 | 2026-11-26 | T-401, blik's HDR look: the 0.6.130 package (/usr/bin/blik, glow, libmpv's `vo=gpu` renderer) against mpv 0.42.0 `--no-config --vo=gpu-next` and `--vo=gpu`, `python -I bench/hdr-look.py` on bench_kit's headless rig (3440x1440, RX 9070 XT radeonsi): each player fullscreen, paused by an exact seek to the middle of the frame near 10 s, the video's middle (60 % x 50 %) grabbed. Clips: S22's synthetic PQ (testsrc2 tagged HDR10), the CC0 HLG crewe-train and kalem-boat (public-videos-1, hevc10), an SDR control (S22 H.264 2160p30); each blik setting set through its own mpv profile and read back over the socket. Runs 10 and 11 agree within 0.3 of a level (runs 1-9 discarded: the grab caught the frame before the seek, a frame boundary, or the window before fullscreen; journal 0424) | desktop (headless rig) | SDR: blik = gpu = gpu-next (median 0, p95 1). HDR: blik default = mpv `vo=gpu` (median 1-3). Against gpu-next, mean of the channel means: PQ 72.8 vs 125.9 (-53.1), crewe 132.8 vs 107.8 (+25.0), kalem 135.6 vs 127.0 (+8.6); per-pixel median / p95 116 / 149, 19 / 59, 24 / 36. `tone-mapping=hable`: gaps +2.3, -5.8, +1.8 (closes 96 / 77 / 79 %), median / p95 65 / 138, 11 / 15, 12 / 20, SDR unchanged (two runs). mobius, reinhard, clip, bt.2390 with knee 0.5 or 2, target-peak 400, gamut-mapping-mode clip / desaturate: no closer on both HLG clips; hdr-compute-peak=no and target-peak 100 further off | 0424 |
| B-92 | 2026-11-26 | T-404, blik's HDR default after D-384: HEAD's `just bench-build` binary (glow, libmpv's `vo=gpu` renderer, `tone-mapping=hable` set before the config) against mpv 0.42.0 `--no-config --vo=gpu-next` and `--vo=gpu`, `python -I bench/hdr-look.py --variants default,hable,bt2390` on bench_kit's headless rig (3440x1440, RX 9070 XT radeonsi), B-91's clips and grab; blik's default read back `tone-mapping=hable` on all four clips; 20 s | desktop (headless rig) | blik's default = its hable profile, byte for byte in the numbers: against gpu-next HLG crewe median 11 p95 15 (was 19 / 59), kalem median 12 p95 20 (was 24 / 36), the synthetic PQ clip mad 2.9 / 9.6 / 56.0 (was 54.0 / 58.9 / 83.3; its blue stays off). `bt2390` (gl_video's own default, blik's before) = mpv `vo=gpu` (median 1-3), as B-91. SDR: median 0, p95 1, unchanged | 0426 |
| B-93 | 2026-12-14 | T-414, B-85 rerun: blik HEAD (595dc35, `just bench-build`), `PALETTE_BENCH=1 sh scripts/fleet-installed-test.sh target/release/blik testpc chrome` with bench_kit 0.2.62 (the rig's window laid out on the output): the same folder of 100000 names and five queries, one run | testpc (headless rig, the fleet) | the names read on the window thread once an opening: 11072 us (B-85: 8658); lowered once on the worker: 6294 us (6065); the worker's match a key: median 2545 us (2618), max 3805 us (3893) over 37 keys; the window thread's longest palette frame per opening 11350, 8298, 6887, 6289, 6007 us (8937, 6811, 5708, 5687, 5746). B-85's verdict stands: the match is off the window thread; the reading costs about two 175 Hz frames at the first letter of an opening, under one 60 Hz frame | 0389 |
| B-94 | 2026-12-14 | T-414, B-86 rerun: blik 0.6.133's package (/usr/bin/blik; 0.6.119's is gone), `python -I scripts/tile-coldstart.py` through the fleet with bench_kit 0.2.62, RUNS=3, the same helper start and 1080p60 H.264 clip | testpc (headless rig) | cold: socket median 0.129 s (B-86: 0.123), playing median 0.184 s (0.185), max 0.281 s (the first run, as in B-86); warm: socket 0.125 s, playing 0.184 s (max 0.186); 30 shader-cache files a cold run; 0 misses of 6. B-86's verdict stands: an empty shader cache costs about 0.1 s once | 0397 |
| B-96 | 2026-12-18 | T-417, how many video tiles one tiles window plays smoothly (the media library organizer's stress test): `bench/tile-stress.py` (7d8dfe2) on blik HEAD's bench build (0.6.135 + D-393), the grid layout, one `--tile-into` helper per tile as the organizer starts them, synthetic 1080p30 clips of 30 s (testsrc2 with grain; libx264 veryfast, libx265 ultrafast), each tile at its own offset and looping, 20 s once every tile plays, in bench_kit's private headless sway at the output's mode. The rule, stated before the run: SMOOTH when no tile drops over 1 % of its frames (dropped plus late, `frame-drop-count` + `vo-delayed-frame-count` observed through their restarts at a loop; one frame can count in both, so a stalled tile passes 100 %) | testpc (headless rig, the fleet; Ryzen 7 5800X3D, Radeon Navi 22 on amdgpu, VA-API); on the boxes' own screens: testpc and laptop (i5-1345U, Iris Xe on i915, VA-API iHD) | 1920x1080 and 3440x1440 alike (the boundary run, 21:59): H.264 SMOOTH up to 25 tiles (worst tile 0.33 % and 0.17 %, frame p95 16.0 ms, the window's tree 32-33 % of a core, 1.34 GiB resident), NOT SMOOTH at 30 (worst 74 % and 65 %, p95 590 and 178 ms); HEVC SMOOTH up to 16 (0.00 %, 21 %, 757 MiB), NOT at 20 (56 % and 49 %, p95 130 and 135 ms). Every tile on vaapi. Past the edge the window stalls (p95 0.6 to 3.4 s at 25 to 49 tiles) with its CPU under 22 % and the GPU's graphics busy at 0 to 2 %; the output size changes nothing; with 320x180 clips the same window opened 56 tiles in about 85 s, one tile's render taking 121 ms there, and 64 in 561 s: the cost grows with the tiles and their clips' size, not the output's (UNVERIFIED which of the decode, the frame's import into GL or libmpv's render; the video engine's load is not read). The first ladder (19:43, 2 h 4 min, its drops read once before and once after, journal 0442) agreed but at 3440x1440 H.264 25 (18.6 %): one run of three at 25 NOT SMOOTH, so 25 is the edge, not a margin. Above 58 tiles, at the 1024 open files a systemd unit gives, the window died with every tile (`XIO: fatal IO error 24`) in all four ladders: 16 files a tile (85 / 165 / 277 at 4 / 9 / 16), fixed by D-393 (blik raises its soft limit to 8192 and refuses a tile short of room: at a soft 300, 24 tiles play; at a hard 300, tile 17 is refused and the window plays on); past 1024, 64 tiles of 320x180 all started and played (about 1045 files at 16 a tile, not read at 64: the window, at seconds a frame, missed the bench's 2 s check, since given START_S, 2582853), no crash: D-393's `select` risk not met. Verdict, testpc: one window plays 25 H.264 or 16 HEVC 1080p30 tiles smoothly at either output; 99 open, far from smooth. On the boxes' own screens (bench_kit T-174, 2026-12-19, `--rig display` on 0.6.136's bench build of 4ca6cbf, each window full screen; bench/results/2026-12-19-testpc-tile-stress-display.csv and -laptop-): testpc on DP-1 2560x1600 at 57.7 Hz, exarch's virtual connector (a fake EDID, scanned out, no monitor): H.264 SMOOTH up to 25 (worst 0.50 %, p95 17.3 ms, 33 % of a core, 1.31 GiB), NOT at 30 (77 %, p95 657 ms, start 37 s); HEVC SMOOTH up to 16, NOT at 20 (44.6 %, p95 129 ms): the headless verdict holds on a screen. Past the knee the window's CPU and the GPU's graphics busy both fall (H.264 33 % and 0.34 % at 25, 21 % and 0.05 % at 30): neither is saturated (UNVERIFIED whether the video engine, which `gpu_busy_percent` does not count, or the helpers' start). laptop on its own eDP-1 1920x1200 at 60 Hz: H.264 and HEVC SMOOTH up to 16, NOT at 20 (12.2 % and 13.5 %, p95 50 ms); there the window's CPU climbs with the count (HEVC 59 % at 16, 108 % at 36; i915 gives no GPU busy). Every tile on VA-API on both. yoga3050 left the fleet (exarch:D-107). The owner's DP-1: B-97 | 0442, 0444 |
| B-95 | 2026-12-18 | T-439, blik's start to its map and the media library organizer's start of a viewer replayed: blik HEAD (`just bench-build`, 0.6.134 + this release's commits), `START_BENCH=1 SUITES=chrome FORCE_FLEET=1 just installed-test target/release/blik` (chrome-test `start_bench`, a75e8f8) with bench_kit 0.3.1, nine runs each, fresh homes; mpv 0.42.0 `--no-config`; the map is sway's `new` window event on its IPC socket | testpc (headless rig, the fleet) | a picture on argv with a socket: blik maps at 52.2 ms after its spawn (51.0 to 56.2; spawn to main() 3.8, main() to the toolkit 0, the toolkit to App::new 40, App::new to the first paint 9), mpv at 276. The organizer's start replayed (a socket, no file, `--image-display-duration=inf --keys=mpv --log-file`, then 22 setup commands: observe_property x6, keybind x14, loadlist, set_property playlist-pos): sent one at a time, each reply awaited, blik answers the last at 150.1 ms (the first after 41.0, waiting for App::new; then 7.1, 1.4 and 5.0 for each of the other 19: one frame of the window thread per command), mpv at 69.4 (its first after 67.5, then 0.0 to 0.5); sent in one write, blik answers all 22 at 45.4 ms, in one frame, mpv at 68.6. blik's socket is there at 4.6 ms, mpv's at 0.4; maps 52 and 277 either way. Verdict: blik's start is not the organizer's 360 ms; its 22 awaited commands are (22 frames), with its 100 ms socket poll | 0438 |
| B-97 | 2026-12-19 | T-417 on the owner's screen, and the Rust GUI study's ask for f1vrooom (8 tiles at 175 Hz, its handoff 2026-12-19): `bench/tile-stress.py --rig display` (258e570, `--fps` added there) on the 0.6.138 package (bench/scratch/pkg-0.6.138, the installed /usr/bin/blik's sha256), the window full screen on DP-1, everything else as B-96: the grid layout, one `--tile-into` helper per tile, synthetic 1080p clips of 30 s (testsrc2 with grain; libx264 veryfast, libx265 ultrafast), 20 s once every tile plays. Counts 8, 16, 20, 25, 30 at 30 fps; then 8 at 50 fps. The rule, B-96's, stated before the run: SMOOTH when no tile drops over 1 % of its frames. The owner's go for the run, hands off, no load (rig preflight ok, load1 1.4). bench/results/2026-12-19-desktop-tile-stress-display-dp1.csv and -display-50fps-dp1.csv | desktop (Ryzen 9 9950X3D, Radeon Navi 48 on amdgpu, VA-API), the owner's DP-1 3440x1440 at 175 Hz (a frame every 5.7 ms) | Every count SMOOTH in both codecs, every tile on vaapi. 8 tiles at 30 fps: H.264 worst tile 0.00 %, window frame p95 8.0 ms, the window's tree 11 % of a core, 530 MiB; HEVC 0.00 %, 9.1 ms, 11 %, 493 MiB. 8 tiles at 50 fps: H.264 0.00 %, 7.3 ms, 16 %, 535 MiB; HEVC 0.00 %, 6.0 ms, 12 %, 493 MiB. Up the ladder at 30 fps: H.264 16 / 20 / 25 / 30 tiles worst 0.00 / 0.00 / 0.33 / 0.17 %, p95 13.9 / 5.8 / 11.4 / 17.2 ms, 16 / 21 / 20 / 25 %, 1.61 GiB at 30; HEVC 0.00 % at every count, p95 8.0 / 5.8 / 6.0 / 22.9 ms, 16 / 19 / 24 / 28 %, 1.34 GiB at 30. Start of all tiles 0.6 to 4.3 s. The frame p95 is the window's gap between redraws, not a limit: with few tiles a refresh often has no new video frame to draw, so the gap is one or two refreshes (6 to 9 ms at 8 tiles); at 20 tiles a new frame comes nearly every refresh (5.8 ms). The per-tile drop counters carry the verdict. Against B-96: testpc's knee (H.264 NOT SMOOTH at 30, HEVC at 20) is not reached here at 30 in either codec; the ladder stopped at 30 by its counts, not by a failure, so desktop's own edge is not measured. The whole run took 5 min (237 s and 44 s plus the clips), not the 28 min estimated. Verdict for f1vrooom: 8 tiles play smoothly on the owner's 175 Hz screen at 30 and 50 fps, H.264 and HEVC, with no dropped frame and an eighth of a core | 0453 |
| B-98 | 2026-12-19 | T-369, a video tile's two control UIs (D-394): `tile_ui = "blik"` (a bare core, blik's timeline and volume) against `"uosc"` (blik's buttons in uosc's controls line), `bench/tile-ui.py` (9bbeb9b) on the 0.6.139 package (bench/scratch/pkg-0.6.139, sha256 bded623b...), 4 and 16 tiles of a synthetic 720p30 H.264 clip, the grid layout, the bar off: ten pause clicks on tile 1, press to the tile's `pause` change on its socket; then 20 s of the pointer circling the window for the tree's CPU, the worst tile's drops and the frame gaps. The rule, stated before the run: the faster click p50, neither UI dropping over 1 % of a tile's frames | testpc (headless rig, Ryzen 7 5800X3D, Radeon Navi 22), run by bench_kit (its queue nights/2026-12-19-blik-b98.toml, bench_kit journal 0202; the box idle at each start, load1 0.00 and 0.12) | No drops in any window (0.0 %, frame p95 16.0 ms everywhere). Click p50: blik 79.47 ms at 4 tiles and 79.26 at 16, uosc 78.73 and 78.89, every click between 78.6 and 80.0 ms (the press is held 50 ms). CPU of the window's tree with the pointer circling: blik 6.09 % at 4 tiles and 18.43 % at 16, uosc 8.99 % and 30.26 %. Misses: blik's row lost exactly one click in every window (1 of 3 in the quick form, 1 of 10 at 4 and at 16 tiles), uosc none of 23. Judged per D-395 by the owner: blik's own controls win ("the cpu usage speaks for itself", the clicks within 0.74 ms), D-396; the misses are T-471's class. bench/results/2026-12-19-testpc-tile-ui-testpc.csv and -quick-testpc.csv | 0454 |
| B-99 | 2026-12-19 | T-478 (B-98's lost row clicks, the bar off; T-471's own cause was the bar, D-398): B-98's `bench/tile-ui.py` again, blik's UI only (`--uis blik`), on the 0.6.140 package (its press lines, journal 0456; T-447's hold, D-397; the bar's hold, D-398), 4 and 16 tiles, 30 pause clicks a window; each missed click named in the CSV note and its press, row and focus lines in the log. The rule, stated before the run: 0 missed clicks in every window; a miss is read from its press line (T-471) | testpc (headless rig), asked of bench_kit (its queue, bench_kit:D-036) | 2026-12-19, bench_kit's run (its journal 0203; the package binary 01c6a887...): quick 4 tiles 1 of 3 missed; 4 tiles 1 of 30 missed, click p50 78.9 ms, max 80.0, CPU 5.94%, frame p95 16.0 ms; 16 tiles 1 of 30 missed, p50 79.2 ms, max 80.1, CPU 18.43%, frame p95 16.0 ms; no dropped frames. **Rule not met:** one miss in each window, each time click 1. Cause (blik's, T-478): a tile's first row is laid out before the icon font is live, with word faces (pause 50 px, sound 52 px), and one frame later with icons (29 px each); tile-ui aimed at the first layout's pause, the press landed in the second layout's back. CSVs bench/results/2026-12-19-testpc-tile-ui{,-quick}-testpc-b99.csv | 0456 |
| B-100 | 2026-12-19 | T-478's fix (blik 6aff3b7, journal 0459: a tile's first row waits one pass for the icon font and is laid out once): B-99's command again (`bench/tile-ui.py --uis blik`, 4 and 16 tiles, 30 pause clicks a window, and its quick form) on the 0.6.141 package (binary sha256 eb655940...). The rule, stated before the run: 0 missed clicks in every window; a miss is read from its press, row and focus lines | testpc (headless rig), asked of bench_kit (its queue, bench_kit:D-036) | 2026-12-20, bench_kit's run (its journal 0204, unit `bench-kit-blik-b100`; the package binary eb655940..., the scripts of blik 6ae0122): quick 4 tiles 0 of 3 missed, click p50 78.43 ms, CPU 5.97%, frame p95 16.0 ms; 4 tiles 0 of 30 missed, p50 79.06 ms, max 80.19, CPU 7.09%, frame p95 16.1 ms; 16 tiles 0 of 30 missed, p50 79.04 ms, max 79.97, CPU 19.23%, frame p95 16.0 ms; no dropped frames. **Rule met:** 0 misses in every window. Against B-99 (0.6.140): p50 78.9 and 79.18 ms then, CPU 5.94% and 18.43% then (B-98: 6.09% at 4 tiles); one run each, the spread between runs unknown, not judged. CSVs bench/results/2026-12-20-testpc-tile-ui{,-quick}-testpc-b100.csv | 0459 |
| B-101 | 2026-12-22 | T-476's done-when (blik's strip the default in 0.6.144, journal 0465; the sound button's rule T-488 in it, journal 0464): B-100's command again (`bench/tile-ui.py --uis blik`, 4 and 16 tiles, 30 pause clicks a window, and its quick form) on the 0.6.144 package. The rule, stated before the run: 0 missed clicks in every window; a miss is read from its press, row and focus lines | testpc (headless rig), asked of bench_kit (its queue, bench_kit:D-036) | PASS (bench_kit, 2026-12-22 10:12 to 10:14, testpc, no foreign load; the package's binary, scripts of 6a01b00): **0 of 63 clicks missed**. Quick form, 4 tiles: 0 of 3, click p50 78.41 ms, max 78.69; 4 tiles: 0 of 30, 79.24 and 79.99, CPU of the window's tree 6.89 %; 16 tiles: 0 of 30, 79.12 and 80.04, 19.17 %; no frame dropped on the worst tile. With none in 60 a miss rate up to about 5 % is still possible at 95 % confidence. Rows: bench_kit's docs/evidence/0225-b101.txt | 0465 |
| B-102 | 2026-12-22 | T-498's question (D-415): how long a frame at a place in a video takes without thumbfast, on a core that has the file loaded, by the grid's way (a libmpv core in software, one keyframe seek). S23's tool with thumbfast's options, 2 decoder threads, 384 px, on LONG files: S22's clips repeated by stream copy to 10 min (H.264 1080p60: MKV, MP4, and TS, which has no index) and 5 min (HDR10 HEVC 4K). The rule, stated in the plan before the run: over 150 ms the time shows first and the frame follows. `bash spikes/keyframe_slideshow/long.sh` | desktop (Ryzen 9 9950X3D), headless, files in memory, 3 runs a file, 21 seeks | A seek, median and range: MKV 9.4 ms (8.8 to 26.2), MP4 10.0 (8.7 to 16.6), TS 129.3 (42.7 to 183.6, 5 of 21 over 150), HDR10 4K 82.1 (72.9 to 292.7, 4 of 21 over 150, the first seek after the load each time). The first frame, load included: 24, 26, 65 and 158 ms. On S22's 30 s clips (2026-10-25) a seek took 8 to 70 ms. So most files answer within a frame or six, but a file without an index and a 4K file's first seek do not: the time shows at once, the frame follows. Not measured: a file on a network mount. spikes/keyframe_slideshow/results/2026-12-22-long.jsonl | 0490 |
| B-103 | 2026-12-23 | T-528's question (D-443): how long `ffprobe` takes to read a video's languages. 36 public clips on the NAS (sshfs; 20 mkv, 8 mp4, 8 webm, 1585 MB) and 51 made ones on this disk, `-show_entries stream=codec_type:stream_tags=language`, page cache dropped by `posix_fadvise` before the cold runs (the NAS's own cache was not) | NAS: one at once 97 ms a file (57 in the middle, 1345 at most), four at once 13 ms a file. This disk: 37 ms and 9 ms. A warm run is no faster: the time is the program's start | One run each, desktop in use. | 0538 |
| B-104 | 2027-01-02 | T-652: blik 0.8.13 (the package, binary sha256 9e3ca7b8...) against swayimg 5.7, qView 7.1, qimgv 1.0.3alpha, Geeqie 3.6, nomacs 3.23.5, feh 3.14, imv 5.0.1, Loupe 51.2, pqiv 2.13.3, nsxiv 34, oculante 0.9.6, XnView MP 1.12.4. `bench.py --set public-camera --next --cold --gallery`, `--set public-formats`, `--set public-sizes` with two pairs; 10 runs each, 5 for the grid | testpc and z20 on their own screens, by bench_kit in the night (its journal 0265) | testpc: blik opens a camera photo first (232 ms; qimgv 258, qView 261) and the 12 MP photo too (187; 223); ninth of 13 with the 1 MP photo (200; feh 93). z20: first with the camera photo (424; qimgv 458), behind qimgv with 12 MP (360; 343) and the formats (334; 321). Grid of 10,000: 412 against swayimg's 1302, and 1554 against 2931. The section below | 0608 |
| B-105 | 2027-01-02 | T-652: blik 0.8.13 against mpv 0.42.0, VLC, Celluloid and Haruna on `public-videos-1`, `video-bench.py --players blik,mpv,celluloid,haruna,vlc --conditions fullscreen --pairs 1 --no-grid`; and the seek clock before and after its repair, mpv alone, two AV1 clips, headless (`seekclock-*`) | testpc and z20 on their own screens, by bench_kit (its journal 0265); the seek clock on z20 by this session | testpc, by D-190's rule: 12 PASS, 12 BOTH-DROP, no FAIL; blik takes 1.00 to 1.33 times mpv's CPU, at most 2.9 points more; the first picture after 209 ms, mpv 252. z20: 5 PASS, 19 BOTH-DROP. The seek of 10 s is no result of this night: the clock could stop too early (repaired; on z20 neither script showed it again). The section below | 0608 |

## B-104 and B-105: blik 0.8.13 against twelve viewers and four players (2027-01-02, bench_kit)
Files: `bench/results/2027-01-02-testpc-*b0813*` and `...-toshiba-*b0813*` (z20's host name). Medians of the valid runs, warm, in
ms where nothing else stands. Both boxes had been upgraded just before (kernel 7.3.11, mesa 26.3.3), so no number here is set
against an older row.

**testpc** (Ryzen 7 5800X3D, 2560x1600 at 57.7 Hz, one frame is 17.3 ms):

| viewer | opens | next | opens 12 MP | 12 to 24 MP | opens 1 MP | formats | peak, MiB | CPU, ms |
|---|---|---|---|---|---|---|---|---|
| blik | 232 | 110 | 187 | 142 | 200 | 216 | 192 | 345 |
| qimgv | 258 | 228 | 223 | 272 | 161 | 222 | 177 | 240 |
| qView | 261 | 122 | 223 | 115 | 171 | 221 | 391 | 550 |
| imv | 267 | 196 | 232 | 263 | 179 | 230 | 207 | 190 |
| swayimg | 306 | 114 | 263 | 130 | 193 | 260 | 236 | 570 |
| oculante | 318 | 268 | 284 | 356 | 197 | 263 | 371 | 310 |
| nsxiv | 335 | 302 | 299 | 407 | 159 | 265 | 97 | 210 |
| nomacs | 388 | 124 | 345 | 126 | 267 | 335 | 353 | 560 |
| XnView MP | 407 | 264 | 373 | 375 | 186 | 260 | 187 | 290 |
| feh | 508 | 286 | 438 | 406 | 93 | 317 | 99 | 210 |
| Loupe | 550 | 110 | 534 | 121 | 395 | 534 | 462 | 1105 |
| pqiv | 798 | 113 | 620 | 142 | 288 | 516 | 536 | 935 |
| Geeqie | 1220 | 291 | 1133 | 335 | 933 | 1160 | 393 | 1800 |

**z20** (Core m5-6Y57, 1920x1080 at 60 Hz):

| viewer | opens | next | opens 12 MP | 12 to 24 MP | opens 1 MP | formats | peak, MiB | CPU, ms |
|---|---|---|---|---|---|---|---|---|
| blik | 424 | 107 | 360 | 113 | 249 | 334 | 118 | 530 |
| qimgv | 458 | 590 | 343 | 812 | 184 | 321 | 150 | 550 |
| qView | 667 | 186 | 450 | 98 | 250 | 437 | 260 | 1050 |
| nsxiv | 719 | 655 | 537 | 897 | 187 | 519 | 92 | 590 |
| XnView MP | 728 | 537 | 544 | 774 | 337 | 552 | 147 | 730 |
| feh* | 798 | 631 | 768 | 933 | 203 | 626 | 92 | 500 |
| nomacs | 869 | 128 | 642 | 134 | 409 | 619 | 229 | 1350 |
| swayimg | 1057 | 309 | 824 | 356 | 375 | 801 | 220 | 2170 |
| oculante | 1112 | 916 | 639 | 1269 | 426 | 622 | 336 | 1460 |
| Loupe | 1603 | 343 | 1348 | 486 | 912 | 1198 | 349 | 3605 |
| pqiv | 1808 | 157 | 1629 | 133 | 561 | 1238 | 421 | 2430 |
| Geeqie | 3178 | 441 | 3040 | 495 | 2380 | 2962 | 336 | 5130 |

\* feh on z20 with a window of the box's own size, in short runs beside blik alone, so its row did not take turns with the others.
The long run had given it desktop's window of 3440x1416 and read 1229 ms. `viewers.toml` asks the box now.

**Players** (24 clips, 12 s each, fullscreen, one run):

| player | CPU, testpc | highest | frames lost | first picture, testpc | first picture, z20 |
|---|---|---|---|---|---|
| blik | 4.3 % | 56 % | 302 of 13422 | 209 ms | 785 ms |
| mpv | 3.7 % | 53 % | 301 of 13422 | 252 ms | 1012 ms |
| vlc | 3.3 % | 129 % | 296 of 13506 | 371 ms | 917 ms |
| haruna | 5.2 % | 59 % | 298 of 13422 | 1385 ms | 3278 ms |
| celluloid | 84.6 % | 118 % | 3734 of 13422 | 997 ms | 3460 ms |

What to know before quoting:
- **The seek of 10 s is not in the table.** mpv sends the value of `seeking` at once when somebody asks to hear of it. On a busy
  player that came after the seek had begun and was read as its end: z20 has readings of 0.2 to 17 ms, shorter than a frame.
  The clock waits for that first value now, and a made-up player with a late one fails the old script. On z20, headless and
  cool, neither the old script nor the new one read short, but one of six seeks to 10 s took 63 ms and the other five 950 to
  1,300. Why is open (T-655).
- **z20's CPU numbers hold within one clip only.** Half an hour of 4K on the processor makes it hot, and its clock falls to half.
- **BOTH-DROP on testpc is its screen:** a clip of 60 pictures a second loses about 27 of 719 in every player but Celluloid.
- **Celluloid** takes 51 to 88 % of a core on 15 of the 16 fast clips, nearly all in its main thread. Why is not known.
- **Left out:** imv on z20 (`/usr/bin/imv` is another program there); XnView MP was there. Runs lost to z20's stuck screen are
  marked invalid in the files: Geeqie 3 of 10 in the camera set, 2 in the formats, 3 and 1 in the sizes, qimgv 1, pqiv 2.

## Baseline on the CC0 sets (2026-10-13, blik 0.6.36, T-054)
Run `baseline-public` on DP-1 (3440x1440@175Hz), conducted by bench_kit in one queue, 48 min,
20 of 20 chunks done (journal 0149). Up 5:10, governor `performance`, no swayidle. The repeat
check PASSes: rel-A vs rel-B and rel-A vs rel-C (after 10 min), 0 of 31 rows flagged. swayimg and
qView ran in every chunk as controls of the rig (D-152); their numbers stay in the CSVs, unpublished
until the comparison before the public release (T-069). The sets are CC0 / public domain (D-153,
`bench/images/SOURCES.toml`). Manifests: the `.manifest.json` beside each CSV,
`bench/results/2026-10-13-desktop-public-*-baseline-public-*`.

Warm medians in ms: `open` = spawn -> the picture on screen, `next` = key -> the next picture on
screen, `decode` = blik's own decode timer.

| set / file | open | next | decode | n |
|---|---|---|---|---|
| camera: ten 17.7 MP JPEGs | 150.3 | 24.0 | 69.9 | 20 |
| camera, file cache dropped | 163.1 | - | - | 10 |
| 12 MP -> 24 MP | 127.1 | 32.4 | 49.3 | 5 |
| 50 MP -> 58 MP | 507.7 | 27.1 | 343.5 | 3 |
| 79 MP -> 155 MP panoramas | 594.1 | 27.2 | 477.4 | 3 |
| JPEG, 12 MP | 120.3 | - | 40.2 | 5 |
| PNG 8-bit | 140.4 | - | 58.4 | 5 |
| WebP lossless | 216.0 | - | 138.2 | 5 |
| AVIF | 145.0 | - | 65.7 | 5 |
| HEIC | 424.4 | - | 326.5 | 5 |
| JPEG XL | 288.8 | - | 195.5 | 5 |
| animated GIF | 128.9 | - | 64.8 | 5 |
| SVG (big) | 190.5 | 23.1 | 109.7 | 5 |
| PNG, 96 MP | 654.7 | - | 476.8 | 5 |
| grid start (`--grid`), camera set | 228.5 | - | - | 5 |

- The window maps at 49-51 ms and the toolkit is ready at 39-40 ms in every set; the rest of an
  open is the decode plus the upload (9.8 ms for 17.7 MP).
- `next` stays at one or two frames for every size, 155 MP included: the next picture is decoded
  before the key comes (prefetch, D-107).
- Idle: CPU 0.0 %, resident memory 214.5 MB right after an open and 297.3 MB after riffling the
  camera set (decoded neighbours held), VRAM 144-193 MB.
- The slowest decodes are JPEG XL (jxl-oxide, pure Rust), HEIC and WebP lossless.
- How far to trust these numbers (bench_kit's README "Trust status", 2026-10-13; scores out
  of 100, none yet checked against a known delay or an outside clock):
  - the screen times (`open`, `next`): 70 (rows C-4, C-5);
  - idle CPU, memory and VRAM: 75-80 (C-7);
  - blik's own timers (`decode`): 85 (C-8);
  - the repeat check: 75 (C-10), which catches gross drift only.

## Other screens: testpc's OLED and z20's panel (2026-10-16, blik 0.6.39, bench_kit item 1)
bench_kit ran blik alone on each box's own screen (`--rig display --viewers blik --runs 10`,
the shipped binary, CC0 sets only). Each box is read against itself, never pooled with DP-1
or with the other (bench_kit D-047). Medians of 10 warm runs in ms.
- testpc: HDMI-A-1 2560x1600 at 57.7 Hz; one probe capture takes 37 ms, so its screen times
  are good to about one capture, not one frame.
- z20: eDP-1 1920x1080 at 60.1 Hz, Core m5; one capture 20 ms.

| box / set | window map | open | next | capture | probe - blik stamp [probe] |
|---|---|---|---|---|---|
| testpc, camera (17.7 MP) | 63.4 | 229.7 | 131.1 | 37.4 | 87.7 |
| testpc, 12 -> 24 MP | 63.2 | 212.4 | 142.9 | 37.5 | 70.8 |
| z20, camera | 140.1 | 372.7 | 69.3 | 20.2 | 51.1 |
| z20, 12 -> 24 MP | 139.6 | 326.3 | 93.7 | 21.3 | 54.9 |

Every row valid, `open_ncc_fit` 1.0 on every run. CSVs: `bench/results/2026-10-16-testpc-*`
and `2026-10-16-toshiba-*` (z20's hostname). On z20 blik's first-paint stamp comes about 20 ms
after the probe sees the frame (bench_kit S15); T-111. Superseded 2026-10-16 (journal 0166):
the table's own +51 / +55 ms, C-11 part B's rerun (+56.8) and the JPEG XL run (+73.0) all
put the screen after the stamp; only S15 part A read -20.

- **JPEG XL on z20** (2026-10-16 17:30, blik 0.6.41 with the system libjxl, `--set
  public-formats --first 08-jxl.jxl --second 09-jxl-from-jpeg.jxl --runs 10`, blik alone,
  open only; journal 0166): open 670.2 ms warm (500.1 first run), decode 442.6 warm (297.6
  first run; 26 ms on the desktop headless), window map 159.3, probe - stamp 73.0. Every warm
  decode is slower than the first run's (cause UNVERIFIED). CSV:
  `bench/results/2026-10-16-toshiba-public-formats.csv`.
- **JPEG XL on testpc** (2026-10-16 17:46, blik 0.6.42, the same command; journal 0168): open
  248.7 ms warm (270.6 first run; one probe capture there is 37-60 ms), decode 59.3 warm (58.8
  first run), window map 68.2. CSV: `bench/results/2026-10-16-testpc-public-formats.csv`.
- **T-111 closed** (journal 0168): S15 part A's z20 run also showed blik's first-run question;
  its -20.2 ms was the dialog's. Without it z20 reads +51 to +73 ms (the screen after the stamp).
- **testpc's OLED vs its virtual output** (bench_kit spike S17, 2026-10-21, blik 0.6.46; its
  handoff, bench_kit journal 0082, bench_kit:D-088): testpc got a virtual output (`DP-1`, an
  EDID with no screen; not the desktop's DP-1) and loses its OLED. On one boot, the outputs in
  turn (OLED, DP-1, DP-1, OLED), `--rig display --viewers blik,swayimg --runs 10` on
  public-formats, public-camera and public-sizes, plus `--next` and `--idle`: parity (D-015,
  strict) PASSes on every metric the bench writes. Camera medians: blik `open_t_image` 300.1 ms
  on the OLED, 300.6-300.9 on DP-1; swayimg 366.6-366.7 on both; blik `probe_delta_internal`
  89.0-89.5 vs 89.8; idle VRAM 149632 kB on both. So the testpc rows above compare with later
  DP-1 rows. DP-1 runs at scale 1 once exarch sets it; until then sway gives it scale 2,
  another geometry.

## Videos: blik against mpv (D-190), batch 1 (2026-10-17, blik 0.6.45, bench_kit)
The 24 CC0 clips of `public-videos-1`, 5 pairs, fullscreen and a 1280x720 window, on each
box's own screen; judged per clip x condition (journal 0176, verdicts and paths in
`bench/results/2026-10-17-videos-fleet.verdict.md`). PASS = blik's drops within mpv's + 1 %
and its CPU within 1.5x or 2 points of mpv's; BOTH-DROP = mpv itself drops over 1 %.

| box | condition | PASS | FAIL | BOTH-DROP | REFUSED | first frame blik / mpv | seek 10 s blik / mpv |
|---|---|---|---|---|---|---|---|
| z20 | fullscreen | 1 | 3 | 20 | 0 | 1248 / 1064 ms | 365 / 55 ms |
| z20 | window | 0 | 1 | 23 | 0 | 1282 / 1052 ms | 252 / 41 ms |
| testpc | fullscreen | 12 | 0 | 12 | 0 | 589 / 226 ms | 409 / 172 ms |
| testpc | window | 12 | 0 | 12 | 0 | 585 / 230 ms | 409 / 172 ms |
| yoga3050 (HD) | fullscreen | 0 | 3 | 9 | 12 | 2345 / 2225 ms | 67 / 36 ms |
| yoga3050 (HD) | window | 0 | 1 | 11 | 12 | 2555 / 2211 ms | 34 / 28 ms |

- Every FAIL is H.264 Full HD, the one codec z20 and yoga3050 decode in hardware: blik
  drops 47-80 frames of 719 where mpv drops none, and spends 7.5-16 points of a core more
  (T-126's baseline). Where both decode in software, both drop (BOTH-DROP).
- blik's seeks are 200-310 ms slower on testpc and z20, and its first frame 2.6x on testpc
  (journal 0174's lead holds on the fleet; T-126).
- yoga3050 refuses 4K (D-190): an i915 GPU hang in mpv itself.

## Videos: blik against mpv, batch 1 again on 0.6.50 (2026-10-25, B-29, bench_kit)
B-28's run on 0.6.45's playback path (0.6.46-0.6.50 left it alone), judged the same way
(journal 0181, verdicts and paths in `bench/results/2026-10-25-videos-b29.verdict.md`).
laptop ran after exarch installed its VA-API driver, on 0.6.51's release build (playback
unchanged). Medians pool both conditions.

| box | condition | PASS | FAIL | BOTH-DROP | first frame blik / mpv | seek 10 s blik / mpv |
|---|---|---|---|---|---|---|
| testpc | fullscreen | 12 | 0 | 12 | 587 / 228 ms | 407 / 179 ms |
| testpc | window | 12 | 0 | 12 | (pooled) | (pooled) |
| z20 | fullscreen | 0 | 1 | 23 | 1330 / 1134 ms | 408 / 42 ms |
| z20 | window | 1 | 0 | 23 | (pooled) | (pooled) |
| laptop | fullscreen | 24 | 0 | 0 | 603 / 254 ms | 323 / 113 ms |
| laptop | window | 24 | 0 | 0 | (pooled) | (pooled) |

- testpc's BOTH-DROPs are its 57.731 Hz output: both players drop 22-27 of 713-719 frames
  on the 60 fps clips (3.8 % = 27 frames).
- z20's H.264 Full HD is again the one blik-only gap: blik drops 186-235 where mpv drops
  38-160 (granvia-snow, supertree-night; mpv's own drops make them BOTH-DROP this time, they
  were FAILs in B-28), and leningradskaya-aerial fullscreen FAILs at 23 / 0 drops, CPU 2.60x.
- laptop decodes every codec in hardware (vaapi): all 48 rows PASS, blik's CPU 1.16-1.53x
  mpv's (+1.4 to +2.6 points), 0 drops in every judged row.
- Grid frames: testpc 24, median 294 ms, max 821 ms; z20 22, median 1848 ms, max 5546 ms;
  laptop 24, median 214 ms, max 707 ms.

## Peak memory and CPU per open and next (2026-10-26, B-30, bench_kit)
The T-123 rows (journal 0187) on three boxes, display runs only: bench_kit:D-091 ruled that
headless runs do not stand in for these four metrics until a parity pair passes them. Warm
medians, n = 10 per cell; peak memory in MiB (VmHWM of the viewer's process tree), CPU in ms
of the tree (10 ms steps), times in ms. Read again on desktop from the kit's CSVs (journal
0190); every cell equals the kit's own table.

| box | set | viewer | open | open peak | open CPU | next | next CPU | next peak |
|---|---|---|---|---|---|---|---|---|
| testpc | formats | blik | 258 | 292 | 390 | - | - | - |
| testpc | formats | swayimg | 267 | 183 | 705 | - | - | - |
| testpc | camera | blik | 300 | 288 | 410 | 118 | 240 | 344 |
| testpc | camera | swayimg | 353 | 232 | 810 | 183 | 305 | 232 |
| testpc | sizes | blik | 256 | 285 | 370 | 112 | 215 | 393 |
| testpc | sizes | swayimg | 179 | 121 | 250 | 147 | 235 | 137 |
| z20 | formats | blik | 472 | 248 | 555 | - | - | - |
| z20 | formats | swayimg | 1078 | 175 | 2630 | - | - | - |
| z20 | formats | xnviewmp | 568 | 247 | 510 | - | - | - |
| z20 | camera | blik | 590 | 222 | 675 | 104 | 195 | 362 |
| z20 | camera | swayimg | 1379 | 211 | 3425 | 571 | 1360 | 212 |
| z20 | camera | xnviewmp | 749 | 266 | 690 | 456 | 515 | 339 |
| z20 | sizes | blik | 432 | 233 | 525 | 103 | 185 | 304 |
| z20 | sizes | swayimg | 416 | 114 | 750 | not seen | - | - |
| z20 | sizes | xnviewmp | 392 | 217 | 335 | 340 | 415 | 279 |
| laptop | formats | blik | 176 | 291 | 220 | - | - | - |
| laptop | formats | swayimg | 186 | 172 | 580 | - | - | - |
| laptop | camera | blik | 193 | 249 | 240 | 35 | 80 | 371 |
| laptop | camera | swayimg | 236 | 220 | 735 | 78 | 270 | 220 |
| laptop | sizes (blik alone) | blik | 160 | 249 | 205 | 36 | 10 | 341 |
| laptop | sizes (swayimg alone, no next) | swayimg | 95 | 114 | 180 | - | - | - |

- blik peaks at 220-290 MiB at the open on every box, swayimg at 115-230 (blik carries a
  toolkit, a GPU context and its read-ahead; not split by part). blik's open costs less CPU
  than swayimg's on every set but sizes on testpc (370 against 250 ms) and laptop (205
  against 180).
- blik's next peaks 300-390 MiB, 50-140 above its open.
- blik's next on laptop is 35 ms at 10-80 ms CPU, on testpc and z20 103-118 ms at 185-240
  ms CPU, with the same 1.5 s dwell before the key. The pattern fits a next picture decoded
  before the key on laptop and after it elsewhere; the cause is UNVERIFIED (T-153).
- swayimg's sizes next was never seen on z20 (15 of 15 runs); on laptop sway logged a
  failed page flip during it and the bench hung (T-152). The run was split there.

## T-016: blik's start, headless (2026-11-03, B-37)
`python -I bench/bench.py --rig headless --no-net --force --set public-camera --viewers blik` (n 20 warm
plus a first run; vulkan through a scratch viewer entry with `[perf] renderer = "vulkan"`); the box idle
(0.3-0.6 busy threads; `--force` skipped bench.py's load1 check only, which a niced `ds` thread in D state
on its FUSE mount held over 2 with the CPU idle; the owner paused the other session's pypy3 jobs for the
last pair). One run of each was thrown out: the jobs resumed during it (probe capture 11.6 ms against
5.0-5.8, every internal timer up). Warm medians, ms (peak in MB); verdicts by `bench/compare.py`. CSVs
`bench/results/2026-11-03-desktop-public-camera-headless-t016-{0653,head,dlopen2,head-vulkan,dlopen2-vulkan}.csv`.

| build | renderer | window map | image | t_app_new | first frame | open CPU | peak |
|---|---|---|---|---|---|---|---|
| 0.6.53 (vendored eframe) | glow | 65.8 | 118.9 | 25 | 26 | 130 | 196.0 |
| e180ea7 (T-017) | glow | 66.4 | 121.8 | 25 | 26 | 130 | 196.8 |
| + libmpv at the first video (D-214) | glow | 29.9 | 81.6 | 17 | 18 | 90 | 157.5 |
| e180ea7 (T-017) | vulkan | 89.2 | 147.2 | 49 | 51 | 150 | 203.6 |
| + libmpv at the first video (D-214) | vulkan | 49.7 | 108.2 | 38 | 39 | 110 | 164.4 |

- T-017 against 0.6.53: 0 flagged, PASS (image +2.9 ms, under the bar; the probe's own capture +0.7).
- The libmpv cut: 7 flagged on glow and 7 on vulkan, every one a gain; decode (41.8 / 41.8) is the
  unchanged control. `blik --version` 31.1 -> 6.4 ms, `ldd` 209 -> 25 libraries.
- `t_run_native` is 0 ms on every build: blik's own start (config, list) costs nothing measurable.
- Repeat check (B-38's before batch, same binary and bench.py, 03:17, load1 2.3 with the other
  session's jobs stopped): 2 flagged, FAIL, both on the screen side: image 81.6 -> 88.6 ms and the
  probe's delay after blik's first paint 10.7 -> 17.4 ms (capture 5.1 -> 6.1 ms). blik's own
  stamps hold (decode 41.8 / 41.7, t_app_new 17 / 17.5, first frame 18 / 18) and so does the
  window map (29.9 / 31.1). So the cut's map and internal numbers stand; its image gain carries
  about 7 ms of probe drift: about 33 ms, not 40. The dlopen2 pair ran at load1 5.75 / 4.91 (the
  jobs just stopped, the average still falling), past bench.py's load check with `--force`.

## The fleet's runs of 2026-11-06 on the boxes' screens (B-54, B-47, B-46, B-48)
bench_kit ran blik 0091d6e (0.6.58, the bench-build features, built on desktop) on testpc, z20 and
laptop, each on its own screen, after full upgrades (mesa 26.2.6, mpv 0.41.0-7, swayimg 5.7-1,
qView 7.1-2 everywhere; z20 kernel 7.2.11 -> 7.2.14); bench_kit journal 0117, its CSVs on desktop
under `~/tmp/bench-2026-11-06-blik/`. Verdicts are the long step's own `--judge` output, which the
kit got again from each CSV.

B-54, public-videos-1 (5 pairs, both conditions, 4184 rows a box, 0 errors):
- PASS / FAIL / BOTH-DROP of 48: testpc 24 / 0 / 24, z20 4 / 3 / 41, laptop 47 / 1 / 0.
- 4K (T-126's bar, D-187): laptop 24 of 24 PASS, 0 drops, 1.13-1.32x (median 1.22x, B-29
  1.33x); testpc 16 PASS, 0 drops, 1.03-1.39x (median of 24 1.21x, B-29 1.29x), the other 8 one 60
  fps clip on its 57.7 Hz panel (22-23 of 719 lost by each player, blik 1.15-1.23x); z20 all 24
  BOTH-DROP (AV1, HEVC 10-bit, VP9 with `hwdec no`, 250-365 % CPU for both; 4K H.264 drops for both
  on vaapi).
- FAILs: z20 1080p H.264 fullscreen, granvia-snow 1.62x, leningradskaya-aerial 1.58x,
  supertree-night 1.53x, +5.4 to +9.7 points, 0 drops (windowed 1.39-1.46x PASS; blik's window
  thread 12 %, mpv's vo 7.3 %; BOTH-DROP in B-29, before z20's upgrade); laptop
  vhd-granvia-snow-av1 fullscreen, blik drops 12 / 0 / 12 / 0 / 11 in pairs 1-5 (blik first in 1, 3,
  5), mpv 0, 1.24x (B-29 PASS 1.22x).
- Medians blik / mpv ms (B-29): first frame testpc 560 / 222 (587 / 228), z20 1173 / 1021 (1330 /
  1134), laptop 539 / 253 (603 / 254); seek 10 s testpc 381 / 171 (407 / 179), z20 225 / 46 (408
  / 42), laptop 323 / 118 (323 / 113); grid frame testpc 156 (294), z20 1332 (1848), laptop 139
  (214).

B-47, public-videos-2 (5 pairs, both conditions, 2172 rows a box, 0 errors):
- the four re-muxes, one pair: 8 of 8 PASS on each box, 0 drops;
- PASS / FAIL / BOTH-DROP of 24: laptop 24 / 0 / 0 (0 drops, 1.19-1.37x); testpc 16 / 0 / 8 (the 8
  vport-puerta-drone, 60 fps on 57.7 Hz, 25-28 of 720 lost by each); z20 13 / 2 / 9, the FAILs
  vport-puerta-drone-h264 fullscreen (blik drops 8, mpv 0, 1.58x) and -source fullscreen (5 / 0,
  1.63x);
- z20, BOTH-DROP where only mpv drops: vport-fireworks av1 / hevc10 / source windowed (mpv 34-82 of
  1440 at 288-351 % CPU, blik 0 at 121-136 %), puerta-drone h264 / source windowed (mpv 257-258,
  blik 0); both players drop on puerta-drone av1 / hevc10;
- medians blik / mpv ms: first frame testpc 574 / 213, z20 859 / 644, laptop 578 / 222; seek 10 s
  testpc 268 / 51, z20 312 / 47, laptop 260 / 52.

B-46, public-riffle, `--runs 10`, 236 keys a run. Medians, blik / qView / swayimg:
- testpc (569 rows): pictures a second 17.9 / 16.6 / 10.9; skipped 56 / 68.5 / 124.5; late 3 /
  20.5 / 50.5; gap p95 52.3 / 89.6 / 173.1 ms; settle 2.4 / 50.3 / 91.9 ms; VmHWM 172 / 361 / 128 MB;
  CPU 8.65 / 12.29 / 18.07 s; blik's own count 182 (182-183) of 236.
- laptop (412 rows; swayimg's 157 rows from a rerun at 12:23-12:27 with the owner's go, 4.5 h
  after the others, because bench.py's preflight had raised on the missing blik binary, fixed in
  journal 0231; 14 s at >= 85 C, no throttle): 18.6 / 22.1 / 16.1; skipped 48.5 / 13 / 73; late 3 /
  4.5 / 33.5; gap p95 50.5 / 67.0 / 132.2 ms; settle 20.2 / 19.4 / 39.5 ms; VmHWM 213 / 381 / 127 MB;
  CPU 6.35 / 12.53 / 22.29 s; blik's own count 190 of 236.
- z20: sanity blik 1.5 a second (16 of 236 shown), qView 5.3, swayimg 0.1; the long run gave blik
  1.8 (19 shown) and swayimg 0.1, then qView's baseline grab hit `grim gave no frame of
  96x96+1472+448 within 2.0 s` and the run ended (68 rows, none for qView).
- blik's gap p95 is about three refreshes of each panel; B-44 headless on desktop had 236 of 236 at
  23.4 a second (T-175).

B-48, z20, swayimg on public-sizes, `--runs 15 --probe-trace`, sway at `-d` (exarch:D-129):
- swayimg's first run: `next-image not detected (no change within 10s)`; the second run's baseline
  grab timed out, so the 15 runs were refused.
- The probe: 620 samples from 7.8 to 12261 ms after the spawn, every 18-20 ms; the next key at
  2196.6 ms; the region mean 156.05 from 410 ms and 156.26 from 2369 ms to the end, never the next
  picture's.
- sway's log: a direct scan-out on / lock / off triple per probe grab (623); at 5.138 s `Failed to
  get DMA-BUF from buffer` and `connector eDP-1: Failed to import buffer for scan-out`; at 12.251 s
  `Atomic commit failed: Device or resource busy` and `Page-flip failed on output eDP-1` (B-30's
  laptop line). No surface commits in the log, so whether swayimg sent a buffer is open (T-152).

B-51 did not run: Celluloid, Haruna and VLC are on no fleet box (H-96).

## The fleet's runs of 2026-11-07 on the boxes' screens (B-55, B-56, B-57, B-58, B-51)
bench_kit ran blik e6ea68b (0.6.63, the bench-build features, built on desktop; not stripped) on
testpc, z20 and laptop, each on its own screen. Before the runs exarch installed Celluloid
0.30, Haruna 1.9.0 and VLC 3.0.24 on all three and perf 7.3.1 on z20; kernel, mesa 26.2.6 and
mpv 0.41.0 as for B-54, no reboot (bench_kit journal 0118; its files on desktop under
`~/tmp/bench-2026-11-07-blik/<box>/`). laptop's session had run geoclue's `geoclue-demo-agent`
(a COSMIC dependency, from XDG autostart) since its boot of 2026-11-06 01:27, so through B-54,
B-47 and B-46; it was hidden from 2026-11-07 00:25, before these runs.

B-55, laptop, vhd-granvia-snow-av1 fullscreen, 5 pairs after a warm-up pair:
- blik drops 11 in the warm-up and 12 in pair 5, 0 in pairs 1-4; mpv 0 in all six. Both came
  with blik playing second; in B-54 they came with blik playing first. They follow blik, not the
  order: blik's, now and then, 11-12 of 719 frames (about 0.2 s at 60 Hz).
- `--judge` on the 5 pairs: PASS, drops 0 / 0 (medians), CPU 9.2 / 7.2 % = 1.27x; first frame
  721 / 198 ms.
- sway logged `Page-flip failed on output eDP-1` 7 times in the measured step and none in the
  warm-up, whose run dropped 11: the page flips do not explain the drops (the CSV holds no time
  per run to pin the others).

B-56, z20, blik alone on the three 1080p H.264 clips fullscreen, `perf record -g
--user-callchains -F 499` (z20's `perf_event_paranoid` 2 refuses `-g` alone; user space only),
flat reports (`--no-children -g none`; the first sitting's call trees were unusable):
- blik 13.4 / 11.4 / 13.3 % (granvia-snow / leningradskaya-aerial / supertree-night), 0 drops,
  vaapi; the first sitting the same.
- Samples by thread, granvia-snow: blik's window thread 30.9 %, python (the harness) 18.6 %,
  pacman (the manifest's package list) 17.1 %, mpv's core 11.2 %, lua/osc 6.7 %, the four h264
  decode threads 1.7-2.3 % each, demux 2.1 %, vo 1.3 %. Flat symbols, the top one 1.26 %;
  blik's own functions resolve, libmpv's are hex (Arch strips it).
- Against B-54 (0.6.58; the same box, kernel, mesa and mpv), granvia-snow's CPU by thread from
  the CSV notes: blik 12.2 -> 5.5 %, core 4.7 -> 2.9 %, lua/osc 2.5 -> 1.5 %, the whole 25.2 ->
  13.4 %. libmpv's own threads halved with blik's window thread, which that thread alone cannot
  do, and no mpv ran beside it: no verdict on T-172; B-59 runs B-54's pairs again on 0.6.65.
  (B-59, below: mpv fell as much beside blik 0.6.66; the halving is the box's.)

B-57, public-riffle, `--runs 10`, the key repeat 600 ms then 25 a second (236 keys in 10 s),
with blik's per-picture lines (journal 0235). Medians, pictures a second blik / qView /
swayimg: testpc 17.9 / 16.6 / 10.9, laptop 18.7 / 22.4 / 16.2, z20 1.7 / 7.3 / 0.1.
- testpc and laptop: blik showed 182 and 190 pictures in every one of the 10 runs, each the
  one after the last (places 2..183 and 2..191), none skipped, every decode a read-ahead hit
  (decode median 31.5 / 20.0 ms). The same count in every run, in the ratio of the panels'
  refresh (190 / 182 = 1.044; 60 / 57.73 Hz = 1.039), is about one picture per three refreshes:
  blik moves one place per shown picture and the key repeats in between are lost (how is
  UNVERIFIED). Headless, with no refresh to wait on, it took all 236 (B-44). blik's (T-187).
- z20: 17-21 shown, places 2..18 from the read-ahead's start, then nothing until the key came
  up (the last place 172-182). 103-122 of 126-149 decodes were for the picture under the cursor
  (the read-ahead had missed it), and each landed after the cursor had moved on (decode median
  54-73 ms, 40 ms between keys), so none of them was shown. blik's (T-185).
- Lost runs: z20 qView's run 4 (two grab timeouts, T-174), then `probe died` ended the batch;
  laptop swayimg after 8 runs on `probe died`, with 75 `Page-flip failed on output eDP-1`
  lines (B-30's error). The probe's sampling thread keeps its first grab error and stops
  (bench_kit T-129); until that is done, a lost run on z20 ends the batch.

B-58, z20, swayimg on public-sizes, `--next --runs 15 --probe-trace`, sway at `-d`:
- 2 of 15 runs: runs 0 and 1 `next-image not detected (no change within 10s)`, run 2 lost, then
  `probe died`.
- By hand with `WAYLAND_DEBUG=1`: each Page_Down gives `set_title`, `attach`, `damage_buffer(0,
  0, 1920, 1080)` and `commit` 85 ms after the key (398 ms for c-24mp), and the frame callback 3-8
  ms later. swayimg sends the next picture.
- public-sizes' `a-1mp.jpg` (1224x918) and `b-12mp.jpg` (4000x3000) are one photo at two sizes:
  their mean difference at 64x48 grey is 1.1 of 255, and the run's failure shot differs from both
  by 1.0-1.3. At fit size the next changes nothing the probe can see (B-48's region mean went
  156.05 -> 156.26). The bench's set, not swayimg or sway (T-152 -> T-186).

public-sizes' next before 2026-11-07 (T-186): its SET.toml sent `--next` from `a-1mp.jpg` to
`b-12mp.jpg`, which is `b-12mp.jpg` scaled down (64x48 grey difference 3.1 of 255 by `make-sets.py
--check-next`; B-58's own figure 1.1). A sizes next timed on the screen in B-30, B-36, B-48 and B-58
timed a change hardly there and is void; blik's own timers on it (B-42's stamps, the read-ahead) stand,
since blik decodes `b-12mp.jpg` either way. From 2026-11-07 the next goes to `c-24mp.jpg`, another
scene (60.3), a 24 MP decode instead of 12 MP, so a sizes next row before and after is never one
series. matrix.toml's sizes runs name `--first b-12mp.jpg --second c-24mp.jpg` and were never affected.

B-51, blik / mpv / Celluloid / Haruna / VLC, one pair, both conditions:
- testpc (1946 rows): `--judge` 24 PASS / 24 BOTH-DROP; the BOTH-DROPs are crewe-train,
  granvia-snow and supertree-night (713-719 frames at 60 fps) on the 57.7 Hz panel, every player
  20-27 frames; blik / mpv CPU 1.19x fullscreen, 1.21x window (1.04-1.58).
- laptop (1935 rows): 26 FAIL / 22 PASS. Fullscreen 23 of 24 on CPU alone (1.52-2.34x, 0
  drops); window 3 (crewe-train av1 and source: blik drops 11 of 719; leningradskaya-aerial-av1
  1.74x). One pair: on granvia-snow-av1 it gave 1.81x where B-55's five pairs gave 1.27x; B-28 /
  B-29 stay the verdict for CPU.
- The desktop players, medians over the clips, CPU fullscreen / window and drops fullscreen /
  window: testpc Celluloid 84.6 / 26.1 % and 174.5 / 22, Haruna 5.0 / 5.2 % and 10 / 11, VLC 3.5
  / 3.3 % and 10.5 / 11; laptop Celluloid 8.2 / 9.8 %, Haruna 10.1 / 10.8 %, VLC 5.9 / 5.8 %, 0
  drops. VLC takes 136-191 % on every AV1 clip.
- Times, blik / mpv / Celluloid / Haruna / VLC: first frame testpc 590 / 221 / 1191 / 1004 / 371
  ms, laptop 528 / 245 / 1018 / 738 / 351 ms; seek 10 s testpc 410 / 181 / 199 / 172 ms,
  laptop 329 / 118 / 96 / 97 ms (VLC has no seek rows, D-223).
- `video-valid` FAILs on both CSVs: Celluloid's window missed 1280x720 (testpc once, laptop 3
  times); 6 of blik's seek rows have no number (testpc 1, laptop 5): no `seeking` false came
  within 10 s. blik's socket sends a `property-change` only when a poll of the property differs
  from the last one sent (`ipc_sync`), so a seek that starts and ends between two polls sends
  nothing (T-188).
- z20 not run: Celluloid did not take 1280x720 on its 1920x1080 screen. Not wanted (the owner,
  2026-11-07): B-54, B-56 and B-59 cover blik against mpv there.

## B-59, z20: blik vs mpv on 1080p H.264 again (2026-11-07)
bench_kit ran blik ef8bb31 (0.6.66, the bench-build features with `comics`, built once on desktop,
not stripped) against mpv 0.41.0 on z20's own screen, 04:48-05:07, the three 1080p H.264 clips of
public-videos-1, 5 pairs in both conditions after one warm-up pair (`--tag b59-warmup`, not
filed); no perf. Kernel 7.2.14, mesa 26.2.6, sway and the performance governor as for B-54;
Celluloid, Haruna, VLC and perf installed, never started (bench_kit journal 0118; its files on
desktop under `~/tmp/bench-2026-11-07-blik/z20/blik-b59/`).
- Valid: the warm-up 104 rows, 0 invalid; the measured step 520 rows, 260 valid a player.
  Foreign cores 0.14 mean (1.05 peak); 1 s at >= 85 C.
- `--judge`: 5 PASS / 1 FAIL, 0 drops for both players in all 30 pairs. CPU blik / mpv %, B-59
  then B-54 (0.6.58, 5 pairs):
  - granvia-snow fullscreen 12.7 / 11.4 = 1.11x; B-54 25.2 / 15.5 = 1.63x
  - granvia-snow window 16.6 / 14.0 = 1.19x; B-54 29.2 / 20.1 = 1.45x
  - leningradskaya-aerial fullscreen 10.9 / 8.7 = 1.26x; B-54 14.6 / 9.2 = 1.59x
  - leningradskaya-aerial window 12.2 / 8.0 = 1.53x, the FAIL; B-54 15.3 / 10.8 = 1.42x
  - supertree-night fullscreen 17.0 / 14.4 = 1.18x; B-54 22.9 / 14.9 = 1.54x
  - supertree-night window 28.3 / 19.1 = 1.48x; B-54 27.4 / 19.7 = 1.39x
- mpv fell too, by up to 30 % (granvia-snow 15.5 -> 11.4 % fullscreen, 20.1 -> 14.0 % window), so
  B-56's halving of every thread is the box's, not blik's alone. Between these two runs the ratio
  is the comparable figure, the absolute CPU is not. What moved the box is UNVERIFIED: no package
  version changed (the list only adds the players, perf and their dependencies); B-54 started 8
  min after a boot and ran 140 min over 25 clips, B-59 at 22 h uptime for 15 min over 3.
- supertree-night fullscreen moved for both players inside the run: pairs 1-2 blik / mpv 14.7 /
  10.7 %, pairs 4-5 22.5 / 15.3 %; the queue's series logged 236 s under half clock in the step.
- Threads, granvia-snow fullscreen (the CSV notes): blik's window thread 5.5-7.5 %, mpv's core
  2.5-3.2 %, lua/osc 1.2-1.6 %; B-54 12.0-12.7 / 4.7-5.2 / 2.4-2.6 %.
- Times, medians blik / mpv over 30 runs: first frame 918 / 527 ms, seek 10 s 294 / 98 ms, seek 2
  s 273 / 108 ms.
- Read: fullscreen fell from 1.54-1.63x to 1.11-1.26x on all three clips, so T-172's FAIL does not
  repeat on 0.6.66. In the window the ratio fell on granvia-snow and rose on the other two, and
  it sits above the same clip's fullscreen ratio on all three, where B-54's sat below (T-190).

## B-60 and B-61, the fleet's screens on 0.6.70 (2026-11-07)
bench_kit ran blik 6557358 (0.6.70, the bench-build features, built once on desktop, not
stripped, binary sha256 77a06dd2...) on each box's own screen, 18:50-18:59, with the kit's
preflight and load gate and a sanity read before every long step (bench_kit journal 0119;
its files on desktop under `~/tmp/bench-2026-11-07-blik/<box>/blik-b60/` and
`~/tmp/bench-2026-11-07-blik/laptop/blik-b61/`). Every unit ended rc 0, every row valid,
no `probe died`. Nothing was installed for the runs; exarch's `pacman -Rnsc` of 05:25 had
taken the desktop players and their dependencies off all three boxes, and `strace` 7.3-1 is
new (for bag); no package version changed since B-55, B-57 and B-59. Kernel 7.2.14 on testpc
and z20 (36 h up), 6.18.60-lts on laptop (41 h); the performance governor on every unit.

B-60, public-riffle, `--runs 10`, blik alone, after a `--runs 2` sanity; medians, B-57
(0.6.63, before T-185 and T-187) in brackets:
- testpc: 17.9 pictures a second (17.9), 182 shown (182), gap p95 52.4 ms, settle 4.8 ms.
- laptop: 18.7 (18.7), 190 (190), 50.7 ms, 16.5 ms.
- z20: 13.1 (1.7), 107.5 shown (18), 228.1 ms, 52.0 ms; 10 runs of 10 (4 of 10).
- z20 no longer stalls: 109-116 decodes landed and 105-111 were shown a run, every run to
  the key's release. A held key waits for the picture under the cursor (D-240), so the
  decodes stop landing after the cursor has left. T-185 done.
- testpc and laptop: every landed decode was shown, as before; the wait costs them
  nothing.
- The frame lines (T-187), all 30 runs: no egui frame got more than one key press or repeat.
  Each 10 s hold brought 1 key and 180-189 repeats, where sway's 600 ms delay and 25 a
  second make 236. The first repeat came 597-601 ms after the key; after it the frames with
  a repeat came every 52.0 ms on testpc (p5 51, p95 53) and every 50.0 ms on laptop (49 /
  51): three refreshes at 57.7 Hz and at 60 Hz, never sway's 40 ms. z20: median 49 ms,
  40-68.
- Read: on Wayland the client makes the key repeats; sway only sends the rate and the delay,
  and winit runs the timer. winit 0.30.13 reschedules that timer with calloop's
  `TimeoutAction::ToDuration(gap)` (`src/platform_impl/linux/wayland/seat/keyboard/mod.rs`
  line 200), which calloop 0.13 turns into `Instant::now() + gap` (`src/sources/timer.rs`
  line 125): each repeat is counted from the moment the last one was served, not from its
  deadline. A loop that serves its timers once per presented frame serves a 40 ms timer at
  the first frame after 40 ms: 52.0 ms at 57.7 Hz, 50.0 ms at 60 Hz, the measured spacing.
  The first repeat lands on time because its timer runs from the key press; headless (B-44)
  there is no refresh to wait on, and blik took all 236. The two sources are read; that
  blik's loop is served only at frame edges during a riffle is inferred from the exact match
  (UNVERIFIED by a trace). Not the decode: on laptop qView showed 22.4 a second (B-57). A
  fix or the reason it stays is the owner's (T-187).

B-61, laptop, vhd-granvia-snow-av1 fullscreen, B-55's command with `--frame-lines`, 5
pairs after a warm-up pair:
- Drops: 0 for both players in all 5 pairs and in the warm-up (B-55: blik 12 in pair 5 and
  11 in its warm-up). 745-746 video frames per 12.44 s window, the longest gap 33 ms in
  every run (4.6-11.9 s in), render time median 0.57-0.60 ms (max 4.85).
- The stall T-184 was to place did not come. B-55's 11-12 frames are 0.2 s at 60 Hz, the
  length of libmpv's vo timeout for a render (B-63), and 0.6.69 took every window-thread
  wait on the core away (T-192); that this was the cause is UNVERIFIED, with no drop left to
  place. T-184 done, not repeated.
- CPU blik / mpv 12.4 % (11.8-12.7) / 6.8 % = 1.82x, `--judge` FAIL; B-55 without the lines
  9.2 / 7.2 % = 1.27x. Not compared, as the kit notes: a run with `--frame-lines` against
  one without. On desktop headless the lines and T-192 left the ratio where it was (B-64 with
  them 1.44 / 1.39 / 1.00x, B-62 without 1.44-1.50x on H.264), so laptop's 1.82x on AV1
  stays open (T-198, a run without the lines).
- Seeks, no `--mpv-log`: seek 10 s blik 136.5 / mpv 179.0 ms, seek 2 s 27.6 / 27.3 ms (B-55:
  386.6 / 174.1 and 218.1 / 34.1).
- First frame: blik 510 ms (721, 713, 510, 509, 508), mpv 199 ms.

B-61's seeks, laptop, vhd-granvia-snow-h264 fullscreen, `--mpv-log`, 3 pairs after one
sanity pair (the first `--mpv-log` run on a screen; neither the sanity nor the warm-up is
filed):
- 54 of 54 rows valid. In all 6 blik seeks `vo_waits_ms` and `blik_waits` were empty and
  `first_vframe_ms` 0-16 from the bench's send; mpv's 6 seeks had no vo wait either. T-192
  holds on a screen (B-64 was headless).
- Medians: seek 10 s blik 114.9 / mpv 96.9 ms, seek 2 s 74.2 / 75.4 ms. blik's done time is
  20-33 ms after libmpv's playback restart (run 3: done 102.3, restart 70.0).

The boxes:
- Foreign cores, mean / peak a long step: testpc 0.78 / 1.03, z20 0.60 / 1.02; laptop 0.34
  / 0.69 (B-60), 0.08 / 0.35 (B-61), 0.08 / 0.40 (seeks), against 0.08 / 0.39 in B-55.
- laptop's clock median 400 MHz, 142 s under half clock in B-61 (B-55: 145 s); z20 peaked
  at 80 C, laptop spent 1 s at 85 C in B-60.
- laptop's sway logged 4 `Page-flip failed on output eDP-1`, each after `Atomic commit
  failed: Device or resource busy` (1 in the warm-up, 2 in B-61, 1 in the seeks; B-55: 7);
  none shows as a drop or a frame gap over 33 ms. testpc's sway logged 3 libinput "event
  processing lagging behind" lines for the bench keyboard in B-60 (B-57's window: 2); z20's
  nothing.

## B-77: T-268 placed (2026-11-13)
T-268's done-when (journal 0326) on desktop's headless rig. Raw: `bench/results/2026-11-13-desktop-videos-t268-*`
(`place-*`: this build, blik alone, AV1 / HEVC 10-bit; `0695-*`: installed 0.6.95, the same; `b76`: B-76's
command on this build).
- The waits B-76 put "after a seek" are the close's: on 0.6.95, 6 of 12 runs log one `not being called or
  stuck` 249-644 ms after the bench's last seek, and each comes 1-2 ms before the core's own `quit`, which
  0.6.95's close sends right after the render context's free returns (T-267's 200 ms wait). The bench quits
  35-450 ms after its last seek command (AV1's seeks are the slow ones), so the wait landed in that window.
- With T-267's fix (20eecff): 0 of 12 on the same clips; B-76's whole command 0 of 24 blik runs, mpv 0 of 24.
- First frame median blik 114 ms, mpv 137; seek 10 s 144 / 141 ms, 2 s 149 / 145. AV1 seeks take about
  205 ms for both players on this GPU (4K AV1 restarts 474 / 477 ms), HEVC 10-bit about 25 ms: the decoder.
- D-190's CPU verdict FAILs 2 of 24 clips (granvia-snow HEVC 10-bit 1.81x, leningradskaya-aerial H.264
  2.35x; +2.6 and +2.9 points), B-76 3 of 24: the same size, not a change.

## B-76: T-264's fix (2026-11-13)
blik with D-310 (a socket's requests to the core off the window thread) against mpv 0.41.0, B-74's
command with `--mpv-log` on desktop's headless rig, 48 of 48 runs valid. Raw:
`bench/results/2026-11-13-desktop-videos-t264-fix.*`; the placing run before the fix (blik alone,
the 12 Full HD clips, `--verbose`'s `vupdate` / `vpass` lines in `blik.out`):
`bench/results/2026-11-13-desktop-videos-t264-place.*`.
- First frame (launch to `time-pos` moving on the socket), median: blik 118 ms, mpv 142 (B-74:
  503 / 137). The 200 ms steps are gone; why blik now comes in under mpv is not measured.
- libmpv's log: 0 `not being called or stuck` before `first video frame after restart shown` in
  24 of 24 blik starts (B-75: 1-3 in every start of 12).
- Seeks: 10 s 141 / 135 ms, 2 s 149 / 151 ms. 6 of 24 blik runs log one vo wait 0.25-0.64 s after
  a seek, all AV1 or HEVC 10-bit; no blik call on the window thread waited over 5 ms there (`mpv
  wait` lines: none). The placing run on the old reply path had 2 of 12 such waits, on the same
  codecs: older than D-310, its cause open (T-268).
- Drops 0 for both. D-190's CPU verdict FAILs 3 of 24 clips at 2-6 % of a core (2.0-2.5x, +2.3 to
  +3.4 points; B-74 4 of 24): the same size as B-74's, not a change.

## B-74, B-75: blik 0.6.92 against mpv, Celluloid and Haruna (2026-11-13)
T-257's done-when (journal 0318): the libmpv embedders that run headless, measured against blik
0.6.92 on bench_kit's headless rig on desktop (its load check passed at 13:19; the PC had been
busy before). qimgv, ImPlay and media-kit are not installed; VLC is not a libmpv embedder.
- B-74 (24 clips, one run each, fullscreen), blik / mpv / Celluloid / Haruna, medians: first
  frame 503 / 137 / 1097 / 605 ms; seek 10 s 143 / 136 / 102 / 146 ms; seek 2 s 142 / 142 / 148 /
  145 ms; drops 0 everywhere but Haruna's 2 of 719 (supertree-night HEVC 10-bit). CPU per clip:
  blik 2.2-37.8 %, mpv 1.3-34.9 %, Celluloid 9.6-51.7 %, Haruna 2.1-39.5 %. CSV
  `bench/results/2026-11-13-desktop-videos-t257-0692.csv`.
- blik's first frame per clip falls in steps: about 300 ms on 9 clips, about 500 ms on 12, about
  700 ms on 3; mpv 108-251 ms on every clip. B-53 (2026-11-06, the same clips): blik 490, mpv
  126; seeks were 384 then (T-192 brought them to mpv's).
- B-75 (the 12 Full HD clips with libmpv's log): first frame 502 / 132 ms. Every blik start logs
  1 to 3 `mpv_render_context_render() not being called or stuck` lines from vo_libmpv's
  `flip_page` (its 200 ms wait, RESEARCH_libmpv 7), mpv none; 9 of 12 starts show one line per
  200 ms step. One start (granvia-snow, the source): `VO:` at 0.027 s, the first frame shown at
  0.227 s after the first wait, two more waits at 0.450 and 0.650 s, then an audio underrun:
  blik calls no render for about 0.6 s after the core is ready. The single view renders at the
  window's size from its first frame (main.rs, the video area), so this is not T-256's wait for
  the shape. Placing it is T-264. CSV `bench/results/2026-11-13-desktop-videos-t257-firstframe.csv`.

## B-73, colour management's cost per open (2026-11-10)
T-052's done-when (journal 0292), with the owner's encoder paused: bench_kit's headless rig on
desktop (rig-preflight CHECK ok, foreign busy cores 0.36 / 0.5), blik at dbef128 (`just
bench-build`), scratch config and state folders for every run, minimal chrome, `--verbose`. Three
copies of `public-camera/cc0-camera-01.jpg` resized to 6000 x 4000 (24 MP, quality 92): no
profile, Ghostscript's sRGB profile assigned, moxcms's Display P3 profile assigned (ImageMagick 7,
the pixels unchanged). A scratch runner (not kept) opened each and read the first-paint line's
`decode_ms` (the worker's decode and conversion) and the `colour:` line; three runs each, medians
(min-max):
- **Scaled first paint** (the default, D-165: libjpeg-turbo's scaled decode to the 1920 x 1080
  screen, about 1.4 MP converted): P3 on 33.1 ms (32.6-33.2), off 29.8 (29.5-30.8); sRGB-tagged on
  30.6, off 29.7; untagged on 30.5, off 30.0.
- **Full decode at first paint** (`[advanced] jpeg_scaled_first_paint = false`, 24 MP converted on
  four threads): P3 on 67.8 ms (66.6-71.4), off 45.9 (45.1-46.0); sRGB-tagged on 45.5, off 45.1;
  untagged on 45.6, off 47.3.
- **The colour lines:** `colour: Display P3 -> sRGB`, `colour: Artifex Software sRGB ICC Profile`,
  `colour: no profile`, and with the switch off `colour: not managed ([view] colour_management =
  false)`, in every run.

A wide-gamut photo's first paint costs 3.3 ms more (+11 %), its full decode (zoom past the fit
copy) 21.9 ms more (+48 %); an sRGB-tagged or untagged file costs nothing measurable, so the
27-colour check that skips sRGB profiles is free at this size.

## B-72, shift+o's pass with the screenshot and colour plugins (2026-11-10)
T-232's cost (journal 0288), with the owner's encoder paused: bench_kit's headless rig on desktop,
`bench/images/public-camera` (ten CC0 JPEGs, 4864 x 3648), scratch config and state folders for
every run, minimal chrome, the page cache warm; a scratch runner (not kept) opened the folder,
waited 1 s, pressed shift+o and read the pass's `--verbose` line. Three runs each, medians:
- **0.6.83, extras on** (`[plugins] screenshot` and `colours` true, the default): 224 ms for the
  ten (217, 224, 226), 117 ms a file on its worker (112-118).
- **0.6.83, extras off** (both false): 163 ms (162-165), 82 ms a file (81-83).
- **0.6.82** (no extras): 163 ms (162-182), 82 ms a file (81-86).
- **The window during the pass:** its own work at most 1.3 ms a frame in all nine runs.

The two plugins add 35 ms a file on its worker (+43 %) and 61 ms to the folder's ten (+37 %);
with them off the pass is 0.6.82's. The window never waits on them.

## B-82, laptop's AV1 with the OSC off and on (2026-11-15)
bench_kit ran B-71's step twice on laptop's own screen, `--osc no` first, then `--osc yes`
(bench_kit journal 0124, 17:57:06-18:02:52). Filed here 2026-11-24 from that journal (T-322,
journal 0373).
- **The binary:** usr/bin/blik of the 0.6.111 package (sha256 78199857..., the package
  ebcfa01b...); mpv `v0.41.0-dirty`. bench/video-bench.py was v0.6.111's.
- **The runs:** the preflight passed every row. Each warm-up had 18 of 18 rows valid, each
  measured run 90 of 90, `hwdec vaapi` on every run, 0 drops in every pair for both players
  (719 frames).
- **CSVs:** `.../bench/results/2026-11-15-laptop-videos-b82-oscno.csv` and `...-b82-oscyes.csv`,
  the judges in `b82-oscno-judge.txt` / `b82-oscyes-judge.txt`, under
  `~/tmp/bench-2026-11-15b/laptop/blik-b82/` on desktop.
- **CPU, medians of 5 (range):**
  - OSC off: blik 9.0 % (8.8-9.2), mpv 5.9 % (5.3-6.0), 1.53x, +3.1 points; `--judge` FAIL.
  - OSC on: blik 13.5 % (13.0-14.2), mpv 7.0 % (6.8-7.4), 1.95x, +6.6 points; `--judge` FAIL.
  - B-71 (0.6.82, OSC on) was 12.7 / 7.0, 1.80x.
- **Per thread, medians of 5, OSC off / on:**
  - blik's main thread 5.0 / 6.8;
  - blik's `lua/osc` absent / 2.4;
  - blik's `core` 2.5 / 3.1;
  - blik's `vo` 0.5 / 0.5;
  - mpv's `vo` 3.0 / 3.1;
  - mpv's core 2.4 / 2.4;
  - mpv's `lua/osc` absent / 1.0.
- **Reading (T-322's done-when):** the OSC carries 3.5 of blik's 6.6 extra points on laptop's
  screen.
  - Its script runs at 2.4 % in blik against 1.0 in mpv.
  - With it on, blik's main thread does 1.8 points more and its core 0.6 more. mpv's other
    threads do not move.
  - With the OSC off, blik's extra is +3.1 points, mostly its window thread (5.0 with its `vo`
    0.5, against mpv's `vo` 3.0). That is egui's frame around the video, as B-70 read it on
    desktop.
  - What the OSC reacts to on the screen and not headless stays unknown. No row for the rest
    (the owner's R14, 2026-11-24): the hybrid video path (T-260, after the public release) is
    where blik's video path changes.

## B-71, laptop's AV1 on 0.6.82 (2026-11-15)
bench_kit ran B-65's step on laptop's own screen on the owner's go (bench_kit journal 0123,
its handoff of 2026-11-15, applied in journal 0362), 10:20:05-10:23:02. The binary is a
rebuild: 0.6.82's package was gone from dist/ and the pacman cache, so bench_kit built v0.6.82
(c0bcd56) on desktop as its PKGBUILD does (`git archive`, `cargo build --frozen --release
--package blik --no-default-features` with the preset's features, `-C
force-frame-pointers=yes`, `strip --strip-all`, rustc 1.100.0; makepkg's CFLAGS unset), sha256
c5d9e542..., not the package's 75d81a2d.... The kit's preflight passed every row; the warm-up
pair (`--tag b71-warmup`) 18 of 18 rows valid, the long step 90 of 90, `hwdec vaapi` on every
run, 0 errors. Files on desktop under
`~/tmp/bench-2026-11-15/laptop/blik-b71/image_viewer_organizator/bench/results/`
(`2026-11-15-laptop-videos-b71.csv` with its manifest and package list, the warm-up's, and
`b71-judge.txt`).
- CPU: blik 12.7 % (11.9-12.9), mpv 7.0 % (6.8-7.1); `--judge` FAIL, 1.80x, +5.6 points (B-65
  12.2 / 7.0, 1.75x). blik's total +0.5 points; mpv's threads did not move.
- Per thread, medians of 5 pairs (B-71 / B-65): blik's main thread 6.2 / 5.8; blik's `lua/osc`
  2.3 / 2.3; blik's `core` 3.0 / 3.0; blik's `vo` 0.5 / 0.5; mpv's `vo` 3.2 / 3.1; mpv's core
  2.4 / 2.5; mpv's `lua/osc` 0.9 / 1.0.
- Drops 0 in every pair for both players (719 frames). First frame blik 516 ms (502-732), mpv
  205. Seek 10 s blik 201 / mpv 124 ms, 2 s 27 / 24.
- The box: governor performance (the unit's), kernel 6.18.60-lts, 9 days up; foreign cores 0.09
  mean, 0.30 peak; clock median 400 MHz, 142 s under half clock (as in B-65); 42 -> 47 C, peak
  48 C, no throttle; the package list equals B-65's. sway logged 3 "Page-flip failed on output
  eDP-1", each after "Atomic commit failed", all in the long step (B-65: 6); none shows as a
  drop.
- **Reading:** libmpv's OSC script costs blik 2.3 % on laptop's screen against mpv's own 0.9,
  on 0.6.82 as on 0.6.70; headless on desktop it read 0.2 / 0.2 (B-70). So the OSC reacts to
  something the screen run has and the headless rig lacks (T-322; B-70's reading assumed the
  rig places the same threads). The main thread's +0.4 may be the rebuild's frame pointers,
  since B-65's bench-build had none (UNVERIFIED). The first frame (516 ms) predates T-264's fix
  (0.6.93, 503 -> 118 ms headless).
- The slow-machine check (exarch:D-039) has no box now: z20 left the fleet on 2026-11-12
  (exarch:D-133, bench_kit D-103); its return is the owner's word.

## B-70, the AV1 CPU per thread and the HLG clip's log (2026-11-10)
T-201's and T-206's done-whens, with the owner's encoder paused: bench_kit's headless rig on desktop
(rig-preflight CHECK ok, foreign busy cores 0.61 / 0.55), blik at HEAD 4558123 (`just bench-build`;
it still prints 0.6.81), mpv 0.41.0 with `--vo=gpu --gpu-api=opengl` (blik's renderer). Five pairs
of `vhd-granvia-snow-av1` (1920 x 1080, 59.94 fps), fullscreen, 12 s of playback each.
- **CPU, % of one core (five runs):** blik 2.65, 2.57, 2.98, 4.97, 2.57; mpv 3.48, 2.07, 1.90, 2.73,
  2.07. Medians 2.6 / 2.1 = 1.28x, +0.6 points. 0 drops of 719 for both.
- **Threads (medians):** blik's window thread `blik` 1.3 (1.2-2.5), mpv's `vo` 1.0 (0.8-1.8); the core
  `core` 0.8 against mpv's main thread 0.7; `lua/osc` 0.2 against 0.2; `blik:cs0` 0.2 against
  `mpv:cs0` 0.2.
- **Frame lines (one blik run):** 784 window frames in 12.085 s (64.9 a second) for 724 video
  frames (59.9 a second); each video render 0.23 ms median, 0.33 p95; the longest gap between
  video frames 20 ms.
- **HLG (`v4k-crewe-train-hevc10`, 3840 x 2160, 59.94 fps, one pair):** CPU blik / mpv 5.2 / 4.8 %,
  0 drops; libmpv's log: `GL_VERSION='4.6 (Core Profile) Mesa 26.2.6-arch1.1'`, the tone-mapping
  compute shader with its `PeakDetect` buffer, no `Disabling HDR peak computation`; the same under
  `hdr-compute-peak=yes` (a scratch run on the same rig, not kept).
- **Reading:** on desktop the extra is blik's egui frame around the video (+0.3 points on the window
  thread), and 5 window frames a second beyond the video's; the OSC's extra on laptop's screen
  (B-65) does not repeat headless. B-71 asks the fleet for 0.6.82 on laptop.

## B-69, the `i` overlay's plugins on worker lanes (2026-11-10)
T-210's done-when, measured as B-68 was: bench_kit's headless rig on desktop (rig-preflight CHECK
ok), scratch config folders, minimal chrome, `--verbose`, `bench/images/public-camera` (ten CC0
JPEGs, 4864 x 3648); `i` toggled first, then Right nine times 1.5 s apart, a focus guard before
each key. The window's own `blik: frame` lines (T-187): the frame that took the key, its length
read from the next line's `since_ms`; each `blik: plugin NAME` line stamped on arrival. One run of
each; a scratch probe, not kept.
- **0.6.77 (/usr/bin/blik), `i` off:** the key's frame 2.5 ms median (2.3-3.3).
- **0.6.77, `i` on:** 99.1 ms median (56.1-105.0): every plugin runs inside that frame (B-68).
- **T-210, `i` off:** 3.0 ms median (2.6-3.3).
- **T-210, `i` on:** 3.0 ms median (2.7-4.8): at most 1.5 ms over `i` off, inside the bar of 5.
  The lines follow on their own, after the key (medians, max): shake and phone 3.0 (4.8), histogram
  4.0 (8.7), screenshot 8.0 (9.8), colours 13.0 (14.9), assess 28.1 (29.9), tilt 81.1 (87.9).
- **Reading:** the window thread no longer waits for the plugins. Tilt still takes its 80 ms on
  its own lane; its line shows about 14 refreshes at 175 Hz after the picture. A riffle faster
  than that never shows tilt for the pictures it passes, by design (the owner's "each line when
  ready").

## B-68, the `i` overlay's plugins on the window thread (2026-11-08)
H-111's note ("blik feels much slower with this many plugins", journal 0263) measured on the
packaged 0.6.73 (/usr/bin/blik), bench_kit's headless rig on desktop (the rig's load gate passed
three times in a row first), scratch config folders, minimal chrome, `--verbose`. blik opened
`bench/images/public-camera` (ten CC0 JPEGs, 4864 x 3648); Right nine times, 1.5 s apart; each
plugin's own `blik: plugin NAME N ms` line read (the call's wall time on the window thread,
inside one frame). A scratch probe, not kept; one run each.
- **`i` off:** no plugin runs: 0 ms for each of the nine pictures.
- **`i` on:** 52-105 ms a picture (102.6, 94.5, 52.2, 81.4, 101.4, 97.3, 100.4, 104.7, 59.1):
  tilt 33.0-85.0 (on its 1024 px area copy), assess 11.1-15.6 (its 512 px area copy), colours
  4.9-5.7, screenshot 1.3-3.3, histogram 0.8-3.3 (the first call compiles its module). The
  phone and shake plugins read EXIF only and print no time.
- **`i` on, `[plugins] wasm = false`:** 0 ms, as with `i` off.
- **Reading:** the frame that shows a new picture with `i` on waits for all five, so each
  riffle step is late by about a tenth of a second; the decode's read-ahead does not help,
  since the plugins run when the picture is shown. T-210.

## B-67, four view tiles against one window (2026-11-08)
T-208's view tiles (journal 0267) on `bench/images/public-camera` (ten CC0 JPEGs, 4864 x 3648):
`PARTS=viewmem just video-test` on bench_kit's headless rig on desktop, `just bench-build` of the
T-208 tree, scratch config folders, minimal chrome. One blik window opened the ten with a socket;
then a tiles window took four `--tile-view` helpers, each with the same ten. Each was read once its
first picture showed (its socket's `path`) and after 3 s of rest: VmRSS, then the CPU over 5 s of
rest (utime + stime). Two runs.
- **One window:** 206 MB both runs, 0.0 % CPU at rest.
- **Four view tiles:** 208 and 212 MB (1.01x, 1.03x one window's), 0.0 % CPU at rest. Each view
  decodes for its own cell, a quarter of the window, so four quarter-size pictures and their
  read-ahead cost what one full-size picture does. The four helpers hold 50 MB together (about
  12 MB each, journal 0230's 15).
- **Not measured:** nine views, views on 100 MP pictures, the grid open in every view (each view
  has its own thumbnail pool, `[perf] thumb_workers` threads).

## B-66, the sharpness pass on the CC0 camera set (2026-11-08)
T-164's folder pass (journal 0263) on `bench/images/public-camera` (ten CC0 JPEGs, 4864 x 3648,
99 MB), `just bench-build` of the T-164 tree, bench_kit's headless rig on desktop (32 threads),
scratch config folders, minimal chrome; a scratch runner (not kept) opened the folder, waited 1 s,
pressed shift+o and read the pass's `--verbose` line and the frame lines (T-187). Three runs warm
and three cold (the set evicted with `posix_fadvise` DONTNEED before each, `fincore` 0 bytes
cached; no root).
- **One worker** (the first build): 700, 705, 721 ms for the ten, 70 ms each.
- **Six workers** (`[perf] thumb_workers`, its default, D-257): warm 160, 162, 167 ms; cold 164,
  165, 168 ms. Each file took 82-84 ms with six decodes at once, so the folder costs about 16 ms
  of wall time a photo (a 1000-photo folder about 16 s, extrapolated, UNVERIFIED). Cold and warm
  are alike: the NVMe read is under 1 ms a file, the decode is the cost.
- **The window during the pass:** its own work at most 1.1 ms a frame (the pass line's longest
  frame, `frame_start` to the poll); frames came one per landing, the longest gap 50.8 ms (the
  wait for the first files, not a stall).
- **Where a file's time goes** (a scratch example on one thread, not kept): read 0.4-1.1 ms,
  libjpeg-turbo's 1/8 decode (608 x 456) 37-78 ms, the assess plugin 9.5-13.4 ms (29.4 ms the
  first, its module compiled), against a full decode of 53-102 ms. The 1/8 scale saves about 30 %:
  the entropy decode of a 10 MB file is paid at any scale.
- **The number against the full picture:** the pass's sharpness over the full decode's 512 px
  area copy (journal 0259's way) 0.989 to 1.034, median 1.008; the same order of the ten both
  ways (sharpness 33 to 3984).

## B-65, laptop's AV1 without the frame lines (2026-11-08)
bench_kit ran B-61's AV1 step again without `--frame-lines` (bench_kit journal 0120; its
handoff of 2026-11-08, applied in journal 0260): blik 6557358 (0.6.70, B-60's build,
`target/b60/blik`, sha256 77a06dd2... checked before the start), mpv 0.41.0, laptop's own
screen, the kit's preflight and load gate. The warm-up pair (`--tag b65-warmup`) 00:17:43-00:18:13,
the long step 00:18:14-00:20:35, both rc 0; 90 of 90 rows valid (warm-up 18 of 18), no `probe
died`, `hwdec vaapi` on every run. Files on desktop under
`~/tmp/bench-2026-11-08/laptop/blik-b65/image_viewer_organizator/bench/results/`
(`2026-11-08-laptop-videos-b65.csv` with its manifest and package list, the warm-up's, and
`b65-judge.txt`).
- CPU per pair: blik 12.1, 11.9, 12.5, 12.2, 12.2 (median 12.2 %); mpv 6.6, 7.1, 7.0, 7.3, 7.0
  (median 7.0 %); `--judge` FAIL, 1.75x, +5.2 points. B-61 with the lines: 12.4 / 6.8; B-55
  (0.6.63): 9.2 / 7.2. The lines cost no CPU that shows here; blik rose 3.0 points since 0.6.63,
  mpv did not move.
- Per thread, medians of 5 pairs (now / B-61 / B-55): blik's main thread 5.8 / 5.8 / 4.0;
  blik's `lua/osc` 2.3 / 2.3 / 1.2; blik's `core` 3.0 / 3.0 / 2.8; blik's `vo` 0.5 / 0.5 / 0.5;
  mpv's core 2.5 / 2.3 / 2.5; mpv's `vo` 3.1 / 3.0 / 3.1; mpv's `lua/osc` 1.0 / 1.0 / 1.0. Of
  blik's 3.0 points, the main thread carries 1.8 and libmpv's OSC script 1.1 (why: T-201).
- Drops 0 for both in every pair and the warm-up (719 frames). First frame blik 512 ms, mpv
  206. Seek 10 s blik 198 / mpv 121 ms, 2 s 35 / 31 (B-61: 136.5 / 179.0 and 27.6 / 27.3).
- The box: governor performance, kernel 6.18.60-lts, 46.8 h up; foreign cores 0.08 mean, 0.30
  peak; clock median 400 MHz, 142 s under half clock (B-61 the same), peak 57 C, no throttle;
  the package list equals B-61's. sway logged 6 "Page-flip failed on output eDP-1" in the long
  step (B-61 2, B-55 7), none showing as a drop.

## B-62, desktop headless: 1080p H.264 in both conditions (2026-11-07)
For T-188 (every seek row valid with the seeking count) and T-190 (z20's window FAIL, B-59: does
blik's window cost more against mpv than its fullscreen?). blik 0.6.67 + T-188's change, built by
`just video-test` (binary sha256 e54329f8...), against mpv 0.41.0, on bench_kit's private sway
(3440 x 1416, vaapi), 06:42-07:07, the three 1080p H.264 clips of public-videos-1, 3
pairs in both conditions, no warm-up pair. Rig preflight ok; this session ran light edits only
during it (a 3 s bench self-test, a few vips thumbnails, two commits).
- Valid: 312 rows, 0 invalid; seek rows 18 / 18 a player (T-188's done-when).
- `--judge`: 6 PASS, 0 drops for both players. CPU blik / mpv %, medians of 3:
  - granvia-snow fullscreen 3.8 / 2.6 = 1.44x, +1.2; window 3.4 / 2.2 = 1.52x, +1.2
  - leningradskaya-aerial fullscreen 4.1 / 2.8 = 1.44x, +1.2; window 3.2 / 1.8 = 1.85x, +1.5
  - supertree-night fullscreen 4.2 / 2.8 = 1.50x, +1.4; window 3.6 / 2.1 = 1.66x, +1.4
- Threads (the CSV notes, medians of 9): blik's window thread 2.0 % fullscreen, 1.8 % window;
  mpv's vo 1.2 / 0.8 %; blik's core and mpv's core 0.4 % in both.
- Times, medians blik / mpv over 18 runs: first frame 302 / 132 ms, seek 10 s 308 / 101 ms,
  seek 2 s 302 / 102 ms; blik's seeks fall near 210, 300 and 507 ms (T-191).
- Read: here too the window's ratio sits above the fullscreen's, but the gap in points does not
  move (+1.2 to +1.5 in both): mpv's vo draws less in the smaller window (1.2 -> 0.8 %), blik's
  window thread hardly less (2.0 -> 1.8 %), so the ratio grows from the smaller denominator. blik's
  own CPU in the window is below its fullscreen here (3.2 against 4.1 % on leningradskaya-aerial);
  on z20 it was above (12.2 against 10.9 %) and its gap in points doubled (+2.2 -> +4.2). That
  growth does not repeat on desktop: z20's box (its Intel GPU's window path, UNVERIFIED), and T-190
  closes by its done-when. blik's flat extra of a point or so is its own window thread's work per
  frame (2.0 against mpv's vo 1.2 %), what part of it is egui's frame around the video UNVERIFIED.

## B-64, desktop headless: the seek without the wait (2026-11-07)
For T-192 (B-63: every blik seek waits out libmpv's vo 200 ms once or twice). The bench build of
bb13d93's tree with the fix (uncommitted then; binary sha256 ed5dfb85...) against mpv 0.41.0 on
bench_kit's private sway (vaapi), B-63's command with `--tag b64`: the three 1080p H.264 clips of
public-videos-1, fullscreen, 3 pairs, `--frame-lines --mpv-log`. Rig preflight ok, marker free,
a plan mark over each run.
- The cause run first (`--players blik --pairs 1 --tag b64-cause`, the step-1 build: blik 0.6.68
  plus `--verbose` lines for a client call on the window thread over 5 ms): 6 of 6 seeks wait out
  the vo (205-314 ms), and each has a window-thread call of 200-216 ms that ends with the vo's
  timeout: 4 `get_json seeking` (the bench's own socket observer, polled each frame), 1 `get
  eof-reached`, 1 `get playlist-pos`. libmpv's render.h forbids any such wait on the render thread.
- A first run on the fix (`b64-first.csv`; its seek records went with the rerun): no vo wait, but 5
  of 9 seek-10 s rows ended at 4 ms, a fake end (the socket's `seeking` and T-188's seek count came
  from two observes of `seeking`, whose events reach blik apart); their seek 2 s then landed on the
  running seek (205-221 ms). Fixed (journal 0250) and run again; the rerun is the result.
- Valid: every row; seek records 18 / 18 a player, every one matched in its log.
- No wait: 0 vo waits and 0 `blik: mpv wait` lines in 18 of 18 blik seeks (B-63: 18 of 18 waited).
- Seeks: blik 14-116 ms, median seek 10 s 107.3 / seek 2 s 105.4 ms; mpv 7-128 ms, 103.8 / 104.1
  (`--judge`: 107 / 104 and 105 / 104). B-63: blik 314 / 303, mpv 114 / 113.
- `--judge`: 3 PASS, 0 drops for both; CPU blik / mpv 1.44x / 1.39x / 1.00x.
- T-126: in each 12 s play window blik draws 601-724 video frames for 601-724 clip frames (ratio
  0.999-1.001) in 613-784 egui passes, the same as the cause run before the fix (614-784).
- The first frame after opening: blik 293 / mpv 126 ms, as before (B-63: 300 / 138); not T-192's.

## B-63, desktop headless: where blik's seek time goes (2026-11-07)
For T-191 (blik's seek 3x mpv's, B-62: seek 10 s 308 / 101 ms in steps near 210 / 300 / 507 ms).
blik 0.6.68's bench build (c4f50fe, binary sha256 055ecf4b...) against mpv 0.41.0, on bench_kit's
private sway (vaapi), 08:17-08:22, the three 1080p H.264 clips of public-videos-1, fullscreen, 3
pairs, then 1 pair of blik alone for its egui passes; a dry pair (one clip) before it is not
recorded. Each run had its own libmpv log (`--mpv-log`, video-bench.py's new flag: `log-file=` in
the run's mpv.conf, written at libmpv's debug level), aligned on the seek's "Run command: seek"
line to the moment the bench sent it. Rig preflight ok; the box was free (marker 0) from 08:16:51.
- Valid: every row of both runs; seek records 18 / 18 a player, every one matched in its log.
- `--judge` (the run's own): 3 PASS, 0 drops for both; CPU blik / mpv 1.08x / 1.45x / 1.42x (the
  log on: not compared with runs without it).
- mpv's seeks: done 13-25 ms (6) or 104-128 ms (12), median 113.5; no vo wait in any.
- blik's seeks: done 209-221 (6), 302-322 (7), 502-506 ms (5), median 314.3. Every one (18 / 18)
  waits out libmpv's vo for a render: `flip_page` in libmpv's vo_libmpv.c gives the program 200 ms
  (`MP_TIME_MS_TO_NS(200)`) to call `mpv_render_context_render`, then logs "mpv_render_context_render()
  not being called or stuck." and goes on. 13 seeks wait once, 5 twice; libmpv's playback restart
  (and with it the socket's `seeking` false) comes 0-2 ms after the last wait. blik's time is mpv's
  own 13-128 ms plus 200 ms a wait: the 210 / 300 / 507 steps of B-62.
- libmpv's own seek inside blik is as fast as in mpv: its decoder has the new frame 1-4 ms after the
  command (its "Decoder format" line), and with no wait the restart would follow.
- blik's egui passes (the passes run, 6 seeks): passes at 0-22 ms after the send (one draws a video
  frame, at 0-6 ms), then none until the wait ends (at 216 / 219 / 298 / 300 + 500 / 310 / 301 + 501
  ms); the first pass after it draws the frame at once. blik's window thread is idle while libmpv
  waits for it.
- The render call itself: 0.14 ms median, 0.71 ms at most, over 6149 calls in the play windows.
- Read: the 200 ms is neither libmpv's seek nor the render call. It is blik's frame loop: after a
  seek, libmpv's update callback asks blik for a repaint (`request_repaint_after(1 ms)`, video.rs
  `on_update`), and that pass does not come. Why the request goes unanswered is T-192's to find
  (lead UNVERIFIED: the callback fires while blik's own pass is still running, right after its
  render unblocks libmpv's vo). Not T-126's 1 ms delay: B-28 on 0.6.45 (before T-126, journal
  0226) already had blik's seeks 200-310 ms behind mpv's on testpc and z20.

## T-126: one frame per video frame, headless (2026-11-06, B-53)
blik asked egui for `request_repaint()` on each libmpv update, and egui answers that with a second
frame, so every video frame was drawn twice (`--verbose`: 120 frames a second on a 60 fps clip, 50
on a 25 fps one); the fix asks `request_repaint_after(1 ms)` (journal 0226). desktop, quiet box.

- `PARTS=load just video-test` (S22 clips, medians of 3 alternating pairs), blik / mpv CPU %:
  hevc-2160p60 6.3 / 3.5 -> 3.8 / 3.0 (1.81x -> 1.28x), av1-2160p60 4.0 / 2.8 -> 3.0 / 2.2 (1.41x
  -> 1.33x), h264-1080p60 4.0 / 2.9 -> 3.2 / 3.6 (1.37x -> 0.88x); 0 drops.
- `BLIK=B python -I bench/video-bench.py --rig headless --players blik,mpv --pairs 1 --conditions
  fullscreen --no-grid --tag t126-{before,after}`, B = 7e649ce's build and the fix, 24 clips, one
  run each: blik's CPU median 3.7 -> 3.7 %, its window thread 1.75 -> 1.7 %; the ratio to mpv's
  median 1.49 -> 1.30 (after 0.80-1.87; mpv's own runs moved as much), D-187's bar failed on 3 clips
  before and none after; 0 drops; blik's first frame 494 -> 490 ms (mpv 126), seek 10 s 361 -> 384
  ms (mpv 154). CSVs `bench/results/2026-11-06-desktop-videos-t126-{before,after}.csv`.

## T-168: HEAD's next picture on vulkan and on glow, headless (2026-11-06, B-52)
`BLIK_BIN=B python -I bench/bench.py --rig headless --viewers blik --set public-camera --next
--runs 10 --tag t168-{novideo,video}` on desktop, B = HEAD (7e649ce) built with `cargo build
--release -p blik --no-default-features --features
turbo,avif-out,heif,libwebp,png-squeeze,jxl,ipc,http,chrome-icons,wasm`, once as it is (vulkan) and
once plus `video` (glow, D-179); load1 1.66 and 1.30 at the starts (no `--force`). CSVs
`bench/results/2026-11-06-desktop-public-camera-headless-t168-{novideo,video}.csv`.

next_t_image, each of the 11 runs, ms:
- vulkan: 22.2 17.1 28.5 27.9 29.8 22.1 17.2 29.5 20.4 22.7 22.1 (median 22.2, 4 of 11 above 23.5)
- glow: 21.4 20.5 27.3 27.0 27.0 29.3 27.1 12.1 27.4 23.1 29.3 (median 27.0, 7 of 11 above 23.5)

On vulkan HEAD lands where 0.6.37 and 0.6.39 did in B-45 (4 of 11 in the upper group); glow is one
probe sample later, the cost D-179 accepted (T-117: the next picture +11 %). next_vmhwm 325 / 313 MB.

## T-147: videos in Celluloid, Haruna and VLC, headless (2026-11-05, B-50)
`python -I bench/video-bench.py --rig headless --players celluloid,haruna,vlc --pairs 1
--conditions fullscreen --no-grid --tag t147` on desktop under busy.py, load1 1.74 at the
start, swap full (8191 MB, 3 MB free); 72 runs in 17.1 min, all valid. CSV
`bench/results/2026-11-05-desktop-videos-t147.csv`. Celluloid and Haruna are read through
mpv's JSON IPC as mpv is; VLC through its rc `stats` (no A/V sync figure, no seek rows: rc
refuses a seek while paused). Medians over the 24 clips:

| | Celluloid 0.30 | Haruna 1.9 | VLC 3.0.24 |
|---|---|---|---|
| first frame | 990 ms | 607 ms | 319 ms |
| CPU while playing | 20.7 % | 3.1 % | 2.6 % |
| frames dropped or late | 0 | 0 | 0 lost |
| seek 10 s / 2 s | 177 / 235 ms | 150 / 116 ms | - |

Celluloid's CPU is in its main thread (18.2-23.7 % at 50-60 frames a second, 9.5-11.8 % at
25); VLC's depends on the codec (H.264 1.1-2.5 %, AV1 13.3-77.9 %, 1080p HEVC 10-bit
21.7-46.7 %; its decoder per clip not read). VLC starts in 303-348 ms on every clip but the
six H.264 re-encodes (520-551 ms). blik and mpv were not in this run (B-51 asks all five on
the fleet).

## T-145: a cold start with the page cache dropped, headless (2026-11-05, B-49)
`BLIK_BIN=/usr/bin/blik python -I bench/bench.py --rig headless --viewers blik,swayimg,qview
--set public-camera --full-cold --full-cold-sudo --full-cold-runs 5 --runs 0 --tag t145`,
the owner's run on desktop (sudo drops the page cache before each open; every full-cold run
gets an empty cache folder, 9d3709b), blik 0.6.56 from the package, load1 1.60 at the start,
gpu busy 0.17 with no foreign load, sandbox drift 0; up 7.4 days with 8188 MB swapped (probe
capture 5.5 ms median, as on a fresh boot). One first-run open and 5 full-cold opens per
viewer, all valid. CSV `bench/results/2026-11-05-desktop-public-camera-headless-t145.csv`.
Medians, ms:

| | blik 0.6.56 | swayimg 5.7 | qView 7.1 |
|---|---|---|---|
| window mapped, first-run | 31.8 | 117.3 | 86.2 |
| window mapped, full-cold | 125.1 | 211.3 | 148.5 |
| picture on screen, first-run | 90.7 | 148.7 | 176.6 |
| picture on screen, full-cold | 187.4 | 247.7 | 235.2 |
| full-cold range | 184.6-197.0 | 240.4-249.3 | 234.4-247.9 |
| CPU time to the picture, full-cold | 110 | 310 | 180 |
| VmHWM at the picture, full-cold | 124 MiB | 230 MiB | 308 MiB |

blik's own stamps, first-run -> full-cold: `t_run_native` 0 -> 13, `t_app_new` 19 -> 69,
decode 41.3 -> 52.2. `drop_caches` keeps the pages running programs map (the rig's sway and
X server hold Mesa's drivers), so this is a cold viewer on a running desktop, not a cold
boot.

## T-110: the next picture's one-frame step, headless (2026-11-05, B-45)
`BLIK_BIN=B python -I bench/bench.py --rig headless --viewers blik --set public-camera --next
--runs 10 --tag t110-{v0.6.37,v0.6.39,head}` on desktop, B = 0.6.37 and 0.6.39 rebuilt from their
tags (`git archive`, `cargo build --release -p blik --no-default-features --features
turbo,avif-out,heif,libwebp,png-squeeze,jxl,ipc,http`, 0.6.39 plus `wasm`) and HEAD's
`target/release/blik`; each batch started by a script once load1 was under 1.5 (no `--force`).
CSVs `bench/results/2026-11-05-desktop-public-camera-headless-t110-{v0.6.37,v0.6.39,head}.csv`.

next_t_image (key to the next picture on screen), each of the 11 runs, ms:
- 0.6.37: 22.0 22.2 21.9 22.7 20.8 21.3 26.1 26.7 28.2 26.0 20.9 (median 22.2)
- 0.6.39: 22.3 21.5 17.5 17.9 25.8 26.1 25.8 27.3 17.7 21.5 21.7 (median 21.7)
- HEAD: 18.0 26.1 25.7 26.0 26.5 24.8 25.4 26.2 25.8 26.8 25.9 (median 25.9)

The values fall into groups 4-5 ms apart, the probe's sample interval. bench_kit's DP-1 step
(24.0 -> 30.4 ms, 0.6.37 -> 0.6.39, journal 0151) does not show headless: 4 of 11 runs in the upper
group on both. HEAD has 10 of 11 there, a later change (T-168). next_vmhwm 331 / 293 / 269 MB.
Superseded in part by B-52 (journal 0225): HEAD was built with `video` and so drew on glow (D-179),
the old builds on vulkan; HEAD on vulkan lands with them.

## T-146: the held-key riffle, headless (2026-11-05, B-44)
`python -I bench/bench.py --rig headless --viewers blik,swayimg,qview --set public-riffle --riffle
--runs 10 --tag t146` on desktop, blik HEAD (0.6.55 + T-166, T-092), load1 1.47 at the start (the
owner paused a heal run and another session's job; no `--force`), gpu busy 0.16, sandbox drift 0.
Right is held 10 s through the kit's keyboard; the rig repeats after 600 ms at 25 a second, so the
hold makes 236 keys. The probe counts screen changes; blik's `showing` lines count its own pictures.
CSV `bench/results/2026-11-05-desktop-public-riffle-headless-t146.csv`; the first batch on the
200-picture set is `...-t146-set200.csv` (blik reached the folder's end, journal 0221).

Medians of 10, blik / swayimg / qView:
- pictures a second (probe changes): 23.4 / 23.4 / 23.5;
- keys "skipped" (keys minus changes seen): 2 / 1 / 1, pictures the probe missed: blik's own count
  is 236 of 236, the last at 237 / 300;
- gaps over 80 ms during the hold: 2 / 2 / 1; gap p95 44.0 / 61.0 / 44.7 ms;
- key up to the last change: 0 / 23.2 / 0 ms (swayimg runs on about one picture);
- CPU over hold and settle: 5.4 / 15.0 / 6.8 s; VmHWM growth: 184 / 143 / 345 MB.

All three keep up at 25 a second on desktop; they differ in cost. The fleet's slower boxes are
asked of bench_kit (B-46).

## T-167: what one shift+l costs, key to screen, headless (2026-11-05, B-43)
`BLIK_BIN=B python -I bench/bench.py --rig headless --viewers blik --set public-camera --lut --runs 10
--tag t167-{0655,head}` on desktop, B = `/usr/bin/blik` (0.6.55) and `target/release/blik` (d9359ef),
each started by a script once load1 was under 1.9 (no `--force`; the owner paused a heal run and
another session's job for the HEAD batch). bench.py writes an inverting 17-point LUT into the run's
config, presses shift+l on the fit copy (key -> the probe square changes), turns it off, presses `=`
once and shift+l again; beside each it reads blik's `lut NAME WxH MS ms` lines. CSVs
`bench/results/2026-11-05-desktop-public-camera-headless-t167-{0655,head}.csv`.

- Fit copy (1888 x 1416): key to screen 109.4 ms (0.6.55) / 106.4 ms (HEAD), median of 10; the
  plugin's own time 93.2 / 92.1 ms.
- Zoomed once: the screen changes at 94.4 / 96.2 ms (the LUT on the fit copy first, 79.3 / 79.2
  ms), and the full decode (4864 x 3648) gets it 519.4 / 518.2 ms after the key.
- The builds match: T-166 changed only a one-photo folder (journal 0217: 578.7 ms -> 83-96 ms there,
  single runs).

## T-153: when blik's next picture is decoded, headless (2026-11-05, B-42)
`python -I bench/bench.py --rig headless --viewers blik --set SET --next --runs 10 --tag TAG` on
desktop, each run started by a script once load1 was under 1.9 (no `--force`; a zombie `ds` thread
asleep in FUSE adds 1.0 to load1 since 2026-10-31, handed to ds). bench.py now stamps the key in unix
ms and reads blik's `landed` lines (T-156) after the 1 s settle: picture 2's decode start and end
against the key, whether it was read ahead, picture 3's decode start. Pictures are found by id
(minted in list order: picture n is picture 1's id + n - 1). CSVs
`bench/results/2026-11-05-desktop-public-{sizes,camera}-headless-t153.csv` (blik e275e7f),
`...-public-camera-headless-t153p3.csv` (the same build again; its picture 3 column is empty: read
before the 1 s settle), `...-public-camera-headless-t165-{before,after}.csv`.

- public-sizes (picture 2 `b-12mp.jpg`): read ahead 10 of 10; decode 29 ms, done 1567.5 ms before the
  key (median; 1563-1875); next 23.3 ms (20.1-26.1), CPU 5 ms.
- public-camera (17.7 MP): read ahead 10 of 10 in each of the three runs; decode 42 ms, done
  1534-1536 ms before the key; next 27.0-27.6 ms; CPU 50-60 ms, more than the wall time: a second
  thread works after the key.
- That thread was the read-ahead past picture 2 (T-165). `t165-before`: picture 3's decode starts 9.9
  ms after the key (median, 5.6-11.8), and blik's log shows pictures 3-10 (8 decodes, 46-88 ms each)
  all after it. `t165-after`: picture 3 starts 1420.3 ms before the key (1415-1743), and one decode
  runs after it (picture 10, the window's new end). Next 27.6 ms, CPU 60 ms: unchanged, since the
  27 ms window holds that one decode's start either way.

## T-055: bench.py on bench_kit's probes, headless (2026-11-03, B-38)
`python -I bench/bench.py --rig headless --no-net --force --set public-camera --viewers blik`, the
same blik (a59a44a, D-214) through bench.py as of a59a44a (before) and through T-055's (after), back
to back at 03:17, the other session's pypy3 jobs stopped (state T) for both; load1 2.28 / 2.13 from a
niced `ds` worker asleep in FUSE (`request_wait_answer`) and a kworker, 0.4-0.9 busy threads.
`--force` skipped the load check only. A first after batch at 03:08 was thrown out: load1 16.9 (the
jobs running, 8 GB swapped), which the session's CPU-only idle guard did not see (POSTMORTEM
2026-11-03). CSVs `bench/results/2026-11-03-desktop-public-camera-headless-t055-{before,after}.csv`.

- 0 flagged, PASS (13 rows comparable): window map 31.1 -> 30.1 ms, image 88.6 -> 87.4, probe
  capture 6.1 -> 5.7 ms, peak 157.4 / 157.4 MB, blik's stamps equal.
- `bench/manifest.py --diff` from a version 1 manifest (t016-dlopen2) to version 2 (t055-after):
  "other packages changed: 0", no kernel, graphics or GPU line.

## T-016 + T-055 on DP-1 (2026-11-03, B-39)
The owner's go for these runs; the other session's pypy3 jobs stopped throughout; load1 2.4-3.6 from
the sleeping FUSE / kworker threads only (named before each run), so `--force` after a preflight
whose only FAIL was the load; uptime 4.6 days, 8 GB swapped (journal 0142's drift band). blik a59a44a
(D-214), bench.py f4e3e83 (T-055). Numbers only for pics2 (the owner's pictures).

- `python -I bench/bench.py --quick --force` (n 10 warm): blik map 33.0 ms, image 88.9, next 31.3;
  qView 37.2 / 115.0 / 32.0; swayimg 105.6 / 135.6 / 38.8. T-016's bar (map under 100 ms on DP-1)
  holds. The last quick (0.6.0, 2026-10-06: map 168.6) predates D-117's probe and does not compare.
- `--no-net --force --set pics2 --calibrate` against 2026-10-11 (t058-dp1-pics2-calibrate): 11 of 12
  viewers found, image and next reached, one run each; blik's window mapped (35.8 ms) but no image
  within 15 s: since 0.6.41 blik opens pics2's 1342x11035 screenshot as a strip fitted to its width
  (D-156, D-177), which the whole-picture probe squares never match. The bench seeds now set
  `[view] strip_detect = false` and re-seed when a seed changes (journal 0203); blik alone again:
  map 35.2, image 69.7, next 26.7 ms, probe delay after its first paint 16.7 ms [probe] (31.0 on 2026-10-11),
  capture 5.7 ms. Single runs (n 1): imv's image 177 -> 279 ms and feh's 173 -> 376 ms moved,
  unexplained; the done-when asks for found / reached, not timings.
- CSVs `bench/results/2026-11-03-desktop-quick-t016-dp1-quick.csv`,
  `bench/results/2026-11-03-desktop-pics2-t055-dp1-pics2-calibrate{,-blik}.csv`, the headless check
  `bench/results/2026-11-03-desktop-pics2-headless-t055-headless-pics2-calibrate.csv`.

## 0.6.52 against 0.6.51 (2026-10-30, B-36, bench_kit)
B-30's suite with two builds, blik only, display runs on each box's own screen: per set a
sanity run per build, then ABBA (0651a, 0652a, 0652b, 0651b) at 10 runs each, n = 20 a side,
behind the kit's load wait (bench_kit journal 0094, queue `nights/2026-10-30-blik-b36.toml`).
Both builds from `git archive` of the tags with the package's features minus `chrome-icons`.
Every CSV valid (`image-valid --require blik`). Verdicts by the kit's
`tools/compare.py 0651a 0651b -- 0652a 0652b`; warm medians, 0.6.51 / 0.6.52; peak in MiB, CPU
in ms (10 ms steps), times in ms. `iqr`: over the kit's threshold but inside the larger IQR,
not flagged. CSVs: `~/tmp/bench-day-2026-10-30/<box>/blik-b36/image_viewer_organizator/bench/
results/2026-10-30-<box>-public-<set>-<tag>.csv`; compares `~/tmp/bench-day-2026-10-30/<box>/
compare-b36-<set>.txt` (z20 is the host `toshiba` in the manifests).

| box | set | verdict | open | open peak | open CPU | next | next CPU | next peak |
|---|---|---|---|---|---|---|---|---|
| testpc | formats | 0 flagged, PASS | 257.9 / 257.2 | 320 / 342 (iqr) | 360 / 390 (iqr) | - | - | - |
| testpc | camera | 0 flagged, PASS | 299.2 / 300.9 | 350 / 364 | 410 / 420 | 118.0 / 112.7 | 230 / 230 | 372 / 372 |
| testpc | sizes | 0 flagged, PASS | 257.9 / 257.6 | 314 / 315 | 370 / 370 | 111.5 / 111.5 | 200 / 200 | 423 / 423 |
| z20 | formats | 0 flagged, PASS | 476.4 / 471.5 | 249 / 250 | 570 / 570 | - | - | - |
| z20 | camera | 0 flagged, PASS | 559.0 / 564.0 | 222 / 222 | 645 / 650 | 99.7 / 97.0 | 190 / 195 | 362 / 363 |
| z20 | sizes | 0 flagged, PASS | 426.5 / 432.6 | 233 / 233 | 525 / 530 | 98.8 / 96.1 | 190 / 180 (iqr) | 304 / 304 |
| laptop | formats | 1 flagged, FAIL | 176.6 / 176.3 | 311 / 289 (lower) | 220 / 220 | - | - | - |
| laptop | camera | 0 flagged, PASS | 193.1 / 192.6 | 245 / 241 | 240 / 240 | 34.5 / 34.5 | 80 / 80 | 371 / 371 |
| laptop | sizes | 0 flagged, PASS | 160.1 / 160.4 | 250 / 250 | 210 / 210 | 34.8 / 35.0 | 10 / 10 | 341 / 341 |
| desktop headless | formats | 0 flagged, PASS | 106.2 / 106.2 | 223.9 / 224.3 | 110 / 110 | - | - | - |
| desktop headless | camera | 0 flagged, PASS | 122.1 / 122.3 | 194.4 / 194.2 | 130 / 130 | 27.3 / 27.9 | 55 / 50 (iqr) | 331.4 / 332.9 |
| desktop headless | sizes | 0 flagged, PASS | 91.2 / 91.8 | 206.1 / 206.3 | 110 / 110 | 21.4 / 21.3 | 0 / 0 | 369.8 / 369.8 |

- No time and no CPU row moved on any box: 0.6.52's decode changes (T-143, T-149, T-151,
  T-154) cost nothing on these sets.
- The one flag is a gain: laptop's formats open peak 311 -> 289 MiB (-7 %).
- testpc's formats open peak is bimodal per run on both builds: 0.6.51 319-320 MiB in 13 of 20
  runs and 340-347 in 7; 0.6.52 300-301 in 7 and 340-346 in 13. The low mode fell 19 MiB, the
  high mode did not move and came twice as often, so the median rose. Which path a run took is
  in no column; the cause is UNVERIFIED (T-156). testpc camera 350 -> 364 (+4 %, p 0.076,
  under the threshold).
- laptop's sizes next CPU of 10 ms is one 10 ms tick: below the row's resolution.
- desktop's half (bench_kit's run 2026-11-03 01:29-01:45, bench_kit journal 0108, queue
  `nights/2026-11-03-blik-b36-headless.toml`): `--rig headless`, the same builds, order and sets,
  driven by this repo's `bench/` at c485232 from a staged copy; 19 of 19 steps rc 0, every CSV
  valid, foreign busy cores on the own L3 a mean of 0.38 at most. Its screen times are the
  headless rig's, for this A/B only (bench_kit:D-031, D-040). Every other row, `open_t_map`,
  `probe_delta_internal` and the `blik_*` stamps among them, inside the threshold. The formats
  open peak is unimodal there on both builds (0.6.51 221-228 MiB, 0.6.52 221-227): testpc's two
  modes do not show on desktop headless (T-156). Compares and CSVs on desktop under
  `~/tmp/bench-desktop-2026-11-03/` (`compare-b36-<set>.txt`, `blik-b36/.../bench/results/
  2026-11-03-desktop-public-<set>-headless-<tag>.csv`).

## T-081: big JPEGs on DP-1 (2026-10-15, blik 0.6.38, run t081-dp1 by bench_kit)
The same chunks as baseline-public, with swayimg and qView as controls; journal 0151 has the
comparison. Medians in ms, blik before (0.6.36) -> after (0.6.38).

| chunk | open | decode | upload | next |
|---|---|---|---|---|
| camera, ten 17.7 MP JPEGs (n 20) | 150.3 -> 107.7 | 69.9 -> 40.8 | 9.8 -> 0.8 | 24.0 -> 30.4 (T-110) |
| 12 MP -> 24 MP (n 5) | 127.1 -> 99.7 | -40 % | -88 % | - |
| 50 MP (n 3, not comparable by count) | - | 343.5 -> 239.2 | - | - |

The controls' window map rose 3-20 % and the probe's capture 10.5 % since 10-13: the rig's
drift, which also sits in blik's map and first-change times.

## T-117: blik on glow vs wgpu (2026-10-16, headless, journal 0170)
The same 0.6.42 release binary, `[perf] renderer = "vulkan"` against `"glow"`, bench_kit's
headless rig at 3440 x 1416, medians (public-camera n 10, public-sizes n 5): open 106 -> 84 ms
and 78 -> 59 ms; next 24.0 -> 26.7 ms (spread 18-38) and 21.0 -> 21.1; zoom step 10.6 -> 10.4;
idle VRAM 140 -> 163 MB (camera) and 160 -> 100 MB (sizes). The VRAM on camera missed the 5 %
bar: glow is the default of a build with videos only. public-strips gave no valid row on
either (the probe saw no content); `just strip-test` passes on glow.

## T-105: JPEG XL through libjxl (2026-10-16, headless, journal 0161)
blik's own decode timer, old (jxl-oxide) -> new (libjxl), 7 alternating rounds, medians: 12 MP
`08-jxl.jxl` 191 -> 26 ms; `09-jxl-from-jpeg.jxl` 170 -> 19 ms. Headless open of 08 (n 5, run
under a load of about 16 from other sessions, preflight forced): blik 103 ms, swayimg 144 (on
libjxl too); qView shows no JPEG XL here (no kimageformats). On DP-1 (baseline-public) blik was
289 ms against swayimg's 142.

## T-083: still WebP through libwebp (2026-10-13, headless, journal 0154)
blik 0.6.38 plus T-083 (built apart, `BLIK_BIN`) against the controls, run `t083-webp` on the
public-formats set; headless, so screen times are indicative only (bench_kit:D-040). Medians
in ms of 5 warm runs; decode = blik's own timer, old binary -> new.

| 12 MP file | blik open | qView open | swayimg open | blik decode |
|---|---|---|---|---|
| lossy WebP | 125 | 131 | 158 | 185 -> 67 |
| lossless WebP | 183 | 166 | 210 | 170 -> 134 |

## R-7: a slow laptop (2026-10-13, blik 0.6.38, H-4)
The Toshiba Portege Z20 (Core m5-6Y57, 2 cores / 4 threads, Intel HD 515, 7.8 GB, panel
1920x1080@60) against the Ryzen, on the same ten 15.8 MP JPEGs (the owner's test photos:
counts and timings only), driven by `scripts/r7-drive.py` over `exarch run` (journal 0153).
- On battery, nearly empty: the box powered off hard minutes later. No thermal event was
  logged, and no daemon changes the CPU policy on battery. Read the numbers as an upper
  bound (journal 0153).
- No screen probe: these are blik's own timers and the driver's clock on blik's output lines
  (bench_kit:D-040).
- The Ryzen column ran in bench_kit's headless sway at 3440x1440.
- Medians in ms, 3 opens and 9 riffle steps per mode, one run.

| measure | Toshiba | Ryzen |
|---|---|---|
| decode, whole JPEG (headless) | 119 | 55 |
| spawn -> first paint, default renderer | 228 | 149 |
| spawn -> full-size frame | 498 | 276 |
| next, one picture per 0.5 s | 8.5 | 5.9 |
| first paint: gl / vulkan-performance / --no-gpu | 199 / 258 / 246 | 110 / 144 / 154 |
| --no-gpu zoom step: CPU s / key -> CPU quiet ms | 0.5 / 144 | 0.5 / 64 |
| idle CPU % / memory MB | 0.00 / 231 | 0.00 / 292 |

## T-067: the media library organizer's commands to a picture on screen (2026-10-12, blik 0.6.31, mpv 0.41)
`bench/ipc_time.py` (method: bench/README, "T-067"), headless, 10 rounds, the 10 G80 JPEGs (16
MP), from the command sent to the picture shown. About 2 foreign cores busy throughout (another
session's unmarked load, the same for both). CSV: `bench/results/2026-10-12-t067-ipc.csv`.

| viewer | step | screen ms: median (min - max) | own report ms: median (min - max) | n |
|---|---|---|---|---|
| blik | `loadlist` -> first picture | 95 (87 - 112) | 87 (83 - 98) | 10 |
| mpv | `loadlist` -> first picture | 124 (115 - 131) | 108 (99 - 113) | 10 |
| blik | `playlist-next` -> next picture | 11 (6 - 24) | 2.1 (1.5 - 6.8) | 50 |
| mpv | `playlist-next` -> next picture | 63 (49 - 91) | 59 (46 - 83) | 50 |

- blik's next is its prefetch at work: the picture is decoded before the command comes; mpv
  decodes on demand. The screen column reads up to one grim capture (~10 ms) late.
- The first picture is a cold decode in both: blik 23 % faster on screen.
- The own reports are not the same instant: blik's line comes in the frame its texture
  uploads, mpv's `playback-restart` once the frame is decoded and the output set up.

## T-067: blik's batch commands against the usual tools (2026-10-12, blik 0.6.31)
`bench/cli_batch.py` (method: bench/README, "T-067"), no display, 3 runs round-robin, medians.
Inputs: copies of the owner's 10 camera JPEGs (16 MP), their 2048 px versions (AVIF) and 5 PNGs
(two screenshots, 8-bit, 16-bit, alpha). Each tool keeps its own parallelism: blik works on 4
files at once, the others one at a time (magick and vips thread inside). CSVs:
`bench/results/2026-10-12-t067-cli-<task>.csv`; the first session of six tasks ran under an
unmarked C++ build (13-31 foreign cores) and is kept as `...-disturbed.csv`, re-run quiet (1-5
foreign cores of 32).

| task | tool | wall s | CPU % | peak RSS MB | output MB |
|---|---|---|---|---|---|
| shrink to 2048 px, JPEG q85 | blik shrink | 0.40 | 325 | 615 | 4.49 |
| | vipsthumbnail | 0.69 | 133 | 426 | 4.41 |
| | magick mogrify | 1.22 | 834 | 330 | 4.82 |
| WebP q80 | blik convert | 2.27 | 357 | 857 | 8.71 |
| | magick mogrify | 8.12 | 100 | 334 | 8.71 |
| AVIF q70 (2048 px) | blik convert (rav1e) | 3.50 | 1989 | 497 | 2.10 |
| | magick mogrify (libheif) | 1.58 | 501 | 176 | 3.12 |
| JPEG lossless optimise | blik optimize | 0.40 | 320 | 293 | 53.95 |
| | jpegoptim | 1.23 | 100 | 79 | 53.95 |
| PNG, oxipng level 2 | oxipng | 5.30 | 317 | 735 | 33.33 |
| | blik optimize | 5.58 | 316 | 667 | 33.33 |
| rename by date, dry run | blik rename | 0.003 | 95 | 16 (*) | - |
| | exiftool | 0.22 | 99 | 58 | - |
| duplicates (20 files) | blik dupes | 0.21 | 531 | 610 | - |

- blik is faster where it runs 4 files at once over a fast decoder (shrink, WebP, JPEG
  optimise: 1.7-3.6x), and costs more memory for it (up to 857 MB against 334).
- AVIF: blik is 2.2x slower and takes every core, but its files are a third smaller. "q70" means
  different things to rav1e and libheif, so this row is not a like-for-like quality; judging it
  needs a quality metric (not run).
- PNG: the same oxipng code; blik 5 % slower.
- exiftool's 0.22 s is mostly Perl starting; blik reads 10 EXIF headers in 3 ms.
- (*) blik rename's peak RSS was printed as 28 MB: bench_kit 0.2.15 and older read a command
  smaller than its Python driver as the driver's size (bench_kit D-048). Re-measured
  2026-10-16 with bench_kit 0.2.22 on blik 0.6.39: 15.5-15.9 MiB
  (`bench/results/2026-10-16-t067-cli-rename.csv`).
- dupes has no contender: czkawka_cli is AUR only, not installed.

## 2026-10-09 overnight (blik 0.6.24): recorded, NOT a baseline
The repeat check failed, so the verdict below (2026-09-01) stays the current one. On DP-1
blik's toolkit start is either ~105 or ~160 ms, and the median follows the mix; the headless
rig showed no slow run that night (it does at other times, journal 0104). The cause is open
(T-057): neither rig was pinned, so journal
0102's CPU placement lead is superseded (D-116); the swing is wgpu's `set_window` on both
rigs, pinned or not (journals 0104, 0105), and spike S14 found it is the bench itself
(journal 0107): the probe's back-to-back `grim` screen copies keep sway busy while blik's
start waits on it, so `set_window` takes 28-73 ms instead of 10-12. **Every blik open time
on this page carries that penalty, the 2026-09-01 verdict included**; other viewers may pay
some too (not measured). The probe change is H-41. The night's tables, failed runs and the
confounded headless parity are in journal 0102; the CSVs, manifests and `overnight.verdict.md`
are in `bench/results/`. Read with those caveats: blik next 42 -> 29 ms and resident memory
469 -> 214 MB since 0.4.1.

## Verdict (2026-09-01, blik 0.4.1, twelve viewers)
- blik is 9th of twelve to put the image on screen: 241 ms warm median vs qView 122, feh
  129, nsxiv 131, imv 131, swayimg 145, oculante 156, XnViewMP 207, nomacs 227; behind it
  Loupe 260, pqiv 266, Geeqie
  461. File-cold 263 ms. Last of the seven measured on 2026-08-29 (269 ms then), 9th once
  the five lightweight and GTK viewers joined.
- The gap is startup, not decode: blik's window is mapped at 161 ms (10th; qView 57, imv 64,
  oculante 69, nomacs 75, nsxiv 88), and decode + upload after that takes 80 ms - the same
  +65..+90 ms imv, qView, oculante and Geeqie spend after their map. wgpu adapter / surface
  / pipeline init on egui/eframe is the debt (ROADMAP v0.8 "startup cost", O-13).
- blik is the HEAVIEST in memory: 469 MB resident vs feh 81, nsxiv 138, swayimg 175, Loupe
  262, nomacs 266, pqiv 271, imv 287, oculante 306, Geeqie 365, XnViewMP 381, qView 409.
  Cause, from the code: a hard-coded prefetch radius of 3 keeps up to 7 full-resolution RGBA
  frames of a 16 MP image (63 MB each) under a 512 MiB cap, and the current frame's CPU copy
  stays after the GPU upload (ROADMAP v0.8 "viewer memory budget", O-14).
- next-image: blik is in the fast group at 42 ms (pqiv 32, qView 36, Loupe 39, nomacs 42,
  swayimg 45), then imv 78, oculante 93, XnViewMP 103, nsxiv 107, Geeqie 126, feh 149. The
  10 ms between pqiv and blik is about one probe period (6-7 ms) - "fast group", not
  "fastest". Bought with the memory above: the neighbour is already decoded.
- Idle and occluded CPU are 0% of a core for ALL twelve. "0% idle" is table stakes in 2026.
- Day-to-day drift: the same blik binary opened in 269 ms on 08-29 and 241 today; nomacs
  went 195 -> 227, feh 118 -> 129 (3.12.3 -> 3.12.4). Differences under ~15% between days
  are noise; the ORDER within one round-robin run is the claim. The 08-29 seven-viewer
  tables stay in `bench/results/`.
- So: "blik is fast" is true for riffling, false for opening (the four viewers that beat it
  by 100 ms are the no-toolkit / Xlib ones plus qView), and its footprint is the worst of
  twelve. Positioning in DESIGN.md sec 2 is written from these numbers, not the other way
  round.

## Method
- Driver: `bench/bench.py` (Python, sway only). Each run spawns the viewer on a single file
  with a private XDG config / cache / data / state (XnViewMP: a private HOME, it ignores
  XDG) on an empty workspace, the lone window tiled to the whole workspace (3440x1416 under
  the bar).
- No sway titlebar (D-122, journal 0115): from 2026-10-11 each DP-1 batch sets sway's
  `default_border none` and puts the owner's back at the end, as the headless rig always
  had. With the owner's `normal`, some windows got a 31 px titlebar (3440x1385) in some
  runs and mapped 5-14 ms later (journal 0114). DP-1 window times before it carry that.
- Three stamps per run, all from OUTSIDE the process: `window-mapped` = the viewer's node
  appears in `swaymsg -t get_tree`; `open-to-pixels` = a 96x96 probe region inside the
  fitted image rect becomes non-uniform (stddev > 8 and differs from the empty-workspace
  baseline) for two consecutive samples AND a second, far-away region confirms. The probe is
  one long-lived thread calling `grim -g` on the region; its period on this rig is 11-26 ms
  (median ~14). From 2026-10-09 (D-117) it pauses from each launch until the window maps:
  its screen copies had kept sway busy while blik's start waited on it (spike S14, journal
  0107). Open times before that carry the load (blik most, +20-60 ms headless) and do not
  compare with later ones. DP-1 check (journal 0109, 30 runs, g80-jpeg): blik 254.2 ->
  152.1 ms, swayimg 160.3 -> 149.1, qView 116.2 -> 112.2. From blik 0.6.25 (D-118) its
  start also no longer starts Xwayland for an X11 clipboard: -36 ms on a desktop where no X
  program runs (journal 0111); bench runs that started another X11 viewer first hid that
  cost. The reference match (NCC against
  the test image scaled to the fit rect) is logged, not gated - viewers with a title bar or
  menu bar shift the layout.
- The probe squares are chosen so that both images have content there, however a viewer
  draws them: fitted or 1:1, as stored or EXIF-turned, and moved down by the viewer's own
  bars (D-120, journal 0113). Only pics2's squares changed; every other set keeps the
  squares of earlier batches. From 2026-10-11 they must also hold content in a picture drawn
  inside a viewer's own menu, toolbar and status bar (D-123, journal 0116: XnViewMP's
  picture is about 3440x1266 at y 122). Only the 50 -> 60 MP pair's squares changed.
- [probe] Probe latency was MEASURED against blik's own stamp: blik prints `first-paint unix_ms=`
  when the texture is uploaded; external minus internal = 24 ms median, 30 ms p95 (N=20). It
  is the same for every viewer, so it is left inside the numbers rather than subtracted.
- `next-image` = a real key event through /dev/uinput (wtype's virtual keyboard is ignored
  by swayimg and by winit-0.28 apps) after a 1500 ms dwell, until the probe sees the second
  image. Invalid if the focus guard fails, or the content changes again within 1 s
  (auto-repeat / slideshow).
- `idle CPU` / `occluded CPU` = utime+stime from /proc over 5 s sitting still (focused; then
  on a hidden workspace); `resident memory` = VmRSS after the idle window. Warm runs 1..3
  only (N=3).
- Conditions: `warm` = the file was read once before spawn (N=20); `file-cold` = page cache
  dropped for the two test files with `dd iflag=nocache` and checked with `fincore` (N=10);
  `first-run` = run 0 with a fresh private config (recorded, excluded from the headline).
  Round-robin across viewers so any drift is shared. Load gate: 1-minute load < 2 (it was
  0.6).
- Image set `g80-jpeg`: P1260112.JPG (Panasonic G80, 4592x3448, 8.6 MiB) then P1260118.JPG,
  the next in name order. Sets live in `bench/images/<set>/` (images gitignored, on the NAS
  through a symlink since 2026-11-11, D-298), each set's toml tracked in `bench/sets/`; the
  harness copies a set into `bench/scratch/img-<set>/` before every invocation
  and checks the copy after every viewer run - a run during which a file was deleted,
  renamed or rewritten is kept as `valid=no` (`sandbox drift`). No file permission is ever
  changed (the 0444/0555 copies of 2026-08-29 are gone: they broke the owner's own
  `--calibrate` once the source folder gained files).

## Rig
AMD Ryzen 9 9950X3D; DP-1 3440x1440@175 Hz, scale 1.0; sway 1.12; mesa 26.2.1; kernel
7.1.11-arch1; CPU governor `powersave` (deliberately left as the owner runs it - a
`performance` run would flatter everyone equally).

## Results (generated by `bench/plot.py`, pasted verbatim - never typed)
Rig: AMD Ryzen 9 9950X3D 16-Core Processor; DP-1 3440x1440@175Hz scale 1.0; sway 1:1.12-4;
mesa 1:26.2.1-1; kernel 7.1.11-arch1-1; governor powersave; 2026-09-01; image set g80-jpeg.

### window-mapped (ms)

| viewer | version | warm median / p95 (N) | file-cold median / p95 (N) | first-run median / p95 (N) |
|---|---|---|---|---|
| qview | qview 7.1-2 | 57 / 62 (20) | 54 / 59 (10) | 36 / 36 (1) |
| imv | imv 5.0.1-2 | 64 / 77 (20) | 76 / 88 (10) | 64 / 64 (1) |
| oculante | oculante 0.9.2-1 | 69 / 75 (20) | 67 / 84 (10) | 67 / 67 (1) |
| nomacs | nomacs 1:3.23.3-1 | 75 / 87 (20) | 75 / 82 (10) | 79 / 79 (1) |
| nsxiv | nsxiv 34-1 | 88 / 90 (20) | 92 / 112 (7, x3) | 91 / 91 (1) |
| swayimg | swayimg 5.5-1 | 113 / 119 (20) | 138 / 141 (10) | 106 / 106 (1) |
| feh | feh 3.12.4-1 | 121 / 129 (16, x4) | 138 / 151 (8, x2) | 127 / 127 (1) |
| blik | blik 0.4.1 | 161 / 218 (20) | 152 / 204 (10) | 131 / 131 (1) |
| xnviewmp | xnviewmp 1.11.5-1 | 164 / 175 (20) | 169 / 179 (10) | 171 / 171 (1) |
| loupe | loupe 50.0-1 | 199 / 220 (20) | 203 / 236 (10) | 174 / 174 (1) |
| pqiv | pqiv 2.13.3-4 | 204 / 213 (17, x3) | 224 / 230 (7, x3) | 213 / 213 (1) |
| geeqie | geeqie 3.1-1 | 371 / 425 (20) | 376 / 403 (10) | 342 / 342 (1) |

### open-to-pixels (ms)

| viewer | version | warm median / p95 (N) | file-cold median / p95 (N) | first-run median / p95 (N) |
|---|---|---|---|---|
| qview | qview 7.1-2 | 122 / 134 (20) | 152 / 157 (10) | 120 / 120 (1) |
| feh | feh 3.12.4-1 | 129 / 136 (16) | 142 / 161 (8) | 132 / 132 (1) |
| nsxiv | nsxiv 34-1 | 131 / 134 (20) | 136 / 164 (7) | 135 / 135 (1) |
| imv | imv 5.0.1-2 | 131 / 143 (20) | 140 / 153 (10) | 133 / 133 (1) |
| swayimg | swayimg 5.5-1 | 145 / 153 (20) | 172 / 179 (10) | 136 / 136 (1) |
| oculante | oculante 0.9.2-1 | 156 / 169 (20) | 177 / 211 (10) | 154 / 154 (1) |
| xnviewmp | xnviewmp 1.11.5-1 | 207 / 216 (20) | 210 / 221 (10) | 216 / 216 (1) |
| nomacs | nomacs 1:3.23.3-1 | 227 / 311 (20) | 210 / 255 (10) | 204 / 204 (1) |
| blik | blik 0.4.1 | 241 / 279 (20) | 263 / 283 (10) | 214 / 214 (1) |
| loupe | loupe 50.0-1 | 260 / 283 (20) | 272 / 307 (10) | 258 / 258 (1) |
| pqiv | pqiv 2.13.3-4 | 266 / 310 (17) | 289 / 292 (7) | 274 / 274 (1) |
| geeqie | geeqie 3.1-1 | 461 / 520 (20) | 463 / 537 (10) | 428 / 428 (1) |

### probe latency vs blik's own stamp (ms) [probe]

| viewer | version | warm median / p95 (N) | file-cold median / p95 (N) | first-run median / p95 (N) |
|---|---|---|---|---|
| blik | blik 0.4.1 | 25 / 30 (20) | 26 / 33 (10) | 26 / 26 (1) |

### next-image (ms)

| viewer | version | warm median / p95 (N) | file-cold median / p95 (N) | first-run median / p95 (N) |
|---|---|---|---|---|
| pqiv | pqiv 2.13.3-4 | 32 / 38 (16, x1) | 33 / 39 (7) | 35 / 35 (1) |
| qview | qview 7.1-2 | 36 / 38 (20) | 31 / 41 (10) | 33 / 33 (1) |
| loupe | loupe 50.0-1 | 39 / 46 (20) | 40 / 47 (10) | 37 / 37 (1) |
| nomacs | nomacs 1:3.23.3-1 | 42 / 49 (20) | 39 / 46 (10) | 38 / 38 (1) |
| blik | blik 0.4.1 | 42 / 47 (20) | 43 / 47 (10) | 36 / 36 (1) |
| swayimg | swayimg 5.5-1 | 45 / 51 (20) | 43 / 50 (10) | 40 / 40 (1) |
| imv | imv 5.0.1-2 | 78 / 82 (20) | 85 / 102 (10) | 76 / 76 (1) |
| oculante | oculante 0.9.2-1 | 93 / 102 (20) | 102 / 122 (10) | 92 / 92 (1) |
| xnviewmp | xnviewmp 1.11.5-1 | 103 / 109 (20) | 105 / 127 (10) | 106 / 106 (1) |
| nsxiv | nsxiv 34-1 | 107 / 116 (20) | 116 / 118 (7) | 114 / 114 (1) |
| geeqie | geeqie 3.1-1 | 126 / 148 (20, x2) | 134 / 140 (10) | 110 / 110 (1) |
| feh | feh 3.12.4-1 | 149 / 153 (16) | 157 / 185 (8) | 150 / 150 (1) |

### idle CPU (% of one core)

| viewer | version | warm median / p95 (N) |
|---|---|---|
| blik | blik 0.4.1 | 0 / 0 (3) |
| feh | feh 3.12.4-1 | 0 / 0 (3) |
| geeqie | geeqie 3.1-1 | 0 / 0 (3) |
| imv | imv 5.0.1-2 | 0 / 0 (3) |
| loupe | loupe 50.0-1 | 0 / 0 (3) |
| nomacs | nomacs 1:3.23.3-1 | 0 / 0 (3) |
| nsxiv | nsxiv 34-1 | 0 / 0 (3) |
| oculante | oculante 0.9.2-1 | 0 / 0 (3) |
| pqiv | pqiv 2.13.3-4 | 0 / 0 (1) |
| qview | qview 7.1-2 | 0 / 0 (3) |
| swayimg | swayimg 5.5-1 | 0 / 0 (3) |
| xnviewmp | xnviewmp 1.11.5-1 | 0 / 0 (3) |

### resident memory (MB)

| viewer | version | warm median / p95 (N) |
|---|---|---|
| feh | feh 3.12.4-1 | 81 / 81 (3) |
| nsxiv | nsxiv 34-1 | 138 / 139 (3) |
| swayimg | swayimg 5.5-1 | 175 / 175 (3) |
| loupe | loupe 50.0-1 | 262 / 262 (3) |
| nomacs | nomacs 1:3.23.3-1 | 266 / 266 (3) |
| pqiv | pqiv 2.13.3-4 | 271 / 271 (1) |
| imv | imv 5.0.1-2 | 287 / 287 (3) |
| oculante | oculante 0.9.2-1 | 306 / 306 (3) |
| geeqie | geeqie 3.1-1 | 365 / 366 (3) |
| xnviewmp | xnviewmp 1.11.5-1 | 381 / 381 (3) |
| qview | qview 7.1-2 | 409 / 409 (3) |
| blik | blik 0.4.1 | 469 / 470 (3) |

### occluded CPU (% of one core)

| viewer | version | warm median / p95 (N) |
|---|---|---|
| blik | blik 0.4.1 | 0 / 0 (3) |
| feh | feh 3.12.4-1 | 0 / 0 (3) |
| geeqie | geeqie 3.1-1 | 0 / 0 (3) |
| imv | imv 5.0.1-2 | 0 / 0 (3) |
| loupe | loupe 50.0-1 | 0 / 0 (3) |
| nomacs | nomacs 1:3.23.3-1 | 0 / 0 (3) |
| nsxiv | nsxiv 34-1 | 0 / 0 (3) |
| oculante | oculante 0.9.2-1 | 0 / 0 (3) |
| pqiv | pqiv 2.13.3-4 | 0 / 0 (1) |
| qview | qview 7.1-2 | 0 / 0 (3) |
| swayimg | swayimg 5.5-1 | 0 / 0 (3) |
| xnviewmp | xnviewmp 1.11.5-1 | 0 / 0 (3) |

Binary start without a window (hyperfine 1.20, `-N -w 3 -r 20`, mean): `blik --help` 0.49
ms, `feh -v` 2.4 ms, `loupe --version` 14.8 ms, `nomacs --help` 21.6 ms. This measures the
runtime linker and argument parsing only - nothing about pixels - and is here to show that
blik's 161 ms window-map (191 on 08-29) is NOT process start. `swayimg -v` is `--viewer` (it
segfaults with no file, rc 139; `-V` is the version flag and was not timed); oculante and
XnViewMP open a window on every flag, so neither is in this list.

## Results - second set `pics2` (2026-09-01, twelve viewers): a tall PNG, then a small PNG
Set: first = a 1342x11035 PNG screenshot (2.9 MB, fits as a 172 px wide sliver), second = a
1343x1268 PNG; a 1080x2340 WebP sits in the folder (present, never shown - next-image only
goes one step). Same rig and method; warm only, N=10 (+ first-run), no cold / idle rows;
probe region 64 px because of the sliver, which is why the probe latency vs blik's stamp is
46 ms here (24 on the JPEG set) - the smaller patch needs more of the image before its
stddev crosses the threshold. Names with spaces, so also a CLI-argument test: all twelve
took the path. The morning's seven-viewer run of this set is kept as
`bench/results/2026-09-01-desktop-pics2-7viewers.*`; this is the afternoon re-run with all
twelve.

Rig: AMD Ryzen 9 9950X3D 16-Core Processor; DP-1 3440x1440@175Hz scale 1.0; sway 1:1.12-4;
mesa 1:26.2.1-1; kernel 7.1.11-arch1-1; governor powersave; 2026-09-01; image set pics2.

### window-mapped (ms)

| viewer | version | warm median / p95 (N) | first-run median / p95 (N) |
|---|---|---|---|
| qview | qview 7.1-2 | 57 / 61 (10) | 63 / 63 (1) |
| imv | imv 5.0.1-2 | 65 / 76 (10) | 65 / 65 (1) |
| oculante | oculante 0.9.2-1 | 66 / 75 (10) | 68 / 68 (1) |
| nomacs | nomacs 1:3.23.3-1 | 75 / 83 (10) | 77 / 77 (1) |
| nsxiv | nsxiv 34-1 | 140 / 142 (7, x13) | 137 / 137 (1, x1) |
| feh | feh 3.12.4-1 | 159 / 166 (7, x3) | - (x1) |
| pqiv | pqiv 2.13.3-4 | 166 / 174 (8, x2) | 159 / 159 (1) |
| xnviewmp | xnviewmp 1.11.5-1 | 191 / 202 (10) | 203 / 203 (1) |
| swayimg | swayimg 5.5-1 | 243 / 250 (10) | 244 / 244 (1) |
| loupe | loupe 50.0-1 | 247 / 275 (10) | 263 / 263 (1) |
| blik | blik 0.4.1 | 353 / 388 (10) | 148 / 148 (1) |
| geeqie | geeqie 3.1-1 | 386 / 392 (10) | 394 / 394 (1) |

### open-to-pixels (ms)

| viewer | version | warm median / p95 (N) | first-run median / p95 (N) |
|---|---|---|---|
| oculante | oculante 0.9.2-1 | 118 / 129 (10) | 127 / 127 (1) |
| feh | feh 3.12.4-1 | 166 / 171 (7) | - |
| nsxiv | nsxiv 34-1 | 167 / 169 (7, x10) | 162 / 162 (1, x1) |
| qview | qview 7.1-2 | 171 / 180 (10) | 177 / 177 (1) |
| imv | imv 5.0.1-2 | 192 / 198 (10) | 185 / 185 (1) |
| pqiv | pqiv 2.13.3-4 | 201 / 206 (8) | 200 / 200 (1) |
| xnviewmp | xnviewmp 1.11.5-1 | 228 / 242 (10) | 247 / 247 (1) |
| nomacs | nomacs 1:3.23.3-1 | 275 / 285 (10) | 274 / 274 (1) |
| swayimg | swayimg 5.5-1 | 310 / 318 (10) | 314 / 314 (1) |
| loupe | loupe 50.0-1 | 352 / 377 (10) | 358 / 358 (1) |
| blik | blik 0.4.1 | 375 / 415 (10) | 323 / 323 (1) |
| geeqie | geeqie 3.1-1 | 447 / 611 (10) | 637 / 637 (1) |

### probe latency vs blik's own stamp (ms) [probe]

| viewer | version | warm median / p95 (N) | first-run median / p95 (N) |
|---|---|---|---|
| blik | blik 0.4.1 | 46 / 53 (10) | 31 / 31 (1) |

### next-image (ms)

| viewer | version | warm median / p95 (N) | first-run median / p95 (N) |
|---|---|---|---|
| loupe | loupe 50.0-1 | 22 / 25 (10) | 23 / 23 (1) |
| pqiv | pqiv 2.13.3-4 | 28 / 35 (8) | 22 / 22 (1) |
| blik | blik 0.4.1 | 31 / 36 (10) | 22 / 22 (1) |
| nsxiv | nsxiv 34-1 | 36 / 41 (7, x10) | 40 / 40 (1, x1) |
| nomacs | nomacs 1:3.23.3-1 | 36 / 41 (10) | 31 / 31 (1) |
| swayimg | swayimg 5.5-1 | 37 / 42 (10) | 40 / 40 (1) |
| xnviewmp | xnviewmp 1.11.5-1 | 50 / 60 (10) | 49 / 49 (1) |
| geeqie | geeqie 3.1-1 | 64 / 78 (10) | 54 / 54 (1) |

Reading, blunt:
- The tall PNG reorders the field: oculante 118 < feh 166 < nsxiv 167 < qView 171 < imv
  192 < pqiv 201 < XnViewMP 228 < nomacs 275 < swayimg 310 < Loupe 352 < blik 375 < Geeqie
  447 ms. swayimg drops from 5th to 9th - it decodes the full 14.8 MP PNG before it maps its
  window (243 ms map vs 113 on the JPEG); blik's window ALSO maps 192 ms later than on the
  JPEG (353 vs 161), which says its window creation waits on something the first decode
  holds - O-13 has that as its second data point. Geeqie is last on both sets; blik is 11th
  of twelve here, 9th on the JPEG.
- next-image (second image = the small PNG): Loupe 22 < pqiv 28 < blik 31 < nomacs 36 =
  nsxiv 36 < swayimg 37 < XnViewMP 50 < Geeqie 64 ms. imv, qView and oculante advanced in
  EVERY run (their titles switch to the second file - checked with a screenshot after the
  key) but the probe never fired: they show the 1343x1268 PNG at 1:1 (no upscaling) and the
  64 px probe region, placed for the tall sliver, lands on a near-flat dark patch of it
  (stddev 6-8 measured on the screenshot, threshold 8). feh has the same no-upscale policy
  and fired in 4 of 11 runs. A detector limit of THIS set, recorded as invalid rows, not
  tuned away (a lower threshold would also fire on noise).
- nsxiv: the afternoon batch opened the WRONG file for nsxiv (`-n INDEX` was computed with a
  bytewise sort; nsxiv sorts with `strcoll`, and under en_CA "bafk...webp" comes before
  "Screenshot...png"); those rows are marked `valid=no` with the reason, the harness now
  collates by locale, and nsxiv was re-run alone (N=7: three runs lost to the Xwayland
  window race). Its 167 ms is the corrected number.
- N is small (10; feh 7, pqiv 8, nsxiv 7); treat the order as indicative, the JPEG set as
  the headline. Charts: `bench/charts/<metric>-pics2.svg`; proofs
  `bench/charts/proof-<viewer>-pics2.jpg` (nsxiv's is a hand-taken shot after the re-run:
  its run 1 lost the window race). Data: `bench/results/2026-09-01-desktop-pics2.csv`.

## Reading: where does blik's DECODE stand? (derived from the two tables above, 2026-09-01)
No viewer's decode is isolated by this harness; what is visible is window-mapped ->
open-to-pixels (warm medians, ms), which holds decode + upload + first layout ONLY for
viewers that map the window before decoding:
- Same bytes, in-process (spikes/decode_crates, 2026-09-01, single thread, release): blik's
  crate (image 0.25 = zune-jpeg + RGBA conversion) decodes the 4592x3448 JPEGs in 61-72 ms;
  libjpeg-turbo 3.2 through turbojpeg does 43-49 ms (1.4x) and 36-42 ms at DCT scale 1/2.
  That is the honest decoder gap against the C viewers (imv, feh, nsxiv, swayimg all sit on
  libjpeg-turbo). The fit SCALER blik ships (`image::imageops`) costs 92 ms per 16 MP frame
  vs 17 ms in `fast_image_resize` - the finding that decides v0.4.2's decode-to-fit design.
- JPEG 4592x3448 (2026-09-01 run, twelve viewers): feh 121 -> 129 (+8); swayimg 113 -> 145
  (+32); nsxiv 88 -> 131 (+43); xnviewmp 164 -> 207 (+43); loupe 199 -> 260 (+61); pqiv 204
  -> 266 (+62); qview 57 -> 122 (+65); imv 64 -> 131 (+67); blik 161 -> 241 (+80); oculante
  69 -> 156 (+87); geeqie 371 -> 461 (+90); nomacs 75 -> 227 (+152). blik's JPEG
  decode+upload is mid-pack, within 15 ms of imv / qView / oculante; its 241 ms total is 161
  ms of wgpu/winit init before any pixel (O-13, startup), not decode.
- tall PNG 1342x11035 (twelve viewers): feh 159 -> 166 (+7); blik 353 -> 375 (+22); nsxiv
  140 -> 167 (+27); pqiv 166 -> 201 (+35); xnviewmp 191 -> 228 (+37); oculante 66 -> 118
  (+52); geeqie 386 -> 447 (+61); swayimg 243 -> 310 (+67); loupe 247 -> 352 (+105); qview
  57 -> 171 (+114); imv 65 -> 192 (+127); nomacs 75 -> 275 (+200). Two families: the viewers
  that decode BEFORE mapping carry the PNG cost in the map number - blik maps 192 ms later
  than on the JPEG, swayimg 130, nsxiv 52, feh 38 - and the ones that map first show it in
  the gap: imv +127, qView +114, Loupe +105 (also its fade), nomacs +200. So a libpng-class
  decode of this file is ~115-130 ms (imv, qView, swayimg). The earlier reading of this
  paragraph ("blik's image-rs png decode is ~190 ms, 1.5x") was WRONG and is superseded:
  blik's own `decode_ms` stamp (added 2026-09-01, journal 0024; headless `--selftest`,
  release build) decodes this PNG in 23 ms. blik's slow open on it is the 11035-pixel height
  exceeding the 8192 GPU texture limit: the UI thread downscales 14.8 MP
  (`image::imageops::resize`, Triangle) before the upload. The windowed `upload_ms` stamp
  will put a number on that in the next `--quick` run; v0.4.2 moves the downscale onto the
  worker (decode-to-fit).
- Limit: upload and layout share the gap, and the map-before-decode viewers hide decode
  entirely. blik now prints `decode_ms=` / `scale_ms=` / `upload_ms=` under `--verbose`
  (internal, blik only; bench.py records them as `blik_decode_ms` / `blik_upload_ms` rows -
  since 2026-09-01). A cross-viewer decode metric still needs a jump-to-uncached key (End to
  the last image of a folder larger than every prefetch window - oculante caches 30); still
  open.

## Charts
`bench/charts/`: `open_t_image.svg`, `open_t_map.svg`, `next_t_image.svg`, `idle_cpu.svg`,
`occluded_cpu.svg`, `idle_rss.svg`, `probe_delta_internal.svg` (grouped bars = median,
whisker = p95, N and invalid counts annotated). Proof screenshots of run 1 warm, downscaled:
`bench/charts/ proof-<viewer>.jpg` - look at them, they show what each viewer actually
painted (nomacs with its menu bar, feh with the X title bar, XnViewMP after its splash, pqiv
at its 80% window scaling, Geeqie fullscreen; pqiv's proof is its file-cold run 1, the warm
run 1 lost the Xwayland window race).

## Caveats (what is NOT equal - read before quoting a number)
- [probe] DP-1 probe delay (journal 0117, T-061): the time from blik's own first-frame stamp to the
  probe seeing it was 21.9-26.9 ms on 2026-10-09 and 26.9-35.7 ms on 2026-10-11 (DP-1
  only; headless 21-24.5). Most viewers' next image moved +2-9 ms with it. Do not compare
  DP-1 times across days to better than about 10 ms until T-061 finds the cause. Spike S16
  (journal 0119): not the desktop's open windows. Screen times fall into two groups one
  refresh (5.7 ms at 175 Hz) apart, and a median of 15 jumps between them when the share
  of the later group crosses half, on both rigs. Journal 0122: on DP-1 the drift is the
  probe's own capture time (each sample is a whole `grim` run; the longest of the last 50,
  `probe_period_max` in each row's note, was 12-14 ms on 2026-10-09 and 17-18 ms on
  2026-10-11 while viewers drew; headless 11-13 ms both days). Compare DP-1 times only
  between runs whose capture times match: `python -I bench/probetime.py CSV ...`.
- Xwayland: feh, nsxiv, pqiv and oculante 0.9.2 ran as X11 clients (oculante aborts on
  native Wayland here: `unknown opcode 0 for wl_shm`, winit 0.28; pqiv's GTK3 picked X11
  under this environment). Their map time includes Xwayland; a "window never mapped" race
  cost feh 4 warm + 2 cold runs, pqiv 3 + 3, nsxiv 0 + 3 (each is a `valid=no` row, the N in
  the tables says what is left). Since 2026-09-01 the driver aborts such a run as soon as
  the process is gone; these ones sat alive without a sway node, so they cost their full
  timeout. The cause (spike S15, journal 0112): the probe's screen copies running during the
  launch. With that load: 4 hangs in 124 launches; without it: 0 in 114. D-117 pauses the
  probe until the window maps. A headless 12-viewer batch then had 0 in 33 X11 launches
  (journal 0113).
- Layout: nomacs keeps its menu + status bar, XnViewMP its toolbar, feh its X title, pqiv
  scales the image to 80% of the window (its non-fullscreen default) - the probe region is
  inside the image either way, but the reference match (NCC) is low for them; the detector
  does not depend on it. Geeqie runs fullscreen (`-f`, image only) because its shipped
  layout puts the image in a side pane; qView runs with `windowresizemode=0` because it
  otherwise paints a window-sized surface top-left of the tiled window until a resize event.
  Both are documented start modes, not tuning.
- XnViewMP's number includes its splash screen (no off switch found); Loupe's includes its
  animated fade-in; both are how the user sees them.
- Prefetch policies differ and are NOT equalized: blik radius 3, swayimg preload 1, oculante
  cache 30, XnViewMP read-ahead 1, feh none, imv / nsxiv / pqiv / qView / Geeqie whatever
  they ship. `next-image` measures each viewer's own policy.
- Two image sets (a 16 MP JPEG at N=20; a tall PNG at N=10, warm only), one machine. N=3 for
  the CPU/RSS rows (pqiv N=1: its warm runs 1 and 3 lost the window race).
- Governor powersave; the 9950X3D is a fast desktop CPU - a slow laptop would spread these
  numbers, not compress them (R-7 in DESIGN.md is still open).
- The probe adds ~24 ms to everyone; a frame-exact wlr-screencopy probe is the upgrade if a
  metric ever drops under ~70 ms median.

## Per-viewer notes (flags and seeds used; full text in `bench/viewers.toml`)
- blik 0.4.1: `blik --verbose FILE`, default config (fit, name sort). Native Wayland, app_id
  `blik`.
- swayimg 5.5: `-e` Lua sets fit, text overlay off, decoration off,
  `imagelist.adjacent=true` (a single file argument is otherwise a one-image list). Native,
  no toolkit.
- oculante 0.9.2: `WINIT_UNIX_BACKEND=x11`; default config.json. Maintenance-mode winit
  0.28. From 2026-10-09 (0.9.6): native Wayland, no env. Its config.json, seeded under
  `XDG_DATA_HOME`, sets `fit_image_on_window_resize=true`. As shipped, it kept its first,
  pre-tiling fit, ~86 % big and ~250 px left of centre (D-121, journal 0113).
- nomacs 3.23.3: Qt6 native Wayland; seed conf skips the first-run dialogs, docks and update
  check.
- feh 3.12.3: `--scale-down -x -N -B black --sort filename --start-at FILE DIR`. X11 only.
- XnViewMP 1.11.5: private HOME with a seed `xnview.ini` (`startBrowser=false
  oneInstance=false updater=0 survey=0`, `[Viewer] fit=1`). Native Wayland (app_id `XnView`,
  bundled Qt 5.15). Next after the 7207x7002 SVG is not measured (`skip_next`, D-121): it
  drops a key pressed 1.5 s after the picture shows, while it still renders it.
- Loupe 50.0: GTK4 + glycin sandboxed decoders; launched from the CLI so the pid owns the
  window.
- imv 5.0.1: `imv -s shrink -n FILE DIR` (a single file argument is a one-image list; `-n`
  is what `imv-dir` does). Native Wayland, no toolkit; `]` = next.
- qView 7.1 (AUR): `qview FILE`; seed `qView.conf` with `windowresizemode=0` (see Caveats)
  and `firstlaunch=true` (qView's meaning: the welcome dialog was already shown). Qt6 native
  Wayland.
- Geeqie 3.1: `geeqie -f FILE` (fullscreen, image only; the shipped pane layout is not
  timed). GTK4.
- pqiv 2.13.3: `pqiv --browse --sort --hide-info-box FILE` (`--browse` loads the folder and
  starts at the file; the info box is its filename overlay). GTK3, ran under Xwayland here.
- nsxiv 34: `nsxiv -n INDEX DIR` (1-based index of the file in name order; a single file
  would be a one-image list). Xlib + Imlib2 under Xwayland.

## History of the field
2026-08-29: seven viewers (blik, swayimg, oculante, nomacs, feh, XnViewMP, Loupe) - tables
in `bench/results/2026-08-29-desktop.md`. imv, qView, Geeqie, pqiv and nsxiv were calibrated
the same day and NOT published: their next keys looked dead and their layouts defeated the
detector. 2026-09-01: the cause was the harness, not the viewers (single-file arguments gave
imv / pqiv / nsxiv a one-image list; Geeqie and qView needed an image-only start mode;
`bench/README.md` "Rig gotchas"), fixed in commit 3d73728, and all twelve ran in one
round-robin batch - the tables above.

## Reproduce
```
just bench            # prints the exact lines below
cargo build --release -p blik
python bench/bench.py --preflight
python bench/bench.py --calibrate
python bench/bench.py --runs 20 --cold --cold-runs 10 --next --idle --occluded
python bench/plot.py bench/results/<date>-<host>.csv --table bench/results/<date>-<host>.md
# the second set (bench/sets/pics2.toml)
python bench/bench.py --set pics2 --runs 10 --next
# regression preset, ~3 min (see below)
python bench/bench.py --quick
```

### Regression preset (`--quick`, since 2026-09-01, journal 0024)
The owner's rule for the perf work: optimize the core now, then let every later benchmark
slowdown name the feature that caused it. That only works if the check runs per FEATURE, not
per release, so `--quick` is the cheap form: blik + swayimg + qView (the fast native-Wayland
reference and the fastest opener), warm N=10, next-image + idle/RSS, its own
`<date>-<host>-quick.csv`, and the open / map / next / RSS tables plus blik's own
`--verbose` stamps (`t_app_new`, `decode_ms`, `scale_ms`, `upload_ms`) printed at the end.
About three minutes; run it before a feature is committed, paste the blik line into the commit
body. The published tables above come ONLY from the full batch at a release (EXCEPTION,
owner ruling 2026-09-01: v0.4.2 was tagged on the 48dd5ec quick column below - the
twelve-viewer tables stay 0.4.1 until the next release-time batch). Display-free check with
no bench at all: `./target/release/blik --selftest bench/scratch/img-g80-jpeg` (decode_ms
per image + RSS). v0.4.2 gates (ROADMAP): RSS under swayimg's 179 MB on this folder, next <=
45 ms, open not worse than 241 ms, pics2 open not worse than 375 ms, idle 0.0%.

Two quick runs, 2026-09-01 (`--quick --viewers blik`, binaries = commits 753caf4 and
48dd5ec, both still reporting 0.4.1; warm N=10 each; both appended to
`bench/results/2026-09-01-desktop-quick.csv` - the first ten `run` numbers per metric are
753caf4, the second ten 48dd5ec; the table bench.py prints pools them, the columns below are
split by hand). The owner ruled the other viewers keep the morning's full-batch rows, so
only blik was re-measured:

| metric | 0.4.1 (full batch, N=20) | 753caf4 (quick, N=10) | 48dd5ec (quick, N=10) | gate |
|---|---|---|---|---|
| open-to-pixels warm median / p95 | 241 / - | 246 / 264 | 245 / 274 | <= 241: INCONCLUSIVE (+4 ms, inside the spread) |
| window-mapped warm median / p95 | 161 | 180 / 192 | 180 / 207 | - |
| next-image warm median / p95 | 42 / - | 43 / 45 | 32 / 38 | <= 45: PASS (-24%) |
| resident memory after next | 469 | 290 | 253 | floor + budget: PASS (155 + ~96 fit copies, flat over 3 samples: 252.6 / 252.6 / 252.1) |
| idle CPU | 0.0% | 0.0% | 0.0% | 0.0%: PASS |
| stamps (ms) | - | t_app_new 130, t_first_frame 168, decode 75, scale 0, upload 9 | t_app_new 130, t_first_frame 167, decode 75, scale 0, upload 9 | - |

Reading: (1) next-image and idle hold. (2) open/map moved inside the run's own spread: the
ten runs are bimodal (map 144-148 in four runs, 180-192 in six; 0.4.1's N=20 median 161 sits
between the modes), and the open path changed only by the centre-full-first publish, so N=10
cannot call a +5 ms difference - the full batch decides. `t_app_new` = 130 ms under the
harness says eframe + wgpu device creation is more than half of the open time (v0.8 O-7/O-13
territory) - but the same binary launched by hand right after prints `t_app_new` = 41-47 ms;
the harness's idle gaps (a cold CPU on the `powersave` governor, the probe's 6 ms capture
loop) inflate every viewer's startup alike, an open item for the harness. (3) RSS: 469 ->
290 was the cache change, but 290 was still 110 MB over the gate. The smaps diagnostic (same
day, owner's go; `/proc/<pid>/smaps` on a tiny image and on this folder, after open and
after one and two next-image keys) split it:
- Toolkit floor 155 MB on a 64x64 PNG: 107 MB `Shared_Clean` = Mesa's RADV itself (`libLLVM`
  79 + `libgallium` 25, file-backed pages shared with every other Mesa process); wgpu +
  egui + eframe ~48. Excluding lavapipe (`VK_LOADER_DRIVERS_DISABLE=*lvp*`) changed nothing:
  the hardware ICD links the same libraries. Unavoidable below the toolkit (O-7).
- 2 x 60 MB full-size frames after open: `App::new` issued the first prefetch window BEFORE
  the first frame supplied the fit bound, so the centre and its neighbour were decoded full
  and the "no re-shrink" rule kept them. FIXED (commit below): a fit bound APPEARING dirties
  the window and the worker shrinks full entries to their fit copies from the cached frame
  (`shrink_to_fit`, a 6-8 ms scale, no re-decode); the App re-derives the read-ahead radius
  when the centre entry's size changes.
- 50-60 MB of glibc slack: once the dynamic mmap threshold rose past ~11 MB, freed fit
  copies stayed in the thread arenas (+20 MB per next-image even at `cache_mb = 32`). FIXED:
  `mallopt(M_MMAP_THRESHOLD, 1 MiB)` first thing in `main` (`pin_malloc_mmap_threshold`);
  every frame-sized buffer is its own mapping and `free` returns it. After both fixes (hand
  launches, 3 s settle): open 178 MB, after next-image 251 MB and flat from there with the
  default `cache_mb = 256` (radius 8 = ~96 MB of fit copies); `cache_mb = 32` reads 188 MB
  flat. The second quick run (48dd5ec column) confirms it under the harness: 253 MB, the
  three idle samples within 0.5 MB of each other. (4) next-image 43 -> 32 ms came free with
  the same fix: the neighbour is now a fit copy (1886x1416) instead of the full frame the
  first window used to decode, so the upload on the first next-image key is a quarter of the
  pixels; `open` did not move (245), as the centre is still published full first. Headless
  `--selftest` on the folder: 150 -> 107 MB. So RSS = 155 MB floor + the cache budget,
  exactly; the "under swayimg's 179 MB" gate was written for the cache alone and is RESTATED
  as: RSS = measured toolkit floor + `cache_mb`-bounded cache, zero slack, flat across
  navigation. Getting the whole process under 179 MB means `cache_mb <= 24` (one fit copy
  each side). OWNER RULING the same day: the 256 default stays; low-RAM machines lower
  `[perf] cache_mb` (32 -> 188 MB, caveats documented in the config template + README); the
  155 MB floor is O-7's problem (DESIGN O-14). Everything runs inside the repo: images from
  `bench/images/<set>/`, copies and private viewer configs under `bench/scratch/` (both
  gitignored). Hands off the keyboard and mouse for ~20 minutes; `bench/README.md` has the
  fairness and safety rules.

v0.6.0 quick run, 2026-10-06 (owner's run, `--quick`, release build of the tagged tree; load1
1.69 - the first try was refused by the load preflight at 2.19; warm N=10, all three
viewers; `bench/results/2026-10-06-desktop-quick.csv`):

| metric | blik 48dd5ec | blik 0.6.0 | swayimg 5.6 | qView 7.1 | gate |
|---|---|---|---|---|---|
| open-to-pixels warm median / p95 | 245 / 274 | 252 / 268 | 171 / 176 | 135 / 140 | <= 241: INCONCLUSIVE (+7 ms, inside the spread) |
| window-mapped warm median / p95 | 180 / 207 | 169 / 189 | 131 / 139 | 56 / 65 | - |
| next-image warm median / p95 | 32 / 38 | 34 / 37 | 48 / 58 | 46 / 53 | <= 45: PASS |
| resident memory after next (MB) | 253 | 213 | 188 | 414 | floor + budget: PASS; under swayimg: FAIL (O-14) |
| idle CPU | 0.0% | 0.0% | 0.0% | 0.0% | 0.0%: PASS |

Reading: the v0.5 / v0.6 features (tree panel, cull, rotate, crop) did not cost the hot
path: next-image holds, open and map stay inside the 0.4.2 spread, RSS fell 40 MB.
blik stamps (warm medians): t_app_new 134, t_first_frame 158, decode 78, upload 13 ms -
startup is still eframe + wgpu (T-016, O-7). Not measured: idle CPU with the tree panel
open (D-049's second sample; quick has no panel mode - T-022). Only one image set (16 MP
camera JPEG): the format and size matrix for the v1.0 run is T-022.

T-048 renderer run, 2026-10-08 (agent's run on the owner's go, release build of 36f6c7e, set
g80-jpeg, warm N=5, idle / zoom N=3; load1 3.2 at the start: the preflight load gate was
overridden on the owner's word - the build had just ended; 0 sandbox drift;
`bench/results/2026-10-08-desktop-t048.csv`, journal 0093). VRAM = the process's fdinfo, which
matched the card's sysfs delta in every run:

| metric (warm median) | Vulkan, big blocks (0.6.23) | Vulkan, small blocks (D-110 default) | Vulkan, RADV the only driver | GL |
|---|---|---|---|---|
| VRAM idle / after 10 zoom steps (MB) | 285 / 285 | 121 / 166 | 285 / 285 | 179 / 230 |
| t_app_new (ms) | 132 | 144 | 99 | 44 |
| window-mapped (ms) | 183 | 197 | 146 | 61 |
| open-to-pixels (ms) | 255 | 264 | 228 | 169 |
| next-image (ms) | 32 | 36 | 29 | 37 |
| zoom step, key to screen (ms) | 11.5 | 11.9 | 12.5 | 12.2 |
| idle / occluded CPU | 0.0 / 0.0 % | 0.0 / 0.0 % | 0.0 / 0.0 % | 0.0 / 0.0 % |
| resident memory idle (MB) | 188 | 188 | 182 | 218 |

Reading: the VRAM gap is wgpu's block size (small blocks beat GL too). Of GL's faster start,
about 33 ms is the Vulkan loader opening all 14 installed drivers; the rest is Vulkan device
setup. GL's window is 3440x1385 against 1416 (unexplained, as in S10; 2026-10-11: 1385 is
a window with sway's titlebar, journal 0114; from journal 0115 every DP-1 batch runs with
`default_border none`, D-122).

## Data
`bench/results/2026-09-01-desktop.csv` (2204 rows incl. the calibrate rows of the day's
harness work and the invalid runs, marked `valid=no`), `bench/results/2026-09-01-desktop.md`
(the tables above), `bench/results/2026-09-01-desktop-pics2.csv` + `.md` (the second set,
twelve viewers; the morning's seven-viewer pics2 run is kept as `-pics2-7viewers`),
`bench/results/2026-09-01-desktop-quick.csv` (the blik-only v0.4.2 candidate quick run,
commit 753caf4), `bench/charts/*.svg` and `proof-*.jpg`. Previous round:
`bench/results/2026-08-29-desktop.csv` / `.md` (seven viewers, commit 0b8bb9f). Harness:
commit 4315d80 (+ 0b37f3c `--set`, d91a27b in-repo sets and the chmod-free sandbox, 3d73728
the stall fixes and the five start modes). Results: the commit that added the 2026-09-01
files (`git log -- bench/results/2026-09-01-desktop.csv`).
