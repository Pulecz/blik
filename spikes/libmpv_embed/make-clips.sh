#!/bin/sh
# S22 test clips (RUN.md): ffmpeg's testsrc2 (a moving pattern with a frame counter) and a sine tone
# that beeps once a second, 30 s each. Generated here, ours and free to publish (D-153); no download.
# usage: sh spikes/libmpv_embed/make-clips.sh [OUT]   (default bench/scratch/s22/clips)
set -e
OUT="${1:-bench/scratch/s22/clips}"
mkdir -p "$OUT"
clip() {
    name="$1"; size="$2"; rate="$3"; shift 3
    if [ -f "$OUT/$name.mkv" ]; then echo "have $name"; return; fi
    echo "make $name"
    ffmpeg -hide_banner -loglevel error -y \
        -f lavfi -i "testsrc2=size=$size:rate=$rate:duration=30" \
        -f lavfi -i "sine=frequency=440:beep_factor=4:duration=30" \
        "$@" -c:a aac -b:a 128k -shortest "$OUT/$name.mkv.part.mkv"
    mv "$OUT/$name.mkv.part.mkv" "$OUT/$name.mkv"
}
X264="-c:v libx264 -preset veryfast -crf 20 -g 120 -pix_fmt yuv420p"
X265="-c:v libx265 -preset veryfast -crf 22 -g 120 -pix_fmt yuv420p -x265-params log-level=error"
SVT="-c:v libsvtav1 -preset 10 -crf 32 -g 120 -pix_fmt yuv420p"
clip h264-1080p60 1920x1080 60 $X264
clip hevc-1080p60 1920x1080 60 $X265
clip av1-1080p60 1920x1080 60 $SVT
clip h264-2160p30 3840x2160 30 $X264
clip hevc-2160p60 3840x2160 60 $X265
clip av1-2160p60 3840x2160 60 $SVT
# HDR: 10-bit HEVC tagged BT.2020 with PQ (HDR10, mastering metadata) and with HLG
clip hdr10-hevc-2160p30 3840x2160 30 -c:v libx265 -preset veryfast -crf 22 -g 60 -pix_fmt yuv420p10le \
    -color_primaries bt2020 -color_trc smpte2084 -colorspace bt2020nc \
    -x265-params "log-level=error:hdr10=1:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc:master-display=G(13250,34500)B(7500,3000)R(34000,16000)WP(15635,16450)L(10000000,1):max-cll=1000,400"
clip hlg-hevc-1080p60 1920x1080 60 -c:v libx265 -preset veryfast -crf 22 -g 120 -pix_fmt yuv420p10le \
    -color_primaries bt2020 -color_trc arib-std-b67 -colorspace bt2020nc \
    -x265-params "log-level=error:colorprim=bt2020:transfer=arib-std-b67:colormatrix=bt2020nc"
ls -la "$OUT"
