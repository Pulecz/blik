# 0381 - JPEG XL from a module opened at the first JPEG XL (T-347)

- **Date:** 2026-11-24
- **Commits:** this entry's commit
- **Tier:** 2 (built on spike S35's PASS, journal 0374)
- **Decisions:** D-338, D-342 (NEW), D-206, D-168
- **Done when:** `readelf -d` on blik lists no libjxl, `just test`'s JPEG XL fixtures pass through
  the module, a run with libjxl hidden starts and shows the paused line, and the package installs
  the module.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
On 2026-11-20 a libjxl upgrade removed the library file blik 0.6.112 was linked against, and
blik did not start at all, so the media library organizer opened its lists in mpv (POSTMORTEM
2026-11-20). blik now links no libjxl. Its own small library, `libblik_jxl.so`, does, and blik
opens it at the first JPEG XL picture, as it already opened libmpv at the first video and
libarchive at the first book. If libjxl moves again, blik starts as always; each JPEG XL
picture says "JPEG XL paused: libjxl.so.0.13: cannot open shared object file ... (a blik
rebuild brings it back)", `blik --version` lists `jxl-paused`, and `blik recompress` refuses
with the same line (exit 1).

Three crates now:
- **crates/blik-jxl-abi**: the agreement between blik and the module, plain C types only.
- **crates/blik-jxl**: the module. It is the only part of blik that calls libjxl.
- **blik-core's `jxl`**: the loader. It finds the module, opens it once and keeps it open.

## The one design change from DESIGN 37 (D-342)
DESIGN 37 said every result comes back as the module's own memory, which blik copies and hands
back. For the picture itself that copy would hold a 216 MP JPEG XL twice: 864 MB becomes about
1.7 GB for a moment. That breaks D-206 (one buffer per picture) and memcap-test's ceiling. Taking
over the module's memory instead would cross two copies of Rust's allocator, which DESIGN 37
rules out. The way that keeps both rules: **blik lends the buffer.** When libjxl knows the
picture's size, the module calls back into blik. blik's own `check_size` refuses a picture past
`[perf] decode_max_mb` before any pixel memory exists. Otherwise blik allocates the one buffer,
and libjxl writes straight into it. To do that the module drives libjxl's calls itself
(jpegxl-sys) instead of jpegxl-rs's session, which always allocates its own buffer. The small
results (the colour profile, a restored JPEG, an error text) are still copied, as DESIGN 37 said.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **cdylib.** A Rust crate built as a C-style shared library (`.so`). It carries its own copy of
  Rust's standard library. That is why the module quiets its own panic printer without touching
  blik's, and why memory must not change hands between the two.
- **`catch_unwind` at the edge.** A Rust panic must never run across a C function boundary. Every
  function the module exports catches one and returns a code with the panic's text instead.
- **Where the module is looked for.** The package's /usr/bin/blik takes only
  /usr/lib/blik/libblik_jxl.so. Any other copy of blik (a dev build in target/release, a test's
  copy) looks beside itself first. It never looks in a parent folder: a shared folder such as
  /tmp could hold a planted module. blik-core's own test binary sits deep under
  target/debug/build/ in this cargo version. Test builds alone also look in the workspace's
  target/debug and target/release, where `just test` now builds the module first.

## What the checks found on the way
- The `deps` folder rule from the first draft never matched. cargo now puts test binaries under
  `target/<profile>/build/<crate>/<hash>/out/`, so every JPEG XL test read "paused" (loudly, as
  meant) until the test-only places were added.
- `blik recompress` checked its tools while parsing its arguments, so a missing library printed
  the usage text and exited 2. The check now runs after parsing and exits 1. The same goes for
  `cjxl` missing.
- T-329's grid shift+click check failed once in six chrome-test runs. In the failing run the
  click arrived without shift. The kit's keyboard and pointer are two Wayland clients, so sway can
  take the click first. Both scripts now click only after blik drew a frame after the shift press.
- The fuzz crate's `libjxl` target would have fuzzed nothing: a fuzz binary has no module beside
  it. It now calls the module's decode as a Rust library, in-process.

## Key files walked
- `crates/blik-jxl/src/lib.rs`: `decode_into`, the C entry points, `blik_jxl_vtable`.
- `crates/blik-core/src/jxl.rs`: `candidates`, `open`, `alloc_rgba`, `decode`, `profile`,
  `restore`, `status`.
- `crates/blik/src/cli.rs`: recompress's check in `run`.
- `dist/PKGBUILD`, `justfile`, `scripts/test-features.sh`: the module built and installed.
- `scripts/soname-watch.py`: the module's NEEDED read too.
- `scripts/fleet-installed-test.sh`: the module shipped beside the binary.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** module and binary always come from one build, and ABI 1 changes with any change
  to the shared types. **Would break if:** someone edits blik-jxl-abi without bumping `ABI`; an
  older module could then be called with new types. **DESIGN bet:** DESIGN 37.1.
- **Assumed:** libjxl asks for the picture's buffer once per frame, at the same size. **Would
  break if:** an animation's frames had different sizes with coalescing on; the decode refuses
  "a frame of another size". **DESIGN bet:** D-342.
- **Assumed:** a dev copy of blik in a folder others can write is as trusted as that folder.
  **Would break if:** someone runs blik from /tmp; it would load a planted module there, as it
  would run a planted binary. Written in SECURITY.md. **DESIGN bet:** DESIGN 34.

## How to verify
- `readelf -d target/release/blik | grep -c libjxl` prints 0; the module's NEEDED lists
  libjxl.so.0.13 and libjxl_threads.so.0.13.
- `just test`: 704 passed. The 8 JPEG XL tests (the fixtures, the ceiling refused from the basic
  info, the restore) go through the module.
- A release build, then `python -I scripts/chrome-test.py`: 70/70, among them "blik links no
  libjxl", "a JPEG XL is shown through the module (32x24)", "libjxl hidden: --version says
  jxl-paused", "... recompress --restore exits 1 naming libjxl.so.0.99" and "... the viewer
  starts and names libjxl.so.0.99 for the picture".
- `python -I scripts/soname-watch.py target/release/blik`: 14 sonames, libjxl read from the
  module; `--selftest` 4 CHECK ok.
- The package installing /usr/lib/blik/libblik_jxl.so is checked at 0.6.115's release
  (`bsdtar -tf` of the package).
