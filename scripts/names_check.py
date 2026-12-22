#!/usr/bin/env python
"""No private project's name in the tree (D-388, T-413): every place that holds one, by file and line, never the name.

The map is the owner's, outside the repo: `~/.config/public_release_standard/labels.tsv` (or $NAMES_MAP), lines of
name<TAB>label<TAB>flag; a name whose label is itself is public. Without the map (someone else's clone) there is nothing
to check and the check says so. A name counts as release-check counts it: where it starts a word, one under six letters
only where it ends one too, a row flagged `stamp` only before a version; not as the beginning of a public name of the
map. Files git ignores are left out, new ones not.

`label_text` and `label_packages` put the label in the name's place; bench/manifest.py runs a run's record through them.

usage: python -I scripts/names_check.py             the check (`just names-check`), exit 1 on a name
       python -I scripts/names_check.py --selftest  the rules on made-up names
"""

import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
MAP = Path(os.environ.get("NAMES_MAP", "~/.config/public_release_standard/labels.tsv")).expanduser()


def rows(path=MAP):
    """[(line, name, label, regex)] of the names a label replaces; None without the map."""
    try:
        lines = Path(path).read_text().splitlines()
    except FileNotFoundError:
        return None
    of = [(k, *(x.strip() for x in (line + "\t\t").split("\t")[:3])) for k, line in enumerate(lines, 1) if line[:1] not in ("", "#")]
    public = [name for _, name, label, _ in of if name == label]
    return [(k, name, label, pattern(name, flag, public)) for k, name, label, flag in of if name != label]


def pattern(name, flag="", public=()):
    """The name as release-check finds it, a regex for lines read without case."""
    end = r"(?![a-z0-9_])" if len(name) < 6 else ""
    end += "".join(f"(?!{re.escape(p[len(name):])})" for p in public if p.lower().startswith(name.lower()))
    return rf"(?<![a-z0-9_]){re.escape(name)}{end}" + (r"(?= v?[0-9])" if flag == "stamp" else "")


def label_text(text, names):
    """`text` with each name's label in its place."""
    for _, _, label, rx in names:
        text = re.sub(rx, lambda m, label=label: label, text, flags=re.IGNORECASE)
    return text


def label_packages(text, names):
    """`pacman -Q` lines with a private package named by its label in one word; two under one label are numbered."""
    word = {}
    for _, name, label, _ in names:
        stem = re.sub(r"[^a-z0-9]+", "-", label.lower()).strip("-")
        same = [n for n, w in word.items() if re.fullmatch(rf"{re.escape(stem)}(-\d+)?", w)]
        word[name.lower()] = f"{stem}-{len(same) + 1}" if same else stem
    out = []
    for line in text.split("\n"):
        package, gap, version = line.partition(" ")
        own = next((n for n in word if package.lower() == n or package.lower().startswith(n + "-")), None)
        out.append((word[own] + package[len(own):] if own else package) + gap + version)
    return "\n".join(out)


def find(repo, names):
    """[(place, map line)] of every name in the repo's files and their paths."""
    each = [(k, re.compile(rx, re.IGNORECASE)) for k, _, _, rx in names]

    def git(*args, **kw):
        return subprocess.run(["git", "-C", str(repo), *args], capture_output=True, text=True, errors="replace", **kw)

    grep = git("grep", "--untracked", "-n", "-I", "-i", "-P", "-f", "/dev/stdin",
               input="\n".join(rx for _, _, _, rx in names))
    if grep.returncode > 1:
        raise SystemExit(f"names-check: git grep failed: {grep.stderr.strip()[:200]}")
    hits = []
    for line in grep.stdout.splitlines():
        path, number, text = line.split(":", 2)
        hits += [(f"{path}:{number}", k) for k, rx in each if rx.search(text)]
    for path in git("ls-files", "--cached", "--others", "--exclude-standard").stdout.splitlines():
        hits += [(f"the path of a file in {Path(path).parent}/", k) for k, rx in each if rx.search(path)]
    return hits


def selftest():
    with tempfile.TemporaryDirectory() as d:
        Path(d, "map.tsv").write_text("# head\nblik\tblik\t\nzorb\ta made-up tool\truled\nlongname\ta made-up tool\t\n"
                                      "longname_site\tlongname_site\t\nkitty_x\ta kit\tstamp\n")
        names = rows(Path(d, "map.tsv"))
    text = "zorb's Zorb, zorba; longnames, longname_site, along longname; kitty_x_1, kitty_x v2"
    checks = [
        ("comments and public names are no rows", [r[:3] for r in names]
         == [(3, "zorb", "a made-up tool"), (4, "longname", "a made-up tool"), (6, "kitty_x", "a kit")]),
        ("a name becomes its label, a longer word and a public name that begins with it stay, a stamp only before a version",
         label_text(text, names) == "a made-up tool's a made-up tool, zorba; a made-up tools, longname_site, along a made-up tool; "
         "kitty_x_1, a kit v2"),
        ("a package keeps its version and its suffix, two under one label are numbered",
         label_packages("zorb 1.2-1\nzorb-git r1-1\nlongname 3-1\nzorba 9-1", names)
         == "a-made-up-tool 1.2-1\na-made-up-tool-git r1-1\na-made-up-tool-2 3-1\nzorba 9-1"),
        ("no map, nothing to check", rows("/nonexistent/labels.tsv") is None),
    ]
    with tempfile.TemporaryDirectory() as d:
        subprocess.run(["git", "init", "-q", d], check=True)
        Path(d, "a.md").write_text("clean\nhere Zorb stands\n")
        Path(d, "zorb-notes.txt").write_text("zorba\n")
        got = find(d, names)
        checks.append(("a planted name is found by file and line, one in a path too, an unrelated word is not",
                       got == [("a.md:2", 3), ("the path of a file in ./", 3)]))
    for what, ok in checks:
        print(f"{'PASS' if ok else 'FAIL'}  {what}")
    return 0 if all(ok for _, ok in checks) else 1


def main():
    if "--selftest" in sys.argv:
        return selftest()
    names = rows()
    if names is None:
        print(f"names-check: skipped, no label map at {str(MAP).replace(str(Path.home()), '~')}")
        return 0
    hits = find(REPO, names)
    for place, k in hits:
        print(f"names-check: {place}: the name on line {k} of the label map (write its label)")
    print(f"names-check: {len(hits)} places" if hits else f"names-check: ok, none of {len(names)} names in the tree")
    return 1 if hits else 0


if __name__ == "__main__":
    sys.exit(main())
