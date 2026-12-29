#!/usr/bin/env python
"""The window suite (T-631): what a window does while it works. The parts of ipc-test.py that came with the 33 repairs of
0.8.4: thousands of files at once (`many`), the screen after a file changed (`fresh`), videos that cannot play (`videos`),
the mouse and odd keys (`hands`). One script with ipc-test.py, two suites, so that they run side by side: together they took
two minutes of one lane.

  python -I scripts/window-test.py        (IPC=PART[,PART] picks parts, BLIK= the binary, as ipc-test.py)"""

import os
import sys
from pathlib import Path

os.environ["IPC_SUITE"] = "window"
os.execv(sys.executable, [sys.executable, "-I", "-u", str(Path(__file__).resolve().parent / "ipc-test.py")])
