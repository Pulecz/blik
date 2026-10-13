# S20 - jxl_decoders: RESULTS

**Verdict: PASS for libjxl** (by the criterion in RUN.md, written before the timed run).
- **Speed:** libjxl through jpegxl-rs 0.16 decodes the median file of every group in about a
  tenth of jxl-oxide's time (0.09-0.11x; the bar was 0.7x).
- **Pixels:** within 1 level of jxl-oxide's on all 12 files, same size.

Run 2026-10-13 by the LLM, headless, 7 alternating rounds, plan mark held, box free. Raw
output: `results.txt`.

## Decode time (medians in ms; camera = median of the ten files' medians)
| files | jxl-oxide 0.12.6 | libjxl, resizable runner | libjxl, thread pool | ratio |
|---|---|---|---|---|
| 08-jxl.jxl (12 MP, from pixels) | 245.1 | 28.6 | 27.8 | 0.11x |
| 09-jxl-from-jpeg.jxl (12 MP, JPEG transcoded) | 242.0 | 25.7 | 25.6 | 0.11x |
| public-camera with `cjxl -d 1` (10 x 17.7 MP) | 362.5 | 34.8 | 33.3 | 0.09x |

The two runners are within 1-2 ms of each other on this 32-thread box. The resizable runner
(swayimg's choice) sizes its threads per picture, so it should matter more on small
pictures and small machines. That is UNVERIFIED here; the Toshiba could tell.

## Weight (clean release build of the spike, each variant in its own target dir)
| build | stripped binary | over none | clean build | runtime dependency |
|---|---|---|---|---|
| neither decoder | 348,248 B | - | 0.3 s | - |
| jxl-oxide only | 3,202,216 B | +2.85 MB | 5.6 s | none |
| libjxl only | 414,576 B | +0.07 MB | 3.8 s | libjxl.so.0.12, libjxl_threads, libjxl_cms |

The libjxl package (BSD-3-Clause, 6.78 MiB installed) is already required on this box by
ffmpeg, geeqie, glycin, imv, swayimg, gimp and others (`pacman -Qi libjxl`).

## Decision (the owner rules; a D-row records it)
RULED 2026-10-14: adopted (D-168, "adopt libjxl (recommended)"); built as T-105.

Proposal: blik's `jxl` feature switches from jxl-oxide to libjxl through jpegxl-rs:
- the system libjxl as a package dependency (PKGBUILD depends);
- the resizable runner;
- 8-bit RGBA output, as today.

Effects:
- the 12 MP open on DP-1 (289 ms, decode 195) should lose most of its decode;
- the binary shrinks by about 2.8 MB.

What would be given up: a pure-Rust JPEG XL decoder in the default build, so the minimal
build has no JPEG XL; and jxl-oxide's memory safety, against libjxl's C++ (the same trade
already made for libjpeg-turbo, libwebp and libheif).

## Gotchas
- jpegxl-rs's default `image` feature pulls the image crate; the spike turns it off
  (`default-features = false`).
- jpegxl-rs links the system libjxl through pkg-config; the `vendored` feature would build
  libjxl from source instead (not wanted: the package depends on the system library).

## Follow-ups folded elsewhere
- TASKS T-082: done; adopted D-168, built as T-105.
- spikes/README.md: the S20 row. Journal 0155.
