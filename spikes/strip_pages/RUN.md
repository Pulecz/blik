# S30 - strip_pages: RUN

T-113: where does each page of a tall comic strip start and end? Three finders on the strip's
luma (src/main.rs): G gutter runs (full-width flat rows), S seams (a row's difference an outlier
of its neighbourhood), L the page lattice (pages of one height, the boundaries every finder's
evidence supports). Scored against make-sets.py's known layout of bench/images/public-strips.

Needs bench/images/public-strips (`python -I bench/fetch.py`, `python -I bench/make-sets.py --set
public-strips`) and `vips` for the cut-top copy. From the repo root:

```
python -I ../bench_kit/tools/busy.py -- sh spikes/strip_pages/run.sh
```

It writes results/<date>-public-strips.log: per file and mode, the boundaries found, right /
false / missed against the truth, the page height, ms to decode and to find.
