#!/bin/sh
# S26: a camera JPEG whose size is not a multiple of 16 (so the lossless turn trims rows), tagged
# orientation 6. The 216 MP turned JPEG is memcap-test's: python -I scripts/memcap-test.py --make
set -e
out=bench/scratch/s26
mkdir -p "$out"
# Two chroma layouts: vips writes 4:4:4 at Q 90 by default (8-row MCUs); phones write 4:2:0
# (16-row MCUs), where 3643 rows leave 11 for the lossless turn to trim.
for sub in 444:off 420:on; do
    pic="$out/cc0-camera-02-4859x3643-${sub%%:*}-turned.jpg"
    if [ ! -f "$pic" ]; then
        vips crop bench/images/public-camera/cc0-camera-02.jpg "${pic}[Q=90,subsample-mode=${sub#*:}]" 0 0 4859 3643 2>/dev/null
        exiftool -q -overwrite_original -Orientation#=6 "$pic"
    fi
    exiftool -s -s -s -ImageSize -Orientation# -YCbCrSubSampling "$pic"
done
