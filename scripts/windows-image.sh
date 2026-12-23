# shellcheck shell=bash
# shellcheck disable=SC2154
# Sourced by windows-libs.sh and windows-build.sh with $root set: $image names the container image of Containerfile.windows, built
# when this PC does not have it. Its tag holds the file's own hash, so a change of the file is another image.
image=blik-windows-builder:$(sed -n "s/^FROM .*rust:\([0-9.]*\).*/\1/p" "$root/Containerfile.windows")-$(sha256sum "$root/Containerfile.windows" | cut -c1-8)
if ! podman image exists "$image"; then
    echo "windows-build: building the image $image" >&2
    podman build -q -t "$image" - < "$root/Containerfile.windows" >&2
fi

