#!/bin/sh
# S24's test picture: 15 CC0 camera photos (4864 x 3648, bench/images/public-camera) joined
# 3 across x 5 down, cropped to 12000 x 18000 (216 MP) and saved as a non-interlaced RGB PNG.
# Native-resolution photo content, so the PNG compresses like a real big photo, not a gradient.
set -e
out=${1:-bench/scratch/s24/cc0-216mp.png}
mkdir -p "$(dirname "$out")"
set --
i=0
while [ "$i" -lt 15 ]; do
    n=$(( i % 9 + 1 ))
    set -- "$@" "bench/images/public-camera/cc0-camera-0$n.jpg"
    i=$(( i + 1 ))
done
tmp="$(dirname "$out")/mosaic.v"
vips arrayjoin "$*" "$tmp" --across 3
vips crop "$tmp" "$out" 0 0 12000 18000
rm -f "$tmp"
vipsheader "$out"
ls -l "$out"
