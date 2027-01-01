#!/bin/bash
# pkg/nix/check.sh - the flake built and tried in rootless podman, on a system that has only Nix (T-549): `nix build` of a commit
# or tag as people do it, all cores and no more memory than MEMORY (12g, T-650); blik has to show a picture and play a clip there
# (pkg/smoke.sh); then its tests, a build of their own, by CORES compilers at a time (8). Uploads nothing.
#
# usage: bash pkg/nix/check.sh [-C PROJECT] [--worktree] TAG
#        bash pkg/nix/check.sh tree           this tree as it lies there, for a box it was sent to without its git
#        bash pkg/nix/check.sh lock           writes flake.lock for today's nixpkgs
#   --worktree   flake.nix, flake.lock and pkg/ as they are in the working tree, for a tag that has none yet; the run says so
# What Nix downloads and builds stays in the podman volume blik-nix (about 8 GB), so a second run is short.
set -euo pipefail

die() { echo "nix: $*" >&2; exit 1; }
image=docker.io/nixos/nix:2.36.1
nix="nix --extra-experimental-features 'nix-command flakes'"
root=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d "$root/pkg/nix/work.XXXXXX")
trap 'rm -rf "${work:?}"' EXIT

if [ "${1-}" = lock ]; then
    cp "$root/flake.nix" "$work/"
    [ -f "$root/flake.lock" ] && cp "$root/flake.lock" "$work/"
    podman run --rm -v blik-nix:/nix -v "$work":/src -w /src "$image" sh -euc "$nix flake update --flake path:/src"
    cp "$work/flake.lock" "$root/flake.lock"
    echo "nix: flake.lock is today's; now run the check"
    exit 0
fi

project=$root worktree=
while [ $# -gt 1 ]; do
    case $1 in
        -C) project=$2; shift 2 ;;
        --worktree) worktree=1; shift ;;
        *) die "unknown option $1" ;;
    esac
done
[ $# = 1 ] || die "usage: check.sh [-C PROJECT] [--worktree] TAG, check.sh tree, or check.sh lock"
if [ "$1" = tree ]; then
    [ ! -e "$project/.git" ] || die "this tree has its git: name a commit"
    mkdir "$work/src"
    tar -C "$project" -c --exclude="./pkg/nix/work.*" . | tar -x -C "$work/src"
else
    git -C "$project" archive --prefix=src/ "$1" | tar -x -C "$work"
fi
if [ -n "$worktree" ]; then
    echo "nix: the flake is the working tree's, not the release's until it is in a tag"
    cp "$root/flake.nix" "$root/flake.lock" "$work/src/"
    mkdir -p "$work/src/pkg/nix"
    cp "$root/pkg/nix/package.nix" "$work/src/pkg/nix/"
    cp "$root/pkg/smoke.sh" "$work/src/pkg/"
fi
began=$SECONDS log=$root/pkg/nix/check.log
# sway, grim, i3 and Xvfb come from the same nixpkgs; `nix run` is what the README tells people to type
podman run --rm --memory "${MEMORY:-12g}" -v blik-nix:/nix -v "$work/src":/src:ro -w /tmp "$image" sh -euc "
    $nix build --no-link --print-build-logs path:/src
    $nix run path:/src -- --version
    $nix shell --inputs-from path:/src path:/src nixpkgs#sway-unwrapped nixpkgs#grim nixpkgs#i3 nixpkgs#xvfb --command sh /src/pkg/smoke.sh
    $nix build --no-link --print-build-logs --cores ${CORES:-8} path:/src#checks.x86_64-linux.tests
" > "$log" 2>&1 </dev/null || { tail -n 30 "$log"; die "failed, $log"; }
echo "nix: PASS in $((SECONDS - began)) s: $(grep '^smoke' "$log" | tail -n 1), $(grep -c 'test result: ok' "$log") test programs"
