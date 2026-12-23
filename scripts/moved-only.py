#!/usr/bin/env python
"""Did a split only move code? (T-531, D-445)  python -I scripts/moved-only.py BASE [REV]   (REV: default the files on disk)

Every function of crates/**/*.rs with its attributes, before (BASE) and after, compared without spaces, line ends, `pub(crate)` and the comma
rustfmt puts at the end of a broken list. It prints how many are the same text and how many of those stand in another file,
then by name each one that is changed, new or gone. Then the lines outside every function, the same way: a constant, a field, a
comment that got lost shows there (`use`, `mod`, `impl` heads and a file's own `//!` lines are left out, a split writes those).
Exit 0 when nothing is changed, new or gone; 1 otherwise: the commit then says why.

usage: python -I scripts/moved-only.py BASE [REV] | --selftest
"""
import collections
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FN = re.compile(r"^( *)(?:pub(?:\([^)]*\))? )?(?:const )?(?:async )?(?:unsafe )?(?:extern \"C\" )?fn (\w+)")
VISIBLE = re.compile(r"\bpub\((?:crate|super|in [^)]*)\) ")
WRITTEN = re.compile(r"^(?:pub(?:\([^)]*\))? )?(?:use|mod) |^(?:unsafe )?impl\b|^//!|^[\]})({,;]*$")


def bare(text):
    """The text without what a move may change."""
    text = re.sub(r"\s+", "", VISIBLE.sub("", text))
    return text.replace(",)", ")").replace(",]", "]").replace(",}", "}").replace(",>", ">")


def parts(files):
    """({(name, text): [file]}, {line: count}) of {path: text}: rustfmt ends a function at its own indent."""
    fns, rest = collections.defaultdict(list), collections.Counter()
    for path, text in files.items():
        lines, i, used, over = text.split("\n"), 0, False, []
        while i < len(lines):
            m = FN.match(lines[i])
            if not m:
                line = lines[i].strip()
                if line.startswith("#[") and line.endswith("]"):
                    over.append(line)
                    i += 1
                    continue
                if not line.startswith("//"):  # they were no function's; the ones over a `use` go with it
                    rest.update(bare(a) for a in over if a != "#[cfg(test)]" and not re.match(r"(pub(\([a-z]+\))? )?use ", line))
                    over = []
                used = used or line.startswith(("use ", "pub use ", "pub(crate) use ")) and not line.endswith(";")
                if line and not used and not WRITTEN.search(line):
                    rest[bare(line)] += 1
                used = used and not line.endswith("};")
                i += 1
                continue
            end = i
            if not re.search(r"[;}]$", lines[i].split(" //")[0].rstrip()) or lines[i].rstrip().endswith("{"):
                end = next((j for j in range(i + 1, len(lines)) if re.match(m[1] + r"(\}|.*;$)", lines[j]) and not lines[j].startswith(m[1] + " ")), i)
            fns[m[2], bare("\n".join(over + lines[i:end + 1]))].append(path)
            over = []
            i = end + 1
    return fns, rest


def compare(before, after):
    """The report's lines and whether anything but the place changed."""
    (old, old_rest), (new, new_rest) = parts(before), parts(after)
    same = moved = 0
    gone, come = collections.defaultdict(list), collections.defaultdict(list)
    for key in old.keys() | new.keys():
        a, b = collections.Counter(old.get(key, [])), collections.Counter(new.get(key, []))
        same += min(a.total(), b.total())
        moved += max(0, min((a - b).total(), (b - a).total()))
        gone[key[0]] += list((a - b).elements())[(b - a).total():]
        come[key[0]] += list((b - a).elements())[(a - b).total():]
    out = [f"{same} functions with the same text, {moved} of them in another file"]
    for word, names in (("changed", [n for n in gone if gone[n] and come[n]]), ("gone", [n for n in gone if gone[n] and not come[n]]),
                        ("new", [n for n in come if come[n] and not gone[n]])):
        out += [f"{word}: {n} ({', '.join(sorted({Path(p).name for p in gone[n] + come[n]}))})" for n in sorted(names)]
    for word, lines in (("line gone", old_rest - new_rest), ("line new", new_rest - old_rest)):
        out += [f"{word}: {text[:100]}" + (f" x {n}" if n > 1 else "") for text, n in sorted(lines.items())]
    return out, len(out) > 1


def at(rev):
    if rev is None:
        return {str(p.relative_to(ROOT)): p.read_text() for p in sorted((ROOT / "crates").glob("**/*.rs")) if "target" not in p.parts}
    git = ["git", "-C", str(ROOT)]
    names = subprocess.run([*git, "ls-tree", "-r", "--name-only", rev, "crates"], capture_output=True, text=True, check=True).stdout.split("\n")
    return {n: subprocess.run([*git, "show", f"{rev}:{n}"], capture_output=True, text=True, check=True).stdout for n in names if n.endswith(".rs")}


def selftest():
    a = "//! m\nuse x::y;\nconst N: u8 = 1;\nstruct S {\n    a: u8,\n}\nimpl S {\n    /// says\n    fn one(&self, a: u8) -> u8 {\n        a\n    }\n\n    fn two(&self) {\n        self.one(1);\n    }\n}\n"
    kept = "//! m\nconst N: u8 = 1;\nstruct S {\n    a: u8,\n}\n"
    away = "//! other\nuse crate::S;\nimpl S {\n    /// says\n    pub(crate) fn one(\n        &self,\n        a: u8,\n    ) -> u8 {\n        a\n    }\n\n    fn two(&self) {\n        self.one(1);\n    }\n}\n"
    gated = away.replace("    fn two", "    #[cfg(unix)]\n    fn two")
    cases = [("a gate got on the way", {"a.rs": kept, "b.rs": gated},
              ["1 functions with the same text, 1 of them in another file", "changed: two (a.rs, b.rs)"]),
             ("a move, its signature broken by pub(crate)", {"a.rs": kept, "b.rs": away}, ["2 functions with the same text, 2 of them in another file"]),
             ("one line changed on the way", {"a.rs": kept, "b.rs": away.replace("self.one(1)", "self.one(2)")},
              ["1 functions with the same text, 1 of them in another file", "changed: two (a.rs, b.rs)"]),
             ("a constant lost", {"a.rs": kept.replace("const N: u8 = 1;\n", ""), "b.rs": away},
              ["2 functions with the same text, 2 of them in another file", "line gone: constN:u8=1;"]),
             ("a function lost", {"a.rs": kept, "b.rs": away[:away.index("\n    fn two")] + "}\n"},
              ["1 functions with the same text, 1 of them in another file", "gone: two (a.rs)"])]
    bad = 0
    for name, after, want in cases:
        got, _ = compare({"a.rs": a}, after)
        bad += got != want
        print(f"{'PASS' if got == want else 'FAIL'}  moved-only: {name}" + ("" if got == want else f"  -- {got}"))
    return 1 if bad else 0


def main():
    args = sys.argv[1:]
    if args == ["--selftest"]:
        return selftest()
    if not 1 <= len(args) <= 2 or args[0].startswith("-"):
        print(__doc__.split("\n\n")[-1].strip(), file=sys.stderr)
        return 2
    out, differs = compare(at(args[0]), at(args[1] if len(args) == 2 else None))
    print("\n".join(out))
    return int(differs)


if __name__ == "__main__":
    sys.exit(main())

