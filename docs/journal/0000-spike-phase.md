# 0000 - spike-phase recap

- Date: (pending - written once blocking spikes S1-S5 pass)
- Commits / spikes: S1 GUI, S2 decode/lazy-load, S3 formats, S4 TUI, S5 scan/watch
- DESIGN refs: sections 4, 5, 6; decisions D-5, D-6

## What + why
STUB. This entry is written after the blocking spikes finish. It will summarize, per spike: the risk it
answered, the PASS/FAIL verdict, the key numbers, and the idioms/patterns it introduced that app code
will reuse (rewritten fresh - spike code is throwaway). It is the bridge from the design-program phase
to Phase 3 app code.

## Placeholder checklist (fill as spikes land)
- [ ] S1 GUI hot-path - toolkit chosen (D-5 resolved): ...
- [ ] S2 decode + lazy-load - open-to-pixels number vs budget: ...
- [ ] S3 format coverage - which of JPEG/PNG/GIF/WebP/AVIF/HEIF/SVG decode cleanly + cost: ...
- [ ] S4 TUI feasibility - D-6 resolved (shared core for TUI, or GUI-only): ...
- [ ] S5 scan + watch - big-folder scan time + incremental population: ...
