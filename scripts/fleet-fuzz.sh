#!/bin/bash
# T-653 (D-542): every fuzz target on a fleet box (testpc) through exarch's fleet, as HEAD has them: SECONDS_EACH for a target and
# an hour for the SVG one, JOBS at once. Sent: the crates and the fuzz crate at HEAD, this PC's corpus and cargo-fuzz; the libraries
# are the box's own. What the corpus gained and what crashed comes back, the rest is deleted there whatever comes of it.
# A crash is a fault somebody could use: it is told to the owner and nowhere else before its repair is out.
# usage, from the repo root: bash scripts/fleet-fuzz.sh HOST [SECONDS_EACH] [JOBS]
set -u
host=${1:?usage: $0 HOST [SECONDS_EACH] [JOBS]}; each=${2:-900}; jobs=${3:-8}
svg=$(( each * 4 ))
fleet=(python -I ../bench_kit/tools/fleet.py)
if [ -n "$(git status --porcelain -- crates fuzz scripts/fuzz-run.py Cargo.toml Cargo.lock)" ]; then
    echo "CHECK FAIL: the crates or the fuzz crate differ from HEAD; the fleet ships HEAD: commit first"
    exit 2
fi
R=$(basename "$PWD"); unit=bench-kit-blik-fuzz-$(git rev-parse --short=8 HEAD)
dest=bench/scratch/fleet-fuzz/$unit
mkdir -p "$dest" bench/scratch/fleet-fuzz
corpus=bench/scratch/fleet-fuzz/corpus.tar.zst
tar -C fuzz -c corpus | zstd -q -3 -T4 -f -o "$corpus" || exit 1
echo "fuzz: $(git describe --tags --always) on $host, the corpus $(du -h "$corpus" | cut -f1)"
# shellcheck disable=SC2016 # all of it is read on the box
there='
tar -x --zstd -f ../corpus.tar.zst -C fuzz && mkdir -p back && touch back/start || exit 9
chmod +x ../bin/cargo-fuzz 2>/dev/null
PATH=$PWD/../bin:$PATH CARGO_HOME=$PWD/../cargo-home CARGO_TERM_COLOR=never CARGO_TERM_PROGRESS_WHEN=never \
    systemd-run --user --scope -q -p MemoryMax=24G -p MemorySwapMax=0 \
    python -I scripts/fuzz-run.py --seconds "$1" --long "image_svg=$2" --jobs "$3"
rc=$?
find fuzz/corpus -type f -newer back/start -print0 | tar -c --zstd --null -T - -f back/corpus-new.tar.zst
find fuzz/artifacts -type f -print0 2>/dev/null | tar -c --zstd --null -T - -f back/artifacts.tar.zst
cp fuzz/work/*.log back/
exit "$rc"'
"${fleet[@]}" start "$host" "$unit" --repo . --paths crates,fuzz,scripts/fuzz-run.py,Cargo.toml,Cargo.lock \
    --ship "$corpus=corpus.tar.zst" --ship "$(command -v cargo-fuzz)=bin/cargo-fuzz" \
    --fetch "$R/back/*" --expect-min $(( svg / 60 + 12 )) -- bash -c "$there" fuzz "$each" "$svg" "$jobs" || exit
# from here on there is something of blik's on the box
trap '"${fleet[@]}" stop "$host" "$unit" 2>/dev/null; "${fleet[@]}" clean "$host" "$unit" --force' EXIT
"${fleet[@]}" wait "$host" "$unit" --every 5 > "$dest/wait.log" 2>&1
rc=$?
"${fleet[@]}" fetch "$host" "$unit" --dest "$dest" || rc=1
grep -h -e '^fuzz:' -e '^  ' -e '^CHECK' "$dest"/out/run.log | tail -40
# a corpus entry's name is the hash of its bytes: one that is here already is the same
back=$dest/$R/back
[ -f "$back/corpus-new.tar.zst" ] && tar -x --zstd --skip-old-files -f "$back/corpus-new.tar.zst" --wildcards 'fuzz/corpus/*'
[ -n "$(tar -t -f "$back/artifacts.tar.zst" 2>/dev/null)" ] && tar -x --zstd --skip-old-files -f "$back/artifacts.tar.zst" --wildcards 'fuzz/artifacts/*'
echo "fuzz: rc $rc, the logs in $dest"
exit "$rc"
