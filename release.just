# release.just - public_release_standard recipes. Add `import 'release.just'` to the project
# justfile; the project's own default recipe (`help`) stays. PUBLIC_RELEASE_STANDARD is where
# that standard is checked out, the sibling directory by default. GPL-3.0-or-later.

PUBLIC_RELEASE_STANDARD := env("PUBLIC_RELEASE_STANDARD", "../public_release_standard")

# release precheck per public_release_standard; lists every failure, exit 1 on any
release-check:
    #!/bin/sh
    rc='{{PUBLIC_RELEASE_STANDARD}}/scripts/release-check'
    if [ -x "$rc" ]; then exec "$rc"; fi
    echo "release-check: $rc not found: not written yet (public_release_standard T-002), or PUBLIC_RELEASE_STANDARD is wrong" >&2
    exit 1
