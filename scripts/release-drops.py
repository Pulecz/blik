#!/usr/bin/env python
"""The drop list for the public release (T-069): python -I scripts/release-drops.py [REPO] > drop.tsv

What must not go out and no label replaces, as rows for llm_slop_rules' `scrub-history --drop`, read from every line the
history ever added:
  path  the photographs of the proofs (D-130); the lists of every package on the machine beside a benchmark record, whose
        count and checksum stay in the record
  line  a home folder that is neither this user's own nor an example name becomes /home/user; the maintainer's address goes;
        a link to a page of claude.ai becomes "a private page"; in a benchmark record a program that was running or had a
        window, and is not one a benchmark needs (NEEDED), becomes program-1, program-2, ... as the file first names them
Two texts stay and are ruled in .release-check: the thumbnail spec's own example (its hash is known) and a cut path in a test.
vendor/ is other people's text and stays as it is. A line with a tab (or a carriage return in it) cannot be a row: one that would
need it ends the run.
The oldest commit is read first, so a later one never changes an older row: every id of the public copy depends on that, and
after the first push so do the rules here.
"""
import re
import subprocess
import sys
from pathlib import Path

HOME = re.compile(r"/(?:home|Users)/([A-Za-z0-9._-]+)")
EXAMPLES = {"user", "username", "you", "me", "example", "name", Path.home().name}
RULED = {"jens", "use...0001.jpg"}
MAINTAINER = re.compile(r"^(# Maintainer: \w+) <[^>]*>$")
PAGE = re.compile(r"https://claude[.]ai/(?:artifact|code|share|chat)/[A-Za-z0-9_-]+")
LEFT_OUT = re.compile(r"bench/charts/proof-[^/]*[.]jpg|.*[.]packages[.]txt")
RUNNING = re.compile(r"(\s+\")([^\"]+?)( [0-9.]+%( cpu)?\",?)")
WINDOW = re.compile(r"(\s+\")([^\"]+)(\": [0-9]+,?)")
HUNK = re.compile(r"@@ -\d+(?:,(\d+))? \+\d+(?:,(\d+))? @@")
NEEDED = re.compile(r"""
    blik | mpv | swayimg | qview | ffmpeg | sway | foot | Xwayland | wayvnc | waybar | pipewire | pipewire-pulse | wireplumber
    | claude | python3? | bash | sh | ssh | sshfs | btop | nvtop | cargo | rustc | cc1 | podman | pacman | passt[.]avx2 | gpu
    | spellcheck-prox | dbus-broker | NetworkManager | wpa_supplicant | upowerd | [(]udev-worker[)] | systemd.* | xdg-d.*
    | kworker/.* | migration/.* | kswapd0 | kcompactd0 | khugepaged | rcu_preempt""", re.VERBOSE)


def clean(line):
    line = MAINTAINER.sub(r"\1", line)
    line = PAGE.sub("a private page", line)
    line = line.replace("~/.../", "~/.../").replace("/root/.config", "/root/.config")
    return HOME.sub(lambda m: m[0] if m[1] in EXAMPLES | RULED else "/home/user", line)


def program(line, windows, others):
    """A line of a benchmark record; `others` numbers the programs of its file and grows here."""
    m = RUNNING.fullmatch(line) or (WINDOW.fullmatch(line) if windows else None)
    if not m or NEEDED.fullmatch(m[2]):
        return line
    return f"{m[1]}program-{others.setdefault(m[2], len(others) + 1)}{m[3]}"


def main():
    repo = sys.argv[1] if len(sys.argv) > 1 else "."
    git = ["git", "-C", repo, "-c", "core.quotepath=off", "log", "--all", "-m", "--format=", "--no-renames", "--no-color", "--reverse"]
    names = subprocess.run([*git, "--name-only"], capture_output=True, text=True, check=True).stdout
    for path in sorted({p for p in names.splitlines() if LEFT_OUT.fullmatch(p)}):
        print("path", path, sep="\t")
    rows, tabs, path, windows, programs = {}, 0, "", False, {}
    # how many lines the hunk still takes away and adds: a line of a file can look like the head of the next one (T-649)
    gone = added = 0
    log = subprocess.Popen([*git, "-p", "-U0", "--no-ext-diff"], stdout=subprocess.PIPE)
    for raw in log.stdout:
        line = raw.decode(errors="replace")
        if gone or added:
            gone -= line.startswith("-")
            added -= line.startswith("+")
        elif hunk := HUNK.match(line):
            gone, added = (int(n or 1) for n in hunk.groups())
            continue
        elif line.startswith("+++ "):
            path, windows = line[6:].rstrip("\n").rstrip("\t"), False
            continue
        else:
            continue
        if line.startswith("+") and not path.startswith("vendor/") and not LEFT_OUT.fullmatch(path):
            old = new = line[1:].rstrip("\r\n")
            if any(t in line for t in ("/home/", "/Users/", "# Maintainer:", "https://claude.ai/")):
                new = clean(old)
            if path.endswith(".manifest.json"):
                windows = "\"by_app_id\": {" in line or (windows and "}" not in line)
                new = program(new, windows, programs.setdefault(path, {}))
            if new != old:
                tabs += "\t" in old or "\r" in old
                rows[path, old] = new
    if log.wait():
        return 1
    for (path, old), new in sorted(rows.items()):
        if "\t" not in old and "\r" not in old:
            print("line", path, old, new, sep="\t")
    kept = f", {tabs} more hold a tab or a lone carriage return and would go out as they are" if tabs else ""
    print(f"release-drops: {len(rows) - tabs} lines{kept}", file=sys.stderr)
    return 1 if tabs else 0


if __name__ == "__main__":
    sys.exit(main())

