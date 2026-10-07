#!/bin/sh
# S11: test frames from drone videos. The OWNER runs this; the frames stay on the owner's disk.
# usage: sh extract.sh OUTDIR VIDEO_OR_FOLDER...
# A folder means its .mp4 / .mov files (any case), by name. At most $S11_MAX videos (default 5).
# Per video: three 10 s segments at 15 %, 50 % and 85 % of its length, every other frame (60 fps ->
# 30 per second), 640 px wide JPEG. Names vNNsM_FFFFF.jpg: the prefix (video NN, segment M) is
# the truth set the spike scores against. Prints counts only, never a file name.
set -e
out=$1
[ -n "$out" ] && [ $# -ge 2 ] || { echo "usage: sh extract.sh OUTDIR VIDEO_OR_FOLDER..."; exit 2; }
shift
max=${S11_MAX:-5}
mkdir -p "$out"
list=$(mktemp)
trap 'rm -f "$list"' EXIT
for a in "$@"; do
    if [ -d "$a" ]; then
        find "$a" -maxdepth 1 -type f \( -iname '*.mp4' -o -iname '*.mov' \) | sort >>"$list"
    else
        printf '%s\n' "$a" >>"$list"
    fi
done
n=0
skipped=0
while IFS= read -r v; do
    [ "$n" -lt "$max" ] || break
    dur=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$v" </dev/null)
    # Three 10 s segments must not overlap: shorter videos are skipped.
    if [ "$(awk -v d="$dur" 'BEGIN { print (d >= 40) }')" != 1 ]; then
        skipped=$((skipped + 1))
        continue
    fi
    n=$((n + 1))
    s=0
    for pct in 15 50 85; do
        s=$((s + 1))
        start=$(awk -v d="$dur" -v p="$pct" 'BEGIN { x = d * p / 100 - 5; if (x < 0) x = 0; printf "%.2f", x }')
        tag=$(printf 'v%02ds%d' "$n" "$s")
        ffmpeg -nostdin -v error -ss "$start" -t 10 -i "$v" \
            -vf "select=not(mod(n\,2)),scale=640:-2" -fps_mode vfr -q:v 3 "$out/${tag}_%05d.jpg"
    done
done <"$list"
echo "videos=$n skipped_short=$skipped frames=$(find "$out" -name '*.jpg' | wc -l)"
