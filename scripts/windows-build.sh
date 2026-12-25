#!/bin/bash
# blik for Windows, compiled on this PC in a podman container (T-541, D-449, D-452): scripts/windows-build.sh [CARGO COMMAND]
# Output: target/windows/blik/, the folder that the zip is made of: blik.exe, and lib/ with what is loaded when it is needed
# (videos, comic books, JPEG XL). blik.exe starts without lib/. The source is mounted read-only; nothing is installed on the host.
# WINDOWS_FEATURES names other features than the release's. WINDOWS_SRC builds another tree than this one. WINDOWS_CRATES names a
# folder for the crates instead of the volume that this PC keeps; a release takes a new one. At most JOBS
# (default 12) processes, at low priority.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
src=${WINDOWS_SRC:-$root}
features=${WINDOWS_FEATURES-chrome-icons,http,wasm,video,comics,turbo,heif,libwebp,jxl,avif-out,png-squeeze}
target=$root/target/windows
[ -f "$src/Cargo.lock" ] || { echo "windows-build: no Cargo.lock in $src" >&2; exit 1; }
libs=$(bash "$root/scripts/windows-libs.sh")
# shellcheck source=scripts/windows-image.sh
. "$root/scripts/windows-image.sh"
mkdir -p "$target"
crates=${WINDOWS_CRATES:-blik-windows-cargo-registry}
[ "${crates#/}" = "$crates" ] || mkdir -p "$crates"
pc=/pkgconfig-${libs##*/} # other libraries, another path: cargo then links them anew
# -static: gcc's own libraries go into the program. The .pc files name the folder the libraries were made in, /work/prefix.
# shellcheck disable=SC2154 # windows-image.sh sets it
podman run --rm \
    -v "$src":/project:ro \
    -v "$target":/target \
    -v "$libs/prefix":/work/prefix:ro -v "$libs/prefix/lib/pkgconfig":"$pc":ro \
    -v "$crates":/usr/local/cargo/registry \
    -e CARGO_TARGET_DIR=/target \
    -e CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc-posix \
    -e CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-C link-arg=-static -C link-arg=-fstack-protector-strong -C link-arg=-Wl,--no-insert-timestamp -C link-arg=/target/icons.o -C strip=symbols" \
    -e CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc-posix \
    -e CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-g++-posix \
    -e CFLAGS_x86_64_pc_windows_gnu="-fstack-protector-strong -D_FORTIFY_SOURCE=3" \
    -e CXXFLAGS_x86_64_pc_windows_gnu="-fstack-protector-strong -D_FORTIFY_SOURCE=3" \
    -e PKG_CONFIG_ALLOW_CROSS=1 -e PKG_CONFIG_ALL_STATIC=1 -e PKG_CONFIG_LIBDIR="$pc" \
    -w /project \
    "$image" \
    sh -c 'x86_64-w64-mingw32-windres -I pkg/icons pkg/icons/blik.rc -O coff -o /target/icons.o && exec "$@"' with-icons \
    nice -n 15 cargo "${1:-build}" --release --locked -j "${JOBS:-12}" --target x86_64-pc-windows-gnu \
    --package blik --package blik-jxl --no-default-features --features "blik/${features//,/,blik/}"
[ "${1:-build}" = build ] || exit 0
made=$target/x86_64-pc-windows-gnu/release
rm -rf "${target:?}/blik" # what an older build left there would go into the zip
mkdir -p "$target/blik/lib"
cp "$made/blik.exe" "$target/blik/"
cp "$made/blik_jxl.dll" "$libs"/out/lib/*.dll "$target/blik/lib/"
# only what every Windows has may be missing in the folder
parts=$(objdump -h "$target/blik/blik.exe")
case $parts in *.rsrc*) ;; *) echo "windows-build: blik.exe has no icon" >&2; exit 1 ;; esac
if missing=$(for f in "$target"/blik/blik.exe "$target"/blik/lib/*.dll; do objdump -p "$f" | sed -n "s/.*DLL Name: //p"; done |
    sort -u | grep -iE "^(lib|zlib)|gcc|stdc|winpthread|vulkan"); then
    echo "windows-build: needed and not in the folder: $missing" >&2
    exit 1
fi
du -h "$target/blik/blik.exe" "$target"/blik/lib/*

