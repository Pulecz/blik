#!/bin/sh
# The headless suites against a built or INSTALLED blik (D-188): chrome, dialog and video tests in
# bench_kit's private headless sway and sound, never the owner's screen or speakers. The agent runs it,
# on the release build before `just dist` and on the installed package after the owner's install; an
# owner script (hNN.sh) never runs it (the owner, 2026-10-17: "I don't want to wait 300s when I have
# to verify the functionality"). Once per binary version: a rerun prints the earlier pass; a failed run
# leaves no marker, so the next run tries again; `just clean-scratch yes` removes the markers.
# The video suite (~5 min) runs only for a release that changes video code (D-249): VIDEO=auto (the
# default) runs it when a video file changed since the last tag before this version, VIDEO=1 always
# (main.rs's video parts, an eframe / glow / libmpv bump: the session's call, D-199), VIDEO=0 never.
# The plugin, ipc, compare and collage suites follow their areas the same way (D-258): a release runs
# each suite once, here, not also on the dev build.
# The video suite's parts follow their own files the same way (D-263, PART_AREAS in video-test.py);
# VIDEO=all runs every part.
# Each suite has a time budget per box (T-238, scripts/suite-budgets.txt): a suite past it FAILs, a suite
# with no row for this box refuses before the first run; BUDGET=N sets every budget to N s.
# The video suite runs first; the others after it side by side, one per lane, their timing checks alone
# after (T-276, D-314, scripts/suite-lanes.py; LANES=N sets the lanes), with their phase's own budget.
# PARTS=a,b runs those video parts only (a feature's own check on a fleet box): no pass is marked; nor with
# PALETTE_BENCH or START_BENCH, whose chrome-test runs its bench only.
# LOOK=a,b runs those parts of look-test only (no pass is marked).
# BARS=name=ms sets a speed bar for the run (D-295, scripts/speed-bars.txt; the watched failure).
# usage, from the repo root: [VIDEO=auto|1|all|0] [SUITES="chrome ..."] [DRY=1] [FLEET=testpc|0] [FORCE_FLEET=1]
#   [BUDGET=N] [PARTS=a,b] [BARS=name=ms] sh scripts/installed-test.sh [BLIK]
#   (default /usr/bin/blik)
blik=${1:-/usr/bin/blik}
# A package extracted for the test (bench/scratch/pkg-X/usr/bin/blik) has its JPEG XL module in
# usr/lib/blik, where only /usr/bin/blik looks; a binary elsewhere looks beside itself (T-347), so the
# package's own module is copied there (and shipped from there to a fleet box)
here=$(dirname "$blik")
if [ "$blik" != /usr/bin/blik ] && [ ! -e "$here/libblik_jxl.so" ] && [ -f "$here/../lib/blik/libblik_jxl.so" ]; then
    cp "$here/../lib/blik/libblik_jxl.so" "$here/libblik_jxl.so"
    echo "NOTE: the package's JPEG XL module copied beside $blik (T-347)"
fi
v=$("$blik" --version | awk '{print $2}')
mark="bench/scratch/installed-test-$v.ok"
mkdir -p bench/scratch
# D-258: each headless suite runs once per release, here on the packaged binary, when the release
# touched its area (files changed since the last tag before this version); chrome, dialog, look and window (T-631) always
# (about a minute each). SUITES="a b" forces a list; VIDEO=1 / VIDEO=0 force the video part (D-249).
tag=$(git describe --tags --abbrev=0 --exclude="v$v" 2>/dev/null || true)
area() {
    case "$1" in
        video) echo crates/blik/src/video.rs crates/blik/src/video/ crates/blik/src/video_tiles.rs crates/blik/src/video_tiles/ \
            crates/blik/src/tile_into.rs \
            crates/blik-core/src/videotools.rs scripts/video-test.py ;;
        plugin) echo plugins crates/blik-core/src/plugin.rs crates/blik-core/src/sharpness.rs \
            crates/blik-core/src/lut.rs crates/blik-core/src/xmp.rs scripts/plugin-test.py ;;
        ipc) echo crates/blik-core/src/ipc.rs crates/blik/src/ipc.rs crates/blik-core/src/input.rs crates/blik-core/src/input/ \
            scripts/ipc-test.py ;;
        compare) echo crates/blik/src/compare.rs crates/blik-core/src/compare.rs scripts/compare-test.py ;;
        answer) echo crates/blik-core/src/input/ crates/blik/src/app/answers.rs crates/blik/src/app/commands.rs \
            crates/blik/src/list_filter.rs scripts/answer-test.py ;;
        collage) echo crates/blik/src/collage.rs crates/blik-core/src/collage.rs \
            crates/blik-core/src/slideshow.rs scripts/collage-test.py ;;
        settings) echo crates/blik/src/settings.rs crates/blik/src/settings/ crates/blik/src/app/settings_live.rs \
            crates/blik-core/src/config/ crates/blik-core/default-config.toml scripts/settings-test.py ;;
    esac
}
# T-288: a suite whose files did not change still runs when a changed main.rs item names its word
# (D-289's rule B by item; SUITE_WORDS in video-test.py); `hit` holds the items. The video suite's own
# parts read main.rs's items themselves (D-289).
main_items() {
    hit=
    [ "$1" = video ] && return 1
    # main.rs and what was split out of it (T-531)
    changed=$(git diff --name-only "$tag"..HEAD -- crates/blik/src/main.rs crates/blik/src/app.rs crates/blik/src/app/)
    [ -n "$changed" ] || return 1
    # shellcheck disable=SC2086 # one path a word
    hit=$(ITEMS=$1 SINCE=$tag python -I scripts/video-test.py $changed)
    rc=$?
    if [ "$rc" -gt 1 ]; then
        echo "CHECK FAIL: main.rs's items for the $1 suite (exit $rc): $hit"
        exit 2
    fi
    [ "$rc" -eq 0 ]
}
# T-351: the plugin suite also runs when the WASM engine moved: wasmtime or its cranelift / pulley family in
# Cargo.lock (a pin's bump moves them together), or blik-core's wasmtime line; another crate's bump counts nothing.
engine() {
    awk '/^name = /{n=$3} /^version = /{if (n ~ /^"(wasmtime|cranelift|pulley)/) print n, $3}'
}
engine_moved() {
    [ "$1" = plugin ] || return 1
    [ "$(git show "$tag:Cargo.lock" 2>/dev/null | engine)" != "$(git show HEAD:Cargo.lock | engine)" ] && return 0
    git diff -U0 "$tag"..HEAD -- crates/blik-core/Cargo.toml | grep -E '^[-+][^-+]' | grep -q wasmtime
}
if [ -n "$SUITES" ]; then
    suites="$SUITES"
    echo "suites: $suites (SUITES)"
else
    suites="chrome dialog look window"
    for s in video plugin ipc answer compare collage settings; do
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
        elif main_items "$s"; then
            suites="$suites $s"
            echo "$s part: runs (main.rs since $tag $hit)"
        elif engine_moved "$s"; then
            suites="$suites $s"
            echo "$s part: runs (the WASM engine moved since $tag: wasmtime / cranelift / pulley, T-351)"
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
# a run of some video parts, or of a bench, is no release's pass: it reads no mark and writes none (a
# START_BENCH run on 2026-12-18 marked 0.6.134's chrome as passed, and the next run was skipped)
if [ -n "$PARTS$PALETTE_BENCH$START_BENCH$LOOK" ]; then
    mark=bench/scratch/installed-test-parts.ok
    rm -f "$mark" "$mark.suites"
fi
if [ -f "$mark" ] && [ "$(cat "$mark.suites" 2>/dev/null)" = "$suites" ]; then
    echo "CHECK ok: the headless suites ($suites) passed for blik $v on $(cat "$mark"); not run again"
    exit 0
fi
# T-238: each suite's budget on this box (scripts/suite-budgets.txt); a suite without one refuses before any
# run. BUDGET=N sets every budget to N s (the watched failure: BUDGET=1).
host=$(uname -n)
budget() {
    if [ -n "$BUDGET" ]; then echo "$BUDGET"; return; fi
    awk -v h="$host" -v s="$1" '$1 == h && $2 == s { print $3 }' scripts/suite-budgets.txt
}
# T-276 (D-314): the video suite runs first, on its own rigs; the other suites after it side by side
# (scripts/suite-lanes.py), whose phase has its own budget, the `lanes` row.
total_budget=0
lanesuites=
for t in $suites; do
    b=$(budget "$t")
    if [ -z "$b" ]; then
        echo "CHECK FAIL: no budget for the $t suite on $host in scripts/suite-budgets.txt (T-238): add its row"
        exit 2
    fi
    if [ "$t" = video ]; then
        total_budget=$(( total_budget + b ))
    else
        lanesuites="$lanesuites $t"
    fi
done
if [ -n "$lanesuites" ]; then
    b=$(budget lanes)
    if [ -z "$b" ]; then
        echo "CHECK FAIL: no budget for the lanes on $host in scripts/suite-budgets.txt (T-276): add its row"
        exit 2
    fi
    total_budget=$(( total_budget + b ))
fi
# the rig's own load check before the first suite: a busy box stops here, not after ten minutes. Busy, the suites
# run on a fleet box instead (T-239, D-294): FLEET=testpc (the default) names it, FLEET=0 stops here; FLEET=testpc
# with FORCE_FLEET=1 sends them there even when this box is free.
if [ -n "$FORCE_FLEET" ] || ! python -I scripts/rig-preflight.py; then
    if [ "${FLEET:-testpc}" = 0 ]; then
        exit 1
    fi
    echo "NOTE: the suites run on ${FLEET:-testpc} (D-294): this box is busy or FORCE_FLEET is set"
    if bash scripts/fleet-installed-test.sh "$blik" "${FLEET:-testpc}" "$suites"; then
        echo "$(date '+%Y-%m-%d %H:%M') on ${FLEET:-testpc}" > "$mark"
        echo "$suites" > "$mark.suites"
        exit 0
    fi
    exit 1
fi
# T-241: each suite's launch ledger (scripts/launch_ledger.py), this run's only
rm -rf bench/scratch/launches
fail=0
total=0
for t in $suites; do
    [ "$t" = video ] || continue
    out="bench/scratch/installed-test-$t.out"
    echo "== $t-test (blik $v)"
    t0=$(date +%s)
    if BLIK="$blik" BLIK_OLD=none SINCE="$since" python -I -u "scripts/$t-test.py" 2>&1 | tee "$out" \
        | grep --line-buffered -E '^(PASS|FAIL|NOTE|KNOWN|launches) ' | sed -u -E 's/ -- .*//; s/^/  /' \
        && tail -1 "$out" | grep -qE '^[0-9]+/[0-9]+ checks PASS$'; then
        # D-315: a written limit's exact signature passes as KNOWN; its count rides on the ok line
        k=$(grep -c '^KNOWN  ' "$out" || true)
        echo "CHECK ok: $t-test ($(tail -1 "$out")$([ "$k" -gt 0 ] && echo "; KNOWN: $k, named above"), $(( $(date +%s) - t0 )) s)"
    else
        # the suite's own count (a FAIL's last lines repeat the FAILs, T-228), else its last line
        sum=$(grep -E '^[0-9]+/[0-9]+ checks PASS' "$out" | tail -1)
        echo "CHECK FAIL: $t-test (${sum:-$(tail -1 "$out")}, $(( $(date +%s) - t0 )) s)"
        fail=1
    fi
    # D-263: each part's seconds (the video suite prints them), the slowest first
    grep -E '^part [a-z_]+: [0-9]+ s$' "$out" | sort -t: -k2 -n -r | sed 's/^/  /' || true
    # T-503: when each rig ended its share (its last line), and the parts alone after them (rig 1 again)
    awk '/^part /{p=$2} /^  rig [0-9]+, [0-9]+ s since the start$/{l[$2]=p " " $0} END{for (r in l) print "  last: " l[r]}' "$out" | sort
    # T-238: the suite against its budget, and the running total against the budgets' sum
    secs=$(( $(date +%s) - t0 ))
    total=$(( total + secs ))
    b=$(budget "$t")
    if [ "$secs" -gt "$b" ]; then
        echo "CHECK FAIL: $t-test took $secs s, past its budget of $b s on $host (T-238); running total $total s of $total_budget s"
        fail=1
    else
        echo "  budget: $secs s of $b s on $host; running total $total s of $total_budget s"
    fi
    # D-231: the release's video suite stays on this PC while it takes under 5 minutes
    if [ "$t" = video ] && [ $(( $(date +%s) - t0 )) -gt 300 ]; then
        echo "NOTE: the video suite took over 5 minutes: trim it or ask the owner (D-231)"
    fi
done
# T-276: the other suites side by side, then their timing checks alone; each suite's lines printed whole when
# it ends; the script checks each suite's budget and the phase's against the `lanes` row
if [ -n "$lanesuites" ]; then
    t0=$(date +%s)
    # the suites' names split on purpose
    # shellcheck disable=SC2086
    python -I -u scripts/suite-lanes.py "$blik" "$since" $lanesuites || fail=1
    total=$(( total + $(date +%s) - t0 ))
fi
echo "suites: $total s of $total_budget s on $host"
if [ "$fail" = 0 ]; then
    date '+%Y-%m-%d %H:%M' > "$mark"
    echo "$suites" > "$mark.suites"
    for t in $suites; do
        rm -f "bench/scratch/installed-test-$t.out" "bench/scratch/installed-test-$t-timed.out"
    done
fi
rm -rf bench/scratch/chrome bench/scratch/dialog bench/scratch/look bench/scratch/look-0 bench/scratch/look-1 \
    bench/scratch/look-settings-0 bench/scratch/look-settings-1
exit "$fail"
