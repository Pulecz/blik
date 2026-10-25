#!/bin/sh
# S24's measurements: every mode in its own process under /usr/bin/time (wall s, peak RSS).
# usage: sh spikes/big_png/run.sh PICTURE LABEL [compare]
# compare: keep the fit result and vips's thumbnail for a pixel check (CC0 pictures only).
# Without it, everything derived from the picture is deleted at the end (the owner's picture
# gives numbers only: no line below prints its name or its pixels).
set -e
pic=$1
label=$2
cmp=${3:-}
bin=spikes/big_png/target/release/big-png
dir=bench/scratch/s24/run-$label
mkdir -p "$dir"
W=3440
H=1440
sw=$(vipsheader -f width "$pic" 2>/dev/null)
sh=$(vipsheader -f height "$pic" 2>/dev/null)
t() {
    /usr/bin/time -f "  process: %e s wall, peak RSS %M KB" "$@" 2>&1 | grep -v openslide || true
}
echo "== $label: ${sw}x${sh}, $(stat -c %s "$pic") bytes, interlaced: $(vipsheader -f interlaced "$pic" 2>/dev/null || echo 0)"
fitout=
[ "$cmp" = compare ] && fitout=$dir/fit.png
r=1
while [ "$r" -le 3 ]; do
    echo "-- run $r"
    t "$bin" full "$pic"
    t "$bin" full-rgba "$pic"
    t "$bin" fit "$pic" "$W" "$H" $fitout
    t "$bin" window "$pic" "$W" "$H" 0.5
    t "$bin" window "$pic" "$W" "$H" 1.0
    t "$bin" tofile "$pic" "$dir/raw.rgba"
    t "$bin" fromfile "$dir/raw.rgba" "$sw" "$sh" "$W" "$H" 0.5
    t "$bin" fromfile "$dir/raw.rgba" "$sw" "$sh" "$W" "$H" 1.0
    rm -f "$dir/raw.rgba"
    t "$bin" fitfile "$pic" "$W" "$H" "$dir/raw.rgba"
    rm -f "$dir/raw.rgba"
    echo "vips thumbnail:"
    t vips thumbnail "$pic" "$dir/vips.png" "$W" --height "$H"
    r=$((r + 1))
done
if [ "$cmp" = compare ]; then
    vips extract_band "$dir/fit.png" "$dir/fit3.v" 0 --n 3 2>/dev/null
    vips subtract "$dir/fit3.v" "$dir/vips.png" "$dir/d.v" 2>/dev/null
    vips abs "$dir/d.v" "$dir/a.v" 2>/dev/null
    echo "fit vs vips thumbnail: mean absolute difference $(vips avg "$dir/a.v" 2>/dev/null) of 255"
    rm -f "$dir/fit3.v" "$dir/d.v" "$dir/a.v"
else
    rm -rf "$dir"
fi
