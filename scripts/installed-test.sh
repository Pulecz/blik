#!/bin/sh
# The headless suites against a built or INSTALLED blik (D-188): chrome, dialog and video tests in
# bench_kit's private headless sway and sound, never the owner's screen or speakers. The agent runs it,
# on the release build before `just dist` and on the installed package after the owner's install; an
# owner script (hNN.sh) never runs it (the owner, 2026-10-17: "I don't want to wait 300s when I have
# to verify the functionality"). Once per binary version: a rerun prints the earlier pass; a failed run
# leaves no marker, so the next run tries again; `just clean` removes the markers with bench/scratch.
# The video suite (~5 min) runs only for a release that changes video code (D-249): VIDEO=auto (the
# default) runs it when a video file changed since the last tag before this version, VIDEO=1 always
# (main.rs's video parts, an eframe / glow / libmpv bump: the session's call, D-199), VIDEO=0 never.
# The plugin, ipc, compare and collage suites follow their areas the same way (D-258): a release runs
# each suite once, here, not also on the dev build.
# The video suite's parts follow their own files the same way (D-263, PART_AREAS in video-test.py);
# VIDEO=all runs every part.
# usage, from the repo root: [VIDEO=auto|1|all|0] [SUITES="chrome ..."] [DRY=1] sh scripts/installed-test.sh [BLIK]
#   (default /usr/bin/blik)
blik=${1:-/usr/bin/blik}
v=$("$blik" --version | awk '{print $2}')
mark="bench/scratch/installed-test-$v.ok"
mkdir -p bench/scratch
# D-258: each headless suite runs once per release, here on the packaged binary, when the release
# touched its area (files changed since the last tag before this version); chrome and dialog always
# (under a minute). SUITES="a b" forces a list; VIDEO=1 / VIDEO=0 force the video part (D-249).
tag=$(git describe --tags --abbrev=0 --exclude="v$v" 2>/dev/null || true)
area() {
    case "$1" in
        video) echo crates/blik/src/video.rs crates/blik/src/video_tiles.rs crates/blik/src/tile_into.rs \
            crates/blik-core/src/videotools.rs scripts/video-test.py ;;
        plugin) echo plugins crates/blik-core/src/plugin.rs crates/blik-core/src/sharpness.rs \
            crates/blik-core/src/lut.rs crates/blik-core/src/xmp.rs scripts/plugin-test.py ;;
        ipc) echo crates/blik-core/src/ipc.rs crates/blik/src/ipc.rs crates/blik-core/src/input.rs \
            scripts/ipc-test.py ;;
        compare) echo crates/blik/src/compare.rs crates/blik-core/src/compare.rs scripts/compare-test.py ;;
        collage) echo crates/blik/src/collage.rs crates/blik-core/src/collage.rs \
            crates/blik-core/src/slideshow.rs scripts/collage-test.py ;;
    esac
}
if [ -n "$SUITES" ]; then
    suites="$SUITES"
    echo "suites: $suites (SUITES)"
else
    suites="chrome dialog"
    for s in video plugin ipc compare collage; do
        case "$s:${VIDEO:-auto}" in
            video:1|video:all) suites="$suites video"; echo "video part: runs (VIDEO=$VIDEO)"; continue ;;
            video:0) echo "NOTE: video part skipped: VIDEO=0"; continue ;;
            video:auto) ;;
            video:*) echo "CHECK FAIL: VIDEO must be auto, 1, all or 0 (D-249, D-263), not '$VIDEO'"; exit 2 ;;
        esac
        # the area's paths split on purpose
        # shellcheck disable=SC2046
        if [ -z "$tag" ]; then
            suites="$suites $s"
            echo "$s part: runs (no earlier tag to compare with)"
        elif git diff --name-only "$tag"..HEAD -- $(area "$s") | grep -q .; then
            suites="$suites $s"
            echo "$s part: runs ($s code changed since $tag)"
        else
            echo "NOTE: $s part skipped: no $s code since $tag (D-258)"
        fi
    done
fi
# D-263: the video suite's parts follow their own files since the last tag; VIDEO=all runs every part
since=$tag
[ "${VIDEO:-auto}" = all ] && since=
if [ -n "$DRY" ]; then
    echo "suites: $suites (DRY: nothing run)"
    case " $suites " in
        *" video "*) DRY=1 SINCE="$since" python -I scripts/video-test.py | sed 's/^/  /' ;;
    esac
    exit 0
fi
if [ -f "$mark" ] && [ "$(cat "$mark.suites" 2>/dev/null)" = "$suites" ]; then
    echo "CHECK ok: the headless suites ($suites) passed for blik $v on $(cat "$mark"); not run again"
    exit 0
fi
# the rig's own load check before the first suite: a busy box stops here, not after ten minutes
python -I scripts/rig-preflight.py || exit 1
fail=0
for t in $suites; do
    out="bench/scratch/installed-test-$t.out"
    echo "== $t-test (blik $v)"
    t0=$(date +%s)
    if BLIK="$blik" BLIK_OLD=none SINCE="$since" python -I -u "scripts/$t-test.py" 2>&1 | tee "$out" \
        | grep --line-buffered -E '^(PASS|FAIL) ' | sed -u -E 's/ -- .*//; s/^/  /' \
        && tail -1 "$out" | grep -qE '^[0-9]+/[0-9]+ checks PASS$'; then
        echo "CHECK ok: $t-test ($(tail -1 "$out"), $(( $(date +%s) - t0 )) s)"
    else
        echo "CHECK FAIL: $t-test ($(tail -1 "$out"), $(( $(date +%s) - t0 )) s)"
        fail=1
    fi
    # D-263: each part's seconds (the video suite prints them), the slowest first
    grep -E '^part [a-z_]+: [0-9]+ s$' "$out" | sort -t: -k2 -n -r | sed 's/^/  /' || true
    # D-231: the release's video suite stays on this PC while it takes under 5 minutes
    if [ "$t" = video ] && [ $(( $(date +%s) - t0 )) -gt 300 ]; then
        echo "NOTE: the video suite took over 5 minutes: trim it or ask the owner (D-231)"
    fi
done
if [ "$fail" = 0 ]; then
    date '+%Y-%m-%d %H:%M' > "$mark"
    echo "$suites" > "$mark.suites"
    for t in $suites; do
        rm -f "bench/scratch/installed-test-$t.out"
    done
fi
rm -rf bench/scratch/chrome bench/scratch/dialog
exit "$fail"
