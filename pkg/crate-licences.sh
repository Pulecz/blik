#!/bin/bash
# The licences of the Rust crates inside blik, as one text: pkg/crate-licences.sh SOURCES TARGET FEATURES > crates.txt
# Each different text stands once, under the crates that carry it. SOURCES holds a folder NAME-VERSION for each crate: cargo's own
# registry/src/INDEX, or what `cargo vendor --versioned-dirs` makes. From the root of the sources; asks no network.
# Used by scripts/windows-zip.sh and by the deb (pkg/deb/debian/rules).
set -euo pipefail
sources=$1 target=$2 features=$3
declare -A of text
bare=()
packages=(blik)
[[ ",$features," == *,jxl,* ]] && packages+=(blik-jxl)
while IFS="|" read -r crate licence where; do
    read -r n v _ <<<"$crate"
    dir=$sources/$n-${v#v}
    [ -d "$dir" ] || { echo "crate-licences: no source of $n $v in $sources" >&2; exit 1; }
    found=
    for f in "$dir"/{LICEN[CS]E,COPYING,COPYRIGHT,NOTICE,UNLICENSE}*; do
        [ -f "$f" ] || continue
        sum=$(tr -d "\r" < "$f" | sha256sum | cut -c1-16)
        of[$sum]+="$n ${v#v} ($licence)"$'\n'
        text[$sum]=$f found=1
    done
    [ -n "$found" ] || bare+=("$n ${v#v}: $licence, $where")
done < <(for p in "${packages[@]}"; do
    with=(); [ "$p" = blik ] && with=(--features "$features")
    cargo tree --locked --offline -q --target "$target" -e normal --prefix none -p "$p" --no-default-features \
        "${with[@]}" -f "{p}|{l}|{r}"
done | grep -v "($PWD\|(\*)\|^$" | sort -u)
echo "The Rust crates inside blik. Each licence text stands once, under the crates that carry it."
echo "Rust's own standard library is under MIT or Apache-2.0, https://github.com/rust-lang/rust"
printf "\nCrates whose package has no text of its own:\n"
printf "  %s\n" "${bare[@]}"
for sum in $(printf "%s\n" "${!of[@]}" | sort); do
    printf "\n%s\n%s\n" "$(printf "=%.0s" {1..100})" "${of[$sum]}"
    tr -d "\r" < "${text[$sum]}"
done
echo "crate-licences: ${#of[@]} texts, ${#bare[@]} crates without one" >&2

