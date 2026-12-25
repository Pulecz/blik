#!/usr/bin/env python
"""No private project's name in the tree (D-388, T-413): every place that holds one, by file and line, never the name.

The map is the owner's, outside the repo: `~/.config/public_release_standard/labels.tsv` (or $NAMES_MAP), lines of
name<TAB>label<TAB>flag; a name whose label is itself is public. Without the map (someone else's clone) there is nothing
to check and the check says so. A name counts as release-check counts it: where it starts a word, one under six letters
only where it ends one too, a row flagged `stamp` only before a version; not as the beginning of a public name of the
map. The map also holds names of machines (MACHINES below): the bench records here are keyed by them, and `just public-copy`
writes their labels into what goes out, where release-check looks for them (D-481). Files git ignores are left out, new ones not. The messages of the commits since the last tag are read too: nothing
of them is pushed yet, so the last one can still be amended.

A bench run's record gets its labels from bench_kit (bench/manifest.py, bench_kit:D-163).

usage: python -I scripts/names_check.py             the check (`just names-check`), exit 1 on a name
       python -I scripts/names_check.py --selftest  the rules on made-up names
"""

import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

# in the public copy these two read as their labels
MACHINES = ("desktop", "laptop")
REPO = Path(__file__).resolve().parent.parent
MAP = Path(os.environ.get("NAMES_MAP", "~/.config/public_release_standard/labels.tsv")).expanduser()


def rows(path=MAP, machines=MACHINES):
    """[(line, name, label, regex)] of the names a label replaces, but for the machines; None without the map."""
    try:
        lines = Path(path).read_text().splitlines()
    except FileNotFoundError:
        return None
    of = [(k, *(x.strip() for x in (line + "\t\t").split("\t")[:3])) for k, line in enumerate(lines, 1) if line[:1] not in ("", "#")]
    public = [name for _, name, label, _ in of if name == label]
    return [(k, name, label, pattern(name, flag, public)) for k, name, label, flag in of if name != label and name not in machines]


def pattern(name, flag="", public=()):
    """The name as release-check finds it, a regex for lines read without case."""
    end = r"(?![a-z0-9_])" if len(name) < 6 else ""
    end += "".join(f"(?!{re.escape(p[len(name):])})" for p in public if p.lower().startswith(name.lower()))
    return rf"(?<![a-z0-9_]){re.escape(name)}{end}" + (r"(?= v?[0-9])" if flag == "stamp" else "")


def shown(path, each):
    """The path without its parts that hold a name."""
    parts = ["(withheld)" if any(rx.search(p) for _, rx in each) else p for p in path.split("/")]
    path = "/".join(parts)
    return "(withheld)" if any(rx.search(path) for _, rx in each) else path


def find(repo, names):
    """[(place, map line)] of every name in the repo's files and their paths."""
    each = [(k, re.compile(rx, re.IGNORECASE)) for k, _, _, rx in names]

    def git(*args, **kw):
        # bytes: read as text, a lone carriage return would end a line and cut a hit in two (T-584)
        run = subprocess.run(["git", "-C", str(repo), *args], capture_output=True, **kw)
        run.stdout = run.stdout.decode(errors="replace")
        return run

    grep = git("grep", "--untracked", "-z", "-n", "-I", "-i", "-P", "-f", "/dev/stdin",
               input="\n".join(rx for _, _, _, rx in names).encode())
    if grep.returncode > 1:
        # git's own words can hold the pattern, which is a name
        raise SystemExit(f"names-check: git grep failed with {grep.returncode}: a row of the map makes no pattern?")
    # another project's handoff in the root is never committed, and a pending one never blocks a commit (rule 24)
    foreign = set(git("ls-files", "-z", "--others", "--exclude-standard", ":(glob)*_handoff.md").stdout.split("\0"))
    hits = []
    for line in grep.stdout.removesuffix("\n").split("\n") if grep.stdout else ():
        if line.count("\0") < 2:
            raise SystemExit("names-check: git grep gave a hit that cannot be read: a line break in the name of a file?")
        path, number, text = line.split("\0", 2)
        if path in foreign:
            continue
        hits += [(f"{shown(path, each)}:{number}", k) for k, rx in each if rx.search(text)]
    for path in git("ls-files", "-z", "--cached", "--others", "--exclude-standard").stdout.split("\0"):
        if path in foreign or not path:
            continue
        hits += [(f"the path {shown(path, each)}", k) for k, rx in each if rx.search(path)]
    tag = git("describe", "--tags", "--abbrev=0", "HEAD~1").stdout.strip()
    for said in git("log", "--format=%h %B%x00", f"{tag}..HEAD").stdout.split("\0") if tag else ():
        hits += [(f"the message of commit {said.split()[0]}", k) for k, rx in each if rx.search(said)]
    return hits


def selftest():
    with tempfile.TemporaryDirectory() as d:
        Path(d, "map.tsv").write_text("# head\nblik\tblik\t\nzorb\ta made-up tool\truled\nlongname\ta made-up tool\t\n"
                                      "longname_site\tlongname_site\t\nkitty_x\ta kit\tstamp\nboxy\ta computer\truled\n")
        names = rows(Path(d, "map.tsv"), ("boxy",))
        every = rows(Path(d, "map.tsv"), ())
    text = "zorb's Zorb, zorba; longnames, longname_site, along longname; kitty_x_1, kitty_x v2"
    checks = [
        ("comments and public names are no rows", [r[:3] for r in names]
         == [(3, "zorb", "a made-up tool"), (4, "longname", "a made-up tool"), (6, "kitty_x", "a kit")]),
        ("a longer word and a public name that begins with one are none, a stamp only before a version",
         [re.findall(rx, text, re.IGNORECASE) for *_, rx in names] == [["zorb", "Zorb"], ["longname", "longname"], ["kitty_x"]]),
        ("a machine of the list is no project, one that is not in it counts", [r[1] for r in every if r not in names] == ["boxy"]),
        ("no map, nothing to check", rows("/nonexistent/labels.tsv") is None),
    ]
    with tempfile.TemporaryDirectory() as d:
        subprocess.run(["git", "init", "-q", d], check=True)
        Path(d, "a.md").write_text("clean\nhere Zorb stands\n")
        Path(d, "of zorb").mkdir()
        Path(d, "of zorb", "b:1:c.md").write_text("zorb\n")
        Path(d, "zorb-notes.txt").write_text("zorba\n")
        Path(d, "cr.md").write_bytes(b"one\rtwo\x0b zorb\rthree\n")
        got = find(d, names)
        checks.append(("a planted name is found by file and line, one in a path too and never printed, an unrelated word is not",
                       sorted(got) == [("(withheld)/b:1:c.md:1", 3), ("a.md:2", 3), ("cr.md:1", 3), ("the path (withheld)", 3),
                                       ("the path (withheld)/b:1:c.md", 3)]))
        Path(d, "x\ny.md").write_text("zorb\n")
        try:
            find(d, names)
            said = ""
        except SystemExit as e:
            said = str(e)
        checks.append(("a hit that cannot be read ends the check", "cannot be read" in said and "zorb" not in said))
    with tempfile.TemporaryDirectory() as d:
        def git(*args):
            return subprocess.run(["git", "-C", d, "-c", "user.name=t", "-c", "user.email=t@t", "-c", "core.hooksPath=/dev/null",
                                   "-c", "commit.gpgsign=false", *args], check=True, capture_output=True, text=True).stdout
        git("init", "-q")
        for message in ("old zorb", "clean", "for\n\nzorb's sake"):
            git("commit", "-q", "--allow-empty", "-m", message)
            if message == "old zorb":
                git("tag", "v1")
        checks.append(("a name in a commit message since the last tag is found, one before it is not",
                       find(d, names) == [(f"the message of commit {git('log', '-1', '--format=%h').strip()}", 3)]))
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
    print(f"names-check: {len(hits)} places" if hits else f"names-check: ok, none of {len(names)} names in the tree or the commits since the last tag")
    return 1 if hits else 0


if __name__ == "__main__":
    sys.exit(main())
