#!/bin/sh
# S17 corpus: generated clips only (ffmpeg testsrc2), into bench/scratch/s17/corpus (gitignored).
# One folder per clip (cmdbench takes a folder as its corpus), plus grid/ with 50 short clips.
set -e
C="${1:-bench/scratch/s17/corpus}"
mkdir -p "$C"/drone-4k60-h264 "$C"/phone-4k-hevc10 "$C"/phone-1080p60-h264 "$C"/long-1080p30-3min "$C"/trunc-nomoov "$C"/trunc-faststart "$C"/grid
src() { echo "testsrc2=size=$1:rate=$2"; }
ff() { ffmpeg -v error -nostdin -y "$@"; }
ff -f lavfi -i "$(src 3840x2160 60)" -t 10 -c:v libx264 -preset ultrafast -b:v 60M -g 60 -pix_fmt yuv420p "$C"/drone-4k60-h264/clip.mp4
ff -f lavfi -i "$(src 3840x2160 30)" -t 6 -c:v libx265 -preset ultrafast -x265-params log-level=error -pix_fmt yuv420p10le -tag:v hvc1 "$C"/phone-4k-hevc10/clip.mp4
ff -f lavfi -i "$(src 1920x1080 60)" -t 10 -c:v libx264 -preset ultrafast -b:v 20M -g 60 -pix_fmt yuv420p "$C"/phone-1080p60-h264/clip.mp4
ff -f lavfi -i "$(src 1920x1080 30)" -t 180 -c:v libx264 -preset ultrafast -b:v 8M -g 60 -pix_fmt yuv420p "$C"/long-1080p30-3min/clip.mp4
# Truncated: the 4K clip cut to 40 %; without faststart its index (moov) is at the end and gone.
size=$(stat -c %s "$C"/drone-4k60-h264/clip.mp4)
head -c $((size * 4 / 10)) "$C"/drone-4k60-h264/clip.mp4 > "$C"/trunc-nomoov/clip.mp4
ff -i "$C"/drone-4k60-h264/clip.mp4 -c copy -movflags +faststart "$C"/faststart.mp4
size=$(stat -c %s "$C"/faststart.mp4)
head -c $((size * 4 / 10)) "$C"/faststart.mp4 > "$C"/trunc-faststart/clip.mp4
rm "$C"/faststart.mp4
i=0
while [ $i -lt 50 ]; do
    ff -f lavfi -i "$(src 1920x1080 30)" -ss "$i" -t 2 -c:v libx264 -preset ultrafast -b:v 10M -g 30 -pix_fmt yuv420p "$C/grid/g$i.mp4"
    i=$((i + 1))
done
echo "s17 corpus: $(find "$C" -type f | wc -l) files, $(du -sh "$C" | cut -f1)"
