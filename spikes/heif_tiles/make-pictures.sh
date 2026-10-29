#!/bin/sh
# S25: the camera-sized grid HEIC (512 px tiles, as phones store them) from a CC0 camera photo.
# The 216 MP grid HEIF (2048 px tiles) is memcap-test's: python -I scripts/memcap-test.py --make
set -e
out=bench/scratch/s25
mkdir -p "$out"
[ -f "$out/cc0-camera-01-grid512.heic" ] || \
    heif-enc --cut-tiles 512 -q 80 -o "$out/cc0-camera-01-grid512.heic" bench/images/public-camera/cc0-camera-01.jpg > /dev/null
heif-info "$out/cc0-camera-01-grid512.heic" 2>/dev/null | grep -E "^image|tiles"
