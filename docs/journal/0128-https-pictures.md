# 0128 - https pictures (T-064)

- **Date:** 2026-10-11
- **Commits:** this commit (code, the acceptance script, docs)
- **Tier:** 2
- **Decisions:** D-134 (the HTTP(S) source), D-128 (`[plugins]`), D-140 (`!lto` in the PKGBUILD)
- **Done when:** T-064 (agreed 2026-10-11, D-134): a local test server with a throwaway TLS
  certificate serves a JPEG, a PNG, a redirect, a 404, a slow reply, an oversized file and a
  non-picture, each opened from the command line in the headless sway (pictures show, errors
  on the canvas, nothing written to disk); riffle across three URLs and a local file; cull /
  edit keys refuse on a URL picture; `[plugins] http = false` and a build without the feature
  refuse `blik URL` clearly; unit tests for URL detection, header parsing and the cap, `just
  test` and `just test-minimal` pass; a local-file start is no slower; one real public URL run
  by the owner (an hNN.sh).

> Plain English for an owner who does not read Rust fluently.

## What + why
`blik https://...` now opens pictures over https, the way `http://` has worked since 0124
for the media library organizer. The pictures stay in memory and are never written to disk,
and they are view-only: Delete, moves and edits do nothing to them. Three settings come with
it:
- `[http] max_mb = 200` caps how big one picture may be;
- `[plugins] http = false` turns URL pictures off, with a line saying so;
- a build without the `http` feature refuses URLs the same way.

`scripts/url-test.py` (`just url-test`) starts a local https server with a throwaway
certificate authority made by `openssl`, which blik trusts for that run only, and opens
nine items in the kit's private headless sway: 32 checks, all PASS. Among them:
- a redirect is followed;
- a 3 s slow reply shows when it arrives, while blik keeps answering its socket;
- a 51 MB reply is refused under `max_mb = 50`;
- without the test authority the certificate is refused;
- no file blik's run wrote holds a picture's bytes or the URL.

`just ipc-test` (108) and `just compare-test` (36) still pass. A local-file start is
unchanged: the median first frame was 39 ms for 0.6.28 and for this build, 10 starts each,
headless.

The check the plan put first found a real packaging failure:
- **The failure:** the TLS code (ring) is the first C that blik's build compiles itself. Your
  makepkg builds with `-flto=auto`, which turns that C into GCC's intermediate form. Rust's
  linker (lld) cannot read it, so the link stopped with `undefined symbol:
  ring_core_0_17_14__...`.
- **The fix:** the PKGBUILD now says `!lto` (D-140), and the same flags without `-flto` link.
- **The cost:** nothing, because blik's other C code is system libraries, which were never
  link-time optimised here.

Without this check your next `makepkg -sircf` would have failed.

## Concepts explained
- **TLS provider.** rustls does the https protocol in Rust. The cryptography underneath is a
  "provider", here ring (C and assembly, fast, widely used). blik hands the provider to ureq
  itself, so no second provider and no bundled list of certificate authorities is compiled
  in.
- **System certificates.** rustls-platform-verifier checks a server against the authorities
  your system trusts (`/etc/ssl`, the `ca-certificates` package). `SSL_CERT_FILE` points it
  at a different file: that is how the test trusts its throwaway authority without touching
  your system.
- **Made on first use.** The https machinery (the agent and its TLS setup) is created the
  first time a URL is read. A start on a local file never builds it, which is why the start
  time does not move.

## Key files walked
- `crates/blik-core/src/source.rs`:
  - `configure_http` (the two settings, process-wide, because the read-ahead workers read
    URLs);
  - `http_get`'s agent, now with TLS;
  - the `https://` refusal from 0124 removed.
- `crates/blik-core/src/config.rs`: `[plugins] http`, `[http] max_mb`, and a test.
- `crates/blik-core/Cargo.toml`: ureq `rustls-no-provider` + `platform-verifier`, rustls with
  `ring`.
- `crates/blik/src/main.rs`: settings applied before any list is read; the `--help` line.
- `scripts/url-test.py` NEW (reuses ipc-test's helpers); `scripts/ipc-test.py` (its https
  line now expects a connection error); `justfile` `url-test`; `dist/PKGBUILD` `!lto`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the owner's system certificates cover the sites the owner opens. **Would break
  if:** a site uses a private authority; then `SSL_CERT_FILE` or the system store is the
  answer. **DESIGN bet:** D-134.
- **Assumed:** makepkg's `lto` option is the only flag that breaks ring. **Would break if:**
  makepkg.conf changes its flags again; the PKGBUILD comment says how this was checked.
  **DESIGN bet:** D-140.
- **Assumed:** a whole picture in memory is fine up to `max_mb`. **Would break if:** several
  read-ahead workers fetch 200 MB pictures at once; the cache budget counts decoded pixels,
  not these bytes.

## The owner's package test (H-53, 2026-10-11)
The 0.6.29 package built with `!lto` on the owner's makepkg. The installed blik passed the
https test headless (32 of 32), and the public picture over https showed. Delete left it
alone ("https picture: y"; "works great"). Tag v0.6.29 on 0e19097.

## How to verify
`just url-test` (32), `just ipc-test` (108), `just compare-test` (36), `just test`, `just
test-minimal`, clippy on both feature sets, `just fmt-check`. Yours: H-53 installs 0.6.29 and
opens one real public https picture.
