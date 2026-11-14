# 0344 - cargo-deny's first run: 0.6.40 .. 0.6.100 shipped known TLS and wasmtime advisories (T-293, T-296)

- **Date:** 2026-11-14
- **Commits:** (this) deny.toml, `just deny`, the updated crates
- **Tier:** 2 (a new check and dependency updates that ship)
- **Decisions:** D-319 (cargo-deny's advisory fetch is the tool's), D-171 (security before 1.0)
- **Done when:** T-293: `cargo deny check` exits 0, each hit fixed or accepted in deny.toml with its reason;
  T-296: the flagged crates updated, `just test`, `just test-minimal`, both clippy runs and `just fmt-check`
  pass, released
- **Tag:** v0.6.101 (with this fix)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
T-107, the security audit, was split on 2026-11-14 (rule 30). Its first part, T-293, is cargo-deny:
- a tool that reads Cargo.lock;
- it checks every crate's licence against a list;
- it checks every crate's version against the RustSec advisory database (known vulnerabilities, yanked
  releases, unmaintained crates);
- and where each crate comes from.

Its first run on blik failed on real findings:
- **rustls 0.23.45** (blik's https pictures, T-064): five advisories of 2026-10-14 (RUSTSEC-2026-0346 ..
  0349: a `Debug` print that shows TLS secrets, data sent after an ECH rejection, a 1 GiB allocation before
  authentication in Brotli certificate decompression, a ServerHello that downgrades later key exchanges);
  fixed in 0.23.46.
- **rustls-webpki 0.103.15:** certificate checks may accept distrusted intermediates (RUSTSEC-2026-0382,
  2026-10-20); fixed in 0.103.16.
- **webpki-root-certs 1.0.9:** the bundled roots trust the distrusted emSign intermediates
  (RUSTSEC-2026-0381, 2026-10-19); fixed in 1.0.10.
- **wasmtime 49.0.2** (the WASM plugins, D-167): 17 advisories, most about the component model,
  which blik does not build (its features are `cranelift`, `runtime`, `std`); the 49.x line's fixes end at
  49.0.5, so the exact pin moves to `=49.0.5`.
- **clipboard-win 5.4.1** was yanked (a Windows-only crate of the clipboard); 5.4.3.
- **paste** is unmaintained with no successor; it is a proc macro rav1e uses while compiling (rav1e <-
  ravif <- image's AVIF output), so no paste code runs in blik. Accepted in deny.toml with that reason.
- **blik's path dependency on blik-core** counted as a wildcard version, which crates.io forbids; blik is
  shipped as the Arch package and never to crates.io, so both crates say `publish = false`.

Which of the rustls and wasmtime advisories reach blik's exact build was not checked one by one. The
updates close all of them, and each is a patch release inside the version blik already asked for.

The advisories were published 2026-10-14 .. 2026-10-20, so every release from 0.6.40 to 0.6.100 shipped with
some of them. No release ran an advisory check. That is the POSTMORTEM entry of this commit. The release
rule now runs `just deny` before the bump.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Cargo.lock and `cargo update -p`:** Cargo.toml says which versions blik accepts (`0.23` means any 0.23.x);
  Cargo.lock records the exact one built. `cargo update -p rustls` moves the lock to the newest accepted
  version, so the fix needs no change to Cargo.toml. wasmtime is pinned exactly (`=`), so its fix is a
  Cargo.toml edit.
- **Why a licence list:** blik is GPL-3.0-or-later. A crate under a licence that cannot be combined with it
  would make the package unlawful to ship. deny.toml lists the allowed ones. The fonts egui bundles
  (OFL-1.1, the Ubuntu font licence) and the root certificate list (CDLA-Permissive-2.0) are data, not
  linked code, and are allowed for those crates only.

## Key files walked
- `deny.toml` - the licences, the one accepted advisory, the sources.
- `Cargo.lock`, `crates/blik-core/Cargo.toml` (`wasmtime = "=49.0.5"`), `crates/*/Cargo.toml`
  (`publish = false`).
- `justfile` - `deny`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a patch release of rustls, rustls-webpki and wasmtime changes no behaviour blik relies on.
  **Would break if:** an https picture or a plugin stops working; `just url-test` and `just plugin-test` run
  on the 0.6.101 package through installed-test. **DESIGN bet:** D-134, D-167.
- **Assumed:** paste runs only at compile time. **Would break if:** rav1e or another crate used paste at
  run time; it is a proc-macro crate, so it cannot. **DESIGN bet:** D-319.
- **Assumed:** RustSec's database is where Rust advisories are published first. **Would break if:** a
  vulnerability shows only in a C library blik links (libjpeg-turbo, libheif, libwebp, libjxl, libarchive,
  libmpv); those come from Arch's packages and their own advisories, outside cargo-deny. **DESIGN bet:**
  D-171.

## How to verify
- `just deny`: exit 0 (it fetches the advisory database first).
- `grep -A1 '^name = "rustls"' Cargo.lock`: 0.23.46 or later.
