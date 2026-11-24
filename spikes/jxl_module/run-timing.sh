#!/bin/bash
# S35 points 3 and 4 (RUN.md), on a fleet box or this PC: decode time through the module against the linked build,
# 20 runs each on one pinned core, in the order host, linked, host, linked; then the start times.
# Run from a folder holding host, linked, libjxlmod.so and fixtures/: bash run-timing.sh
set -e
cd "$(dirname "$0")"
mkdir -p out
F=fixtures
cjxl -q fixtures/cc0-camera-01.jpg $F/cam-jpeg-transcode.jxl > /dev/null 2>&1 || cjxl fixtures/cc0-camera-01.jpg $F/cam-jpeg-transcode.jxl
cjxl --lossless_jpeg=0 -d 1 fixtures/cc0-camera-01.jpg $F/cam-d1.jxl > /dev/null 2>&1
ls -l $F/*.jxl | awk '{print "fixture", $5, $9}'
core=2
for round in 1 2; do
    echo "== round $round: host (module)"
    taskset -c $core ./host --repeat 20 $F/*.jxl
    echo "== round $round: linked"
    taskset -c $core ./linked --repeat 20 $F/*.jxl
done
echo "== the module's size"
stat -c '%s %n' libjxlmod.so host linked
echo "== start, 300 runs each, alternating, ms per start"
for b in host linked host linked; do
    t0=$(date +%s%N)
    for _ in $(seq 300); do taskset -c $core ./$b --none; done
    t1=$(date +%s%N)
    echo "start $b $(( (t1 - t0) / 300000 )) us"
done
echo "== uname / libjxl"
uname -r
pacman -Q libjxl
