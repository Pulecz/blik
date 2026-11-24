# Security policy

blik opens image files from anywhere (a crafted image is the attack), fetches http(s)
pictures, listens on a local control socket and runs WASM plugins, so a vulnerability in it
can hurt someone who only opened a file or a page. Report one privately first; the fix
ships, then the details are published.

## What is claimed
Narrow, and only for the version named: a crafted image file, URL or control-socket line
should not run code in blik or exhaust the machine. It is not "blik is safe on hostile
input". The threat model, what blik trusts and where each input is held, is DESIGN.md
section 34.

## What has been checked (0.6.104, 2026-11-14; 0.6.123, 2026-11-24)
- Dependencies: `cargo deny check` (licences, RustSec advisories, crates only from
  crates.io) passes before every release since 0.6.102. Its first run found that 0.6.40 ..
  0.6.100 had shipped known rustls, rustls-webpki and wasmtime advisories, fixed in 0.6.102
  (journal 0344).
- `unsafe`: each of the 215 sites (0.6.104) carries a SAFETY note, listed in
  docs/unsafe-inventory.md and checked against the code before every release (`just
  unsafe-check`, journal 0345).
- Memory: a picture's size is checked against the decode ceiling (`[perf] decode_max_mb`,
  set to a quarter of the RAM at the first start) before any buffer is made: at the image
  crate's header, at each C decoder's own allocation (libjpeg-turbo, libwebp, libheif,
  libjxl) and across an animation's frames (journals 0347, 0349, 0351).
- An SVG reads no file outside itself, and the pictures it embeds are held to the same
  ceiling (journal 0351). An https picture is fetched once per open (journal 0346).
- Fuzzing: 26 cargo-fuzz targets (fuzz/) over blik's own parsers and its wrappers of the
  decoders, each run 15 minutes with libFuzzer's value profile and no crash left open. 25 of
  them found a crash planted behind a 3-byte check within those 15 minutes; image_svg did
  not (journal 0357), and found it in 40 minutes of an hour's run, whose real twin ran 79.7M
  inputs with no crash (auditer, 2026-11-24). The runs found T-298, T-299 and T-316, each
  fixed.
- An outside pass (auditer, 2026-11-24): gitleaks, osv-scanner and shellcheck over the tree,
  and a model's review of 0.6.100 .. 0.6.104. The one shipped advisory, rustix's
  RUSTSEC-2026-0486, is fixed for 0.6.124; the review's findings are open below.

## Limits
- The code was written by language models (the README's first block). These checks give the
  defence its shape; they prove nothing.
- No sandbox. The system C decoders (libjpeg-turbo, libwebp, libheif, libjxl, libarchive)
  and, in a `video` build, libmpv and FFmpeg run inside blik's process with the user's
  rights. A memory bug in one of them is a bug in blik. blik relies on the distribution's
  updates for them. libjxl sits in blik's own module libblik_jxl.so, opened at the first
  JPEG XL (T-347): from /usr/lib/blik for the package's /usr/bin/blik, from the binary's own
  folder for any other copy, so a copy of blik in a folder others can write takes their
  module too, as it would take their binary.
- The fuzzing reaches those C libraries through blik's wrappers, but the system copies carry
  no coverage instrumentation, so the fuzzer is blind inside them. Their own projects'
  fuzzing is what covers their internals.
- The ceiling counts the output picture, not a decoder's working memory, so a decoder can
  use more for a while.
- Open from the 2026-11-24 review, each a TASKS row before 1.0: a HEIF grid's tiles and a RAW
  file's embedded preview are not yet held to the ceiling (T-373, T-376); an SVG's embedded
  picture is checked by one parser and decoded by another (T-377); `--http-header-fields`
  follow a redirect to another host (T-374).
- chrono, unmaintained (RUSTSEC-2026-0543), comes in through `trash`; it stays until `trash`
  drops it (T-380).
- Not fuzzed: videos (libmpv), the WASM plugins' host calls, the http client's handling of a
  server's reply (only the URL text is), and the GUI's input.

## How to report
- GitHub: the mirror's Security tab, "Report a vulnerability" (the mirror's address comes
  with the first public push, T-069).

Include what you found, how to reproduce it (a file or a request that triggers it), and
which version (`blik --version`).

## What happens next
- A reply that the report was seen; no fix time is promised. The code was vibecoded and may
  be dangerous by design (see the README's first block).
- The fix ships in a commit whose message does not carry the recipe; a release follows.
- About a week after the release the details are published as an advisory, crediting you
  unless you ask not to be named.

Please do not publish the details before the advisory, or 90 days after your report,
whichever comes first.
