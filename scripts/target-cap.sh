#!/bin/sh
# The disk caps (owner 2026-11-24, POSTMORTEM 2026-11-24): before a build, target/, fuzz/target or
# dist/src (a failed makepkg's leftover) at CAP_GB (default 20) or more is cleaned.
set -e
cap="${CAP_GB:-20}"
size_gb() {
    # whole GiB (du rounds up, so the cap trips a little early); 0 when the folder is missing
    if [ -d "$1" ]; then
        du -s --block-size=1G -x "$1" 2> /dev/null | cut -f1
    else
        echo 0
    fi
}
for d in target fuzz/target dist/src; do
    [ -d "$d" ] || continue
    g=$(size_gb "$d")
    if [ "$g" -ge "$cap" ]; then
        echo "target-cap: $d holds $g GB (cap $cap GB): cleaning it before the build"
        case "$d" in
            target) cargo clean ;;
            fuzz/target) (cd fuzz && cargo clean) ;;
            dist/src) rm -rf dist/src ;;
        esac
    fi
done
# bench/scratch is not a build's: nothing here deletes it, so past its cap (SCRATCH_CAP_GB, default 10) no
# build starts until the session that filled it has emptied or moved it (owner 2026-12-23: 29 GB of every
# session's leftovers).
scratch_cap="${SCRATCH_CAP_GB:-10}"
g=$(size_gb bench/scratch)
if [ "$g" -ge "$scratch_cap" ]; then
    echo "scratch-cap: bench/scratch holds $g GB (cap $scratch_cap GB). The largest:"
    du -x --max-depth=1 --block-size=1M bench/scratch | sort -rn | sed -n '2,7s/^/  MB /p'
    echo "scratch-cap: delete what a script makes again, move the rest off this disk, then build"
    exit 1
fi
