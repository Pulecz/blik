#!/bin/bash
# S34 arm E (T-287) on a fleet box through exarch's fleet, before desktop (the owner, 2026-11-14: the fleet first).
# Sent: HEAD's scripts/, bench/mpv_ipc.py and spikes/vaapi_black/ (committed files only), the spike binary built
# here, a blik binary (for `PARTS=blackheal`, which writes the route's blik log run.py reads), T-209's CC0 page
# (two photos of public-camera, the four leningradskaya clips of public-videos-1) and one S22 clip; never the
# owner's files. Back: each arm's out.txt and steps.txt and the
# blackheal log, into bench/scratch/fleet-s34-HOST/.
# usage, from the repo root: bash spikes/vaapi_black/fleet.sh HOST "ARGS" ["ARGS" ...]
#   e.g. bash spikes/vaapi_black/fleet.sh testpc "--upload 1888x1416" "--upload 1888x1416 --upload-how raw"
set -e
host=$1
shift
[ -n "$host" ] && [ $# -ge 1 ] || { echo "usage: $0 HOST \"ARGS\" [\"ARGS\" ...]"; exit 2; }
if [ -n "$(git status --porcelain -- scripts bench/mpv_ipc.py spikes/vaapi_black)" ]; then
    echo "CHECK FAIL: scripts/ or spikes/vaapi_black/ differs from HEAD; the fleet ships committed files only"
    exit 2
fi
spike=spikes/vaapi_black/target/release/blik-vaapi-black-spike
blik=${BLIK:-target/release/blik}
for f in "$spike" "$blik"; do
    [ -x "$f" ] || { echo "CHECK FAIL: no $f (cargo build --release in spikes/vaapi_black; just bench-build)"; exit 2; }
done
arms=$(printf '%s|' "$@")
arms=${arms%|}
R=$(basename "$PWD")
dest=bench/scratch/fleet-s34-$host
rm -rf "$dest"
args=(--repo . --paths scripts,bench/mpv_ipc.py,spikes/vaapi_black --dest "$dest" --env "ARMS=$arms"
      --fetch "$R/bench/scratch/s34/*/out.txt,$R/bench/scratch/s34/*/steps.txt,$R/bench/scratch/video/blackheal-blik.log"
      --ship "$spike=$R/$spike" --ship "$blik=$R/bench/bin/blik")
shipped=2
# only what blackheal and run.py read: T-209's page (two CC0 photos, the four CC0 leningradskaya clips) and the one
# S22 clip video-test's start checks for
for f in bench/images/public-camera/cc0-camera-01.jpg bench/images/public-camera/cc0-camera-02.jpg \
         bench/images/public-videos-1/vhd-leningradskaya-aerial-* bench/scratch/s22/clips/h264-1080p60.mkv; do
    [ -f "$f" ] || { echo "CHECK FAIL: no $f here (bench/make-sets.py / make-clips.sh first)"; exit 2; }
    args+=(--ship "$f=$R/$f") && shipped=$(( shipped + 1 ))
done
log=bench/scratch/fleet-s34-$host.log
echo "== S34 arm E on $host: $# arm(s), $shipped files shipped, log in $log"
t0=$(date +%s)
set +e
python -I ../bench_kit/tools/fleet.py run "$host" "${args[@]}" -- sh spikes/vaapi_black/box.sh </dev/null 2>&1 | tee "$log"
rc=${PIPESTATUS[0]}
set -e
echo "CHECK $([ "$rc" = 0 ] && echo ok || echo FAIL): S34 on $host, rc $rc, $(( $(date +%s) - t0 )) s by the clock"
exit "$rc"
