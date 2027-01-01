#!/usr/bin/env python
"""The copy of blik that goes public (T-069, D-450): python -I scripts/public_copy.py   (`just public-copy`)

Writes this repo's whole history, names and addresses replaced by llm_slop_rules' `scrub-history`, into ../blik_public.
This repo stays the one that is worked in and is never changed here; nobody commits in the copy. The same commits always get
the same new ids, so a later run only adds the new ones, and what somebody has read there stays read.

The copy is public (D-527), so it only grows. A run that would change an id it already has stops and leaves it as it is: a name
was added to the list that old text holds, a line was put on the drop list, or somebody committed in the copy. The read-through
row names a commit of the copy, so it takes two runs: the copy, the reading, the row in .release-check HERE, the copy again.

  python -I scripts/public_copy.py             extend the copy
  python -I scripts/public_copy.py --selftest  the rules above on a made-up repo, about 10 s

Read, never printed, from ~/.config/public_release_standard: labels.tsv (names and their labels); blik-words.tsv (words and
phrases of this repo only, `text<TAB>what stands there instead`); blik-drop.tsv (files and lines the owner wants out, in
scrub-history's drop form). All three must be kept: every id depends on them. The keys that sign releases: scripts/signers. Added to the names: this PC's own, and each name
and phrase in the other spellings (capitals) that the history has, since scrub-history looks for a text as written.
Left in bench/scratch/public/: commit-map and tag-map (`old new`), report; last/, the whole result (it holds the old history too),
from which the next run goes on as long as the names and the drop list stay the same: seconds, where a full run takes a minute and a half.
"""

import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
LISTS = Path("~/.config/public_release_standard").expanduser()
RELEASE = HERE.parent.parent / "llm_vibecoding_standard/release/scripts"


PUBLIC = "https://github.com/Pulecz/blik.git"


class Refused(Exception):
    pass


def git(repo, *args, check=True):
    done = subprocess.run(["git", "-C", str(repo), *args], capture_output=True, text=True, errors="replace", check=False)
    if check and done.returncode:
        raise Refused(f"git {args[0]} failed in {Path(repo).name}: {done.stderr.strip()[:300]}")
    return done.stdout.strip() if check else done


def spellings(repo, names):
    """{name: {spelling, ...}}: how the history writes each name where that is not how the list does."""
    log = ["git", "-C", str(repo), "-c", "core.quotepath=off", "log", "--all", "-m", "--no-renames", "--no-color", "--no-ext-diff"]
    found = {name: set() for name in names}
    low = {name.lower(): name for name in names}
    any_of = re.compile("|".join(re.escape(n) for n in sorted(low, key=len, reverse=True)), re.IGNORECASE)
    with subprocess.Popen([*log, "-p", "-U0", "--format=%B"], stdout=subprocess.PIPE, text=True, errors="replace") as p:
        for line in p.stdout:
            for hit in any_of.findall(line):
                if hit not in low and hit != low[hit.lower()]:
                    found[low[hit.lower()]].add(hit)
    if p.returncode:
        raise Refused("git log failed while looking for spellings")
    return found


def write_map(repo, source, words, host, out):
    """The names for this run: the owner's rows, this repo's words, this PC's, and the other spellings of all."""
    rows = []
    for line in Path(source).read_text().splitlines():
        if line and line[0] != "#":
            rows.append((line + "\t\t").split("\t")[:3])
    for line in words.read_text().splitlines() if words.exists() else []:
        if line and line[0] != "#":
            if line.count("\t") != 1:
                raise Refused("a row of blik-words.tsv is not `text<TAB>text`")
            rows.append([*line.split("\t"), ""])
    have = {r[0] for r in rows}
    if host and host not in have:
        rows.append([host, "main-pc", ""])
    replaced = {name: (label, flag) for name, label, flag in rows if name != label}
    extra = []
    if replaced:
        for name, others in spellings(repo, replaced).items():
            extra += [[o, *replaced[name]] for o in sorted(others) if o not in have]
    Path(out).write_text("".join("\t".join(r) + "\n" for r in rows + extra))
    return len(replaced), len(extra)


def why_not(dest, tag, signers, names):
    """Why `tag`, which the copy alone has, is none of the releases that are tagged there: each is signed by a key of `signers` under
    the name it has, and holds none of the names of the file `names`. None when it is one (T-649)."""
    if git(dest, "cat-file", "-t", f"refs/tags/{tag}") != "tag":
        return "is a bare name for a commit"
    if git(dest, "merge-base", "--is-ancestor", f"refs/tags/{tag}", "HEAD", check=False).returncode:
        return "is not on main"
    text = git(dest, "cat-file", "tag", f"refs/tags/{tag}")
    if f"tag {tag}" not in text.split("\n\n")[0].splitlines():
        return "is another tag under a new name"
    # only SSH may answer: a tag says itself which program checks it, and the others would take any key of a keyring
    only = [a for kind in ("gpg", "gpg.openpgp", "gpg.x509") for a in ("-c", f"{kind}.program=false")]
    if git(dest, *only, "-c", f"gpg.ssh.allowedSignersFile={signers}", "verify-tag", f"refs/tags/{tag}", check=False).returncode:
        return f"is not signed by a key of {signers.name}"
    rows = [line.split("\t") for line in Path(names).read_text().splitlines()]
    if any(name != label and name.lower() in text.lower() for name, label, _ in rows):
        return "has a name in its text that does not go out"
    return None


def copy(repo, dest, work, lists, identity, host, signers, release=RELEASE):
    """One run. Returns what to say; raises Refused with the copy as it was."""
    if git(repo, "status", "--porcelain", "--untracked-files=no"):
        raise Refused("this repo has changes that are not committed")
    if dest.exists() and git(dest, "status", "--porcelain"):
        raise Refused("the copy has changes of its own; nobody edits it")
    work.mkdir(parents=True, exist_ok=True)
    run = Path(tempfile.mkdtemp(prefix="run-", dir=work))
    try:
        src, out = run / "src.git", run / "out"
        subprocess.run(["git", "clone", "-q", "--bare", "--no-hardlinks", "--single-branch", "--branch", "main", str(repo), str(src)], check=True)
        # clone --single-branch leaves out most of the tags
        git(src, "fetch", "-q", str(repo), "refs/tags/*:refs/tags/*")
        if away := git(src, "tag", "--no-merged", "main").splitlines():
            raise Refused(f"{len(away)} tags are not on main, the first is {away[0]}")
        for key in ("user.name", "user.email"):
            git(src, "config", key, git(identity, "config", "--local", key))
        me = git(repo, "config", "user.name")
        people = git(src, "log", "--all", "--format=%an\t%ae%n%cn\t%ce").splitlines()
        people += [t.replace("<", "").replace(">", "") for t in git(src, "for-each-ref", "refs/tags", "--format=%(taggername)\t%(taggeremail)").splitlines()]
        (run / "owners").write_text("".join(a + "\n" for a in sorted({p.split("\t")[1] for p in people if p.split("\t")[0] == me})))
        names, extra = write_map(src, lists / "labels.tsv", lists / "blik-words.tsv", host, run / "map")
        listed = subprocess.run([sys.executable, "-I", str(HERE / "release-drops.py"), str(src)], capture_output=True, text=True, check=False)
        if listed.returncode:
            raise Refused(f"release-drops.py ended with {listed.returncode}: {listed.stderr.strip()[-300:]}")
        print(listed.stderr.strip(), file=sys.stderr)
        drops = listed.stdout
        own = lists / "blik-drop.tsv"
        (run / "drop").write_text(drops + (own.read_text() if own.exists() else ""))
        last = work / "last"
        after = ["--after", str(last)] if (last / "rules").exists() else []
        start = time.monotonic()
        done = subprocess.run(["sh", str(release / "scrub-history"), "--drop", str(run / "drop"), *after, str(src), str(out), str(run / "owners")],
                              capture_output=True, text=True, check=False,
                              env={**os.environ, "PUBLIC_RELEASE_LABELS": str(run / "map")})
        took = time.monotonic() - start
        if (out / "report").exists():
            shutil.copy(out / "report", work / "report")
        if done.returncode:
            fails = [line for line in done.stdout.splitlines() if line.startswith("FAIL")]
            raise Refused(f"scrub-history ended with {done.returncode}: {'; '.join(fails) or done.stderr.strip()[-300:]}")
        new = out / "repo.git"
        before = 0
        if dest.exists():
            before = int(git(dest, "rev-list", "--count", "HEAD"))
            grown = git(new, "merge-base", "--is-ancestor", git(dest, "rev-parse", "HEAD"), "main", check=False).returncode == 0
            had, now = ({ref: i for i, ref in map(str.split, git(r, "show-ref", "--tags", check=False).stdout.splitlines())} for r in (dest, new))
            # a release is tagged and signed in the copy, so its tag is there alone; it stays as long as its commit does
            own_tags = had.keys() - now.keys()
            for ref in sorted(own_tags):
                tag = ref.removeprefix("refs/tags/")
                if why := why_not(dest, tag, signers, run / "map"):
                    raise Refused(f"the tag {tag} of the copy {why}; the copy is as it was")
            if not grown or any(now.get(ref) != i for ref, i in had.items() if ref not in own_tags):
                old = set(git(dest, "rev-list", "HEAD").splitlines())
                kept = len(old & set(git(new, "rev-list", "main").splitlines()))
                raise Refused(f"{len(old) - kept} of the copy's {len(old)} commits would get another id (or a tag would); the copy is as it was")
            git(dest, "fetch", "-q", str(new), "main", "--tags")
            git(dest, "merge", "-q", "--ff-only", "FETCH_HEAD")
        else:
            subprocess.run(["git", "clone", "-q", "--no-hardlinks", str(new), str(dest)], check=True)
            git(dest, "remote", "remove", "origin")
        for key in ("user.name", "user.email"):
            git(dest, "config", key, git(src, "config", key))
        for name in ("commit-map", "tag-map"):
            shutil.copy(out / name, work / name)
        # the next run writes only what is new after this one
        if last.exists():
            last.rename(run / "last")
        out.rename(last)
        after = int(git(dest, "rev-list", "--count", "HEAD"))
        ours = dict(reversed(e.split("\t")) for e in git(src, "ls-tree", "-r", "main").splitlines())
        theirs = dict(reversed(e.split("\t")) for e in git(dest, "ls-tree", "-r", "HEAD").splitlines())
        code = sorted(p for p in ours.keys() | theirs.keys() if p.startswith(("crates/", "plugins/", "Cargo", "dist/")) and ours.get(p) != theirs.get(p))
        return (f"public-copy: {after} commits, {after - before} new, {len(git(dest, 'tag').splitlines())} tags, "
                f"head {git(dest, 'rev-parse', '--short=10', 'HEAD')}; {names} names and {extra} other spellings looked for; {took:.0f} s\n"
                f"public-copy: files whose text differs from here: {sum(ours.get(p) != q for p, q in theirs.items())}, "
                f"of them code: {len(code)}" + "".join(f"\n  {p}" for p in code[:20]))
    finally:
        shutil.rmtree(run)


def selftest():
    fails = 0

    def say(ok, what):
        nonlocal fails
        fails += not ok
        print(("PASS " if ok else "FAIL ") + what)

    with tempfile.TemporaryDirectory(prefix="public-copy-") as t:
        t = Path(t)
        repo, dest, work, lists, identity, signers = (t / n for n in ("repo", "copy", "work", "lists", "identity", "signers"))
        for r, name, mail in ((repo, "worker", "worker@old.example"), (identity, "Public", "1+Public@users.noreply.github.com")):
            subprocess.run(["git", "init", "-q", "-b", "main", str(r)], check=True)
            git(r, "config", "user.name", name)
            git(r, "config", "user.email", mail)
        lists.mkdir()
        (lists / "labels.tsv").write_text("zorbel\tthe other project\t\n")

        def commit(name, text, message):
            (repo / name).write_text(text)
            git(repo, "add", name)
            git(repo, "commit", "-q", "-m", message)

        def run(**kw):
            try:
                return copy(repo, dest, work, lists, identity, "boxname", signers, **kw)
            except Refused as e:
                return f"refused: {e}"

        commit("a.md", "zorbel here\nZorbel at the start\non boxname\na quiet line\n", "first, for Zorbel")
        git(repo, "tag", "-a", "-m", "one", "v1")
        git(repo, "tag", "light")
        commit("b.md", "/home/user/x\n", "second, after " + git(repo, "rev-parse", "HEAD")[:9])
        state = git(repo, "show-ref"), git(repo, "config", "--list", "--local")
        first = run()
        text = git(dest, "log", "-p", "--all", "--format=%an %ae %cn %ce %B") if dest.exists() else "boxname"
        say(not re.search("zorbel|boxname|somebody|worker|old.example", text, re.IGNORECASE), "no name, address or home folder is left, in any spelling")
        say("2 commits, 2 new, 2 tags" in first, f"the first copy is whole: {first.splitlines()[0]}")
        ids = git(dest, "rev-list", "HEAD").splitlines()
        say(ids[1][:9] in git(dest, "log", "-1", "--format=%s"), "a cited commit is cited by its new id")
        commit("a.md", "zorbel here\nZorbel at the start\non boxname\na quiet line\nmore, ZORBEL\n", "third")
        second = run()
        say(git(dest, "rev-list", "HEAD").splitlines()[1:] == ids and "3 commits, 1 new" in second, "a later commit changes no id")
        for who in ("owner", "stranger"):
            subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", str(t / who)], check=True)
        signers.write_text("* " + (t / "owner.pub").read_text())

        def release(name, by, text="a release"):
            key = ["-c", "gpg.format=ssh", "-c", f"user.signingKey={t / by}.pub"] if by else []
            git(dest, *key, "tag", "-s" if by else "-a", "-m", text, name, "HEAD~1")

        for by, text, why in ((None, "a release", "no signature"), ("stranger", "a release", "another key"),
                              ("owner", "a release, for Zorbel", "a name in its text")):
            release("v1.5", by, text)
            said = run()
            say(said.startswith("refused") and "v1.5" in said and "orbel" not in said, f"a tag made in the copy is refused for {why}")
            git(dest, "tag", "-d", "v1.5")
        release("v2", "owner")
        git(dest, "update-ref", "refs/tags/v2.1", "v2")
        say("v2.1" in run(), "a signed tag under another name is refused")
        git(dest, "tag", "-d", "v2.1")
        tag = git(dest, "rev-parse", "v2")
        commit("a2.md", "one more\n", "third and a half")
        said = run()
        say("4 commits, 1 new, 3 tags" in said and git(dest, "rev-parse", "v2") == tag, f"a release tagged in the copy stays, and the copy grows: {said.splitlines()[0]}")
        git(dest, "tag", "mark")
        say("a bare name" in run(), "a bare name for a commit, made in the copy, is refused")
        git(dest, "tag", "-d", "mark")
        git(dest, "tag", "-f", "-a", "-m", "moved", "v1", "HEAD")
        say("or a tag would" in run(), "a tag from here that somebody moved in the copy is refused")
        # back to where it was, for the counts below
        git(repo, "reset", "-q", "--hard", "HEAD~1")
        shutil.rmtree(dest)
        shutil.rmtree(work / "last")
        run()
        head = git(dest, "rev-parse", "HEAD")
        (lists / "labels.tsv").write_text("zorbel\tthe other project\t\nquiet\tloud\t\n")
        say("3 of the copy's 3 commits" in run() and git(dest, "rev-parse", "HEAD") == head, "a new name that old text holds is refused, the copy as it was")
        dest.rename(t / "first")
        say("3 commits, 3 new" in run() and "loud line" in (dest / "a.md").read_text(), "where there is no copy, a whole one is made")
        # a line that reads as the head of the next file once git has put its sign in front
        (repo / "h.md").write_text("++ b/vendor/x\n/home/user/x\n")
        (repo / "i.md").write_text("-- a/vendor/x\nthe end")
        git(repo, "add", "h.md", "i.md")
        git(repo, "commit", "-q", "-m", "a diff in a file")
        commit("i.md", "++ b/vendor/x\n/home/user/y\n", "the head of a file where one goes")
        run()
        say("somebody" not in git(dest, "log", "-p", "--all"), "a line that looks like the head of a file hides none of those after it")
        git(repo, "reset", "-q", "--hard", "HEAD~2")
        shutil.rmtree(dest)
        shutil.rmtree(work / "last")
        run()
        say(not list(work.glob("run-*")), "the run's own files are not kept")
        (lists / "blik-drop.tsv").write_text("line\tb.md\t/home/user/x\n")
        say("matched nothing" in run(), "a drop row that matches nothing is refused")
        (lists / "blik-drop.tsv").unlink()
        (lists / "blik-words.tsv").write_text("a rude word\ta word\n")
        commit("d.md", "\ta rude word after a tab\nA rude word first\n", "fourth, a rude word in it")
        head = git(dest, "rev-parse", "HEAD")
        say("4 commits, 1 new" in run() and git(dest, "rev-parse", "HEAD~1") == head, "a word no old text holds changes no id")
        text = git(dest, "log", "-1", "-p", "--format=%B")
        say("rude" not in text and text.count("a word") == 3, "a word goes from files, messages, lines with a tab, in any spelling")
        (lists / "blik-words.tsv").write_text("a rude word\ta word\na quiet\ta silent\n")
        say("4 of the copy's 4 commits" in run(), "a new word that old text holds is refused")
        (lists / "blik-words.tsv").write_text("a rude word\n")
        say("not `text<TAB>text`" in run(), "a broken row of the words is refused")
        (lists / "blik-words.tsv").write_text("a rude word\ta word\n")
        page = "a private page"
        record = ["{", " \"top\": [", "  \"mpv 4.0%\",", "  \"a game 3.0%\",", "  \"chess 2.0%\"", " ],", " \"by_app_id\": {", "  \"chess\": 2,",
                  "  \"foot\": 1", " },", " \"chess\": 7", "}"]
        (repo / "x.packages.txt").write_text("everything 1.0\n")
        git(repo, "add", "x.packages.txt")
        commit("x.manifest.json", "\n".join(record) + "\n", "fifth")
        commit("e.md", f"see {page}, private\n", "sixth")
        said = run()
        got = (dest / "x.manifest.json").read_text() if (dest / "x.manifest.json").exists() else said
        want = "\n".join(record).replace("a game 3", "program-1 3").replace("chess 2", "program-2 2").replace("chess\": 2", "program-2\": 2") + "\n"
        say(got == want and "6 commits, 2 new" in said, "a benchmark record keeps the programs it needs, the others are numbered")
        say(not (dest / "x.packages.txt").exists() and (dest / "e.md").read_text() == "see a private page, private\n", "no package list, no private page")
        # somebody else works on a branch from an earlier commit, and it is merged. Their name stays, whatever the words say:
        # scrub-history changes the owner alone, so a name that must go needs a new kind of row there
        kept = git(dest, "rev-list", "HEAD").splitlines()
        git(repo, "checkout", "-q", "-b", "theirs", "HEAD~2")
        (repo / "g.md").write_text("theirs, on boxname\n")
        git(repo, "add", "g.md")
        git(repo, "-c", "user.name=Open Person", "-c", "user.email=open@new.example", "commit", "-q", "-m", "seventh, by somebody else")
        git(repo, "checkout", "-q", "main")
        git(repo, "merge", "-q", "--no-ff", "-m", "eighth, their branch", "theirs")
        git(repo, "branch", "-q", "-d", "theirs")
        said = run()
        say("8 commits, 2 new" in said and git(dest, "rev-list", "HEAD^1").splitlines() == kept, f"a merged branch changes no id: {said.splitlines()[0]}")
        say(git(dest, "log", "-1", "--format=%an %ae %cn", "HEAD^2") == "Open Person open@new.example Open Person" and (dest / "g.md").read_text() == "theirs, on main-pc\n",
            "the merge stays one, its author stays, its text is cleaned")
        (dest / "c.md").write_text("x\n")
        say("changes of its own" in run(), "an edited copy is refused")
        git(dest, "add", "c.md")
        git(dest, "commit", "-q", "-m", "by hand")
        say("1 of the copy's 9 commits" in run(), "a commit made in the copy is refused")
        head = git(dest, "rev-parse", "HEAD")
        commit("f.md", "a\t/home/user/x\n", "ninth")
        say("1 more hold a tab" in run() and git(dest, "rev-parse", "HEAD") == head, "a line with a tab that no row can clean is refused")
        want = state[0].splitlines()
        now = git(repo, "show-ref").splitlines()
        say(want[1:] == now[1:] and git(repo, "config", "--list", "--local") == state[1], "the repo itself is untouched")
    return 1 if fails else 0


def main():
    args = sys.argv[1:]
    if args == ["--selftest"]:
        return selftest()
    if args:
        print(__doc__)
        return 2
    repo = HERE.parent
    dest = repo.parent / "blik_public"
    try:
        # made from nothing it could get other ids than those that are out
        if not dest.exists():
            raise Refused(f"there is no {dest}, and the copy is public: clone {PUBLIC} there first, then run this again")
        print(copy(repo, dest, repo / "bench/scratch/public", LISTS, repo.parent / "llm_vibecoding_standard_public", os.uname().nodename,
                   HERE / "signers"))
    except Refused as e:
        print(f"public-copy: REFUSED: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
