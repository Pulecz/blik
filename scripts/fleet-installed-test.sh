#!/bin/bash
# T-239 (D-294): installed-test's suites on a fleet box (testpc) through exarch's fleet, while this box is busy.
# Sent: HEAD's scripts/ and bench/mpv_ipc.py (committed files only, so scripts/ must match HEAD), the blik binary,
# its JPEG XL module (T-347), the generated clips (S22's and the parts' kept ones, T-397) and the CC0 sets public-camera, public-strips and public-videos-1; never the owner's files.
# uosc 5.13.0 and thumbfast (public mpv scripts) go from mpvtender's plugin folder, so the uosc checks run there
# too (T-244, D-299); never the owner's mpv config.
# Only the suites' output comes back. The box has no git, so every part of a picked suite runs there.
# BUDGET, LANES, VIDEO, PARTS, BARS and PALETTE_BENCH go along (PARTS=a,b: those video parts only, a check while
# a feature is built; BARS=name=ms: a speed bar for the run, D-295; PALETTE_BENCH=1: chrome-test runs only
# the palette's 100000-name timing, image_viewer_organizator:B-85; START_BENCH=1: only blik's start to its
# window's map, T-439; CV_HWDEC=vaapi-copy: the collage's cores on that hwdec; REPEAT=N: the suites N times
# from one shipment, T-283).
# usage, from the repo root: sh scripts/fleet-installed-test.sh BLIK HOST "SUITES"
set -e
blik=$1; host=$2; suites=$3
[ -n "$blik" ] && [ -n "$host" ] && [ -n "$suites" ] || { echo "usage: $0 BLIK HOST \"SUITES\""; exit 2; }
if [ -n "$(git status --porcelain -- scripts bench/mpv_ipc.py)" ]; then
    echo "CHECK FAIL: scripts/ differs from HEAD; the fleet ships HEAD's committed files only: commit first (D-294)"
    exit 2
fi
for d in bench/scratch/s22/clips bench/images/public-camera bench/images/public-strips bench/images/public-videos-1; do
    if [ -z "$(ls "$d" 2>/dev/null)" ]; then
        echo "CHECK FAIL: $d is empty here; it ships to $host (make-clips.sh / bench/make-sets.py first)"
        exit 2
    fi
done
v=$("$blik" --version | awk '{print $2}')
R=$(basename "$PWD")
dest=bench/scratch/fleet-$host
rm -rf "$dest"
# shellcheck disable=SC2054 # --paths takes the fleet's comma list
# one --fetch, a comma list: fleet.py keeps the last --fetch given, so a second one drops the first
args=(--repo . --paths scripts,bench/mpv_ipc.py --dest "$dest"
      --fetch "$R/bench/scratch/installed-test-*.out,$R/bench/scratch/video/*.ppm,$R/bench/scratch/video-clips/*" \
      --ship "$blik=$R/bench/bin/blik" --ship "pkg/blik-link.desktop=$R/pkg/blik-link.desktop")
shipped=2
# JPEG XL's module goes beside the binary, where a binary that is not /usr/bin/blik looks first (T-347):
# beside a dev binary, or the package's /usr/lib/blik one for /usr/bin/blik
module="$(dirname "$blik")/libblik_jxl.so"
[ "$blik" = /usr/bin/blik ] && module=/usr/lib/blik/libblik_jxl.so
# an extracted package (PKG/usr/bin/blik) keeps it in PKG/usr/lib/blik, where the package installs it:
# shipped beside the binary all the same (0.6.126's first testpc run had no module, 4 + 1 FAILs)
[ -f "$module" ] || module="$(dirname "$blik")/../lib/blik/libblik_jxl.so"
if [ -f "$module" ]; then
    args+=(--ship "$module=$R/bench/bin/libblik_jxl.so") && shipped=$(( shipped + 1 ))
fi
# the fixtures chrome-test reads (T-347's JPEG XL, T-340's P3 card, T-355's template, whose every
# setting it turns on): committed, generated test data
for f in bench/scratch/s22/clips/*.mkv bench/images/public-camera/* bench/images/public-strips/* \
         bench/images/public-videos-1/* crates/blik-core/testdata/jxl-lossless.jxl \
         crates/blik-core/testdata/colour-p3.png crates/blik-core/default-config.toml \
         crates/blik-core/src/input/command.rs; do
    [ -f "$f" ] && args+=(--ship "$f=$R/$f") && shipped=$(( shipped + 1 ))
done
# T-397: the video suite's generated clips, kept here by their ffmpeg arguments (video-test.py cached_clip):
# the box runs in a fresh temp dir each time, so a clip it made comes back by --fetch (below) and goes out again
# with the next run instead of being encoded there again
for f in bench/scratch/video-clips/*; do
    [ -f "$f" ] && args+=(--ship "$f=$R/$f") && shipped=$(( shipped + 1 ))
done
# uosc (LGPL-2.1) and thumbfast (MPL-2.0), public code, from mpvtender's copy (T-244, D-299)
plugins=$HOME/.local/share/mpvtender/plugins
if [ -d "$plugins/uosc/src/uosc" ]; then
    while IFS= read -r f; do
        args+=(--ship "$f=$R/bench/plugins/uosc/${f#"$plugins/uosc/src/uosc/"}") && shipped=$(( shipped + 1 ))
    done < <(find "$plugins/uosc/src/uosc" -xdev -type f | sort)
fi
[ -f "$plugins/thumbfast/thumbfast.lua" ] \
    && args+=(--ship "$plugins/thumbfast/thumbfast.lua=$R/bench/plugins/thumbfast.lua") && shipped=$(( shipped + 1 ))
for k in BUDGET LANES VIDEO PARTS LOOK BARS PALETTE_BENCH START_BENCH START_RUNS CV_HWDEC REPEAT; do
    [ -n "${!k:-}" ] && args+=(--env "$k=${!k}")
done
log=bench/scratch/installed-test-$host.log
echo "== the suites ($suites) for blik $v on $host (D-294): $shipped files shipped, log in $log"
t0=$(date +%s)
set +e
# FLEET=0 there: the box runs its own suites, never ships them on; $PWD expands on the box, where the shipped
# uosc and thumbfast are (a missing one prints the part's NOTE line)
# shellcheck disable=SC2016
# REPEAT=N (a hunt, T-283): the suites N times on the box from one shipment, each run headed `== repeat i of N`
# and its rc; the last run's rc is the result
python -I ../bench_kit/tools/fleet.py run "$host" "${args[@]}" -- \
    env SUITES="$suites" FLEET=0 sh -c 'i=1; n=${REPEAT:-1}; rc=0; while [ "$i" -le "$n" ]; do
        [ "$n" -gt 1 ] && echo "== repeat $i of $n"
        BLIK_UOSC="$PWD/bench/plugins/uosc" BLIK_THUMBFAST="$PWD/bench/plugins/thumbfast.lua" \
            sh scripts/installed-test.sh "$PWD/bench/bin/blik"; rc=$?
        [ "$n" -gt 1 ] && echo "== repeat $i of $n: rc $rc"
        i=$((i + 1)); done; exit "$rc"' </dev/null 2>&1 | tee "$log"
rc=${PIPESTATUS[0]}
set -e
# the suites' own output comes back (CC0 sets and generated clips only): each FAIL again with its numbers (T-228),
# which installed-test's summary cuts at ` -- `
for f in "$dest/$R"/bench/scratch/installed-test-*.out; do
    [ -f "$f" ] && grep -E '^FAIL  .* -- ' "$f" | awk '!seen[$0]++' | sed 's/^/  /'
done
# T-397: the clips the box made this run join the kept ones here (a name is the hash of its ffmpeg arguments,
# so a name already here is the same clip and stays). Taken are plain files with such a name, no links; one that was
# sent and comes back changed is a FAIL (T-576)
mkdir -p bench/scratch/video-clips
while IFS= read -r f; do
    kept=bench/scratch/video-clips/${f##*/}
    if [ ! -e "$kept" ] && [ ! -L "$kept" ]; then
        mv "$f" "$kept"
    elif ! cmp -s "$f" "$kept"; then
        echo "CHECK FAIL: the clip ${f##*/} came back changed from $host; it stays in ${f%/*}" && rc=1
    fi
done < <(find "$dest/$R/bench/scratch/video-clips" -xdev -maxdepth 1 -type f -regextype posix-extended \
    -regex ".*/[0-9a-f]{20}[.][a-z0-9]{2,5}" 2>/dev/null | sort)
# a part's grabs at a FAIL (the parts' own synthetic clips), for a look here; a parallel run's rig keeps its
# own scratch one level deeper (video/rK/PART/*.ppm, T-248), so at any depth
if [ -d "$dest/$R/bench/scratch/video" ]; then
    find "$dest/$R/bench/scratch/video" -xdev -type f -name '*.ppm' | sort | sed 's/^/  grab: /'
fi
echo "CHECK $([ "$rc" = 0 ] && echo ok || echo FAIL): the suites on $host, rc $rc, $(( $(date +%s) - t0 )) s by the clock"
exit "$rc"
