# 0039 - The interpreter is `python` everywhere

- **Date:** 2026-10-06
- **Commits:** this commit
- **Tier:** 2 (5 non-markdown files: the tier-1 bound is 3)
- **Decisions:** none new (owner rule, ../python_lesson_learned interpreter.md)
- **Done when:** `git grep -n 'python[3]'` prints nothing; both bench scripts and both shell
  generators still run.

> No Rust changed.

## What + why
The owner's Python KB (`../python_lesson_learned`) has one rule this repo broke in 27
places: the interpreter is `python`. On Arch, `python` has been Python 3 since 2010; the
3-suffixed name is only a compatibility alias, and writing it is habit. blik had it in the
bench shebangs, the `make bench` command list, the two sandbox generators' heredoc callers,
the bench docs and two journal command lines. All now say `python`. Three RESEARCH lines
described other projects (Vimiv's language, kitty's dependency list, a ranger path under the
versioned site-packages directory); they now say "Python" and cite the file without the
versioned directory - same facts, no versioned name.

CLAUDE.md gains the KB's paste-in block: grep the KB index before writing Python, use
`python`, propose a lesson after a bug that cost real time.

## How to verify
- `git grep -n 'python[3]'` prints nothing (the bracket keeps the check from matching
  itself).
- `python bench/bench.py --help`, `python bench/plot.py --help`;
  `bash scripts/gen_cull_sandbox.sh bench/scratch/x 3` writes three PNGs (checked, then
  deleted).
