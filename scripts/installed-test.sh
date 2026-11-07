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
# usage, from the repo root: [VIDEO=auto|1|0] sh scripts/installed-test.sh [BLIK]   (default /usr/bin/blik)
blik=${1:-/usr/bin/blik}
v=$("$blik" --version | awk '{print $2}')
mark="bench/scratch/installed-test-$v.ok"
mkdir -p bench/scratch
video=${VIDEO:-auto}
case "$video" in
    auto)
        # the last tag that is not this version's own (a rerun after the tag compares the same)
        tag=$(git describe --tags --abbrev=0 --exclude="v$v" 2>/dev/null || true)
        if [ -z "$tag" ]; then
            video=1
            why="no earlier tag to compare with"
        elif git diff --name-only "$tag"..HEAD -- crates/blik/src/video.rs crates/blik/src/video_tiles.rs \
            crates/blik/src/tile_into.rs crates/blik-core/src/videotools.rs scripts/video-test.py | grep -q .; then
            video=1
            why="video code changed since $tag"
        else
            video=0
            why="no video code since $tag"
        fi
        ;;
    1) why="VIDEO=1" ;;
    0) why="VIDEO=0" ;;
    *)
        echo "CHECK FAIL: VIDEO must be auto, 1 or 0 (D-249), not '$video'"
        exit 2
        ;;
esac
if [ "$video" = 1 ]; then
    suites="chrome dialog video"
    echo "video part: runs ($why)"
else
    suites="chrome dialog"
    echo "NOTE: video part skipped: $why (D-249; VIDEO=1 runs it)"
fi
if [ -f "$mark" ] && ! { [ "$video" = 1 ] && grep -q "video skipped" "$mark"; }; then
    echo "CHECK ok: the headless suites passed for blik $v on $(cat "$mark"); not run again"
    exit 0
fi
# the rig's own load check before the first suite: a busy box stops here, not after ten minutes
python -I scripts/rig-preflight.py || exit 1
fail=0
for t in $suites; do
    out="bench/scratch/installed-test-$t.out"
    echo "== $t-test (blik $v)"
    t0=$(date +%s)
    if BLIK="$blik" BLIK_OLD=none python -I -u "scripts/$t-test.py" 2>&1 | tee "$out" \
        | grep --line-buffered -E '^(PASS|FAIL) ' | sed -u -E 's/ -- .*//; s/^/  /' \
        && tail -1 "$out" | grep -qE '^[0-9]+/[0-9]+ checks PASS$'; then
        echo "CHECK ok: $t-test ($(tail -1 "$out"), $(( $(date +%s) - t0 )) s)"
    else
        echo "CHECK FAIL: $t-test ($(tail -1 "$out"), $(( $(date +%s) - t0 )) s)"
        fail=1
    fi
    # D-231: the release's video suite stays on this PC while it takes under 5 minutes
    if [ "$t" = video ] && [ $(( $(date +%s) - t0 )) -gt 300 ]; then
        echo "NOTE: the video suite took over 5 minutes: trim it or ask the owner (D-231)"
    fi
done
if [ "$fail" = 0 ]; then
    if [ "$video" = 1 ]; then
        date '+%Y-%m-%d %H:%M (chrome, dialog, video)' > "$mark"
    else
        date "+%Y-%m-%d %H:%M (chrome, dialog; video skipped: $why)" > "$mark"
    fi
    rm -f bench/scratch/installed-test-chrome.out bench/scratch/installed-test-dialog.out \
        bench/scratch/installed-test-video.out
fi
rm -rf bench/scratch/chrome bench/scratch/dialog
exit "$fail"
