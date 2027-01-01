# RESEARCH: leaner builds (T-025, measured before T-027)

Status: LIVING inventory (D-028; findings only - verdicts live in DESIGN.md). Last verified:
2026-10-07 on 43ea7be (blik 0.6.13). Changelog: 2026-10-07 written for T-025 (D-086: measure
before tiering); 2026-10-07 PROPOSED taken as D-087 (journal 0072); 2026-10-07 oxipng measured
(D-094, journal 0079).

The question (D-059, D-086): what does each piece of blik weigh, so the build tiers of T-027
gate only what is worth a cargo feature? Measured on the dev box (32 threads), `cargo build
--release` (thin LTO, as the package builds), binaries stripped like makepkg does.

## Method (reproducible)
- A scratch `git worktree` of the commit; each variant edits only that worktree's
  `Cargo.toml` files (and, for the no-AVIF variant, turns the AVIF encoder arm of
  `encode.rs` into "not compiled in"). Nothing from the experiments is committed.
- Size: `strip -o` the release binary, `stat -c %s`. Per crate: `nm -C --print-size
  --size-sort` on the unstripped binary, symbol sizes summed by the crate of the first
  `a::b` path that is not core / alloc / std (a cargo-bloat `--crates` stand-in; thin LTO
  inlines across crates, so the split is approximate).
- RSS: headless `blik --selftest DIR` on 12 generated 6 MP JPEGs (magick plasma), the
  line's `rss`. The windowed RSS floor (155 MB toolkit, BENCHMARKS / D3) is not changed by
  any variant below - the selftest shows the decode side.

## Findings
1. **The tiers D-059 imagined save almost nothing in size.** blik's own code
   (`blik_core` 575 KiB + `blik` 205 KiB of symbols) is under 3 % of the binary; the tree,
   edit, SVG glue and batch code inside it are a fraction of that. Gating them behind cargo
   features would add `cfg` noise for well under 1 MB.
2. **The pure-Rust build is the same size** (31,067,160 vs 31,067,608 bytes): libjpeg-turbo,
   libheif and libwebp are shared system libraries, linked, not compiled in. Its only gain
   is building on a system without them; RSS -6 MB (the libraries are not loaded).
3. **Two trims cost no feature at all** (-2.67 MB, -8.6 %):
   - `image` with only the formats blik opens or writes (jpeg, png, gif, webp, bmp, tiff,
     avif) instead of its defaults, which also pull exr (873 KiB), dds, hdr, ico, pnm, qoi,
     tga and farbfeld: -1.63 MB. `scan::IMG_EXTS` never lists those formats.
   - `resvg` without its `text` / `system-fonts` features: -1.05 MB (rustybuzz,
     ttf-parser, fontdb). blik never loads fonts into resvg (no `load_system_fonts`), so
     SVG text already renders as nothing; the output is unchanged.
4. **AVIF output is the one heavy optional piece**: the AVIF encoder (rav1e, av-scenechange,
   ravif and their helpers) = 3.43 MB (11 % of the binary). It is `blik convert --to avif` /
   the chooser's `a` only - AVIF VIEWING goes through libheif and stays.
5. **The rest is the toolkit and is not optional**: fast_image_resize 3.4 MB (SIMD paths per
   pixel type - the 17 ms fit scale, journal 0024), the wgpu stack (naga + wgpu-core +
   wgpu-hal) 3.4 MB, egui's own font stack (harfrust, skrifa, read-fonts, vello_cpu in
   epaint) ~1.6 MB, winit 0.8 MB.
6. **RSS does not move with any feature**: 153-154 MB headless for every variant (148 MB
   pure-Rust). The RSS levers stay S10 `--no-gpu` (T-019) and O-7, as T-025 expected.

| variant | stripped bytes | vs full | headless RSS |
|---|---|---|---|
| full (package: turbo + heif + libwebp) | 31,067,608 | - | 154 MB |
| pure-Rust (no C libraries) | 31,067,160 | 0 % | 148 MB |
| image formats trimmed | 29,438,264 | -5.2 % | 153 MB |
| resvg without text | 30,014,040 | -3.4 % | - |
| both trims | 28,393,096 | -8.6 % | 153 MB |
| both trims, no AVIF output | 24,965,984 | -19.6 % | 153 MB |

T-038 (2026-10-07, on 0.6.16 + `blik optimize`): package features 28,572,520 bytes; + oxipng
with its bundled C libdeflate 28,975,400 (+402,880, +1.4 %); + oxipng on the SYSTEM libdeflate
28,859,808 (+287,288, +1.0 %) - taken (D-094), so no C is compiled in the build.

Build time per variant (warm dependency cache, only the changed crates rebuilt): 27-45 s.

## PROPOSED (for the owner's T-027 ruling)
- Take the two free trims in the normal build (no tier, no feature lost): -2.7 MB.
- One cargo feature only: `avif-out` (rav1e), on in the package; off = `--to avif` says
  "not compiled in" like lossy WebP without libwebp: -3.4 MB more.
- Keep `pure-rust` as it is (`--no-default-features`, documented), for systems without the
  C libraries - not for size.
- Do NOT gate tree / edit / SVG / animation / batch: under 1 MB together, every `cfg` is a
  code path the tests must cover twice (D-060 matrix). D-059's core / standard / full split
  would then be: full = default; "minimal" = `--no-default-features` without `avif-out`.
