# shellcheck shell=bash
# shellcheck disable=SC2154
# Sourced by windows-libs.sh and windows-build.sh with $root set: $image names the container image of pkg/windows/Containerfile, built
# when this PC does not have it. Its tag holds the file's own hash, so a change of the file is another image.
image=blik-windows-builder:$(sed -n "s/^FROM .*rust:\([0-9.]*\).*/\1/p" "$root/pkg/windows/Containerfile")-$(sha256sum "$root/pkg/windows/Containerfile" | cut -c1-8)
if ! podman image exists "$image"; then
    echo "windows-build: building the image $image" >&2
    podman build -q -t "$image" - < "$root/pkg/windows/Containerfile" >&2
fi

