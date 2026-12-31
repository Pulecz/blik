#!/bin/sh
# pkg/rpm/build.sh - build this project's rpm from a release tag in rootless podman: the tag's
# archive, a vendor tarball made from the tag's Cargo.lock, an offline build, rpmlint, then an
# install and a smoke run in a fresh container. Fedora builds in mock, as Copr and Koji do: the
# source rpm, its BuildRequires installed with the network on, then the rebuild with the network
# off (skill_rpm D-020). Tumbleweed builds with rpmbuild in an image holding its BuildRequires.
# This local run is the primary way to make the rpm; CI runs this same file (skill_rpm D-009).
# Copied verbatim from skill_rpm's template: change the template there, not this copy.
#
# Usage:
#   sh pkg/rpm/build.sh [-C <project dir>] [--spec <file>] [--distro <name>] <tag>
#   sh pkg/rpm/build.sh lint-spec <file>      (checks only; no git, no podman)
#   sh pkg/rpm/build.sh rpmlint-result <file> (0 errors in an rpmlint output's summary line?)
#   sh pkg/rpm/build.sh license [-C <project dir>] <tag>
#             prints the spec's license block for <tag>'s crates (D-018), to paste
#   sh pkg/rpm/build.sh license-expr <file>   (summary lines to the License: expression)
# --spec      default: pkg/rpm/<name>.spec as committed at <tag> (and its <name>.rpmlintrc);
#             a work-tree file (its <name>.rpmlintrc beside it) is for
#             writing a recipe before its tag exists, and the run says so.
# --distro    fedora | tumbleweed | all (default fedora, the target; skill_rpm D-016)
# --check-vendor  remake the vendor tarball in every image and require the same sha256
#             (D-011); by default it is made once, in the first image, and reused.
# Environment: RPM_OUT (default <project>/pkg/rpm/out), RPM_SMOKE (command run after the
# install; default: every file the package puts in /usr/bin, with --version),
# RPM_CARGO_CACHE (crates downloaded once, checked against Cargo.lock on every use;
# default ${XDG_CACHE_HOME:-$HOME/.cache}/skill-rpm/cargo-home, skill_rpm D-015),
# RPM_MOCK_CACHE (mock's root cache and dnf metadata, shared by every project's Fedora build;
# default ${XDG_CACHE_HOME:-$HOME/.cache}/skill-rpm/mock-cache, skill_rpm D-020).
set -eu

TEMPLATE_VERSION=9
# Vendor, build and lint run as the host user, not root, as OBS (abuild) and mock (mockbuild)
# build (skill_rpm D-012); only the install test is root, for dnf and zypper. HOME is
# /builddir as in mock, never /tmp: a test that writes under /tmp must not see it as ~.
# mock itself runs as the image's user mockbuilder (group mock) and builds as its own mockbuild.
AS_USER='--userns=keep-id -e HOME=/builddir'
PUBLIC_ADDRESS=''  # blik: no address in any file (D-446); this and the Tumbleweed image differ from the template (D-457)
# Per distribution: base image by digest (skill_rpm RESEARCH_rpm_tools.md 5, pulled
# 2026-11-17), build tools, the spec's BuildRequires ($f is the spec inside the image; Fedora's
# go into mock's buildroot instead), and the install command for the smoke run.
distro() {
    case "$1" in
        fedora)
            base=registry.fedoraproject.org/fedora@sha256:923371b3d6b39765b75b3ed44e061ef08278d78288b4852e5afc75c206d530fb
            # mock without its weak dependencies (podman, buildah, skopeo, qemu: the bootstrap
            # image and other arches, neither used here; 1.63 GB of tools with them, D-021).
            tools='dnf -y install rpm-build cargo rust cargo-rpm-macros rpmlint tar xz gzip && dnf -y install --setopt=install_weak_deps=False mock && dnf clean all && useradd -m mockbuilder && usermod -a -G mock mockbuilder'
            deps=
            install='dnf -y -q install' ;;
        tumbleweed)
            # blik: by name, not by digest (T-628): the registry deletes its images after some weeks. fixed_base asks once which
            # one the name means now, and all that follows takes that one (T-639)
            base=registry.opensuse.org/opensuse/tumbleweed:latest
            tools='zypper --non-interactive install --no-recommends rpm-build cargo rust cargo-packaging rpmlint tar xz gzip && zypper clean --all'
            # shellcheck disable=SC2016
            deps='req=$(rpmspec -q --buildrequires "$f" | tr -d " "); [ -z "$req" ] || zypper --non-interactive install --no-recommends $req; zypper clean --all'
            install='zypper --non-interactive -q install --allow-unsigned-rpm' ;;
        *) die "unknown distro $1" ;;
    esac
}

die() { echo "build.sh: $*" >&2; exit 1; }
# A base image that is known by a name only becomes the one the name means now, by its digest: the build and the trial run in the
# same one, whatever the name means an hour later. base.txt in the output folder says which.
fixed_base() { # OUTDIR
    case $base in *@sha256:*) ;; *)
        podman pull -q "$base" > /dev/null || die "no image $base"
        digest=$(podman image inspect --format '{{.Digest}}' "$base")
        printf '%s\n' "$digest" | grep -qxE 'sha256:[0-9a-f]{64}' || die "$base: podman names no digest"
        base=${base%:*}@$digest ;;
    esac
    echo "$base" > "$1/base.txt"
}
now() { date +%s; }

# The License: of a binary that links crates (Fedora Rust.adoc "License tags", skill_rpm
# D-018): the crates' license summary from cargo2rpm, kept in the spec as comment lines under
# LICENSE_MARK, and License: their conjunction with AND.
LICENSE_MARK='# cargo2rpm license-summary of the vendored crates (skill_rpm D-018):'
LICENSE_TAIL='# LICENSE.dependencies contains a full license breakdown'
# The spec's license block, bare: the comment lines from LICENSE_MARK down to License:.
spec_license_block() {
    awk -v m="$LICENSE_MARK" '$0 == m { f = 1; next } f && /^License:/ { exit } f { sub(/^# /, ""); print }' "$1"
}
# Summary lines on stdin to one SPDX expression: joined with AND, a line whose top level holds
# OR put in parentheses; no lines is an error.
license_expr() {
    awk '{ l = $0; d = 0; top = 0
           for (i = 1; i <= length(l); i++) {
               c = substr(l, i, 1)
               if (c == "(") d++; else if (c == ")") d--
               else if (d == 0 && substr(l, i, 4) == " OR ") top = 1
           }
           if (top) l = "(" l ")"
           out = (NR == 1) ? l : out " AND " l }
         END { if (NR == 0) exit 1; print out }'
}
# The lines to paste into the spec for a summary file.
license_paste() {
    echo "$LICENSE_MARK"
    sed 's/^/# /' "$1"
    printf 'License:        %s\n' "$(license_expr < "$1")"
    echo "$LICENSE_TAIL"
}

# The recipe rules of skill_rpm D-007, D-008, D-010, D-011; fails on the first broken one.
lint_spec() {
    spec=$1
    [ -f "$spec" ] || die "lint-spec: $spec missing"
    errors=0
    bad() { echo "lint-spec: $spec: $*" >&2; errors=1; }
    grep -qE '^%global repo [A-Za-z0-9._-]+$' "$spec" || bad "no '%global repo <github repo name>' line"
    grep -qE '^Name:[[:space:]]+[A-Za-z0-9._+-]+$' "$spec" || bad "no 'Name:' line"
    grep -qE '^Version:[[:space:]]+[0-9]+(\.[0-9]+)*$' "$spec" || bad "'Version:' is not a plain dotted number"
    [ "$(grep -cE '^Source0?:' "$spec")" -eq 1 ] || bad "needs exactly one Source0"
    grep -qxE 'Source0:[[:space:]]+https://github\.com/Pulecz/%\{repo\}/archive/refs/tags/v%\{version\}\.tar\.gz#/%\{repo\}-%\{version\}\.tar\.gz' "$spec" \
        || bad "Source0 is not the release tag's archive (D-008): https://github.com/Pulecz/%{repo}/archive/refs/tags/v%{version}.tar.gz#/%{repo}-%{version}.tar.gz"
    grep -qxE 'Source1:[[:space:]]+%\{name\}-%\{version\}-vendor\.tar\.xz' "$spec" \
        || bad "Source1 is not %{name}-%{version}-vendor.tar.xz (D-011)"
    if grep -E '^Source([2-9]|[1-9][0-9]+):' "$spec" | grep -qE '://'; then
        bad "a Source2+ is a URL: only Source0 comes from the network (D-008)"
    fi
    grep -qxE '%autosetup -n %\{repo\}-%\{version\} -a1' "$spec" || bad "no '%autosetup -n %{repo}-%{version} -a1'"
    grep -qx '%cargo_prep -v vendor' "$spec" || bad "no '%cargo_prep -v vendor' (Fedora, D-010)"
    grep -qx '%{cargo_vendor_manifest}' "$spec" || bad "no '%{cargo_vendor_manifest}' (Fedora, D-010)"
    grep -qx '%license cargo-vendor.txt' "$spec" || bad "no '%license cargo-vendor.txt' (Fedora, D-010)"
    grep -qx 'BuildRequires:  cargo-packaging' "$spec" || bad "no 'BuildRequires:  cargo-packaging' (openSUSE, D-010)"
    grep -qE '^%global rustflags_codegen_units [0-9]+$' "$spec" \
        || bad "no '%global rustflags_codegen_units <n>' (Fedora, the project's own value, D-014)"
    grep -q 'cargo_generate_buildrequires' "$spec" && bad "%cargo_generate_buildrequires with vendored crates (Fedora MUST NOT)"
    grep -q '^%generate_buildrequires' "$spec" \
        && bad "%generate_buildrequires: mock installs the BuildRequires before the offline build, dynamic ones cannot be (D-020)"
    grep -qE '^(cargo|/usr/bin/cargo) ' "$spec" && bad "plain cargo call: use the distribution macros (D-010)"
    # rpmlint errors, caught here in seconds instead of after a build (skill_rpm T-002).
    grep -E '^Summary:' "$spec" | sed -E 's/^Summary:[[:space:]]+//' | awk 'length > 79 { exit 1 }' \
        || bad "Summary over 79 columns (rpmlint summary-too-long)"
    awk '/^%description/ { d = 1; next } /^%[a-z]/ { d = 0 } d && length > 79 { exit 1 }' "$spec" \
        || bad "a %description line over 79 columns (rpmlint description-line-too-long)"
    for a in $(grep -oE '<[^<> ]+@[^<> ]+>' "$spec" | tr -d '<>' | sort -u); do
        [ "$a" = "$PUBLIC_ADDRESS" ] || bad "address $a: only $PUBLIC_ADDRESS (public_release_standard:D-012)"
    done
    [ "$(grep -cxF "$LICENSE_MARK" "$spec")" -eq 1 ] || bad "no single '$LICENSE_MARK' line (D-018)"
    awk -v m="$LICENSE_MARK" '$0 == m { f = 1; next } f && /^License:/ { ok = 1; exit } f && !/^# [^ ]/ { exit }
        END { exit !ok }' "$spec" \
        || bad "the license block is not '# <expression>' lines from the mark down to License: (D-018)"
    [ "$(grep -cE '^License:' "$spec")" -eq 1 ] || bad "needs exactly one License: line"
    grep -A1 -E '^License:' "$spec" | tail -n 1 | grep -qxF "$LICENSE_TAIL" \
        || bad "no '$LICENSE_TAIL' line under License: (D-018)"
    want=$(spec_license_block "$spec" | license_expr) || want=
    have=$(sed -nE 's/^License:[[:space:]]+//p' "$spec" | head -n 1)
    [ -n "$want" ] && [ "$have" = "$want" ] \
        || bad "License: is not the AND of the license block above it (D-018); it would be: $want"
    [ "$errors" -eq 0 ] || exit 1
    echo "lint-spec: $spec ok"
}

# rpmlint's own summary line decides, never its exit code: openSUSE's rpmlint exits 0 on
# errors below its BadnessThreshold of 999 (/etc/xdg/rpmlint/opensuse.toml; skill_rpm D-017).
rpmlint_result() {
    summary=$(grep -E '^ *[0-9]+ packages and [0-9]+ specfiles checked; [0-9]+ errors, ' "$1" | tail -n 1)
    [ -n "$summary" ] || { echo "rpmlint-result: $1: no summary line" >&2; return 1; }
    case "$summary" in *' checked; 0 errors, '*) return 0 ;; esac
    echo "rpmlint-result: $1:$summary" >&2
    return 1
}

if [ "${1:-}" = rpmlint-result ]; then
    [ $# -eq 2 ] || die "usage: build.sh rpmlint-result <file>"
    rpmlint_result "$2" || exit 1
    echo "rpmlint-result: $2 ok"
    exit 0
fi
if [ "${1:-}" = lint-spec ]; then
    [ $# -eq 2 ] || die "usage: build.sh lint-spec <file>"
    lint_spec "$2"
    exit 0
fi
if [ "${1:-}" = license-expr ]; then
    [ $# -eq 2 ] || die "usage: build.sh license-expr <file>"
    sed 's/^# //' "$2" | grep -v '^###' | license_expr || die "license-expr: $2 has no lines"
    exit 0
fi
MODE=build
if [ "${1:-}" = license ]; then MODE=license; shift; fi

PROJECT=.
SPEC_ARG=
DISTROS=fedora
CHECK_VENDOR=0
while [ $# -gt 1 ]; do
    case "$1" in
        --check-vendor) CHECK_VENDOR=1; shift ;;
        -C) PROJECT=$2; shift 2 ;;
        --spec) SPEC_ARG=$2; shift 2 ;;
        --distro) case "$2" in
                      all) DISTROS='fedora tumbleweed' ;;
                      fedora|tumbleweed) DISTROS=$2 ;;
                      *) die "--distro: $2 is not fedora, tumbleweed or all" ;;
                  esac; shift 2 ;;
        *) die "unknown option $1" ;;
    esac
done
[ $# -eq 1 ] || die "usage: build.sh [-C dir] [--spec file] [--distro name] [--check-vendor] <tag>"
if [ "$MODE" = license ] && { [ -n "$SPEC_ARG" ] || [ "$DISTROS" != fedora ] || [ "$CHECK_VENDOR" -eq 1 ]; }; then
    die "usage: build.sh license [-C dir] <tag> (Fedora's cargo2rpm only)"
fi
TAG=$1
case "$TAG" in v[0-9]*) ;; *) die "tag $TAG does not start with v and a digit (D-008)" ;; esac
VERSION=${TAG#v}

command -v podman >/dev/null || die "podman missing (rootless podman, skill_rpm DESIGN 3)"
PROJECT=$(cd "$PROJECT" && git rev-parse --show-toplevel) || die "$PROJECT is not in a git repo"
git -C "$PROJECT" rev-parse -q --verify "refs/tags/$TAG" >/dev/null || die "tag $TAG missing in $PROJECT"

WORK=$(mktemp -d "${TMPDIR:-/tmp}/rpm-build.XXXXXX")
# mock's build root ($WORK/mock-root) holds files of the container's other users (host subuids):
# removed from inside podman's user namespace when a plain rm cannot.
cleanup() { rm -rf "$WORK" 2>/dev/null || podman unshare rm -rf "$WORK"; }
trap cleanup EXIT
trap 'exit 1' INT TERM
mkdir -p "$WORK/sources" "$WORK/spec" "$WORK/empty"
CARGO_CACHE=${RPM_CARGO_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/skill-rpm/cargo-home}
mkdir -p "$CARGO_CACHE"

# build_image <tag> <log file> <podman build argument> ...: build and tag; when the build moved
# the tag, the image it pointed at before is removed by id (never a prune: other projects'
# images are not this script's), and kept with a note when a container still uses it
# (skill_rpm T-012, defect D3: each changed spec left an untagged image behind).
build_image() {
    bi_tag=$1; bi_log=$2; shift 2
    bi_old=$(podman image inspect --format '{{.Id}}' "$bi_tag" 2>/dev/null || true)
    podman build -q -t "$bi_tag" "$@" > "$bi_log" 2>&1 </dev/null || return 1
    bi_new=$(podman image inspect --format '{{.Id}}' "$bi_tag")
    if [ -n "$bi_old" ] && [ "$bi_old" != "$bi_new" ]; then
        podman rmi "$bi_old" >> "$bi_log" 2>&1 </dev/null \
            || echo "build.sh: the previous $bi_tag ($bi_old) kept: in use, $bi_log" >&2
    fi
    return 0
}

# The Fedora tools image, the same for every project: vendor step, cargo2rpm, the source rpm,
# mock, rpmlint (D-020). tools_image <log file>
TOOLS_IMAGE=localhost/rpm-build-tools:fedora
tools_image() {
    distro fedora
    printf 'FROM %s\nRUN %s && mkdir -m 1777 /builddir\n' "$base" "$tools" > "$WORK/Containerfile.tools"
    build_image "$TOOLS_IMAGE" "$1" -f "$WORK/Containerfile.tools" "$WORK/empty"
}

# mock_run <out dir> <podman flag> ... -- <mock argument> ...: mock as the tools image's user
# mockbuilder (group mock) on the build root $WORK/mock-root and the cache $MOCK_CACHE, for the
# source rpm $WORK/srpm/$srpm; its logs and rpms copied to <out dir> by the container's root,
# the host user. The config is the image's own Fedora release and arch. SYS_ADMIN for mock's
# mounts: in rootless podman no more than the host user holds (skill_rpm S3, D-020).
mock_run() {
    mdir=$1; shift
    flags=
    while [ "$1" != -- ]; do flags="$flags $1"; shift; done
    shift
    # shellcheck disable=SC2086,SC2016
    podman run --rm --cap-add=SYS_ADMIN $flags -v "$WORK/srpm:/in:ro" -v "$WORK/mock-root:/var/lib/mock" \
        -v "$MOCK_CACHE:/var/cache/mock" -v "$mdir:/out" "$TOOLS_IMAGE" sh -uc '
        su - mockbuilder -c "mock -r fedora-$(rpm -E %fedora)-$(uname -m) --no-bootstrap-image --resultdir /tmp/result $*"
        rc=$?; cp -r /tmp/result/. /out/ 2>/dev/null; exit $rc
    ' sh "$@" "/in/$srpm" </dev/null
}

# Vendor step (network on: crates.io), deterministic tar (D-011, D-013); in an image with
# cargo2rpm (Fedora's) it also writes the crates' license summary, offline (D-018).
# vendor_step <image> <out dir>; REPO, NAME, VERSION set.
vendor_step() {
    # shellcheck disable=SC2086
    podman run --rm $AS_USER -v "$WORK/sources:/in:ro" -v "$2:/out" -v "$CARGO_CACHE:/cargo-home" \
        -e REPO="$REPO" -e NAME="$NAME" -e VERSION="$VERSION" "$1" sh -euc '
        export CARGO_HOME=/cargo-home
        cd /tmp && tar -xzf "/in/$REPO-$VERSION.tar.gz" && cd "$REPO-$VERSION"
        mkdir -p .cargo
        cargo vendor --locked --versioned-dirs vendor > .cargo/config.toml
        tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner --format=gnu \
            -cf - vendor .cargo/config.toml | xz -T1 -2 > "/out/$NAME-$VERSION-vendor.tar.xz"
        if command -v cargo2rpm >/dev/null; then
            cargo2rpm --path Cargo.toml license-summary > /tmp/license-summary.raw
            sed -n "s/^# //p" /tmp/license-summary.raw > /out/license-summary.txt
            [ -s /out/license-summary.txt ]
        fi
    ' > "$2/vendor.log" 2>&1 </dev/null
}

if [ "$MODE" = license ]; then
    distro fedora
    REPO=src NAME=license
    mkdir -p "$WORK/out"
    git -C "$PROJECT" archive --format=tar.gz --prefix="$REPO-$VERSION/" \
        -o "$WORK/sources/$REPO-$VERSION.tar.gz" "$TAG"
    tools_image "$WORK/out/image.log" || { cat "$WORK/out/image.log" >&2; die "license: image build failed"; }
    vendor_step "$TOOLS_IMAGE" "$WORK/out" \
        || { cat "$WORK/out/vendor.log" >&2; die "license: vendor step failed"; }
    license_paste "$WORK/out/license-summary.txt"
    exit 0
fi

# The spec: committed at the tag (the release recipe), or a work-tree file (says so).
if [ -n "$SPEC_ARG" ]; then
    [ -f "$SPEC_ARG" ] || die "--spec $SPEC_ARG missing"
    SPEC_NAME=$(basename "$SPEC_ARG")
    cp "$SPEC_ARG" "$WORK/spec/$SPEC_NAME"
    SPEC_FROM="work-tree file $SPEC_ARG (not the release recipe until it is committed and tagged)"
else
    SPEC_PATH=$(git -C "$PROJECT" ls-tree -r --name-only "$TAG" -- pkg/rpm | grep -E '^pkg/rpm/[^/]+\.spec$' || true)
    [ "$(printf '%s\n' "$SPEC_PATH" | grep -c .)" -eq 1 ] \
        || die "no single pkg/rpm/<name>.spec at $TAG (D-007); --spec <file> builds a work-tree recipe"
    SPEC_NAME=$(basename "$SPEC_PATH")
    git -C "$PROJECT" show "$TAG:$SPEC_PATH" > "$WORK/spec/$SPEC_NAME"
    SPEC_FROM="$SPEC_PATH at $TAG"
fi
SPEC=$WORK/spec/$SPEC_NAME
lint_spec "$SPEC"
NAME=$(sed -nE 's/^Name:[[:space:]]+//p' "$SPEC")
REPO=$(sed -nE 's/^%global repo //p' "$SPEC")
SPEC_VERSION=$(sed -nE 's/^Version:[[:space:]]+//p' "$SPEC")
[ "$SPEC_NAME" = "$NAME.spec" ] || die "$SPEC_NAME: the file is named <Name>.spec, here $NAME.spec (D-007)"
[ "$SPEC_VERSION" = "$VERSION" ] || die "spec Version $SPEC_VERSION != tag $TAG"
CARGO_VERSION=$(git -C "$PROJECT" show "$TAG:Cargo.toml" \
    | sed -nE '/^\[(package|workspace\.package)\]/,/^\[/s/^version *= *"([^"]+)".*/\1/p' | head -n 1)
[ "$CARGO_VERSION" = "$VERSION" ] || die "Cargo.toml version at $TAG is '$CARGO_VERSION', tag says $VERSION"
# rpmlint filters come from where the spec came from: beside the work-tree file, or the tag.
RPMLINTRC=
if [ -n "$SPEC_ARG" ]; then
    lintrc=$(dirname "$SPEC_ARG")/$NAME.rpmlintrc
    [ -f "$lintrc" ] && { cp "$lintrc" "$WORK/rpmlintrc"; RPMLINTRC=$WORK/rpmlintrc; }
elif git -C "$PROJECT" cat-file -e "$TAG:pkg/rpm/$NAME.rpmlintrc" 2>/dev/null; then
    git -C "$PROJECT" show "$TAG:pkg/rpm/$NAME.rpmlintrc" > "$WORK/rpmlintrc"
    RPMLINTRC=$WORK/rpmlintrc
fi
OUT=${RPM_OUT:-$PROJECT/pkg/rpm/out}
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)
echo "build.sh $TEMPLATE_VERSION: $NAME $VERSION, spec: $SPEC_FROM; out: $OUT"

# Source0: the tag's archive, laid out as GitHub serves it (D-008).
git -C "$PROJECT" archive --format=tar.gz --prefix="$REPO-$VERSION/" \
    -o "$WORK/sources/$REPO-$VERSION.tar.gz" "$TAG"

VENDOR=$WORK/sources/$NAME-$VERSION-vendor.tar.xz
VENDOR_FROM=
LICENSE_FROM=
MOCK_CACHE=${RPM_MOCK_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/skill-rpm/mock-cache}
for d in $DISTROS; do
    distro "$d"
    out=$OUT/$d
    rm -rf "$out"
    mkdir -p "$out"
    t0=$(now)
    fixed_base "$out"

    # Image (network on). Fedora: the tools image, mock installs the BuildRequires later.
    # Tumbleweed: build tools plus the spec's BuildRequires.
    if [ "$d" = fedora ]; then
        image=$TOOLS_IMAGE
        tools_image "$out/image.log" || die "$d: image build failed, $out/image.log"
    else
        image=localhost/rpm-build-$NAME:$d
        printf 'FROM %s\nRUN %s && mkdir -m 1777 /builddir\nCOPY %s /spec/%s\nRUN set -e; f=/spec/%s; %s\n' \
            "$base" "$tools" "$SPEC_NAME" "$SPEC_NAME" "$SPEC_NAME" "$deps" > "$WORK/Containerfile.$d"
        build_image "$image" "$out/image.log" -f "$WORK/Containerfile.$d" "$WORK/spec" \
            || die "$d: image build failed, $out/image.log"
    fi

    # Vendor step: once, in the first image, or in every image with --check-vendor.
    if [ -z "$VENDOR_FROM" ] || [ "$CHECK_VENDOR" -eq 1 ]; then
        vendor_step "$image" "$out" || die "$d: vendor step failed, $out/vendor.log"
        # The spec's license block must be the crates' own (D-018), checked before the build.
        if [ -f "$out/license-summary.txt" ]; then
            spec_license_block "$SPEC" > "$WORK/license-spec.txt"
            if ! cmp -s "$out/license-summary.txt" "$WORK/license-spec.txt"; then
                echo "build.sh: $d: the spec's license block is not its crates' (D-018); replace it with:" >&2
                license_paste "$out/license-summary.txt" >&2
                exit 1
            fi
            LICENSE_FROM=$d
        fi
        if [ -z "$VENDOR_FROM" ]; then
            cp "$out/$NAME-$VERSION-vendor.tar.xz" "$VENDOR"
            VENDOR_FROM=$d
        elif ! cmp -s "$out/$NAME-$VERSION-vendor.tar.xz" "$VENDOR"; then
            die "vendor tarball from $d differs from $VENDOR_FROM's: D-011 broken"
        fi
    else
        cp "$VENDOR" "$out/"
    fi
    (cd "$out" && sha256sum "$NAME-$VERSION-vendor.tar.xz" > vendor.sha256)

    # The build: no network from here on (skill_rpm D-003), but for mock's BuildRequires install.
    mkdir -p "$WORK/src-$d"
    cp "$WORK/sources/$REPO-$VERSION.tar.gz" "$WORK/src-$d/"
    cp "$VENDOR" "$WORK/src-$d/"
    t1=$(now)
    times=
    if [ "$d" = fedora ]; then
        # The source rpm: the spec, the tag's archive, the vendor tarball.
        rm -rf "$WORK/srpm"
        mkdir -p "$WORK/srpm" "$WORK/mock-root" "$MOCK_CACHE" "$out/deps"
        # shellcheck disable=SC2086
        podman run --rm --network=none $AS_USER -v "$WORK/src-$d:/sources:ro" -v "$WORK/spec:/spec:ro" -v "$WORK/srpm:/out" "$image" sh -euc '
            rpmbuild -bs --define "_topdir /tmp/rpmbuild" --define "_sourcedir /sources" /spec/'"$SPEC_NAME"'
            cp /tmp/rpmbuild/SRPMS/*.src.rpm /out/
        ' > "$out/srpm.log" 2>&1 </dev/null || die "$d: source rpm failed, $out/srpm.log"
        srpm=$(cd "$WORK/srpm" && ls -- *.src.rpm)
        # mock in two runs on one build root (S4): the BuildRequires with the network on, then
        # the rebuild with --network=none, dnf cache-only (--offline) on the kept root (--no-clean).
        mock_run "$out/deps" -- --installdeps > "$out/deps.log" 2>&1 \
            || die "$d: mock --installdeps failed, $out/deps/root.log"
        t2=$(now)
        mock_run "$out" --network=none -- --offline --no-clean --rebuild > "$out/mock.log" 2>&1 \
            || die "$d: mock build failed, $out/build.log (rpmbuild), $out/root.log (mock)"
        times=" (mock: BuildRequires $(( t2 - t1 )) s, build $(( $(now) - t2 )) s)"
    else
        # shellcheck disable=SC2086
        podman run --rm --network=none $AS_USER -v "$WORK/src-$d:/sources:ro" -v "$out:/out" "$image" sh -euc '
            rpmbuild -ba --define "_topdir /tmp/rpmbuild" --define "_sourcedir /sources" /spec/'"$SPEC_NAME"'
            cp /tmp/rpmbuild/RPMS/*/*.rpm /tmp/rpmbuild/SRPMS/*.src.rpm /out/
        ' > "$out/build.log" 2>&1 </dev/null || die "$d: rpmbuild failed, $out/build.log"
        times=" (rpmbuild $(( $(now) - t1 )) s)"
    fi
    main=
    for f in "$out/$NAME-$VERSION"-*.rpm; do
        case "$f" in *.src.rpm) continue ;; esac
        [ -z "$main" ] || die "$d: more than one main package in $out"
        main=$(basename "$f")
    done
    [ -f "$out/$main" ] || die "$d: no $NAME-$VERSION-*.rpm in $out"

    # rpmlint on the main package and the source rpm; errors fail, a filter file accepts
    # a known false positive (pkg/rpm/<name>.rpmlintrc).
    lintrc_mount=''
    lintrc_arg=''
    if [ -n "$RPMLINTRC" ]; then lintrc_mount="-v $RPMLINTRC:/lint/rpmlintrc:ro"; lintrc_arg='-r /lint/rpmlintrc'; fi
    # Errors are read from the summary line first (D-017); a non-zero exit without errors
    # (Fedora fails on any badness) still fails.
    rc=0
    # shellcheck disable=SC2086
    podman run --rm --network=none $AS_USER -v "$out:/out:ro" $lintrc_mount "$image" \
        sh -c "rpmlint $lintrc_arg /out/$main /out/*.src.rpm" > "$out/rpmlint.txt" 2>&1 </dev/null \
        || rc=$?
    rpmlint_result "$out/rpmlint.txt" || die "$d: rpmlint errors, $out/rpmlint.txt"
    [ "$rc" -eq 0 ] || die "$d: rpmlint exit $rc, $out/rpmlint.txt"

    # Install in a fresh container of the distro (network on: runtime dependencies), then run.
    # shellcheck disable=SC2016
    smoke=${RPM_SMOKE:-'bins=$(rpm -ql '"$NAME"' | grep "^/usr/bin/" || true); [ -n "$bins" ] || { echo "no file in /usr/bin: set RPM_SMOKE" >&2; exit 1; }; for b in $bins; do "$b" --version; done'}
    podman run --rm -v "$out:/rpms:ro" "$base" sh -euc "$install /rpms/$main; $smoke" \
        > "$out/install.log" 2>&1 </dev/null || die "$d: install or smoke run failed, $out/install.log"

    echo "$d: PASS in $(( $(now) - t0 )) s$times: $main; vendor $(cut -c1-16 "$out/vendor.sha256"); $(tail -n 1 "$out/install.log")"
done

if [ -n "$LICENSE_FROM" ]; then
    echo "license block matches the crates (cargo2rpm, $LICENSE_FROM image)"
else
    echo "license block NOT checked: cargo2rpm is in the Fedora image only (--distro fedora or all)"
fi
if [ "$CHECK_VENDOR" -eq 1 ]; then
    echo "vendor tarball identical from: $DISTROS"
else
    echo "vendor tarball made once, in $VENDOR_FROM (--check-vendor remakes it in every image)"
fi
