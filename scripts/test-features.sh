#!/bin/sh
# `just test-features` (D-060, D-087): the workspace tests with no features, then once per
# blik feature alone. The feature names come from crates/blik/Cargo.toml [features], so a new
# feature is covered without editing this file. Plain cargo, no extra tool: Arch's cargo-hack
# depends on rustup, which replaces the rust package (H-22, 2026-10-07).
set -e
cd "$(dirname "$0")/.."

features=$(sed -n '/^\[features\]/,/^\[/p' crates/blik/Cargo.toml |
    sed -n 's/^\([a-z][a-z0-9-]*\) = .*/\1/p' | grep -v '^default$')
[ -n "$features" ] || { echo "test-features: no features found in crates/blik/Cargo.toml"; exit 1; }

echo "== test-features: no features"
# the JPEG XL module the jxl runs open (T-347, D-338; blik-core's tests look in target/debug)
cargo build -p blik-jxl
cargo test --workspace --no-default-features
for f in $features; do
    echo "== test-features: blik/$f alone"
    cargo test --workspace --no-default-features --features "blik/$f"
done
echo "== test-features: ok (none, $(echo $features | tr ' ' ','))"
