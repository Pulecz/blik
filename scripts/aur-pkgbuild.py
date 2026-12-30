#!/usr/bin/env python
"""The AUR's PKGBUILD, written from dist/PKGBUILD (T-069): python -I scripts/aur-pkgbuild.py https://github.com/Pulecz/blik > PKGBUILD

One recipe, two sources: dist/PKGBUILD builds from the committed tree, the AUR's from the release tag of URL. What
differs is replaced here, and a line that is no longer there stops the script. The checksum is `updpkgsums`' work, once
the tag is public. The credit's models are read from the README's first block, which release-check compares with the history.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DESC = "Fast keyboard-driven culling viewer for pictures and videos (vibecoded)"


def main():
    if len(sys.argv) != 2 or not re.fullmatch(r"https://[\w./-]+\w", sys.argv[1]):
        print(__doc__.split("\n")[0], file=sys.stderr)
        return 2
    url = sys.argv[1].removesuffix(".git")
    text = (ROOT / "dist/PKGBUILD").read_text()
    readme = " ".join((ROOT / "README.md").read_text().split("## ")[0].split())
    credit = re.search(r"(\w+) had it written by (.+?), following .?llm_slop_rules", readme)
    if not credit:
        print("aur-pkgbuild: README.md's first block names no models", file=sys.stderr)
        return 1

    def swap(pattern, new):
        nonlocal text
        text, n = re.subn(pattern, lambda _: new, text, flags=re.M)
        if not n:
            print(f"aur-pkgbuild: dist/PKGBUILD has no line like {pattern}", file=sys.stderr)
            sys.exit(1)

    head = [f"# Maintainer: {credit[1]}", f"# Vibecoded: {credit[1]} had it written by", f"# {credit[2]},",
            "# following llm_slop_rules. It may contain hallucinated code; read it before you build it.", ""]
    swap(r"\A# Maintainer: (?:#.*\n|.*\n)*?(?=pkgname=)", "\n".join(head))
    swap(r"^pkgdesc=.*$", f"pkgdesc='{DESC}'")
    swap(r"^# No url before.*\n(?:#.*\n)+", f"url='{url}'\n")
    swap(r"^makedepends=\(", "makedepends=('git' ")
    swap(r"^source=.*$", 'source=("git+$url.git#tag=v$pkgver")')
    swap(r"'SKIP'", "'written by updpkgsums'")
    swap(re.escape('cd "$pkgname-$pkgver"'), 'cd "$pkgname"')
    print(text, end="")
    return 0


if __name__ == "__main__":
    sys.exit(main())
