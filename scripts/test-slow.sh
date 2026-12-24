#!/bin/bash
# The unit tests as a slow, full build machine runs them (T-562): the libraries compiled without optimisation, as the packages
# do for their tests, and every copy of the tests on the same single core. A test that gives up too early shows here, not in a
# release on GitHub. Usage: scripts/test-slow.sh [COPIES]   (3; about 2 min after the compile, one core)
set -euo pipefail
copies=${1:-3}
cd "$(dirname "$0")/.."
root=$PWD
logs=$(mktemp -d "${TMPDIR:-/tmp}/blik-test-slow.XXXXXX")
# blik-core's tests open the JPEG XL module, as in `just test`; a cleaned target/ has none
cargo build --quiet -p blik-jxl
cargo test --no-run --workspace --features blik/heif,blik/libwebp,blik/wasm --config "profile.dev.package.\"*\".opt-level=0" 2>&1 | tee "$logs/build" | tail -1
program() { # program "the source cargo names" "how the file starts"
    sed -n "s,.*Executable unittests $1 (\(.*/$2-[0-9a-f]*\))\$,\1,p" "$logs/build"
}
core=$(program src/lib.rs blik_core)
window=$(program src/main.rs blik)
[ -x "$core" ] && [ -x "$window" ] || { echo "test-slow: no test programs in $logs/build" >&2; exit 1; }
core=$(realpath "$core") window=$(realpath "$window")
one() { # one CRATE PROGRAM COPY
    cd "$root/crates/$1"
    if BLIK_TEST_SETS=1 taskset -c 0 "$2" --test-threads=16 > "$logs/$1-$3" 2>&1; then
        echo "PASS $1, copy $3: $(grep -o "[0-9]* passed" "$logs/$1-$3")"
    else
        echo "FAIL $1, copy $3, log $logs/$1-$3"; grep "FAILED\$" "$logs/$1-$3" || true
        return 1
    fi
}
pids=() bad=0
for n in $(seq "$copies"); do
    one blik-core "$core" "$n" & pids+=($!)
    one blik "$window" "$n" & pids+=($!)
done
for p in "${pids[@]}"; do wait "$p" || bad=1; done
exit $bad
