# S35 - jxl_module: RESULTS

Verdict: PASS

**Run:** 2026-11-24, desktop (this PC). testpc was held by another session (bench_kit hold
`an IRC summary bot` until 14:30); RUN.md allows this PC. The rig preflight was CHECK ok: load 4.52,
foreign busy cores 1.16 on the L3 of the pinned core (2), mostly two `a video analysis engine` encoders. Kernel
7.3.5, libjxl 0.13.0-1, jpegxl-rs 0.16.0 / jpegxl-sys 0.13.0 (blik-core's pins), release
builds. `run-timing.sh` holds points 3 and 4. Points 1 and 2 are the commands below.

## 1. No libjxl in the host; the same bytes (PASS)
- `readelf -d host` NEEDED: libgcc_s.so.1, libc.so.6, ld-linux-x86-64.so.2. No libjxl.
  The module's NEEDED: libjxl.so.0.13, libjxl_threads.so.0.13, libgcc_s.so.1, libc.so.6.
- The host decoded the 8 T-105 fixtures (crates/blik-core/testdata/*.jxl) through the
  module. All 16 outputs (8 RGBA buffers, 8 ICC profiles) are byte-equal (`cmp`) to the
  linked build's. jxl-big-solid's 4096 x 4096 is 67,108,864 bytes.
- The panic probe (a magic input that panics inside `decode`) returned rc 2 with "panic in
  the module: s35: the panic probe", and the host went on. Rust's default panic hook still
  printed its own two lines to stderr.

## 2. libjxl hidden, the module missing, another ABI (PASS)
`patchelf --replace-needed` gave a copy of the module that needs libjxl.so.0.99 and
libjxl_threads.so.0.99. That is the 2026-11-20 case: a soname the system no longer has.
- **libjxl hidden:** "JPEG XL paused: libjxl.so.0.99: cannot open shared object file: No
  such file or directory (a blik rebuild brings it back)". Each JPEG XL then prints
  `paused`, exit 0.
- **The module missing:** the same line naming the module's path, exit 0.
- **Another ABI** (`S35_ABI=2`): "the module speaks another ABI than 2", exit 0.
- **No JPEG XL given:** the module is never opened, so a missing one says nothing.

## 3. Decode time through the module (PASS)
The median of 20 runs on core 2 (`taskset -c 2`), in two rounds, host then linked each
round, in microseconds (round 1 / round 2). Two larger files were made on the run from
bench/images/public-camera/cc0-camera-01.jpg (CC0, 4864 x 3648) by cjxl 0.13: the JPEG's
lossless transcode (6.1 MB) and a VarDCT `-d 1` encode (1.6 MB).

| file | host (module) | linked | largest difference |
|---|---|---|---|
| cam-d1 4864x3648 | 174,929 / 175,575 | 178,823 / 174,979 | 2.2 % (round 1) |
| cam-jpeg-transcode 4864x3648 | 180,159 / 182,113 | 183,874 / 181,351 | 2.0 % (round 1) |
| jxl-big-solid 4096x4096 | 1,143,269 / 1,140,518 | 1,132,940 / 1,143,503 | 0.9 % |
| the 7 small fixtures (16x12 .. 32x24) | 96 .. 175 | 95 .. 176 | at most 2 us |

Every file is inside the bar of 3 % or 1 ms, whichever is larger. The two builds swap the
lead between rounds: for cam-d1, the host is 2.2 % faster in round 1 and 0.3 % slower in
round 2. So the differences are noise, not the boundary's cost. A call through the vtable is
one indirect call per picture.

## 4. Size and start (recorded, not judged)
- Sizes: libjxlmod.so 445,080 bytes, host 487,584, linked 502,928 (release, not stripped).
- Start, a `--none` path that returns at once, 300 starts each, alternating: host 509 / 514
  us, linked 1,442 / 1,365 us. With libjxl linked, the loader maps and relocates libjxl and
  its dependencies at every start, about 0.9 ms. A host whose module is never opened pays
  none of it.

## What T-347 takes (patterns and numbers, no code)
- The shape held as DESIGN 37.1 says:
  - one exported `blik_jxl_vtable(abi)`, `repr(C)` structs;
  - each buffer handed out as pointer + length + capacity and given back through the
    module's `free`, so no allocation crosses allocators;
  - `catch_unwind` in every entry point;
  - `RTLD_NOW | RTLD_LOCAL`, the handle never closed.
- The module's own panic hook prints to stderr before the catch. blik's module should set a
  quiet hook, or route the message through blik's log.
- The paused line comes straight from `dlerror()`, which names the missing soname
  (libjxl.so.0.99). DESIGN 37's line can quote it as it is.
- **`--version`:** DESIGN 37.1 wants `jxl-paused` among `--version`'s feature words, and
  also says `--version` pays nothing. Opening the module costs about 0.9 ms (point 4). So
  `--version` may open it to report the word, and everything else opens it at the first JPEG
  XL. This is T-347's call, at 0.9 ms.
- A Rust cdylib carries its own copy of std (445 KB with jpegxl-rs). Nothing showed in the
  decode times.
- The profile must keep `panic = "unwind"` (today's default) for the module's
  `catch_unwind` to work.
