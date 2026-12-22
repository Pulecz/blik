#!/bin/bash
# S23 again for T-498: long files, one keyframe at each of 8 places; an index, an index at the end, none.
# usage, from the repo root: bash spikes/keyframe_slideshow/long.sh (4 GB in TMPDIR, left there)
set -eu
R=$(pwd)
C=$R/bench/scratch/s22/clips
D=$(mktemp -d "${TMPDIR:-/tmp}/blik-long.XXXX")
export CARGO_TARGET_DIR="$D/target"
cargo build --release --offline --manifest-path "$R/spikes/keyframe_slideshow/Cargo.toml" 2>&1 | tail -1
B=$D/target/release/keyframe-slideshow
long() { ffmpeg -hide_banner -loglevel error -stream_loop "$3" -i "$C/$1" -map 0:v -c copy "$D/$2"; }
long h264-1080p60.mkv h264-1080p60-10min.mkv 19 &
long h264-1080p60.mkv h264-1080p60-10min.mp4 19 &
long h264-1080p60.mkv h264-1080p60-10min.ts 19 &
long hdr10-hevc-2160p30.mkv hdr10-hevc-2160p30-5min.mkv 9 &
wait
ls -la "$D" | awk '{print $5, $9}'
for run in 1 2 3; do
    for f in "$D"/*min.*; do timeout 60 "$B" "$f" fast 384 2; done
done | tee "$D/out.jsonl" | cut -c1-260
echo "in $D"
