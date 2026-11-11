"""The bench's picture and video sets for the headless suites (D-298): bench/images is the NAS through a
symlink, so a suite reads its pictures from a local copy under bench/scratch, never from bench/images itself.
A hard link from the NAS into the scratch cannot exist (two filesystems), and a part that plays or times a file
reads the local disk, as bench.py's sandbox does.

`stage(name, dest, files=None)` gives DEST/NAME holding the set's files (or only FILES): a hard link where the
set sits on DEST's own filesystem (a fleet box, where the shipped set is a real folder), else a copy. A file
already there with the source's size and mtime is kept, so a run copies a set once. Prints one line per call
that staged anything: the set, how many files, linked or copied.
"""

import os
import shutil
from pathlib import Path

SETS = Path(__file__).resolve().parent.parent / "bench" / "images"


def stage(name, dest, files=None):
    """DEST/NAME with the files of bench/images/NAME (all regular files, or the names in FILES), each a hard
    link on one filesystem or a copy across two, kept while its size and mtime match the source's. Raises
    FileNotFoundError naming a missing source file."""
    src = SETS / name
    out = Path(dest) / name
    out.mkdir(parents=True, exist_ok=True)
    names = sorted(files) if files is not None else sorted(p.name for p in src.iterdir() if p.is_file())
    same_fs = src.stat().st_dev == out.stat().st_dev
    made = 0
    for n in dict.fromkeys(names):  # a name given twice is staged once
        s = src / n
        st = s.stat()  # FileNotFoundError names the missing file
        t = out / n
        try:
            tt = t.stat()
            if tt.st_size == st.st_size and int(tt.st_mtime) == int(st.st_mtime):
                continue
        except FileNotFoundError:
            pass
        tmp = out / f".{n}.{os.getpid()}.tmp"  # parallel rigs may stage the same file: rename is atomic
        tmp.unlink(missing_ok=True)
        if same_fs:
            os.link(s, tmp)
        else:
            shutil.copy2(s, tmp)
        os.replace(tmp, t)
        made += 1
    if made:
        print(f"bench_sets: {name}: {made} of {len(names)} files {'linked' if same_fs else 'copied'} into {out}",
              flush=True)
    return out
