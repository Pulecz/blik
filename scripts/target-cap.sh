#!/bin/sh
# The target/ cap (owner 2026-11-24, POSTMORTEM 2026-11-24): before a build, target/, fuzz/target or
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
