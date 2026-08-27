#!/usr/bin/env bash
# Generate N solid-color PNGs into DIR for a BOUNDED grid-spike smoke - so the spike can be exercised
# without touching the owner's real photo folders. 12 base variants (different hue + aspect), then copied
# round-robin so generation is fast (12 magick calls + N cheap copies). Each file still decodes per-open.
#
# usage: gen_synthetic.sh [N=2000] DIR
set -eu
N="${1:-2000}"
DIR="${2:?usage: gen_synthetic.sh [N] DIR}"
mkdir -p "$DIR"
base="$DIR/.base"
mkdir -p "$base"
sizes=(200x300 300x200 256x256 400x250)
for k in $(seq 0 11); do
  hue=$(( (k * 30) % 360 ))
  sz=${sizes[$((k % 4))]}
  magick -size "$sz" "xc:hsb(${hue},70%,85%)" "$base/b$k.png"
done
for i in $(seq 1 "$N"); do
  cp "$base/b$((i % 12)).png" "$DIR/img_$(printf '%05d' "$i").png"
done
echo "generated $N PNGs in $DIR (12 base variants)"
