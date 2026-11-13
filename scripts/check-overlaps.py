#!/usr/bin/env python
"""T-274: the suites' `check(` texts read for overlaps (two checks that prove the same thing): the call
sites per suite, the texts at more than one site, the pairs inside one suite whose words are 80 % alike,
and (with --terms) the checks that share a term across suites. Candidates only: a drop needs the same
behaviour on the same path (D-314), which the code tells, not the text.

usage: python -I scripts/check-overlaps.py [--terms a,b,c] [SUITE.py ...]   (default every scripts/*-test.py)"""

import ast
import re
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SUITES = ("chrome", "dialog", "video", "plugin", "ipc", "compare", "collage")
SMALL = {"f", "the", "a", "and", "of", "its", "it"}


def sites(path):
    """(line, text) of every `check(` call's first argument in `path`."""
    src = path.read_text()
    out = []
    for n in ast.walk(ast.parse(src)):
        if isinstance(n, ast.Call) and getattr(n.func, "id", getattr(n.func, "attr", None)) == "check" and n.args:
            out.append((n.lineno, re.sub(r"\s+", " ", ast.get_source_segment(src, n.args[0]) or "")))
    return sorted(out)


def words(text):
    return set(re.findall(r"[a-z][a-z-]+", re.sub(r"\{[^}]*\}", " ", text.lower()))) - SMALL


def main(argv):
    terms = []
    if argv[:1] == ["--terms"]:
        terms, argv = argv[1].split(","), argv[2:]
    files = [Path(a) for a in argv] or [ROOT / "scripts" / f"{s}-test.py" for s in SUITES]
    every = {f.stem.replace("-test", ""): sites(f) for f in files}
    print("check sites: " + ", ".join(f"{s} {len(v)}" for s, v in every.items()))
    same = defaultdict(list)
    for s, v in every.items():
        for line, text in v:
            same[re.sub(r"\{[^}]*\}", "{}", text).strip("f\"' ").lower()].append(f"{s}:{line}")
    print("\nthe same text at more than one site:")
    for text, where in sorted(same.items(), key=lambda kv: -len(kv[1])):
        if len(where) > 1:
            print(f"  {len(where)} {text[:90]} | {' '.join(where[:6])}")
    print("\npairs in one suite, 80 % of the words alike, more than 3 lines apart:")
    for s, v in every.items():
        rows = [(line, text, words(text)) for line, text in v if len(words(text)) >= 4]
        pairs = [(a, b) for i, a in enumerate(rows) for b in rows[i + 1:]
                 if len(a[2] & b[2]) / len(a[2] | b[2]) >= 0.8 and b[0] - a[0] > 3]
        print(f"  {s}: {len(pairs)}")
        for a, b in pairs:
            print(f"    {a[0]} {a[1][:80]}\n    {b[0]} {b[1][:80]}")
    for term in terms:
        hits = [(s, line, text) for s, v in every.items() for line, text in v if re.search(term, text, re.I)]
        if len({h[0] for h in hits}) > 1:
            print(f"\n{term}: {len(hits)} in {sorted({h[0] for h in hits})}")
            for s, line, text in hits:
                print(f"  {s}:{line} {text[:100]}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
