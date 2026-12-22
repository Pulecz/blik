# 0411 - auditer's review fixed: grids, previews, SVGs, redirects, the login, the body, the fuzz file, lone features

- **Date:** 2026-11-25
- **Commits:** one per row, under "Commits by row" below
- **Tier:** 2
- **Decisions:** D-365 (an SVG's embedded picture), D-366 (each feature linted alone), D-367
  (0.6.124 tested inside 0.6.125)
- **Done when:** each row's own done when (TASKS T-373 .. T-379, T-383); each new unit test fails
  with its guard off and passes with it; B-88 before and after for T-378

> Plain English for an owner who does not read Rust fluently.

## What + why
auditer's review of 0.6.100 .. 0.6.104 (answered 2026-11-24 in ../auditer/image_viewer_organizator_request.md) left seven real
findings, each an S row under T-107 (D-171: the security audit is critical before 1.0). T-367's
checks found an eighth, older fault: a `video` build without `ipc` did not compile (T-383). The
owner picked the batch for 0.6.125 and ruled two of them (D-365, D-366).

- **A HEIF grid (T-373).** A HEIF photo from a phone is a grid of tiles. blik checked only the
  whole picture's size against the decode ceiling. A crafted file could declare tiles far larger
  than its picture, and libheif decodes each tile whole, four at once. It could also declare a
  spare row of tiles, which made blik index a band that does not exist (a panic, caught and
  shown as a decode error). Now a grid is cut in bands only when its columns and rows are exactly
  the ones that cover the picture. Otherwise libheif's own whole-picture path decodes it, as
  before. The picture plus one tile per worker must fit under the ceiling before anything is made.
- **A RAW file's preview (T-376).** A camera RAW carries a JPEG preview. blik decoded it under the
  image crate's own 512 MB limit, not blik's ceiling. Now the preview's size is read from its
  header and checked first, and the decode runs under the crate's limits at blik's ceiling.
- **An SVG's embedded picture (T-377, D-365).** An SVG can carry a picture inside it. blik checked
  that picture's size with one parser, then the SVG renderer decoded it with its own older copy,
  and the two can read one header differently. Now blik decodes the picture itself under the
  ceiling and hands the renderer a PNG it wrote, so there is one reading.
- **Redirects and headers (T-374).** `--http-header-fields` (the media library organizer's login
  or an API key) went on every request, and the http library followed redirects with them to any
  host, over plain http too. Only `Authorization` and `Cookie` were stripped, by the library.
  blik now follows redirects itself, up to 5 as before. The headers go only while the scheme,
  host and port are the first URL's; once a hop leaves, they stay off.
- **The waiting line (T-375).** The "fetching host ..." line cut a URL at `?` or `#` before it
  dropped `user:password@`. A password holding a `?` showed the user and part of the password on
  screen. The login now goes first.
- **A URL's body (T-378).** A picture fetched over http was held twice while it decoded: the
  read buffer and the copy kept for later views. The buffer now moves into the kept copy before
  the decode.
- **The fuzz crate (T-379).** A book target wrote its file to the system's temporary folder under
  a predictable name when run without `scripts/fuzz-run.py`. Another local user could plant a link
  there. It now stops with a message naming `BLIK_FUZZ_DIR`. This is a developer tool, not shipped.
- **Each feature alone (T-383, D-366).** `just clippy` builds the package's feature set and the
  minimal one, never a feature alone. The `video` build without `ipc` called a function that
  only `ipc` had (since T-332), and `ipc` alone left four items unused. `just clippy-features` now
  lints each of the 13 features alone, zero warnings, in every release (38 s). Its first run
  also caught string slicing in the new redirect code.

## Concepts explained
- **Defence in depth.** T-378 and T-373's tiles in flight cost memory inside caps that already
  hold. The fixes make the cap mean what it says; they are not a hole closed.
- **A guard watched failing.** Each new test was run once with its guard taken out
  (a scratch script swapped the guard's lines, ran the one test, put them back). A test that
  passes either way proves nothing. T-376's guard has two layers, the size check and the
  crate's limits, and each alone held the 1 MB case. Only with both out did the test fail,
  which is the point of two layers.
- **Same origin.** A header given for `https://a.example:443` goes to that scheme, host and port
  only. Port and scheme count, so `http://` on the same host, or another port, is another
  origin.

## Key files walked
- `crates/blik-core/src/heif_tiles.rs`: `usable` (the exact grid), `workers_for`,
  `in_flight_fits`; the first test module there.
- `crates/blik-core/src/jpeg_thumb.rs`: `raw_decode_under`.
- `crates/blik-core/src/decode.rs`: `svg::options`'s `resolve_data`, `svg::as_png`;
  `header_size` and `limits_for` now crate-wide.
- `crates/blik-core/src/source.rs`: `http_get`'s own redirect loop, `origin` / `same_origin`,
  `resolve`, `Source::host`.
- `crates/blik-core/src/prefetch.rs`: `decode_entry`'s `keep` before `bytes`.
- `fuzz/src/lib.rs`: `as_book`.
- `crates/blik/src/video_tiles.rs` (`clip_screen_number` ungated), `crates/blik/src/ipc.rs`
  (four items gated to `video`), `scripts/clippy-features.sh` (NEW), `scripts/url-peak.py` (NEW,
  B-88).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** no camera or phone writes a HEIF grid with a spare row or column. **Would break
  if:** one does. Such a file then decodes through libheif's whole-picture path, as before T-148:
  correct, but at twice the peak memory.
- **Assumed:** a redirect's `Location` is absolute, `//host`, `/path` or a plain relative name.
  **Would break if:** a server sends `../x`. blik sends it as written and the server resolves it,
  usually fine. The header decision reads the host and port alone, so no header goes astray.
- **Assumed:** resvg 0.44's own parsers can read a header differently from the image crate's,
  as libwebp and the image crate do (T-299). Not reproduced for resvg itself (UNVERIFIED). D-365
  makes the question moot: resvg reads only blik's PNG.
- **Risk:** D-365 decodes an embedded picture twice. An SVG with many large embedded pictures
  draws slower than on 0.6.124.

## How to verify
- `cargo test -p blik-core --features heif --lib heif_tiles source:: jpeg_thumb:: decode::tests`.
- `just clippy-features`: 13 features, `ok`.
- `python -I scripts/url-peak.py OLD_BLIK NEW_BLIK` (B-88): VmHWM per run and the medians.
- `ROUTES=h168 H168=svg BLIK=PKG/usr/bin/blik python -I scripts/route-replay.py`: h168-svg.sh's start
  replayed, the embedded picture's colour at the drawn centre and the grey frame beside it read
  on screen, by the script's route (Right) and a minimal one (Right, Left).

## Results
- Guards watched failing: T-373 (exact grid, tiles in flight), T-374 (the key at the other
  host), T-376 (both layers), T-377 (resvg handed the JPEG). T-375's old code returns `me:p` as
  the host, so its test cannot pass there.
- `just clippy-features`: 13 features in 38 s warm after the fixes.
- B-88 (T-378): median VmHWM 303 -> 265 MB for a 37.1 MB body at `[http] max_mb = 40` (3 runs
  each, 0.6.124's package against HEAD's bench build): 38 MB less, the body's size.
- `just test` 772 + `just test-minimal` 620 passed, `just clippy`, `just fmt-check`, `just deny`,
  `just unsafe-check` (277 sites) clean. test-minimal caught the redirect test running without
  `http`, which then got the same gate as the loopback test beside it.
- 0.6.125's package (26cc4a8 + 657a92d; check() 772 passed; /usr/bin/blik sha256 ffa9a4dc...) on
  testpc: chrome-test 118/118, dialog-test 32/32, ipc-test 266/266, the video suite 488/488 in 293 s
  of its 309 s budget, url-test 39 PASS (T-374's redirects on the package), route-replay
  `ROUTES=all` 210/210 (h168-svg.sh's two routes among them). The first replay run stopped at its
  first picture: the fleet run had not shipped public-camera and the colour card fixture; shipped,
  it passed.
- H-168's h168-svg.sh on the installed 0.6.125 (sha256 ffa9a4dc..., the package's): both SVGs shown, none
  refused, the orange and the blue picture seen inside the frame (y). Tagged v0.6.125.

## Commits by row
- T-375 the waiting line's host: bc9c8ba
- T-379 the fuzz crate's book file: 18bbece
- T-376 a RAW's preview under the ceiling: 52e899f
- T-373 a HEIF grid's tiles: af2075a
- T-374 the headers stay with the first host: 35ef452
- T-378 a URL body held once (B-88): 155f612
- T-377 an SVG's embedded picture (D-365): 619a2df
- T-383 each feature alone (D-366): c706813
