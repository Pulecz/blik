#!/usr/bin/env python
"""Every source file of the crates with its length and what it owns: the first sentence of its `//!` head (T-109).
usage: python -I scripts/code-map.py [WORD]   (WORD: only the lines that name it). A file without a head fails."""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def owns(text):
    """The first sentence of the `//!` head, "" without one."""
    head = []
    for line in text.splitlines():
        if not line.startswith("//!"):
            break
        if not line[3:].strip():
            break
        head.append(line[3:].strip())
    said = " ".join(head)
    m = re.match(r"(.+?[.:])(?= [A-Z`]|$)", said)
    return (m[1] if m else said)[:150]


def main():
    word = sys.argv[1].lower() if len(sys.argv) > 1 else ""
    files = subprocess.run(["git", "ls-files", "crates/*/src/*.rs"], cwd=ROOT, capture_output=True, text=True,
                           check=True).stdout.split()
    bare = []
    for name in sorted(files):
        text = (ROOT / name).read_text()
        what = owns(text)
        if not what:
            bare.append(name)
        row = f"{text.count(chr(10)):6} {name.removeprefix('crates/'):42} {what}"
        if word in row.lower():
            print(row)
    if bare:
        sys.exit(f"code-map: no `//!` head: {', '.join(bare)}")


main()
