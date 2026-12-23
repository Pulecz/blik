#!/bin/bash
# blik for Windows, compiled on this PC in a podman container (T-541, D-449): scripts/windows-build.sh [CARGO ARGUMENTS]
# Output: target/windows/x86_64-pc-windows-gnu/release/blik.exe. The source is mounted read-only; nothing is installed on the host.
# WINDOWS_FEATURES names what is built in: no library that Linux takes from the system (T-545), no videos (T-543), no control
# socket. WINDOWS_SRC builds another tree than this one. At most JOBS (default 12) processes, at low priority.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
src=${WINDOWS_SRC:-$root}
features=${WINDOWS_FEATURES-chrome-icons,http,wasm}
image=blik-windows-builder:$(sed -n "s/^FROM .*rust:\([0-9.]*\).*/\1/p" "$root/Containerfile.windows")
[ -f "$src/Cargo.lock" ] || { echo "windows-build: no Cargo.lock in $src" >&2; exit 1; }
if ! podman image exists "$image"; then
    echo "windows-build: building the image $image"
    podman build -q -t "$image" - < "$root/Containerfile.windows"
fi
mkdir -p "$root/target/windows"
podman run --rm \
    -v "$src":/project:ro \
    -v "$root/target/windows":/target \
    -v blik-windows-cargo-registry:/usr/local/cargo/registry \
    -e CARGO_TARGET_DIR=/target \
    -w /project \
    "$image" \
    nice -n 15 cargo "${@:-build}" --release --locked -j "${JOBS:-12}" --target x86_64-pc-windows-gnu \
    --package blik --no-default-features --features "$features"
