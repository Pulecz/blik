#!/usr/bin/env bash
# Sample an ALREADY RUNNING process's CPU% of one core over N seconds (utime+stime from /proc/PID/stat),
# for the "idle with a context menu / modal / prompt open" measurements where the window state is set up
# by hand (or by swaymsg/wtype) before sampling. measure.sh does the same for a process it spawns.
# usage: sample.sh PID [secs=8]
set -u
pid=${1:?usage: sample.sh PID [secs]}
secs=${2:-8}
clk=$(getconf CLK_TCK 2>/dev/null || echo 100)
ticks() {
  local rest
  rest=$(sed 's/.*) //' "/proc/$1/stat" 2>/dev/null) || { echo 0; return; }
  # shellcheck disable=SC2086
  set -- $rest
  echo $(( ${12:-0} + ${13:-0} ))
}
t0=$(ticks "$pid")
sleep "$secs"
t1=$(ticks "$pid")
cpu=$(awk -v a="$t0" -v b="$t1" -v c="$clk" -v s="$secs" 'BEGIN{printf "%.1f",(b-a)/c/s*100}')
rss=$(awk '/^VmRSS:/{print $2" "$3}' "/proc/$pid/status" 2>/dev/null)
echo "SAMPLE pid=$pid cpu=${cpu}% rss=${rss:-n/a} secs=$secs"
