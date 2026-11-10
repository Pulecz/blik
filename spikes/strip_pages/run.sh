#!/bin/sh
# S30: the page finders on bench/images/public-strips (make-sets.py public_strips) and on one
# copy of the touching strip cut inside its first page (cases/, gitignored), into results/.
set -e
cd "$(dirname "$0")"
SET=../../bench/images/public-strips
mkdir -p cases results
[ -f cases/e-strip-cut-top.png ] || vips crop "$SET/c-strip-10-touching.jpg" cases/e-strip-cut-top.png 0 300 1600 11700
cargo build --release -q --offline
log="results/$(date +%F)-public-strips.log"
{
    echo "# $(date -Is) $(uname -n), image 0.25.10, release build"
    for mode in G S L; do
        echo "## mode $mode"
        S30_MODE=$mode ./target/release/strip-pages "$SET"/a-strip-5-gutters.png "$SET"/b-strip-10-gutters.jpg \
            "$SET"/c-strip-10-touching.jpg "$SET"/d-photo.jpg cases/e-strip-cut-top.png
    done
} | tee "$log"
