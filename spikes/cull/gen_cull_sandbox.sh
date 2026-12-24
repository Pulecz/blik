#!/usr/bin/env bash
# Build a THROWAWAY cull sandbox: dummy images + the sentinel the spike requires + target subdirs +
# a seeded name collision. Everything here is safe to trash/move/delete. NEVER run the spike on real photos.
#
# usage: gen_cull_sandbox.sh <dir> [N=40]
set -eu
DIR="${1:?usage: gen_cull_sandbox.sh <dir> [N=40]}"
N="${2:-40}"
rm -rf "$DIR"
mkdir -p "$DIR"
# a folder that holds something and was not made here is somebody's: the sentinel would allow a cull there (T-576)
if [ ! -f "$DIR/.blik-cull-sandbox" ] && [ -n "$(ls -A "$DIR")" ]; then
    echo "$DIR is not empty and has no .blik-cull-sandbox: name a new folder" >&2
    exit 1
fi
touch "$DIR/.blik-cull-sandbox" # sentinel: the spike refuses to run in a dir without this
for i in $(seq 1 "$N"); do
  hue=$(( (i * 37) % 360 ))
  magick -size 320x240 "xc:hsb(${hue},70%,85%)" "$DIR/img_$(printf '%03d' "$i").png"
done
mkdir -p "$DIR"/target_1 "$DIR"/target_2 "$DIR"/target_3
# seed a name collision: moving img_001.png into target_1 must rename to 'img_001 (1).png'
cp "$DIR/img_001.png" "$DIR/target_1/img_001.png"
echo "cull sandbox ready: $DIR ($N images; target_1..3; collision seed in target_1)"
