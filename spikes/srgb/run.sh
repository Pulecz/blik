#!/bin/sh
# S13: moxcms vs lcms2 (ImageMagick's lcms delegate) converting embedded profiles to sRGB.
# Scratch output in bench/scratch/srgb (gitignored). Usage: sh run.sh
set -e
cd "$(dirname "$0")"
S=../../bench/scratch/srgb
B=./target/release/blik-srgb-spike
cargo build --release --offline
rm -rf "$S"
"$B" gen "$S"
"$B" run "$S"
for f in "$S"/in-*.png; do
    n=$(basename "$f" .png); n=${n#in-}
    # relative colorimetric, no black-point compensation: what the spike asks moxcms for
    if magick "$f" -intent relative -profile "$S/srgb.icc" -strip "$S/ref-$n.png" 2>"$S/ref-$n.err"; then
        if [ -f "$S/mox-$n.png" ]; then "$B" cmp "$S/mox-$n.png" "$S/ref-$n.png"; fi
    else
        echo "$n: ImageMagick refused: $(head -1 "$S/ref-$n.err")"
    fi
done
