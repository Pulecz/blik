#!/bin/bash
# The Windows version as people download it (T-548, D-452): scripts/windows-zip.sh
# Builds blik (windows-build.sh) and writes target/windows/blik-VERSION-windows-x86_64.zip and its .sha256: one folder with
# blik.exe, lib/, licenses/, the manual and a README.txt, to unpack and start. Names, order and times inside are those of the
# commit. GitHub runs this same script on a release's tag (.github/workflows/windows.yml).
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
        -v blik-windows-cargo-registry:/usr/local/cargo/registry -e TZ=UTC -w /project \
        "$image" bash scripts/windows-zip.sh inside "$name" "$(git -C "$root" log -1 --format=%ct)"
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

# the Rust crates inside the program: each different licence text once, with the crates it is of
declare -A of text
bare=()
while IFS="|" read -r crate licence where; do
    read -r n v _ <<<"$crate"
    dir=$(echo /usr/local/cargo/registry/src/*/"$n-${v#v}")
    [ -d "$dir" ] || { echo "windows-zip: no source of $n $v" >&2; exit 1; }
    found=
    for f in "$dir"/{LICEN[CS]E,COPYING,COPYRIGHT,NOTICE,UNLICENSE}*; do
        [ -f "$f" ] || continue
        sum=$(tr -d "\r" < "$f" | sha256sum | cut -c1-16)
        of[$sum]+="$n ${v#v} ($licence)"$'\n'
        text[$sum]=$f found=1
    done
    [ -n "$found" ] || bare+=("$n ${v#v}: $licence, $where")
done < <(for p in blik blik-jxl; do
    features=(); [ $p = blik ] && features=(--features "$(sed -n "s/^features=.*-\(chrome-icons.*\)}$/\1/p" scripts/windows-build.sh)")
    cargo tree --locked --offline -q --target x86_64-pc-windows-gnu -e normal --prefix none -p $p --no-default-features \
        "${features[@]}" -f "{p}|{l}|{r}"
done | grep -v "(/project\|(\*)\|^$" | sort -u)
{
    echo "The Rust crates in blik.exe and blik_jxl.dll. Each licence text stands once, under the crates that carry it."
    echo "Rust's own standard library is under MIT or Apache-2.0, https://github.com/rust-lang/rust"
    printf "\nCrates whose package has no text of its own:\n"
    printf "  %s\n" "${bare[@]}"
    for sum in $(printf "%s\n" "${!of[@]}" | sort); do
        printf "\n%s\n%s\n" "$(printf "=%.0s" {1..100})" "${of[$sum]}"
        tr -d "\r" < "${text[$sum]}"
    done
} > "$out/licenses/rust/crates.txt"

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
echo "$name: $(find "zip/$name" -type f | wc -l) files, ${#of[@]} licence texts of crates, ${#bare[@]} crates without one"

