#!/bin/sh
# S34 arm E on a fleet box (T-287): the route's blik log from `PARTS=blackheal`, then run.py once per arm.
# ARMS: run.py's flags per arm, arms separated by `|` (fleet.sh sets it). Run from the repo root on the box.
set -e
BLIK="$PWD/bench/bin/blik" PARTS=blackheal python -I scripts/video-test.py < /dev/null || echo "blackheal: exit $? (the log is what run.py needs)"
[ -s bench/scratch/video/blackheal-blik.log ] || { echo "CHECK FAIL: no bench/scratch/video/blackheal-blik.log"; exit 2; }
echo "blackheal log: $(grep -c 'collage cell plays' bench/scratch/video/blackheal-blik.log) core starts"
old_ifs=$IFS
IFS='|'
for arm in $ARMS; do
    IFS=$old_ifs
    # shellcheck disable=SC2086 # an arm's flags split into words on purpose
    python -I spikes/vaapi_black/run.py full $arm < /dev/null || echo "arm $arm: run.py exit $?"
    IFS='|'
done
IFS=$old_ifs
