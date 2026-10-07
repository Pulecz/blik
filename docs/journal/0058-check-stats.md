# 0058 - `blik check` and `blik stats`

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-076, D-077 (spike S12, journal 0057)
- **Done when:** check finds every truncation in JPEG / PNG / WebP / GIF / HEIF and lost
  sectors in JPEG / PNG / GIF, reports damaged paths, exits 1, states its WebP / AVIF / HEIC
  limit; camera previews after a JPEG are not flagged; stats prints aggregates only (no
  names); tests on generated damaged files + CLI tests.

> Plain English for an owner who does not read Rust fluently.

## What + why
Two read-only commands for a card dump, before culling. Neither writes, moves or deletes.

`blik check` reads every file and tells ok / warning / damaged / unsupported. It follows
what spike S12 measured (journal 0057): each JPEG gets a walk over its block layout (a
cut-off file has no end marker) and a full decode by libjpeg-turbo, which reports a cut-off
file and a lost sector. blik's view decoder would pad them silently, so it is not used here.
PNG has a checksum per chunk, so even one flipped bit is found. WebP, AVIF / HEIC and GIF
get a walk over their size fields (every cut-off file is found) and a decode. A lost sector
INSIDE WebP / AVIF / HEIC picture data is invisible to every decoder (those formats store no
checksum), and the owner ruled to ship with that limit stated (D-077). The summary line
names how many such files were checked "for cut-off and header damage only". Damaged files
and warnings are printed with their paths; exit code 1 means something is damaged, for
scripts.

Bytes after the end of an image are a warning. The exceptions are a second JPEG after a
JPEG's end (Panasonic and others store their preview images there; all of the owner's
photos have one) and zero padding.

`blik stats` reads only headers and EXIF, so it is fast: formats, total size, smallest and
largest picture, capture-date range with photos per day, cameras, lenses, ISO / focal length
/ aperture (min / median / max), undated count. It prints no file names, so its output can
be pasted anywhere.

## Concepts explained
- **Exit code.** The number a command returns to the shell: 0 = fine, 1 = something
  damaged, 2 = a usage mistake. `blik check DIR && echo clean` prints only for a clean
  folder.
- **Median.** The middle value when sorted. "ISO 125 / 200 / 3200" says most photos sit near
  200 even though one went to 3200.

## Key files walked
- `crates/blik-core/src/check.rs` - `sniff`, `check_bytes`, the walks, `run`, `Summary`.
- `crates/blik-core/src/stats.rs` - `facts`, `Stats::add`, `Stats::render`, `gather`.
- `crates/blik-core/src/organize.rs` - `capture_date_of` (EXIF already read).
- `crates/blik/src/cli.rs` - `INSPECT_USAGE`, `run_inspect`.

## Measured (synthetic, 2026-10-07)
Ten files in a scratch folder (exiftool-tagged JPEG / PNG / WebP, a 3000x2000 JPEG, the same
JPEG cut in half, another with a zeroed 4 KiB sector, a PNG cut by 20 bytes, a WebP cut by
10): `check` reported exactly the four damaged files (the zeroed sector through
libjpeg-turbo's "corrupt JPEG data"), 6 ok, exit 1, "WebP 2" in the limit note. `stats`
printed 10 images (JPEG 6, PNG 2, WebP 2), 40x30 .. 3000x2000, 7 dated on one day, 3
undated, cameras TestCam 7. Tests: 245 with heif + libwebp, 206 in the pure-Rust core build.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** card damage is mostly cut-off files and lost sectors. **Would break if:**
  damage hides inside WebP / AVIF / HEIC data - not detectable, stated in the output.
  **DESIGN bet:** D-077.
- **Assumed:** real camera JPEGs decode through libjpeg-turbo without warnings. **Would
  break if:** a camera writes something libjpeg-turbo warns about on a good file - every
  such file would show as damaged. The owner's H-17 run on their test folder is the check.
- **Assumed:** data after a JPEG's end that starts with a JPEG marker is a preview.
  **Would break if:** damage happens to look like that - the preview itself is not checked.

## How to verify
- `make test` (check.rs: good files ok, truncation in every format, zeroed JPEG sector, PNG
  bit flip, trailers, HEIF boxes, GIF trailer, the folder run; stats.rs: aggregates and no
  names; `tests/cli_check.rs`).
- Owner (H-17, 2026-10-07, their 10 test photos, aggregate only): check 0 ok, 10 warning
  (428001 .. 1013467 bytes after the end of the image), 0 damaged, exit 0; a copy with one
  photo cut to 3 MB added = 1 damaged ("no end-of-image marker"), exit 1. stats: 10 JPEG,
  4592x3448, 10 dates on 10 days, one camera model, lenses none recorded (this camera keeps
  the lens in its maker note, which kamadak-exif does not read), ISO 200 / 200 / 3200, focal
  length and aperture on 9 of 10. NOT tagged: every good photo warned - fixed in journal
  0059 (0.6.11). makepkg 184 s under machine load; owner: 80 s is fine, build numbers are
  chased near v1.0.
