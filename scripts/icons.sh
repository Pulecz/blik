#!/bin/sh
# scripts/icons.sh - what blik needs of its icons beside the SVGs of pkg/icons (T-540): the .ico files that go into blik.exe,
# and the pictures its window carries on Windows and X11 and the first start shows. Run it after a change of an SVG and commit what it writes.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -r "$tmp"' EXIT
for name in blik blik-wink blik-one-eye; do
    for px in 16 20 24 32 48 64 256; do
        rsvg-convert -w $px -h $px "pkg/icons/$name.svg" -o "$tmp/$(printf %03d $px).png"
    done
    magick "$tmp"/*.png -strip -define icon:png-compression-size=256 "pkg/icons/$name.ico"
    rsvg-convert -w 128 -h 128 "pkg/icons/$name.svg" -o "$tmp/window"
    magick "png:$tmp/window" -strip -define png:compression-level=9 "crates/blik/assets/$name-128.png"
done
