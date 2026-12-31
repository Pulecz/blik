#!/bin/bash
# One file of a release as people download it (T-560, D-459): scripts/release-file.sh KIND TAG
#   KIND   debian-13 | debian-testing | fedora | opensuse | windows
# Runs that system's own recipe on the tag, which ends with a trial in a fresh container, then leaves the package under a name
# that says what it is for, with its .sha256, in target/release-files, and what the release has to say of it, if anything, in
# target/release-note.txt. GitHub runs this on a release's tag
# (.github/workflows/release.yml); it uploads nothing itself.
set -euo pipefail
kind=${1-} tag=${2-}
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
die() { echo "release-file: $*" >&2; exit 1; }
[ -n "$tag" ] || die "usage: release-file.sh debian-13|debian-testing|fedora|opensuse|windows TAG"
version=${tag#v}
src=
note=
# at the end, and when a step fails: what failed in the log written last and its last lines, since nobody can open a file on
# GitHub's machine
ending() {
    local rc=$? log
    echo "release-file: $(df -h --output=avail . | tail -n 1 | tr -d " ") left on the disk"
    [ -z "$src" ] || rm -rf "$src"
    [ "$rc" != 0 ] || return 0
    # one of the two folders is never there, and find says so with its status
    log=$({ find pkg/rpm/out pkg/deb/out -name "*.log" -printf "%T@ %p\n" 2>/dev/null || true; } | sort -n | tail -n 1 | cut -d" " -f2-)
    [ -n "$log" ] || return 0
    echo "release-file: what failed in $log:"
    grep -nE "panicked at|\.\.\. FAILED$|^error|No space left" -A 4 "$log" | tail -n 60 || true
    echo "release-file: its end:"
    tail -n 40 "$log"
}
trap ending EXIT
one() { # one FILE...: the only file that matches
    [ $# = 1 ] && [ -f "$1" ] || die "$kind: wanted one package, found: $*"
    echo "$1"
}
case $kind in
    debian-13)
        bash pkg/deb/build.sh --suite trixie "$tag"
        made=$(one pkg/deb/out/trixie/blik_"$version"-*_amd64.deb) name=blik-$version-debian-13-ubuntu-26.04.deb ;;
    debian-testing)
        bash pkg/deb/build.sh --suite testing "$tag"
        made=$(one pkg/deb/out/testing/blik_"$version"-*_amd64.deb) name=blik-$version-debian-testing.deb ;;
    fedora | opensuse)
        distro=$kind; [ "$kind" = opensuse ] && distro=tumbleweed
        RPM_SMOKE=$(cat pkg/smoke.sh) sh pkg/rpm/build.sh --distro "$distro" "$tag"
        made=$(one "$(find pkg/rpm/out/"$distro" -name "blik-$version-*.x86_64.rpm")") name=blik-$version-$kind.rpm
        # the one image that no recipe names by its digest: the release says which it was
        [ "$kind" != opensuse ] || note="$name was built in $(cat "pkg/rpm/out/$distro/base.txt")" ;;
    windows)
        # from the tag alone, as the others: its files in a new folder, nothing built before, every crate loaded anew
        mkdir -p target
        src=$(mktemp -d "$root/target/release-src.XXXXXX")
        git archive "$tag" | tar -x -C "$src"
        SOURCE_DATE_EPOCH=$(git log -1 --format=%ct "$tag") WINDOWS_CRATES=$src/target/crates bash "$src/scripts/windows-zip.sh"
        made=$(one "$src/target/windows/blik-$version-windows-x86_64.zip") name=blik-$version-windows.zip ;;
    *) die "no kind $kind" ;;
esac
mkdir -p target/release-files
cp "$made" "target/release-files/$name"
(cd target/release-files && sha256sum "$name" > "$name.sha256" && cat "$name.sha256")
[ -z "$note" ] || echo "$note" | tee target/release-note.txt
