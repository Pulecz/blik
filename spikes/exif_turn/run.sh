#!/bin/sh
# S26: the four ways on one picture tagged orientation 6. 3 rounds; every run its own process under
# /usr/bin/time (peak RSS); the binary prints its own ms, a checksum and VmHWM. Then the pixel
# comparison against today's way.   sh spikes/exif_turn/run.sh PICTURE
set -e
bin=spikes/exif_turn/target/release/exif-turn
pic=$1
tmp=bench/scratch/s26
mkdir -p "$tmp"
for round in 1 2 3; do
    for mode in today lossless inplace strips:4 strips:8 strips:16; do
        m=${mode%%:*}
        n=${mode#*:}
        [ "$m" = "$n" ] && n=8
        /usr/bin/time -f "time_peak_kb=%M" "$bin" "$m" "$pic" "$n" > "$tmp/run.out" 2> "$tmp/run.err" || {
            cat "$tmp/run.err"
            exit 1
        }
        echo "round=$round $(cat "$tmp/run.out") $(cat "$tmp/run.err")"
    done
done
rm -f "$tmp/run.out" "$tmp/run.err"
"$bin" compare "$pic" 8
