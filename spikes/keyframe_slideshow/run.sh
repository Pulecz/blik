#!/bin/sh
# S23's run: every S22 clip, libmpv in software (plain with libmpv's decoder threads; fast with
# thumbfast's options and 2 threads), 5 runs each, one process per run; then S17's libav tool as it
# stands (`video-preview preview`: the keyframe before 8 points, one decoder thread), 3 runs each.
# Run from the repo root, under bench_kit's busy.py; writes results/<date>.jsonl.
set -e
R="$(pwd)"
C="$R/bench/scratch/s22/clips"
B="$R/spikes/keyframe_slideshow/target/release/keyframe-slideshow"
S17="$R/spikes/video_preview/target/release/video-preview"
OUT="$R/spikes/keyframe_slideshow/results/$(date +%F).jsonl"
: > "$OUT"
for clip in "$C"/*.mkv; do
    for run in 1 2 3 4 5; do
        timeout 60 "$B" "$clip" plain 256 0 >> "$OUT"
        timeout 60 "$B" "$clip" fast 256 2 >> "$OUT"
    done
    for run in 1 2 3; do
        j="$(timeout 120 "$S17" preview "$clip" 256 256 | tail -n 1)"
        echo "{\"clip\":\"$(basename "$clip")\",\"mode\":\"s17-libav\",${j#\{}" >> "$OUT"
    done
done
echo "wrote $OUT ($(wc -l < "$OUT") lines)"
