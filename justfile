# blik - self-documenting justfile (T-023, D-104). Bare `just` lists the recipes and NEVER
# builds or runs.

set allow-duplicate-variables := true

# llm_vibecoding_standard v2.6.0: `just docs-check` = the docs consistency check (docs only;
# never chain code checks into it). `just check` is blik's own cargo check.
import 'standard.just'
import 'scripts/release.just'

PKGNAME := "blik"
PKGVER := `sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1 | tr -d -`
DIST := "dist"
TARBALL := DIST / PKGNAME + "-" + PKGVER + ".tar.gz"
# `ALLOW_DIRTY=1 just dist` (or `just ALLOW_DIRTY=1 dist`): stage uncommitted edits too
ALLOW_DIRTY := env("ALLOW_DIRTY", "")

# list the recipes
help:
    @just --list --unsorted

# cargo check the whole workspace
check: _target-cap
    cargo check --workspace

# run the workspace tests (with the heif + libwebp + wasm features the package ships)
# BLIK_TEST_SETS=1: the RAW test reads bench/local/public-raw and fails when it is missing (D-327; `just test-sets`)
# the JPEG XL module first (T-347, D-338): blik-core's tests open target/debug/libblik_jxl.so
test: _target-cap
    cargo build -p blik-jxl
    BLIK_TEST_SETS=1 sh scripts/tidy-tests.sh cargo test --workspace --features blik/heif,blik/libwebp,blik/wasm

# T-325 (D-327): the unit tests' local copy of the CC0 RAW set, bench/local/public-raw (from the NAS or raw.pixls.us,
# each file checked against bench/sets/SOURCES-raw.toml's sha256); `just clean` keeps it
test-sets:
    python -I scripts/test-sets.py

# Rust KB testing-and-audits.md#run-the-tests-the-way-the-package-build-runs-them
# the tests as the package build runs them: release mode, then on a pty. Not in the release flow since
# D-258 (makepkg's check() is the package's gate); for a hunt after a check() failure.
test-package: _target-cap
    cargo build --release -p blik-jxl
    cargo test --workspace --release --features blik/heif,blik/libwebp,blik/wasm
    cargo build -p blik-jxl
    script -qec 'cargo test --workspace --features blik/heif,blik/libwebp,blik/wasm' /dev/null

# T-085 / T-115: the strip view's keys and tiles, headless (BLIK= another blik; needs bench-build and
# bench-build-knobs, the seam check's build)
strip-test:
    python -I scripts/strip-test.py

# T-601: every command answers its key, in nine places (headless)
answer-test:
    python -I scripts/answer-test.py

# T-116: videos inside blik through libmpv (keys, mouse, IPC, the end, cull, the video tools; `video =
# false`), headless with the kit's private sound (needs bench-build and S22's clips). 4K60 drops and CPU
# against mpv only by name: `PARTS=load just video-test` (D-199)
video-test: bench-build
    python -I scripts/video-test.py

# Pictures made once into bench/scratch/memcap; caps by systemd-run --user --scope, no root.
# T-143: decode under memory caps (512 MB .. 2 GB), a 216 MP picture in 8 files; `just memcap-test LABEL=PATH jxl,heif` compares, those only
memcap-test OTHER="" FORMATS="": bench-build
    python -I scripts/memcap-test.py --make
    python -I scripts/memcap-test.py --blik this=target/release/blik {{ if OTHER != "" { "--blik " + OTHER } else { "" } }} {{ if FORMATS != "" { "--formats " + FORMATS } else { "" } }}

# D-188: chrome, dialog and video tests against a built or installed blik (default /usr/bin/blik), once per
# version; the agent runs it on the packaged binary before the owner's install (D-228), never an owner script.
# The video part only when video code changed since the last tag (D-249; VIDEO=1 forces it, VIDEO=0 skips it).
# Each suite within its budget on this box (T-238, scripts/suite-budgets.txt); this box busy, they run on testpc
# (T-239, D-294; FLEET=0 stops instead, FORCE_FLEET=1 sends them there anyway)
installed-test BLIK="/usr/bin/blik":
    sh scripts/installed-test.sh {{BLIK}}

# T-348 (D-338): FAIL when blik lost a library or a pending upgrade removes one (before -Syu, each session)
soname-watch BLIK="/usr/bin/blik":
    python -I scripts/soname-watch.py {{BLIK}}

# T-090 / T-098: the histogram in the `i` overlay, headless (BLIK= a blik with `wasm`)
plugin-test:
    python -I scripts/plugin-test.py

# run the workspace tests of the minimal build (no turbo / avif-out / heif / libwebp / png-squeeze / jxl, D-087)
test-minimal: _target-cap
    BLIK_TEST_SETS=1 sh scripts/tidy-tests.sh cargo test --workspace --no-default-features

# the unit tests as a slow, full build machine runs them: three copies on one core, about 2 min; before a tag whose packages GitHub builds (T-562)
test-slow *COPIES: _target-cap
    bash scripts/test-slow.sh {{COPIES}}

# run the workspace tests with no features, then each blik feature alone; a release runs all three
test-features: _target-cap
    sh scripts/test-features.sh

# clippy with each blik feature alone, zero warnings, timed (T-383, D-366); every release runs it
clippy-features: _target-cap
    sh scripts/clippy-features.sh

# both clippy runs a code commit needs, zero warnings: the package's features, then the minimal build; then that the fuzz
# targets still compile (a crate of its own, 2 s; a function they call was renamed and nothing said so)
clippy: _target-cap
    cargo clippy --workspace --all-targets --features blik/heif,blik/libwebp,blik/wasm -- -D warnings
    cargo clippy --workspace --all-targets --no-default-features -- -D warnings
    cargo check --manifest-path fuzz/Cargo.toml --bins --locked

# the target/ cap (owner 2026-11-24, scripts/target-cap.sh): every building recipe runs it first
_target-cap:
    @sh scripts/target-cap.sh

# format all Rust code
fmt:
    cargo fmt --all

# verify formatting without changing files
fmt-check:
    cargo fmt --all -- --check

# cargo-deny: licences, RustSec advisories (fetched by cargo-deny), sources (deny.toml, T-293, D-319);
# then fuzz/Cargo.lock at the main lock's versions (scripts/lock-follow.py, T-437)
deny:
    cargo deny check
    python -I scripts/lock-follow.py

# the fuzz harness's own tests (its library, not the targets; T-437)
fuzz-test: _target-cap
    cd fuzz && cargo test --lib --locked

# T-295: every fuzz target SECONDS long (900 = the owner's 15 minutes), JOBS at once; a crash lands in
# fuzz/artifacts/TARGET (scripts/fuzz-run.py, D-319: cargo-fuzz with RUSTC_BOOTSTRAP=1)
fuzz SECONDS="900" JOBS="8":
    python -I scripts/fuzz-run.py --seconds {{SECONDS}} --jobs {{JOBS}}

# T-653: the same on a fleet box, the SVG target for an hour; the corpus goes along and comes back grown (scripts/fleet-fuzz.sh)
fuzz-fleet HOST="testpc" SECONDS="900" JOBS="8":
    bash scripts/fleet-fuzz.sh {{HOST}} {{SECONDS}} {{JOBS}}

# T-295: each target, built with a crash planted behind a 3-byte check, must find it within SECONDS
fuzz-plant SECONDS="120":
    python -I scripts/fuzz-run.py --plant --seconds {{SECONDS}} --jobs 15

# T-294: docs/unsafe-inventory.md's table against the code's `unsafe` sites and their SAFETY notes
unsafe-check:
    python -I scripts/unsafe-inventory.py --check

# separate workspaces, some of the spikes' nested one level deeper (spikes/gui_hotpath/egui); bench/scratch stays (POSTMORTEM 2026-12-27)
# cargo clean the workspace, the fuzz crate and every spike's own target/
clean:
    #!/bin/sh
    set -e
    cargo clean
    for d in spikes/*/Cargo.toml spikes/*/*/Cargo.toml; do
        [ -f "$d" ] || continue
        (cd "$(dirname "$d")" && cargo clean)
    done
    (cd fuzz && cargo clean)

# what the suites and benches left in bench/scratch, the largest first; `just clean-scratch yes` deletes all of it
clean-scratch YES="":
    #!/bin/sh
    set -e
    [ -d bench/scratch ] || { echo "bench/scratch is not there"; exit 0; }
    du -x --max-depth=1 --block-size=1M bench/scratch | sort -rn | sed -n '1,30p'
    [ {{quote(YES)}} = yes ] || { echo 'nothing deleted; to delete all of it: just clean-scratch yes'; exit 0; }
    rm -rf bench/scratch

# every source file with its length and what it owns, or only those that name WORD (T-109)
code-map WORD="":
    @python -I scripts/code-map.py {{quote(WORD)}}

# make the README's pictures and film again (docs/media), headless, on CC0 material: just demo [stills] [film] [moving]; about 100 s (T-069)
demo *PARTS:
    python -I scripts/demo-shots.py {{PARTS}}

# make or extend ../blik_public, the copy that goes public: this repo's history without private names, about a minute; it only grows, and it is public (D-450, D-527)
public-copy:
    python -I scripts/public_copy.py --selftest | (! grep -v '^PASS')
    python -I scripts/public_copy.py

# compile blik for Windows on this PC, in a podman container, into target/windows/blik; the first run makes the image and the libraries, about 10 min (T-541, D-451, D-456)
windows-build *ARGS:
    sh scripts/target-cap.sh
    bash scripts/windows-build.sh {{ARGS}}

# the zip people download: windows-build, then target/windows/blik-VERSION-windows-x86_64.zip with every licence (T-548, D-452)
windows-zip:
    sh scripts/target-cap.sh
    bash scripts/windows-zip.sh

# test the zip of windows-zip on the Windows PC (--folder target/windows/blik: windows-build's folder): sorting, undo, videos, every format, three ways of drawing; two and a half minutes (T-547)
windows-test *ARGS:
    python -I scripts/windows-test.py {{ARGS}}

# fail if a private project's name is in the tree or a commit since the last tag (D-388): file and line, never the name; the map is the owner's, outside
names-check:
    python -I scripts/names_check.py --selftest | (! grep -v '^PASS')
    python -I scripts/names_check.py

# fail if any non-ASCII byte is in tracked *.rs / *.md / *.toml (another repo's untracked handoff
# and its details file are that repo's text, not blik's); names-check runs with it
ascii-check: names-check
    #!/bin/sh
    if grep -RInP '[^\x00-\x7F]' \
        --include='*.rs' --include='*.md' --include='*.toml' \
        --exclude-dir=target --exclude-dir=target-plant --exclude-dir=corpus --exclude-dir=artifacts \
        --exclude-dir=reference --exclude-dir=scratch --exclude-dir=dist --exclude-dir=.git \
        --exclude='*_handoff.md' --exclude='*_findings.md' .; then
        echo "non-ASCII found (see above)"; exit 1
    else echo "ASCII clean"; fi

# --- packaging (the packaging standard: stage into dist/, print pacman commands) ---

# stage the committed tree into dist/<pkg>-<ver>.tar.gz (ALLOW_DIRTY=1: uncommitted)
dist: _check-pkgver
    #!/bin/sh
    set -e
    # The tarball is the WORKING tree's tracked files, so an uncommitted edit would ship in a
    # package no commit describes. Refuse unless tracked files equal HEAD; untracked files
    # never block (they are not in `git ls-files`). Rebuilt every run: a stale tarball of the
    # same version must not survive a later commit (make-dist.md 8, journal 0040).
    if [ -z "{{ALLOW_DIRTY}}" ] && ! git diff --quiet HEAD --; then
        echo "ERROR: tracked files differ from HEAD - commit first, or ALLOW_DIRTY=1 just dist:"
        git diff --name-only HEAD -- | sed 's/^/  /'
        exit 1
    fi
    mkdir -p "{{DIST}}"
    git ls-files -z | tar --null --files-from=- --transform 's,^,{{PKGNAME}}-{{PKGVER}}/,' -czf "{{TARBALL}}"
    echo "wrote {{TARBALL}}; build: just build (the agent's, D-228); install: just install prints it"

_check-pkgver:
    @grep -qx 'pkgver={{PKGVER}}' {{DIST}}/PKGBUILD || { \
        echo "ERROR: Cargo.toml version ({{PKGVER}}) != dist/PKGBUILD pkgver - bump both."; exit 1; }
    @grep -qx 'Version: *{{PKGVER}}' pkg/rpm/blik.spec && grep -q '^\* .* - {{PKGVER}}-1$' pkg/rpm/blik.spec || { \
        echo "ERROR: pkg/rpm/blik.spec is not at {{PKGVER}} (Version, and an entry under %changelog): GitHub builds the rpms from the tag (T-628)."; exit 1; }

# Fedora's and openSUSE's package of a release tag, built and tried in containers; about 15 minutes each (T-551)
rpm TAG DISTRO="all": _target-cap
    RPM_SMOKE="$(cat pkg/smoke.sh)" nice -n 15 sh pkg/rpm/build.sh --distro {{DISTRO}} {{TAG}}

# Debian's package of a release tag, for Debian 13 with Ubuntu 26.04 and for testing, built and tried in containers; about 10 minutes each (T-550)
deb TAG SUITE="all": _target-cap
    nice -n 15 bash pkg/deb/build.sh --suite {{SUITE}} {{TAG}}

# the Nix flake at a release tag, built and tried in a container that has only Nix (T-549)
nix-check TAG:
    nice -n 15 bash pkg/nix/check.sh {{TAG}}

# the agent's: build the package with makepkg inside dist/, no root (D-228; only the agent runs it there)
build: _target-cap dist
    cd {{DIST}} && makepkg -f -C -c

# T-466: dist's package of this version unpacked into bench/scratch/pkg-VERSION (installed-test's BLIK, printed),
# every older pkg-* there but the newest two removed; its scratch-tree selftest runs first
pkg-extract:
    python -I scripts/pkg-extract.py --selftest
    python -I scripts/pkg-extract.py {{PKGVER}}

# build, then PRINT the pacman install command (never runs sudo)
install: build
    @echo; echo "built. install it with:"; \
    echo "  sudo pacman -U {{DIST}}/{{PKGNAME}}-{{PKGVER}}-*.pkg.tar.zst"

# PRINT the pacman remove command
uninstall:
    @echo "remove it with:  sudo pacman -R {{PKGNAME}}"

# build target/release/blik with the package's features (heif, jxl, ...): the bench's blik contender
bench-build: _target-cap
    cargo build --release -p blik --no-default-features --features turbo,avif-out,heif,libwebp,png-squeeze,jxl,ipc,http,wasm,video,comics,chrome-icons
    cargo build --release -p blik-jxl

# bench_kit's C-11 build (D-176): bench-build plus the bench-only knobs, into target/bench-knobs/
bench-build-knobs: _target-cap
    CARGO_TARGET_DIR=target/bench-knobs cargo build --release -p blik --no-default-features --features turbo,avif-out,heif,libwebp,png-squeeze,jxl,ipc,http,wasm,video,comics,chrome-icons,bench-knobs
    CARGO_TARGET_DIR=target/bench-knobs cargo build --release -p blik-jxl

# decode every bench image set headless with target/release/blik (T-022; no window, read-only)
bench-decode:
    sh scripts/bench-decode.sh

# the bench's own checks: the compare self-test, every bench script compiles (kill by name: docs-check check 11)
bench-test:
    python -I bench/compare.py --selftest
    python -I bench/bench.py --selftest-squares
    python -I bench/bench.py --selftest-grab
    python -I bench/bench.py --selftest-riffle-lines
    python -I bench/bench.py --selftest-viewer-spec
    python -I bench/bench.py --selftest-cull
    python -I bench/video-bench.py --selftest-frame-lines
    python -I bench/video-bench.py --selftest-seek-trace
    python -I bench/video-bench.py --selftest-seek-clock
    python -I bench/make-sets.py --selftest-next
    python -I bench/manifest.py --selftest
    python -I bench/probetime.py --selftest
    python -I bench/tile-stress.py --selftest
    python -I -m py_compile bench/bench.py bench/chunks.py bench/compare.py bench/manifest.py bench/fetch.py bench/make-sets.py bench/plot.py bench/probetime.py bench/tile-stress.py

# T-063 / T-074: drive blik's IPC socket and http:// pictures in bench_kit's private headless sway (never DP-1)
ipc-test: bench-build
    python -I scripts/ipc-test.py

# T-631: the window while it works: thousands of files, a file changed under it, videos that cannot play, the mouse
window-test: bench-build
    python -I scripts/window-test.py

# T-627: the settings window by keys and mouse: every setting there and back through config.toml, what a key or a click says
settings-test: bench-build
    python -I scripts/settings-test.py

# T-162: blik's trash and undo with a FUSE mount that never answers present (stdlib, fusermount3, no root)
dead-mount-test:
    python -I scripts/dead-mount-test.py

# T-051: drive the compare view by keys and read it back by pixels in the kit's private headless sway
compare-test: bench-build
    python -I scripts/compare-test.py

# T-460: wide colours read from an HDR screen, in a headless sway of its own with Vulkan; on this PC when wide.rs,
# wide_colour.rs, colour.rs or an hdr.rs moved; PARTS: compare wide hdr
wide-test *PARTS: bench-build
    python -I scripts/wide-test.py {{PARTS}}

# T-065: drive the collage, its slideshow and progress bar by keys, read back by pixels in the kit's headless sway
collage-test: bench-build
    python -I scripts/collage-test.py

# T-017: blik's CPU idle and on a hidden workspace, glow and vulkan, in the kit's private headless sway (D-212)
idle-test: bench-build
    python -I scripts/idle-test.py

# T-062: chrome modes, F10, a toolbar click and the first-run question in the kit's private headless sway
chrome-test: bench-build
    python -I scripts/chrome-test.py

# the look on a real window: margins, hover, the waiting line, a broken file, zoom steps (T-441 .. T-459)
look-test: bench-build
    python -I scripts/look-test.py

# T-079: Open, Open folder and Save a copy as through the picker, in the kit's private headless sway
dialog-test: bench-build
    python -I scripts/dialog-test.py

# T-064: https pictures from a loopback server with a throwaway test CA, in the kit's private headless sway
url-test: bench-build
    python -I scripts/url-test.py

# PRINT the cross-viewer benchmark commands (bench/README.md; never runs on its own)
bench:
    @echo "regression preset (blik + swayimg + qview, ~3 min, before a feature lands; the display is taken):"
    @echo "  python bench/bench.py --quick"
    @echo "cross-viewer benchmark (sway only; takes the display for ~45 min with twelve viewers, hands off):"
    @echo "  just bench-build        # the package's features: HEIC / AVIF / JXL decode"
    @echo "  just bench-decode       # every set decodes (no window)"
    @echo "  python bench/bench.py --preflight"
    @echo "  python bench/bench.py --calibrate"
    @echo "  python bench/bench.py --runs 20 --cold --cold-runs 10 --next --idle --occluded"
    @echo "  python bench/plot.py bench/results/<date>-<host>.csv --table bench/results/<date>-<host>.md"
    @echo "second image set (tall PNG + small PNG + WebP; bench/sets/pics2.toml):"
    @echo "  python bench/bench.py --set pics2 --runs 10 --next"
    @echo "images live in bench/images/<set>/ (gitignored, the NAS through a symlink, D-298), set lists in bench/sets/, copies + viewer configs in bench/scratch/ (gitignored)"
