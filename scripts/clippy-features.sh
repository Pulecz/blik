#!/bin/sh
# `just clippy-features` (T-383, D-366): clippy with each blik feature alone, zero warnings, timed.
# A feature that only builds beside another one (the `video` build without `ipc` failed to compile
# from T-332 to T-383, `ipc` alone warned) is caught here; `just clippy` builds only the package's
# set and the minimal one. The feature names come from crates/blik/Cargo.toml [features], as in
# scripts/test-features.sh, so a new feature is covered without editing this file.
#
# A release runs it every time: 13 features took 38 s warm and about a minute cold (2026-11-25,
# D-366). Past 5 minutes the owner's rule applies instead (2026-11-25): only for a release whose
# diff since the last tag changes a feature gate or a [features] table. DRY=1 prints the list.
set -e
cd "$(dirname "$0")/.."

features=$(sed -n '/^\[features\]/,/^\[/p' crates/blik/Cargo.toml |
    sed -n 's/^\([a-z][a-z0-9-]*\) = .*/\1/p' | grep -v '^default$')
[ -n "$features" ] || { echo "clippy-features: no features found in crates/blik/Cargo.toml"; exit 1; }

echo "== clippy-features: $(echo $features | tr '\n' ' ')"
[ "${DRY:-0}" = 1 ] && exit 0

start=$(date +%s)
for f in $features; do
    t0=$(date +%s)
    cargo clippy -p blik --all-targets --no-default-features --features "$f" --quiet -- -D warnings
    echo "== clippy-features: $f alone ok ($(( $(date +%s) - t0 )) s)"
done
echo "== clippy-features: ok, $(echo $features | wc -w) features in $(( $(date +%s) - start )) s"
