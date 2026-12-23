#!/bin/bash
# pkg/deb/build.sh - blik's deb from a release tag, in rootless podman (T-550): the tag's archive, the crates of its Cargo.lock
# as a second archive, a build without network, lintian, then an install in a fresh container where blik has to show a picture
# and play a clip (pkg/smoke.sh). Its shape is pkg/rpm/build.sh's. It asks no root and uploads nothing.
#
# usage: bash pkg/deb/build.sh [--suite trixie|testing|all] [-C PROJECT] [--worktree] TAG
#   --suite      default trixie, Debian 13. Its Rust comes from trixie-backports, everything else from Debian 13 itself.
#                This package is also Ubuntu 26.04's, so it is tried there too.
#   --worktree   the recipe (pkg/) as it is in the working tree, for a tag that has none yet; the run says so
# DEBFULLNAME and DEBEMAIL name the maintainer in the package, as for every Debian tool; DEB_OUT is the output folder
# (default pkg/deb/out), DEB_CARGO_CACHE keeps the downloaded crates (default ~/.cache/blik/deb-cargo).
set -euo pipefail

die() { echo "deb: $*" >&2; exit 1; }
suites=trixie project=. worktree=
while [ $# -gt 1 ]; do
    case $1 in
        --suite) suites=$2; [ "$2" = all ] && suites="trixie testing"; shift 2 ;;
        -C) project=$2; shift 2 ;;
        --worktree) worktree=1; shift ;;
        *) die "unknown option $1" ;;
    esac
done
[ $# = 1 ] || die "usage: build.sh [--suite trixie|testing|all] [-C PROJECT] [--worktree] TAG"
tag=$1 version=${1#v}
here=$(cd "$(dirname "$0")/.." && pwd)
project=$(git -C "$project" rev-parse --show-toplevel)
git -C "$project" rev-parse -q --verify "refs/tags/$tag" > /dev/null || die "no tag $tag in $project"
in_cargo=$(git -C "$project" show "$tag:Cargo.toml" | sed -n 's/^version = "\(.*\)"/\1/p' | head -n 1)
[ "$in_cargo" = "$version" ] || die "Cargo.toml says $in_cargo at $tag"

out=${DEB_OUT:-$project/pkg/deb/out}
cache=${DEB_CARGO_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/blik/deb-cargo}
mkdir -p "$out" "$cache"
work=$(mktemp -d "$out/work.XXXXXX")
trap 'rm -rf "${work:?}"' EXIT
who="${DEBFULLNAME:-pulec} <${DEBEMAIL:-pulec@localhost}>"
when=$(git -C "$project" log -1 --format=%cD "$tag")

# the recipe: pkg/ of the tag, or of the working tree
if [ -n "$worktree" ]; then
    echo "deb: the recipe is the working tree's, not the release's until it is in a tag"
    mkdir -p "$work/pkg/deb"
    cp -R "$here/deb/debian" "$work/pkg/deb/"
    cp "$here/smoke.sh" "$here/crate-licences.sh" "$work/pkg/"
else
    git -C "$project" archive "$tag" pkg | tar -x -C "$work"
fi
recipe=$work/pkg
[ -f "$recipe/deb/debian/control" ] || die "no pkg/deb/debian at $tag; --worktree takes the one here"

# the tag's archive as GitHub names it, and the crates
src=blik-$version
git -C "$project" archive --format=tar.gz --prefix="$src/" -o "$work/blik_$version.orig.tar.gz" "$tag"

as_me=(--userns=keep-id -e HOME=/tmp)
for suite in $suites; do
    case $suite in
        trixie) base=docker.io/library/debian:trixie-slim more="-t trixie-backports" rev=1~trixie1 also=docker.io/library/ubuntu:26.04 ;;
        testing) base=docker.io/library/debian:testing-slim more="" rev=1 also= ;;
        *) die "no suite $suite" ;;
    esac
    began=$SECONDS
    to=$out/$suite
    rm -rf "${to:?}"
    mkdir -p "$to"
    # the build tools, and what debian/control names
    image=localhost/blik-deb-builder:$suite
    backports=true
    [ "$suite" = trixie ] && backports='echo "deb http://deb.debian.org/debian trixie-backports main" > /etc/apt/sources.list.d/backports.list'
    printf '%s\n' "FROM $base" "RUN $backports && apt-get -qq update \
        && DEBIAN_FRONTEND=noninteractive apt-get -y install --no-install-recommends $more rustc cargo libstd-rust-dev-wasm32 \
        && DEBIAN_FRONTEND=noninteractive apt-get -y install --no-install-recommends build-essential debhelper lintian lld pkgconf \
           libdeflate-dev libheif-dev libjxl-dev libturbojpeg0-dev libwebp-dev \
           libarchive-tools libheif-plugin-dav1d libheif-plugin-libde265 xz-utils ca-certificates" \
        | podman build -q -t "$image" - > "$to/image.log" 2>&1 || { tail -n 20 "$to/image.log"; die "$suite: no image"; }

    # the crates, once: the network is on only here
    if [ ! -f "$work/blik_$version.orig-vendor.tar.xz" ]; then
        podman run --rm "${as_me[@]}" -v "$work":/work -v "$cache":/cargo -e CARGO_HOME=/cargo -w /tmp "$image" bash -euc '
            tar -xzf "/work/blik_'"$version"'.orig.tar.gz" && cd "'"$src"'"
            cargo vendor --locked --versioned-dirs vendor > /dev/null
            tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -cf - vendor \
                | xz -T0 -2 > "/work/blik_'"$version"'.orig-vendor.tar.xz"' > "$to/vendor.log" 2>&1 \
            || { tail -n 20 "$to/vendor.log"; die "$suite: cargo vendor failed"; }
    fi

    # the source folder: the two archives unpacked, debian/ with its changelog and maintainer
    tree=$work/$suite/$src
    mkdir -p "$tree/vendor"
    cp "$work"/blik_*.orig*.tar.* "$work/$suite/"
    tar -xzf "$work/blik_$version.orig.tar.gz" -C "$work/$suite"
    tar -xJf "$work/blik_$version.orig-vendor.tar.xz" -C "$tree"
    cp -R "$recipe/deb/debian" "$tree/debian"
    cp "$recipe/crate-licences.sh" "$tree/debian/"
    sed -i "s|@MAINTAINER@|$who|" "$tree/debian/control"
    printf 'blik (%s-%s) %s; urgency=medium\n\n  * Release %s.\n\n -- %s  %s\n' \
        "$version" "$rev" "$suite" "$version" "$who" "$when" > "$tree/debian/changelog"

    podman run --rm --network=none "${as_me[@]}" -v "$work/$suite":/build -w "/build/$src" "$image" \
        dpkg-buildpackage -us -uc > "$to/build.log" 2>&1 || { tail -n 30 "$to/build.log"; die "$suite: the build failed, $to/build.log"; }
    cp "$work/$suite"/*.{deb,dsc,changes,debian.tar.xz} "$to/"
    deb=blik_$version-${rev}_amd64.deb

    # errors fail; the two left out are about the maintainer's address when DEBEMAIL names none
    podman run --rm --network=none -v "$to":/out:ro "$image" lintian --suppress-tags bogus-mail-host,bogus-mail-host-in-debian-changelog --fail-on error \
        "/out/$deb" > "$to/lintian.txt" 2>&1 || { grep '^E' "$to/lintian.txt"; die "$suite: lintian errors, $to/lintian.txt"; }

    # shellcheck disable=SC2086 # none or one more system
    for on in $base $also; do
        log=$to/install-$(basename "$on" | tr : -).log
        podman run --rm -v "$to":/out:ro -v "$recipe/smoke.sh":/smoke.sh:ro "$on" sh -euc "
            apt-get -qq update
            DEBIAN_FRONTEND=noninteractive apt-get -qq -y install --no-install-recommends /out/$deb > /dev/null
            sh /smoke.sh" > "$log" 2>&1 || { tail -n 20 "$log"; die "$suite: the installed blik failed on $on, $log"; }
        echo "$suite: on $(basename "$on"): $(tail -n 1 "$log")"
    done
    echo "$suite: PASS in $((SECONDS - began)) s: $deb"
done
