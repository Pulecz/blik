#!/bin/sh
# `just bench-decode` (T-022): every bench image set through blik's own decoder, no window
# (`blik --selftest-decode`). Uses target/release/blik (`just bench-build`: the package's
# features) with scratch config / state / data / cache dirs, so no real config is read or written.
# Exit 1 when any file failed to decode.
set -e
BLIK=target/release/blik
if [ ! -x "$BLIK" ]; then
    echo "no $BLIK - run: just bench-build"
    exit 2
fi
S=$(mktemp -d)
trap 'rm -rf "$S"' EXIT
export XDG_CONFIG_HOME="$S/c" XDG_STATE_HOME="$S/s" XDG_DATA_HOME="$S/d" XDG_CACHE_HOME="$S/k"
fail=0
# D-298: each set with a tracked bench/sets/<set>.toml; its files in bench/images/<set>/ (the NAS, a symlink)
for t in bench/sets/*.toml; do
    s=$(basename "$t" .toml)
    case "$s" in SOURCES*) continue ;; esac
    [ -d "bench/images/$s" ] || continue
    "$BLIK" --selftest-decode "bench/images/$s/" || fail=1
done
exit $fail
