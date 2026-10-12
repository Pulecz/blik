#!/bin/sh
# The headless part of an owner test (hNN.sh, D-096): chrome-test and dialog-test against the
# INSTALLED blik, in bench_kit's private headless sway (never the owner's screen), once per
# installed version. A rerun prints the earlier pass instead of taking another minute (the owner,
# 2026-10-12: "the one minute long check should happen once"). A failed run leaves no marker, so
# the next run tries again; `just clean` removes the markers with bench/scratch.
# usage, from the repo root: sh scripts/owner-headless.sh
v=$(blik --version | awk '{print $2}')
mark="bench/scratch/owner-headless-$v.ok"
mkdir -p bench/scratch
if [ -f "$mark" ]; then
    echo "CHECK ok: chrome-test and dialog-test passed for blik $v on $(cat "$mark"); not run again"
    exit 0
fi
fail=0
for t in chrome dialog; do
    out="bench/scratch/owner-headless-$t.out"
    if BLIK=/usr/bin/blik BLIK_OLD=none python -I "scripts/$t-test.py" > "$out" 2>&1; then
        echo "CHECK ok: $t-test"
    else
        echo "CHECK FAIL: $t-test"
        grep '^FAIL' "$out" || true
        fail=1
    fi
    tail -1 "$out"
done
if [ "$fail" = 0 ]; then
    date '+%Y-%m-%d %H:%M' > "$mark"
    rm -f bench/scratch/owner-headless-chrome.out bench/scratch/owner-headless-dialog.out
fi
rm -rf bench/scratch/chrome bench/scratch/dialog
