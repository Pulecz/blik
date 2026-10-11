#!/bin/sh
# S17 frame sheets (H-56): generated clips whose right colours are known, into
# bench/scratch/s17/look (gitignored). Each solid clip is the RGB colour 0x3080C0 = (48, 128, 192)
# turned into YUV with a stated matrix and range; a decoder that reads the tags gives it back.
# Plus testsrc (its frame counter shows the 9 sheet cells are 9 moments in order) and a 4K HEVC
# 10-bit testsrc2 (the phone-like clip).
set -e
C="${1:-bench/scratch/s17/look}"
mkdir -p "$C"
ff() { ffmpeg -v error -nostdin -y "$@"; }
# solid NAME SIZE MATRIX RANGE [TAG ARGS...]
solid() {
    n=$1 s=$2 m=$3 r=$4
    shift 4
    ff -f lavfi -i "color=c=0x3080C0:s=$s:r=30" -t 2 \
        -vf "scale=out_color_matrix=$m:out_range=$r,format=yuv420p" \
        -c:v libx264 -preset ultrafast -qp 0 "$@" "$C/$n.mp4"
}
solid solid-709-tv 1920x1080 bt709 tv \
    -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv
solid solid-601-tv 640x480 bt601 tv \
    -colorspace smpte170m -color_primaries smpte170m -color_trc smpte170m -color_range tv
solid solid-709-pc 1920x1080 bt709 pc \
    -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range pc
solid solid-709-untagged 1920x1080 bt709 tv
ff -f lavfi -i "testsrc=size=1280x720:rate=30" -t 10 -c:v libx264 -preset ultrafast -g 30 \
    -pix_fmt yuv420p -colorspace bt709 -color_primaries bt709 -color_trc bt709 "$C/testsrc-720p.mp4"
ff -f lavfi -i "testsrc2=size=3840x2160:rate=30" -t 6 -c:v libx265 -preset ultrafast \
    -x265-params log-level=error -pix_fmt yuv420p10le -tag:v hvc1 -colorspace bt709 \
    -color_primaries bt709 -color_trc bt709 "$C/testsrc2-4k-hevc10.mp4"
echo "s17 look corpus: $(find "$C" -type f | wc -l) files, $(du -sh "$C" | cut -f1)"
