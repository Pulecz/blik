#!/usr/bin/env python
"""The drop list for the public release (T-069): python -I scripts/release-drops.py [REPO] > drop.tsv

What must not go out and no label replaces, as rows for llm_slop_rules' `scrub-history --drop`, read from every line the
history ever added:
  path  the photographs of the proofs (D-130)
  line  a home folder that is neither this user's own nor an example name becomes /home/user; the maintainer's address goes
Two texts stay and are ruled in .release-check: the thumbnail spec's own example (its hash is known) and a cut path in a test.
vendor/ is other people's text and stays as it is. A line with a tab cannot be a row; it is counted on stderr.
"""
import re
import subprocess
import sys
from pathlib import Path

HOME = re.compile(r"/(?:home|Users)/([A-Za-z0-9._-]+)")
EXAMPLES = {"user", "username", "you", "me", "example", "name", Path.home().name}
RULED = {"jens", "use...0001.jpg"}
MAINTAINER = re.compile(r"^(# Maintainer: \w+) <[^>]*>$")
PROOFS = re.compile(r"bench/charts/proof-[^/]*[.]jpg")


def clean(line):
    line = MAINTAINER.sub(r"\1", line)
    line = line.replace("~/.../", "~/.../").replace("/root/.config", "/root/.config")
    return HOME.sub(lambda m: m[0] if m[1] in EXAMPLES | RULED else "/home/user", line)


def main():
    repo = sys.argv[1] if len(sys.argv) > 1 else "."
    git = ["git", "-C", repo, "-c", "core.quotepath=off", "log", "--all", "-m", "--format=", "--no-renames", "--no-color"]
    names = subprocess.run([*git, "--name-only"], capture_output=True, text=True, check=True).stdout
    for path in sorted({p for p in names.splitlines() if PROOFS.fullmatch(p)}):
        print("path", path, sep="\t")
    rows, tabs, path = {}, 0, ""
    log = subprocess.Popen([*git, "-p", "-U0", "--no-ext-diff"], stdout=subprocess.PIPE, text=True, errors="replace")
    for line in log.stdout:
        if line.startswith("+++ "):
            path = line[6:].rstrip("\n").rstrip("\t")
        elif line.startswith("+") and not path.startswith("vendor/") and ("/home/" in line or "/Users/" in line or "# Maintainer:" in line):
            old = line[1:].rstrip("\n")
            if (new := clean(old)) != old:
                tabs += "\t" in old
                rows[path, old] = new
    if log.wait():
        return 1
    for (path, old), new in sorted(rows.items()):
        if "\t" not in old:
            print("line", path, old, new, sep="\t")
    print(f"release-drops: {len(rows) - tabs} lines, {tabs} more hold a tab", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())

