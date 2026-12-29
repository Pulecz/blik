#!/bin/bash
# blik on macOS with Homebrew's libraries (T-628, D-515): scripts/macos-test.sh deps | build | test [WORDS]
#   deps   the libraries that README.md, macOS, names
#   build  the two release builds of README.md, then the program says what it has and makes small pictures of the test files
#   test   every test of the workspace; WORDS go to the test programs (a name, --skip NAME)
# GitHub's Mac runs all three (.github/workflows/macos.yml); on a Mac of one's own they are the same.
set -euo pipefail
cd "$(dirname "$0")/.."
part=${1-}
[ $# = 0 ] || shift
[ "$(uname -s)" = Darwin ] || { echo "macos-test: this is not macOS" >&2; exit 1; }
case $part in
    deps)
        export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_INSTALL_CLEANUP=1 HOMEBREW_NO_ENV_HINTS=1
        brew install --quiet pkgconf jpeg-turbo libdeflate jpeg-xl libheif webp mpv
        brew list --versions pkgconf jpeg-turbo libdeflate jpeg-xl libheif webp mpv
        sw_vers
        rustc --version ;;
    build)
        cargo build --release --locked -p blik --features heif,libwebp
        cargo build --release --locked -p blik-jxl
        target/release/blik --version
        target/release/blik --selftest-thumbs crates/blik-core/testdata ;;
    test)
        # the tests load the JPEG XL module from target/
        cargo build --locked -p blik-jxl
        cargo test --locked --no-fail-fast --workspace --features blik/heif,blik/libwebp -- "$@" ;;
    *)
        echo "usage: scripts/macos-test.sh deps | build | test [WORDS]" >&2
        exit 2 ;;
esac
