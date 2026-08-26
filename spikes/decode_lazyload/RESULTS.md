# S2 - decode + lazy-load: RESULTS

**Verdict: PARTIAL PASS** - trivially fast on small web screenshots; NOT yet decisive. Needs a rerun on
large images (full-size camera JPEGs 12-50MP, 4K PNGs) before S2 is called PASS. Does not block S1.

## Environment
- Machine / CPU: owner's dev box (Arch Linux). (fill CPU)
- Disk: (fill - SSD/NVMe)
- Rust: 1.98
- image crate: 0.25.10 (from Cargo.lock)
- Date: 2026-08-26

## Measurements

Run 1 - owner, `~/tmp/pics` (27 PNG, mostly ~460x480 web screenshots), default preload (8):
| metric | value | budget | pass? |
|--------|-------|--------|-------|
| scan (27 files) | 0.053 ms | < 1 s @ ~10k | yes (tiny set) |
| open-to-pixels (cold, 460x480 PNG) | 1.744 ms | < 100 ms warm | yes |
| avg decode / image | 6.075 ms | < ~150 ms | yes |
| sequential decode (8) | 48.599 ms | - | - |
| threaded prefetch (8) | 50.531 ms (first ready 2.135 ms) | < sequential-ish | ok (background thread keeps up) |
| exif orientation | None (screenshots carry none) | readable | n/a here |

Reading: for small PNGs everything is sub-10ms and the read-ahead thread trivially stays ahead of any
human browse cadence. This confirms the MECHANISM but not the hard case.

## Still needed (owner rerun)
Point the harness at REAL photo folders and record:
- Full-size camera JPEGs (12-50 MP) - the true open-to-pixels test. The harness now prints MP + MiB.
- Large 4K+ PNG screenshots.
- A folder large enough to matter for scan time (thousands of files).
Command: `./target/release/blik-spike-s2-decode-lazyload /path/to/big/photos 16` (run twice: cold, then warm).
Out of scope here (-> S3): animated GIF (this decodes frame 0 only), HEIF/AVIF (need extra backends).

## Decision (fill after the large-image run)
- Is open-to-pixels fast enough for big JPEGs, or does blik need an embedded-thumbnail fast path /
  progressive / low-res-first decode?
- Is one read-ahead thread enough, or a small decode pool?
- Any format too slow -> different backend?

## Follow-ups folded elsewhere
- Feeds S1 (the grid + viewer reuse this decode path) and O-4 (thumbnail cache).
- DESIGN section 5 "Open-to-pixels fast path" stays SPIKE(S2) until the large-image numbers land.

## Notes / gotchas found
- Runtime output uses the micro sign for microseconds (std Duration Debug); when copying values here,
  convert to ms/us to keep files ASCII (CLAUDE.md rule).
