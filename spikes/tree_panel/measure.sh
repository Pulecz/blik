#!/usr/bin/env bash
# blik S6 tree-panel measurement rig (copy of spikes/grid/measure.sh). Adapted from music_player/spikes/gui_cost/measure.sh.
# Samples /proc/PID/stat (utime+stime) for CPU% of one core, counts `DIAG fps=` lines on the command's
# stderr for fps, asserts focus via swaymsg, and can park the window occluded (-o).
#
# Run the RELEASE binary DIRECTLY (not `cargo run`) so the sampled PID is the app.
# usage: measure.sh [-s secs] [-w warmup] [-f '[app_id="BlikSoftbuffer"]'] [-o] [-k] -- CMD [ARGS...]
set -u

secs=10; warmup=3; crit=""; occluded=0; keep=0
while getopts "s:w:f:ok" opt; do
  case "$opt" in
    s) secs=$OPTARG ;;
    w) warmup=$OPTARG ;;
    f) crit=$OPTARG ;;
    o) occluded=1 ;;
    k) keep=1 ;;
    *) echo "bad flag" >&2; exit 2 ;;
  esac
done
shift $((OPTIND - 1))
[ $# -ge 1 ] || { echo "usage: measure.sh [-s secs] [-w warmup] [-f CRIT] [-o] [-k] -- CMD..." >&2; exit 2; }

clk=$(getconf CLK_TCK 2>/dev/null || echo 100)
log=$(mktemp)

"$@" 2>"$log" &
pid=$!

cleanup() { [ "$keep" -eq 1 ] || kill "$pid" 2>/dev/null; rm -f "$log"; }
trap cleanup EXIT

sleep "$warmup"

focused="n/a"
if [ -n "$crit" ]; then
  if [ "$occluded" -eq 1 ]; then
    swaymsg "$crit move container to workspace measure_occluded" >/dev/null 2>&1
    focused="(occluded on workspace measure_occluded)"
  else
    swaymsg "$crit focus" >/dev/null 2>&1
    sleep 0.4
    if swaymsg -t get_tree 2>/dev/null | grep -q '"focused": true'; then focused="yes"; else focused="NOT-FOCUSED"; fi
  fi
fi

ticks() {
  local rest
  rest=$(sed 's/.*) //' "/proc/$1/stat" 2>/dev/null) || { echo 0; return; }
  # shellcheck disable=SC2086
  set -- $rest
  echo $(( ${12:-0} + ${13:-0} ))   # utime(14) + stime(15), 0-indexed 12+13 after comm
}

lines0=$(wc -l <"$log")
t0=$(ticks "$pid")
gpu0=$(cat /sys/class/drm/card*/device/gpu_busy_percent 2>/dev/null | head -1)
sleep "$secs"
t1=$(ticks "$pid")
gpu1=$(cat /sys/class/drm/card*/device/gpu_busy_percent 2>/dev/null | head -1)

cpu=$(awk -v a="$t0" -v b="$t1" -v c="$clk" -v s="$secs" 'BEGIN{printf "%.1f",(b-a)/c/s*100}')
fps=$(tail -n +"$((lines0 + 1))" "$log" | awk '
  /^DIAG fps=/ { for (i=1;i<=NF;i++) if ($i ~ /^fps=/) { split($i,x,"="); f+=x[2]; n++ } }
  END { printf "%s", (n ? f/n : "n/a") }')
rss=$(awk '/^VmRSS:/{print $2" "$3}' "/proc/$pid/status" 2>/dev/null)

echo "RESULT cpu=${cpu}% fps=${fps} rss=${rss:-n/a} gpu_busy=${gpu0:-n/a}->${gpu1:-n/a} secs=${secs} focused=${focused} pid=${pid}"
