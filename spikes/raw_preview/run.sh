#!/bin/sh
# S7: the three readers on bench/images/public-raw and on copies turned by exiftool
# (Orientation 6 written into each copy's IFD0, the pixels untouched), into results/.
set -e
cd "$(dirname "$0")"
SET=../../bench/images/public-raw
mkdir -p turned results
for f in "$SET"/raw-*; do
    t="turned/$(basename "$f")"
    [ -f "$t" ] || exiftool -q -q -n -Orientation=6 -o "$t" "$f" || echo "exiftool could not turn $f"
done
cargo build --release -q
log="results/$(date +%F)-public-raw.log"
{
    echo "# $(date -Is) $(uname -n), LibRaw $(pacman -Q libraw | cut -d' ' -f2), rawler 0.8.0"
    ./target/release/raw-preview "$SET"/raw-*
    echo "# turned copies (Orientation 6)"
    ./target/release/raw-preview turned/raw-*
} | tee "$log"
