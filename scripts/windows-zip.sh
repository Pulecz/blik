#!/bin/bash
# The Windows version as people download it (T-548, D-452): scripts/windows-zip.sh
# Builds blik (windows-build.sh) and writes target/windows/blik-VERSION-windows-x86_64.zip and its .sha256: one folder with
# blik.exe, lib/, licenses/, the manual and a README.txt, to unpack and start. Names, order and times inside are those of the
# commit. GitHub runs this same script on a release's tag (scripts/release-file.sh).
set -euo pipefail

if [ "${1-}" != inside ]; then
    root=$(cd "$(dirname "$0")/.." && pwd)
    version=$(sed -n "s/^version = \"\(.*\)\"/\1/p" "$root/Cargo.toml" | head -1)
    name=blik-$version-windows-x86_64
    bash "$root/scripts/windows-build.sh"
    libs=$(bash "$root/scripts/windows-libs.sh")
    # shellcheck source=scripts/windows-image.sh
    . "$root/scripts/windows-image.sh"
    # shellcheck disable=SC2154 # windows-image.sh sets it
    podman run --rm -v "$root":/project:ro -v "$root/target/windows":/target -v "$libs/out/licenses":/licenses:ro \
        -v "${WINDOWS_CRATES:-blik-windows-cargo-registry}":/usr/local/cargo/registry:ro -e TZ=UTC -w /project \
        "$image" bash scripts/windows-zip.sh inside "$name" "${SOURCE_DATE_EPOCH:-$(git -C "$root" log -1 --format=%ct)}"
    ls -l "$root/target/windows/$name.zip"
    exit 0
fi

# --- inside the container ----------------------------------------------------------------------------------------------
name=$2 time=$3
rm -rf /target/zip
out=/target/zip/$name
mkdir -p "$out/licenses/libraries" "$out/licenses/rust" "$out/licenses/fonts"
cp -R /target/blik/. "$out/"
cp LICENSE MANUAL.md "$out/"
cp /licenses/* "$out/licenses/libraries/"
cp crates/blik/assets/LICENSE-* "$out/licenses/fonts/"
# what the compiler puts into every program: gcc's runtime and the one of MinGW-w64
for p in gcc-mingw-w64-base mingw-w64-common; do
    cp "/usr/share/doc/$p/copyright" "$out/licenses/libraries/$p.txt"
done

# the Rust crates inside the program
features=$(sed -n "s/^features=.*-\(chrome-icons.*\)}$/\1/p" scripts/windows-build.sh)
bash pkg/crate-licences.sh "$(echo /usr/local/cargo/registry/src/*)" x86_64-pc-windows-gnu "$features" > "$out/licenses/rust/crates.txt"

cat > "$out/README.txt" <<<"$name

A keyboard-driven viewer for pictures and videos that sorts them into folders.
This is the Windows version, one to try: blik is made for Linux and tested there.

START    Unpack the whole folder anywhere and start blik.exe, or drop a folder on it.
         Keep the lib folder beside blik.exe: videos, comic books and JPEG XL need it.
         Nothing is installed. Press ? for the keys. MANUAL.md has the rest; chapter 20
         is about Windows.

WINDOWS  The program is not signed, so Windows warns at the first start: More info, then
         Run anyway. A PC with Smart App Control on refuses it and has no way around that.

REMOVE   Delete the folder, then %APPDATA%\\blik and %LOCALAPPDATA%\\blik with your
         settings.

LICENCE  GPL-3.0-or-later, without any warranty (LICENSE). The licences of what is built
         in or lies in lib are in licenses. The source of this version, with the scripts
         that made this folder: https://github.com/Pulecz/blik, tag v${name:5:-15}. The
         sources of the libraries: licenses\\libraries\\SOURCES.txt."
sed -i "s/$/\r/" "$out/README.txt"

cd /target/zip
find "$name" -exec touch -d "@$time" {} +
rm -f "/target/$name.zip"
find "$name" | LC_ALL=C sort | zip -q -X -9 -@ "/target/$name.zip"
cd /target && sha256sum "$name.zip" > "$name.zip.sha256"
echo "$name: $(find "zip/$name" -type f | wc -l) files"

