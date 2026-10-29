#!/bin/sh
# S25: whole vs tiles on one picture. 3 rounds; every decode is its own process under /usr/bin/time
# (peak RSS); the binary prints its own ms, checksum and VmHWM. Then the pixel diff and 20 runs of
# 8 threads (equal checksums, no crash).   sh spikes/heif_tiles/run.sh PICTURE
set -e
bin=spikes/heif_tiles/target/release/heif-tiles
pic=$1
tmp=bench/scratch/s25
mkdir -p "$tmp"
"$bin" info "$pic"
for round in 1 2 3; do
    for mode in ${MODES:-whole tiles:1 tiles:2 tiles:4 tiles:8 tilesctx:1 tilesctx:2 tilesctx:4 tilesctx:8}; do
        m=${mode%%:*}
        t=${mode#*:}
        [ "$m" = "$t" ] && t=1
        /usr/bin/time -f "time_peak_kb=%M" "$bin" "$m" "$pic" "$t" > "$tmp/run.out" 2> "$tmp/run.err" || {
            cat "$tmp/run.err"
            exit 1
        }
        echo "round=$round $(cat "$tmp/run.out") $(cat "$tmp/run.err")"
    done
done
rm -f "$tmp/run.out" "$tmp/run.err"
"$bin" diff "$pic" 8
i=0
while [ $i -lt 20 ]; do
    "$bin" tilesctx "$pic" 8 | sed "s/^/stable=$i /"
    i=$((i + 1))
done
