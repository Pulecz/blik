# S2 - decode + lazy-load: RESULTS

**Verdict: PENDING** (owner to run on real folders per CLAUDE.md execution model, then fill this in).

## Environment (fill)
- Machine / CPU:
- Disk (SSD/NVMe/HDD/network):
- Rust version:
- image crate version (from Cargo.lock):
- Date:

## Measurements (fill from the harness output)

Single typical JPEG:
| metric | cold | warm | budget | pass? |
|--------|------|------|--------|-------|
| open-to-pixels |  |  | < 100 ms warm |  |
| exif_orientation (value) |  |  | readable |  |

Folder (name / count):
| metric | value | budget | pass? |
|--------|-------|--------|-------|
| scan time |  | < 1 s @ ~10k |  |
| avg decode / image |  | < ~150 ms |  |
| sequential decode (N) |  | - |  |
| threaded prefetch (N) |  | < sequential |  |

Try more than one format if you have them (PNG, WebP, HEIF-not-yet, big JPEG) and note any that are slow
or fail.

## Decision (fill)
- Is "open-to-pixels" fast enough as-is, or does blik need: an embedded-thumbnail fast path, progressive
  decode, or a lower-res-first-then-full approach?
- Is a single read-ahead thread enough, or is a small decode thread-pool needed?
- Any formats decode too slowly and need a different backend?

## Follow-ups folded elsewhere (fill)
- DESIGN section 5 / open questions updated: ...
- Feeds S1 (the grid reuses this decode path) and O-4 (thumbnail cache): ...

## Notes / gotchas found (fill)
-
