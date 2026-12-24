#!/usr/bin/env python
"""Download the bench's public source images (T-022, D-114) into bench/images/_sources/.

usage: python -I bench/fetch.py [--manifest PATH] [--only NAME,...] [--pause SECONDS] [--print-sha256] [--dest DIR]

Reads bench/sets/SOURCES.toml: one [[file]] per image with its URL, the SHA-1 Wikimedia Commons
reports and, once pinned, a SHA-256. Each file is downloaded to `<name>.part`, checked against both
hashes, then renamed into place; a file already there is checked, never downloaded again or
overwritten. A hash mismatch stops the run with the file left as `.part` for a look, and so does an
entry without a SHA-256: the message names the file's own, to pin after that look. Only the hosts
D-114 allows are fetched, over https, after a redirect too, and at most MOST_BYTES of each. The images are gitignored and never redistributed; the license and author
of each are listed at the end (credit them if a file is ever shown outside this rig).

--print-sha256 prints `name sha256` for every file present, to pin new entries in SOURCES.toml.
--manifest names another list of the same shape (bench/sets/SOURCES-videos.toml: the CC0 videos,
T-127, D-189; bench/sets/SOURCES-raw.toml: the CC0 camera RAW files, T-053, D-286); its files land
in the same _sources/.
--dest DIR downloads into DIR instead (scripts/test-sets.py: the unit tests' local copy, D-327).
"""

import argparse
import hashlib
import sys
import time
import tomllib
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
SOURCES = HERE / "sets" / "SOURCES.toml"  # D-298: the lists tracked, the files on the NAS
DEST = HERE / "images" / "_sources"
# raw.pixls.us: the CC0 camera RAW files of SOURCES-raw.toml (T-053, D-286)
HOSTS = {"upload.wikimedia.org", "raw.githubusercontent.com", "raw.pixls.us"}
# the largest file of the three lists is a camera RAW or a video well under this
MOST_BYTES = 2 << 30
MOST_WAIT = 1800  # seconds between two tries, whatever the server asks for
# Wikimedia asks every client for a descriptive User-Agent.
UA = "blik-bench/1.0 (image viewer benchmark set; bench/fetch.py)"


def digests(path):
    sha1, sha256 = hashlib.sha1(), hashlib.sha256()
    with open(path, "rb") as f:
        while chunk := f.read(1 << 20):
            sha1.update(chunk)
            sha256.update(chunk)
    return sha1.hexdigest(), sha256.hexdigest()


def check(path, entry):
    """None when the file matches its pinned hashes, else what is wrong."""
    sha1, sha256 = digests(path)
    if entry.get("sha1") and sha1 != entry["sha1"]:
        return f"sha1 {sha1}, SOURCES.toml has {entry['sha1']}"
    if not entry.get("sha256"):
        return f"the list pins no sha256 for it; this file's is {sha256}"
    if sha256 != entry["sha256"]:
        return f"sha256 {sha256}, SOURCES.toml has {entry['sha256']}"
    return None


def allowed(url):
    at = urllib.parse.urlsplit(url)
    if at.scheme != "https" or at.hostname not in HOSTS:
        raise SystemExit(f"fetch: {url}: not https, or host {at.hostname} is not one D-114 / D-286 allow "
                         f"({', '.join(sorted(HOSTS))})")


class Redirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        allowed(newurl)
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def download(url, part):
    allowed(url)
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    opener = urllib.request.build_opener(Redirect)
    for attempt in range(6):
        try:
            with opener.open(req, timeout=60) as r, open(part, "wb") as f:
                while chunk := r.read(1 << 20):
                    if f.tell() + len(chunk) > MOST_BYTES:
                        raise SystemExit(f"fetch: {url}: more than {MOST_BYTES >> 20} MB")
                    f.write(chunk)
            return
        except OSError as e:
            if attempt == 5:
                raise SystemExit(f"fetch: {url}: {e}")
            # 429 = Wikimedia's rate limit (Retry-After 600 after 9 files one second apart, 2026-10-08)
            wait = 30 * (attempt + 1)
            if isinstance(e, urllib.error.HTTPError) and e.code == 429:
                asked = e.headers.get("Retry-After") or ""
                wait = min(max(wait, int(asked) if asked.isdecimal() else 0), MOST_WAIT)
            print(f"fetch: {e} - retrying in {wait} s", flush=True)
            time.sleep(wait)


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--manifest", default=str(SOURCES), help="the list to fetch (default bench/sets/SOURCES.toml)")
    ap.add_argument("--only", default="", help="comma list of names (default: every file)")
    ap.add_argument("--pause", type=float, default=60, help="seconds between downloads (default 60: Wikimedia answered "
                    "HTTP 429 with Retry-After 600 after nine files one second apart, 2026-10-08)")
    ap.add_argument("--print-sha256", action="store_true", help="print the SHA-256 of every file present")
    ap.add_argument("--dest", default=str(DEST), help="the folder the files go into (default bench/images/_sources)")
    args = ap.parse_args()
    dest = Path(args.dest).resolve()
    entries = tomllib.loads(Path(args.manifest).read_text())["file"]
    if args.only:
        want = set(args.only.split(","))
        entries = [e for e in entries if e["name"] in want]
    dest.mkdir(parents=True, exist_ok=True)
    if args.print_sha256:
        for e in entries:
            p = dest / e["name"]
            if p.exists():
                print(e["name"], digests(p)[1])
        return 0
    got = kept = 0
    for e in entries:
        path = dest / e["name"]
        if path.exists():
            bad = check(path, e)
            if bad:
                raise SystemExit(f"fetch: {path.name} is there but does not match: {bad} - move it away, then rerun")
            kept += 1
            continue
        part = path.with_name(path.name + ".part")
        print(f"fetch: {e['name']} ({e.get('size', '?')})", flush=True)
        download(e["url"], part)
        bad = check(part, e)
        if bad:
            raise SystemExit(f"fetch: {part.name}: {bad} - left as .part, nothing renamed")
        part.rename(path)
        got += 1
        time.sleep(args.pause)  # one file at a time (Wikimedia rate-limits bulk downloads)
    print(f"fetch: {got} downloaded, {kept} already there and checked, in {dest}")
    print("\nlicenses (credit the author if a file is ever shown outside this rig):")
    for e in entries:
        print(f"  {e['name']}: {e['license']}, {e['author']} - {e['page']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
