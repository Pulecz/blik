# RESEARCH: batch uses (T-006 sweep + ranked cut list)

Status: LIVING inventory (D-028; findings only - verdicts live in DESIGN.md). Last verified:
2026-10-07. Changelog: 2026-10-07 written for T-006 (D-054, D-055); 2026-10-07 owner ruling
added (D-064..D-068) - the PROPOSED lines below are superseded where the ruling differs.
2026-10-07 uses 1, 2, 9, 10 built (blik: HAVE lines, journal 0050). 2026-10-07 why blik's
WebP was big (use 19); lossy WebP built (journal 0054); uses 4 + 5 built (journal 0055);
uses 6 + 7 built (journal 0056); 2026-10-07 use 22 built (recompress + JPEG XL view,
journal 0084); 2026-10-07 use 17 built (`--srgb`, S13, journal 0087);
use 3 measured by spike S12 (journal 0057);
uses 3 + 8 built (journal 0058); XMP carry (journal 0066);
uses 11 + 12 built (journal 0067);
use 14 built (journal 0077);
uses 13 + 21 built as `blik optimize` (journal 0079);
uses 15 + 18 built as `blik pack` (journal 0080);
use 16 built as `blik sheet` (journal 0081); 2026-10-11 the licence filter (point 5)
updated for GPL-3.0-or-later (D-129); 2026-11-10 use 14 in the viewer: alt+d keeps the
sharpest of each near group (T-101, journal 0277); 2026-11-10 use 4's tokens (T-094,
journal 0278).

The owner picked nearly every batch use offered (journal 0042) and asked to "implement only
the truly useful". This file looks at each use: how the established tools do it, what blik
would build it from, what it costs, and one PROPOSED line. The owner rules the cut list into
DESIGN; nothing here is a decision.

## Method and sources
- What blik already links: `cargo tree -p blik-core` and the crate sources in
  `~/.cargo/registry` (turbojpeg 1.5.1, image 0.25.10, kamadak-exif 0.5.5, fast_image_resize
  6.1.0), read 2026-10-07.
- Candidate crates: `cargo info <crate>` against crates.io, 2026-10-07 (version, license,
  minimum Rust, features). Toolchain here: rustc 1.99.0, so every minimum Rust version below
  fits.
- Tool practice: the installed tools' own manuals and help - `man jpegtran` (libjpeg-turbo
  3.2.0), `man exiftool` (13.55), `magick -help` / `magick -list format` (ImageMagick
  7.1.2.32) and `/usr/share/doc/ImageMagick-7/www/defines/index.html`, `vipsthumbnail
  --help`, `vips jpegsave`, `vips jpegload` (libvips 8.18.7).
- Web, cited where used: jpegli
  (https://opensource.googleblog.com/2024/04/introducing-jpegli-new-jpeg-coding-library.html),
  JPEG XL JPEG recompression (https://jpegxl.info/why-jxl.html), CBZ
  (https://web.archive.org/web/20220409114530/https://en.wikipedia.org/wiki/Comic_book_archive).
- Anything without one of these sources is marked UNVERIFIED. No sizes or timings were
  measured for this sweep; every build-size or speed remark is UNVERIFIED until a spike.

## Cross-cutting findings
1. **Two families, one rule that does not fit both.** D-054 says a batch needs `-o DIR` and
   never touches its sources. That fits the PRODUCE uses (shrink, convert, strip, ...: new
   files from old). It does not fit the ORGANIZE uses (rename by date, date folders, fix
   extensions, RAW+JPEG split): their whole point is to move or rename the sources. exiftool
   does both in place and offers copy as an option (`-o .` "Same effect as above except
   files are copied instead of moved", `man exiftool`, examples section). The owner needs to
   rule how organize commands behave - see "Questions for the owner".
2. **An AVIF encoder is already compiled into blik and unused.** `image` 0.25's default
   `avif` feature is the ravif / rav1e ENCODER (`image-0.25.10/Cargo.toml`: `avif =
   ["dep:ravif", "dep:rgb"]`; decoding is the separate `avif-native` feature). `cargo tree
   -i rav1e` shows rav1e 0.8.1 <- ravif 0.13.0 <- image <- blik-core. `grep` over crates/
   finds no AVIF encoder use in blik (PNG is written via `image::ImageFormat::Png`,
   `edit.rs:312`). So AVIF output costs no new dependency - and if no use keeps it, T-025
   (leaner build) can drop it by narrowing `image`'s features. The 32.6 MB release binary
   (local `target/release/blik`, 2026-10-07) is not broken down by crate; how much rav1e
   weighs is UNVERIFIED.
3. **The turbojpeg crate already exposes lossless optimize and metadata strip.**
   `turbojpeg::Transform` has `optimize` (TJXOPT_OPTIMIZE, "improve compression slightly
   (generally 5% or less)"), `progressive` (TJXOPT_PROGRESSIVE) and `copy_none`
   (TJXOPT_COPYNONE: "Do not copy any extra markers (including EXIF and ICC profile
   data)") - `turbojpeg-1.5.1/src/transform.rs:60-115`. blik links it today for rotate /
   flip / crop (feature `turbo`).
4. **Metadata defaults are a data-safety trap.** `jpegtran`'s default is `-copy comments`,
   which drops EXIF ("The default behavior is -copy comments", `man jpegtran`). A
   lossless-optimize pass built on jpegtran defaults would silently strip capture dates and
   orientation. turbojpeg's `copy_none` is all-or-nothing and also drops the ICC profile,
   which shifts colours on wide-gamut photos (UNVERIFIED for the owner's cameras). A strip
   that keeps ICC needs a marker filter of our own (or img-parts), not `copy_none`.
5. **Licence filter.** blik was MIT OR Apache-2.0 when this was written; it is
   GPL-3.0-or-later since 2026-10-11 (D-129). Two of the best encoders are copyleft as Rust
   crates: jpegli-rs 0.12.0 is AGPL-3.0-or-later and jpegxl-rs 0.16.0 (libjxl bindings) is
   GPL-3.0-or-later (`cargo info`). jpegxl-rs now fits blik's licence; jpegli-rs (AGPL)
   still would change it. D-014's long tail - an argv shell-out to an installed tool -
   is the clean route for them (libjxl 0.12.0 with `cjxl` is installed here).
6. **C libraries by build.** Already linked: libjpeg-turbo (`turbo`), libheif (`heif`). New
   C code would come from: oxipng (non-optional libdeflater -> libdeflate-sys, compiled from
   bundled C unless `system-libdeflate`), the `webp` crate (libwebp; bundled vs system
   UNVERIFIED), mozjpeg 0.10.13 (mozjpeg-sys, IJG licence, bundled C + nasm), lcms2 6.1.1
   (system lcms2). Pure Rust alternatives exist for colour (moxcms 0.9.1, qcms 0.3.0), zip
   (zip 8.6.0 stable; 9.0.0-pre3 is a pre-release), PDF (lopdf 0.45.0, printpdf 0.12.8),
   metadata containers (img-parts 0.4.0), hashing (image_hasher 3.1.1). Under D-059 a use
   that needs a new C library belongs in the full tier, and the pure-Rust switch must turn
   it off with a clear "not compiled in" refusal (like `heif`).

## Ranking criteria
In order: (1) value for the owner's workflow (cull, organize, share photos); (2) reuse of
what blik-core already has (decoders, `fast_image_resize`, turbojpeg, kamadak-exif,
`fileops::unique_dest`, companions); (3) dependency cost (none < pure Rust crate < C library
< copyleft); (4) fit with D-003 / D-055 (structural and organizing, never pixel editing).

## Ranked cut list
Family: P = produce (needs `-o DIR`, sources untouched), O = organize (moves / renames
sources), R = read-only report. Tier per D-059. Spike = a correctness question that needs a
PASS spike before tier 3 code.

| # | use | fam | builds on / new dependency | tier | PROPOSED | spike |
|---|-----|-----|----------------------------|------|----------|-------|
| 1 | shrink for web | P | fast_image_resize + turbojpeg; none new | standard | v0.7.0 (T-002) | n |
| 2 | format convert | P | image encoders + turbojpeg; AVIF via the linked ravif | standard | v0.7.0 (T-003) | n |
| 3 | integrity check | R | blik decoders; none new | core | v0.7.0 | y |
| 4 | rename by capture date | O | kamadak-exif + unique_dest; none new | standard | v0.7.0 | n |
| 5 | sort into date folders | O | same as 4 | standard | v0.7.0 | n |
| 6 | strip metadata | P | own JPEG marker filter or img-parts (pure Rust); png | standard | v0.7.0 | n |
| 7 | auto-orient lossless | P | write_transform (turbojpeg); none new | standard | v0.7.0 | n |
| 8 | folder stats | R | scan + kamadak-exif; none new | core | v0.7.0 | n |
| 9 | size-budget encode | P | flag on 1: search turbojpeg quality | standard | v0.7.0 (flag of 1) | n |
| 10 | fit / crop to aspect | P | crop + resize ops; none new | standard | v0.7.0 (mode of 1) | n |
| 11 | fix wrong extensions | O | magic-byte sniff (decode.rs); none new | core | later | n |
| 12 | RAW+JPEG pair split | O | companion RAW list; none new | core | later | n |
| 13 | lossless JPEG optimize | P | turbojpeg optimize / progressive | standard | later | n |
| 14 | duplicate finder (new idea) | R | exact: size + hash; similar: image_hasher | full | later, with S11 | y |
| 15 | pack to CBZ | P | zip 8.6 (stored entries) | full | later | n |
| 16 | contact sheet | P | thumbs + a font rasterizer (ab_glyph) | full | later | n |
| 17 | to sRGB | P | moxcms (pure Rust) or lcms2 (C) | full | later, with v0.9 colour | y |
| 18 | pack to PDF | P | lopdf (JPEG pages pass through) | full | later | n |
| 19 | lossy WebP output | P | webp crate (libwebp, C) | full | extra | n |
| 20 | animated GIF -> WebP / AVIF | P | libwebp animation encoder (C) | full | out | n |
| 21 | PNG / screenshot squeeze | P | oxipng (bundled C libdeflate) | - | out (shell-out hook) | n |
| 22 | archive recompress | P | jpegli (AGPL) / JPEG XL (GPL crate) | - | out (shell-out hook) | n |

## Per use

### 1. Shrink for the web
Practice: `vipsthumbnail -s SIZE` shrinks to a box ("shrink to SIZE or to WIDTHxHEIGHT");
ImageMagick `-resize` with `-quality`; both strip metadata on request (vips `keep`,
ImageMagick `-strip`). blik: decode (EXIF orientation applied, `exif::apply_orientation`),
`fast_image_resize` (already in core; 17 ms vs 92 ms on 16 MP, journal 0024), encode JPEG
with `turbojpeg::Compressor` (quality + optimize, `compress.rs:143`). Output in `-o DIR`,
orientation baked in, the EXIF orientation reset. This is T-002's core op, so the GUI key
and the CLI share it (D-054). Open: keep or drop metadata by default (privacy vs dates) - an
owner question. PROPOSED: v0.7.0, spike n.

blik: HAVE as `blik shrink` (0.6.5, journal 0050); the GUI key is the next slice.

### 2. Format convert
Practice: `magick in.png out.jpg`, `vips copy in.png out.webp`. blik has encoders for JPEG
(turbojpeg), PNG (`png` / `image`), WebP LOSSLESS only (`image-webp`; image's own doc: "If
you need lossy encoding, you'll have to use libwebp", `image-0.25.10/src/codecs/webp/
encoder.rs:14`), AVIF (ravif, finding 2), TIFF, QOI. Lossy WebP is use 19. Animated inputs:
first frame only, or refuse - UNVERIFIED which the owner wants. Collisions ` (n)` (D-019,
`fileops::unique_dest`). T-003. PROPOSED: v0.7.0 with targets jpeg / png / webp (lossless) /
avif, spike n.

blik: HAVE as `blik convert` (0.6.5, journal 0050) - jpeg / png / webp lossless / avif; the
GUI key is the next slice.

### 3. Integrity check (`blik check DIR`)
Practice: `magick identify -regard-warnings` ("pay attention to warning messages"); libvips
`fail-on` level on load (`vips jpegload`). Truncated JPEGs often decode with only a WARNING
in libjpeg-turbo, so a plain "did decode return Ok" check misses them (UNVERIFIED for blik's
decoders - zune-jpeg and image may pad silently). blik: run every file through
`decode::decode`, count ok / damaged / unsupported, print aggregates and the damaged paths.
Read-only. Needs a spike: build truncated / bit-flipped fixtures and see which decoder
reports what. Value: catches card-copy damage before culling. PROPOSED: v0.7.0, spike y
(decoder strictness).

Measured (S12, journal 0057): zune-jpeg (blik's view decoder) pads every truncated JPEG
silently; libjpeg-turbo reports truncations and a zeroed sector; PNG CRCs catch everything;
a zeroed sector inside WebP / AVIF / HEIC data is invisible to every decoder (no checksum).

blik: HAVE as `blik check` (0.6.10, journal 0058) - with the WebP / AVIF / HEIC limit
stated.

### 4. Rename by capture date
Practice: `exiftool '-FileName<CreateDate' -d %Y%m%d_%H%M%S%%-c.%%e dir` ("adding a copy
number ... if the file already exists"). blik: kamadak-exif is linked (today only
Orientation is read, `exif.rs:14`); add DateTimeOriginal with fallbacks (CreateDate, then
none -> skip and report; file mtime as fallback is an owner question). Pattern
`%Y%m%d_%H%M%S` default, collisions ` (n)` (D-019), companions renamed with their image
(D-056 list). In scope by D-055. Family O - see the questions. PROPOSED: v0.7.0, spike n.

### 5. Sort into date folders
Practice: `exiftool '-Directory<DateTimeOriginal' -d %Y/%m/%d dir`, copy with `-o .`. blik:
same date reading as 4, `fileops::move_into` / `copy_into` (never overwrite, companions
travel). Value: prepares cull targets (D-055). PROPOSED: v0.7.0 with 4 (one date module),
spike n.

blik: HAVE as `blik rename` (0.6.8, journal 0055) - `{date}_{name}`, dry run, undo log; the
`{make}` `{model}` `{lens}` `{n}` `{genre}` tokens (T-094, journal 0278).

### 6. Strip metadata
Practice: `exiftool -all= file` (with `-tagsFromFile` to keep chosen tags); ImageMagick
`-strip` ("strip image of all profiles and comments" - it re-encodes); `jpegtran -copy none`
/ `-copy icc` (lossless). blik: JPEG losslessly by dropping APPn / COM segments except ICC
(APP2 `ICC_PROFILE`) and optionally orientation - a small marker walker (no decode, no
re-encode) or img-parts 0.4.0 (MIT / Apache, pure Rust); PNG by dropping tEXt / iTXt / zTXt
/ eXIf chunks. Not `turbojpeg copy_none` (finding 4). Value: privacy (GPS) before sharing.
PROPOSED: v0.7.0, keeps ICC by default, spike n.

blik: HAVE as `blik strip` (0.6.9, journal 0056) - all but ICC, or `--gps-only`; JPEG /
PNG / WebP without re-encode.

blik: HAVE as `blik datefolders` (0.6.8, journal 0055) - `%Y/%Y-%m-%d`, `--to ROOT`.

### 7. Auto-orient losslessly
Practice: `exiftran -a`, `jhead -autorot` (UNVERIFIED: not installed here), `magick
-auto-orient` (re-encodes). blik: exactly `edit::write_transform` with the view rotation at
zero - already lossless for MCU-aligned JPEGs with the D-038 fallback (warn, re-encode on a
second press; a batch needs its own rule - T-005 researches that for marks, D-043). Batch
form writes into `-o DIR`. Value: low-medium (most viewers honour the tag) but nearly free.
PROPOSED: v0.7.0, spike n.

blik: HAVE as `blik orient` (0.6.9, journal 0056) - JPEG lossless, unaligned skipped unless
`--allow-lossy`, PNG re-encoded, others skipped.

### 8. Folder stats
Practice: none standard; `exiftool -csv` piped to a spreadsheet. blik: count by format,
total size, pixel-size range, capture-date range, camera models, files without dates.
Read-only, aggregate output. Value: a quick look before culling a card dump. PROPOSED:
v0.7.0, spike n.

blik: HAVE as `blik stats` (0.6.10, journal 0058) - plus photos per day, lenses, exposure.

### 9. Size-budget encode
Practice: ImageMagick `-define jpeg:extent=400KB` ("search for the highest compression
quality level that results in an output file that does not exceed the value", defines page).
blik: binary search over turbojpeg quality on the already-resized buffer (about 7 encodes,
UNVERIFIED cost). Value: upload forms with size limits. PROPOSED: v0.7.0 as a `--max-size`
flag of 1, not its own command, spike n.

blik: HAVE as `blik shrink --max-size` (0.6.5, journal 0050).

### 10. Fit / crop to aspect
Practice: `vipsthumbnail --smartcrop` ("shrink and crop to fill SIZE"); ImageMagick `-resize
WxH^ -gravity center -extent WxH`. blik: centre crop then resize, reusing 1. Smart
(attention) crop is pixel analysis - out. PROPOSED: v0.7.0 as a `--fill WxH` mode of 1
(centre only), spike n.

blik: HAVE as `blik shrink --fill WxH` (0.6.5, journal 0050).

### 11. Fix wrong extensions
Practice: `exiftool '-FileName<%f.$FileTypeExtension'` (UNVERIFIED exact spelling). blik:
the magic-byte sniff already exists (`decode.rs:49`, `with_guessed_format`); rename to the
right extension, ` (n)` on collision. Value: low; blik already opens mislabelled files.
PROPOSED: later, spike n.

blik: HAVE as `blik fixext` (0.6.13, journal 0067).

### 12. RAW+JPEG pair split
Practice: photo-manager imports; no standard CLI. blik: the RAW extensions are already the
companion list (`fileops.rs:256`); move every RAW whose JPEG twin exists into `RAW/`. Value:
depends on whether the owner shoots RAW+JPEG - unknown. PROPOSED: later, spike n.

blik: HAVE as `blik rawsplit` (0.6.13, journal 0067) - paired RAWs only, lone RAWs stay.

### 13. Lossless JPEG optimize
Practice: `jpegtran -optimize -progressive -copy all` (`man jpegtran`; NOTE the default
`-copy comments` drops EXIF, finding 4). blik: `turbojpeg::Transform` `optimize` /
`progressive` with all markers copied. Gain "generally 5% or less" for optimize (turbojpeg
doc); progressive gain UNVERIFIED. Value: low. PROPOSED: later, spike n.
blik: HAVE as `blik optimize` (0.6.17, journal 0079, D-094; markers copied, `--progressive`).

### 14. Duplicate finder (new idea)
Practice: czkawka / dupeGuru (UNVERIFIED versions; not installed). blik: exact duplicates by
size then a hash (cheap, no new dependency beyond a hasher); near-duplicates by perceptual
hash (image_hasher 3.1.1, MIT / Apache, pure Rust). Overlaps spike S11 (burst grouping,
T-026), which needs the same "how similar" threshold. Value: high for culling card dumps and
old backups. PROPOSED: later, decided together with S11, spike y.
blik: HAVE as `blik dupes` (0.6.16, journal 0077, D-092): SipHash + byte compare for exact,
an own 64-bit dHash (S11, D-090) for near - no image_hasher dependency.
In the viewer alt+d marks each near group's copies but the sharpest (T-101, D-271, journal 0277).

### 15. Pack to CBZ
Practice: a ZIP of page images in reading order, zero-padded names, `ComicInfo.xml` optional
(Wikipedia, Comic book archive). blik: zip 8.6.0 (MIT, pure Rust) with STORED entries
(images do not deflate further); natural sort order exists (`scan::natural_path_cmp`).
Value: only if the owner makes comic or scan archives - RESEARCH_mcomix / RESEARCH_YACReader
show comics reading was studied. PROPOSED: later, spike n.
blik: HAVE as `blik pack --cbz` (0.6.17, journal 0080, D-095) - an own stored-ZIP writer, no zip
crate.

### 16. Contact sheet
Practice: `magick montage -tile -geometry -label`. blik: thumbnails exist (`thumbs.rs`), a
grid compose is easy; LABELS need a font and a rasterizer in blik-core (ab_glyph 0.2.32,
Apache-2.0, plus a bundled font). The egui fonts live in the front-end (epaint uses skrifa,
`cargo tree`), not reusable from blik-core as-is. PROPOSED: later, spike n.
blik: HAVE as `blik sheet` (0.6.18, journal 0081, D-097) - reusing them after all: epaint_default_fonts'
Ubuntu Light, skrifa outlines, tiny-skia fill (all already compiled in), no ab_glyph.

### 17. Convert to sRGB
Practice: `vipsthumbnail --output-profile` / `--intent`; ImageMagick `-profile sRGB.icc`.
blik: read the embedded ICC, transform with moxcms 0.9.1 (BSD-3 / Apache, pure Rust) or
lcms2 6.1.1 (system lcms2 2.19.1 is installed). Correctness needs a spike (profile variants,
gamut mapping intent). Same machinery as colour-managed viewing (RESEARCH_Emulsion proposes
v0.9 colour management). PROPOSED: later, with v0.9 colour, spike y.
Superseded by S13 (PASS) and D-105: blik: HAVE as `--srgb` on shrink / convert (moxcms 0.8.1,
already in the tree, floating point, relative colorimetric; journal 0087). Colour-managed
VIEWING is still v0.9.

### 18. Pack to PDF
Practice: `magick *.jpg out.pdf` (re-encodes by default, UNVERIFIED), img2pdf (lossless JPEG
pass-through; UNVERIFIED, not installed). blik: lopdf 0.45.0 (MIT) with JPEG bytes as
DCTDecode streams (no re-encode), other formats via Flate. Value: low-medium (sending
scans). PROPOSED: later, spike n.
blik: HAVE as `blik pack --pdf` (0.6.17, journal 0080, D-095) - an own image-PDF writer (JPEG
as DCTDecode, EXIF orientation as /Rotate), no lopdf.

### 19. Lossy WebP output
Practice: `cwebp -q`, `vips copy x.jpg y.webp[Q=80]`. blik: the `webp` crate 0.3.1 (MIT /
Apache) over libwebp (C; system libwebp 1.6.0 is installed; whether the crate bundles or
links it is UNVERIFIED). Value: AVIF (use 2) already covers "smaller than JPEG" without a
new C library. PROPOSED: extra (full tier, O-15), spike n.

Owner finding (2026-10-07, H-13): the WebP blik exported from their photos was far larger
than the JPEG. Cause: blik's webp is LOSSLESS (`image-webp` has no lossy encoder, finding 2
/ use 2), and lossless coding keeps every pixel of a photo's noise. Measured on one
synthetic 2048x1536 photo-like JPEG (ImageMagick plasma, 425 KB at q85; scratchpad, not the
owner's files): blik lossless webp 3,642 KB (8.6x the JPEG), blik PNG 3,998 KB, blik AVIF
q70 120 KB; ImageMagick's libwebp LOSSY webp at q75 / 80 / 85: 120 / 175 / 240 KB. The
quality scales of the formats are not the same scale, so this ranks modes, not formats at
equal quality.

What the literature says at EQUAL quality: Google's own study puts lossy WebP 25-34% smaller
than JPEG at the same SSIM (https://developers.google.com/speed/webp/docs/webp_study) -
against baseline libjpeg. An independent SSIM-matched test
(https://siipo.la/blog/is-webp-really-better-than-jpeg) found, averaged over sizes, MozJPEG
9%, WebP 6% and AVIF 30% smaller than cjpeg; WebP beat MozJPEG only at 500 px and was equal
or worse at 1000-1500 px. blik's JPEG is libjpeg-turbo with optimized Huffman tables,
between cjpeg and MozJPEG (UNVERIFIED where exactly). So for photos: AVIF is the format that
really is smaller (blik has it); lossy WebP is about JPEG's size at web resolutions and wins
mostly on small images and compatibility with tools that lack AVIF; lossless WebP is for
screenshots and graphics (where it beats PNG), never photos. blik: HAVE (0.6.7, journal
0054): lossy by default through the system libwebp, 164 KB on the same synthetic image
(ImageMagick q80: 175 KB), `--lossless` / chooser `W` for lossless. PROPOSED (2026-10-07,
owner pulled lossy WebP forward, T-039 next): webp = LOSSY by default (libwebp, quality ~80,
metadata in the RIFF container), lossless only on request; the pure-Rust build keeps
lossless and says so.

### 20. Animated GIF -> WebP / AVIF
Practice: `gif2webp`, `magick in.gif out.webp`. blik: needs libwebp's animation encoder (C,
`webp-animation` 0.10.0) - ravif has no animation support (UNVERIFIED). Value: low for a
photo workflow. PROPOSED: out (an installed `gif2webp` covers it), spike n.

### 21. PNG / screenshot squeeze
Practice: `oxipng -o 4`. blik: the oxipng crate 10.2.1 (MIT) pulls libdeflate as bundled C
plus its own CLI deps by default (`binary`, `parallel`, `zopfli`). The owner has the oxipng
binary installed (10.2.1). Value: real for screenshots, but the binary does it with no blik
code. PROPOSED: out as native code; an argv shell-out hook (D-014) later, spike n.
Superseded by D-068 (native oxipng) and D-094: blik: HAVE as `blik optimize` for PNG (oxipng
without its CLI deps, on the SYSTEM libdeflate, +0.29 MB; journal 0079).

### 22. Archive recompress
Practice: jpegli re-encode ("35% compression ratio improvement at high quality", Google
blog) - still a lossy generation; JPEG XL lossless JPEG recompression, about 20% smaller and
restorable byte for byte (`cjxl --lossless_jpeg=1`, jpegxl.info). blik: both Rust routes are
copyleft (finding 5); a JXL archive is also not a JPEG any more. Value: storage on archives
only. PROPOSED: out as native code; a shell-out hook to `cjxl` later, spike n.
Superseded by D-068 and D-100: blik: HAVE as `blik recompress` (cjxl hook, checked by a
byte-exact restore) and `--restore` (jxl-oxide, no tool); .jxl files open (journal 0084).

## Questions for the owner (to rule with the cut list)
1. ORGANIZE commands (4, 5, 11, 12): in place with a dry run first (print the plan, then
   `--apply`), or copy into `-o DIR` like produce commands? If in place: an undo log file
   the next `blik undo LOG` replays, or none?
2. Shrink / convert / auto-orient output metadata: keep EXIF (dates, camera) minus GPS, keep
   all, or strip all by default?
3. Rename pattern default (`%Y%m%d_%H%M%S`?) and files without EXIF date: skip, or fall back
   to the file mtime?
4. Convert of an animated GIF / WebP: refuse, or write the first frame?

## Owner ruling (2026-10-07, journal 0049)
- v0.7.0 = uses 1-10 (D-064). Nothing is cut: 11-18 and 19-22 follow as v0.7.x slices
  (D-065), 17 with the v0.9 colour work.
- Differs from the proposals: 19 lossy WebP and 20 animated WebP go native via libwebp in
  the full tier ("extra" meant exactly that; no gif2webp hook); 21 PNG squeeze goes native
  via the oxipng crate, as D-014 originally ruled (the hook proposal is withdrawn); 22
  becomes a `cjxl` / `djxl` hook PLUS JPEG XL viewing via jxl-oxide - this sweep missed that
  blik cannot open .jxl, so recompressing into JXL alone would produce files blik cannot
  show (D-068).
- Answers to the questions: organize = dry run, `--apply`, undo log (D-066); metadata = keep
  all, GPS / other groups strippable by config or flag; rename `%Y%m%d_%H%M%S`, undated
  skipped; animated -> still refused unless `--first-frame` (D-067).
