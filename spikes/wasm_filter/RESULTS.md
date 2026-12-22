# S19 - wasm_filter: RESULTS

**Verdict: PASS for wasmtime** (by the criterion written in RUN.md before the timed run): the 24 MP
blur under wasmtime takes 350 ms against 190 ms compiled into the program, **1.84x** with the
compile and both copies included (the bar was 3x). A host with the runtime linked starts no
slower: under 1 ms either way. **wasmi** passes the start bar but not the speed bar (19.7x).
All three outputs are byte for byte the same (checksum `4ec4dc67cc3e1f48`). Run 2026-10-11 by the
LLM, headless, bench_kit `cmdbench` n = 5 round-robin, timed mark held, box free (it waited for
the media library organizer's checks to end); `results/*.csv` with manifests.

## Numbers (medians, 6000 x 4000 RGBA = 96 MB)
| | native | wasmtime 49 | wasmi 2 |
|---|---|---|---|
| filter | 190 ms | 307 ms (1.62x) | 3728 ms (19.6x) |
| copy into the module / out | - | 7.2 / 5.0 ms | 8.6 / 5.0 ms |
| compile the module (23 KB) | - | 12.6 ms (Cranelift) | 0.2 ms |
| engine + instantiate | - | 0.1 + 0.04 ms | 0 + 0.2 ms |
| all of it | 190 ms | 350 ms (1.84x) | 3755 ms (19.7x) |
| process peak RSS | 186 MB | 286 MB | 281 MB |
| host binary, stripped | 0.38 MB without a runtime | +11.3 MB | +2.4 MB |
| start with no plugin (`noop`, 21 runs) | < 1 ms | < 1 ms | < 1 ms |

- **Memory:** the module's own linear memory holds the frame and the filter's scratch, which
  is why RSS is about 100 MB higher than native: the frame lives once in blik and once in the
  module while it runs.
- **Copies:** about 12 ms in and out for 96 MB, 3.4 % of wasmtime's total. A plugin that
  works on a fit-size copy (an 8 MP screen) would pay a third of that.
- **Start:** nothing is paid at start. The runtime is plain Rust inside the binary, unlike
  FFmpeg's 162 shared libraries in S17, and no engine exists until a plugin loads.

## What it means for blik (the owner rules; D-143 records it)
- WASM plugins are fast enough for pixel work with wasmtime. The cost is the binary: +11.3 MB
  on blik's ~45 MB, about a quarter. It is an optional cargo feature (D-128), so the `minimal`
  and `default` presets need not carry it.
- wasmi is light (+2.4 MB) but 20x slower; it would suit plugins that do little pixel work
  (metadata, a file rename rule), not filters.
- D-016 still holds: the runtime is post-1.0 unless the owner rules otherwise.

## O-9 draft: what a pixel plugin may call (host functions)
Exports the plugin provides:
- `alloc(len) -> ptr`;
- `process(ptr, w, h)` in place, or `process(src, w, h, dst) -> (w2, h2)` for a size change;
- `describe() -> ptr` naming its parameters (name, kind, range) for blik's settings.

Imports blik grants, and nothing else (no files, no network, no clock):
- `params_get(name) -> value`: the user's settings for this plugin;
- `log(ptr, len)`: a line to blik's `--verbose`;
- `progress(fraction)`: for a long filter, so the status line can show it and Esc can cancel
  (the host then stops the instance through wasmtime's epoch interruption).

Data in and out: the frame copied into the module's memory as RGBA8 (16-bit and float later),
the result copied back; metadata (EXIF, ICC) stays in blik, never shown to the plugin. A
plugin that writes a file goes through blik's own `fileops` (D-019: never overwrite), never on
its own.
