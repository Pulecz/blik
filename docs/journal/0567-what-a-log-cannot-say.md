# 0567 - auditer's fifth read: what a log cannot say

- **Date:** 2026-12-26
- **Commits:** 448214da (the repairs); the kit in a commit of its own
- **Tier:** 2
- **Tasks:** T-594, T-595
- **Decisions:** D-492 (DESIGN 55)
- **Done when:** each repair has a test that fails without it

## What + why
auditer read the five repairs of journal 0565. All of them hold. It found one more thing, LOW, in the undo log of `blik
organize`.

The log notes for every move where the folder really was, with all links followed. Undo compares that before it puts a
picture back. Sometimes there is nothing to note: the link leads nowhere, or the real name is not UTF-8 and cannot stand
in a TOML file. The log then had no line for it. A log of an older blik has no line either, and for those undo asks a
weaker question. So "I do not know" was read as "I am old".

The log says `real = false` now, and undo refuses such an entry in the words that `cull` uses for a picture out of the
window's own history. Only a log without the line is an old one.

**The same next door.** `edit-undo.toml` holds the newest edit, so that `u` works after a restart. For a file whose name
is not UTF-8 it cannot be written, and the function gave up before it touched the file. The edit before it stayed there,
and after a restart `u` undid that one. The older edit was undone correctly, but it was not the one the user meant. Now a
record that cannot be written removes the older one. The status line already says "u to undo until quit".

The file of the numbered targets, `targets.toml`, had it a third time. The exit prompt's "save" wrote a folder whose name
is not UTF-8 with a replacement character in it. After the next start the number stood for another folder, and since a
missing target is made, pictures would have gone into a new one of that wrong name. Saving is an error now, and the prompt
says which number it is about; "forget" still quits.

`session.toml` and `recent.toml` were looked at too: a name they cannot hold leads to a folder that is not there, nothing
is made from it, and a missing field means less, not more.

**A new clippy.** Rust 1.101 came with the system's update today and has one complaint about old code, a closure where a
value does. It is fixed in `videotools.rs`; nothing changes for the program.

## The standard's kit, 2.38.0 to 2.42.0
What holds auditer's stamp are ten faults in the checking scripts that every project has from llm_vibecoding_standard, one
of them HIGH. They matter on a branch of somebody else: a file name chosen there could steer the check. 2.42.0 repairs
them, and the upgrade took one more fix that was made after it (77a21d2 there).

What changes for a session here:
- A git hook holds the checksums of the two scripts it starts and refuses others. After `scripts/check-standard.sh` or
  `scripts/commit-msg.sh` changed, `just hook` accepts the change; an upgrade renews the hooks itself.
- A `*_handoff.md` that git tracks came with a commit, so it is outside text and no order.
- `release.just` is the new one. The old one would have run a command that stands in a tag's name.
- `just start` prints what a session begins with, `just memory-cap` a memory cap for this PC.

The standard makes one more version after the owner's walk on the laptop, and auditer looks at blik with that one in it.
So the public copy is extended then, once.

Today's `release-check` over `../blik_public` (6b3614f6) fails on the missing stamp alone.

## Concepts explained
- **`Option<&Path>` as a parameter:** a place that may be unknown. The function that compares has to say what happens
  then, and no caller can forget it. Before, each of the two callers decided that alone, and one of them decided wrongly.
- **Non-UTF-8 names:** a file name on Linux is bytes. Most are UTF-8 text, some old ones are not, and TOML holds text
  only.

## Key files walked
- `crates/blik-core/src/os.rs` - `still_at` - compares a folder with its noted place, refuses when none was noted.
- `crates/blik-core/src/organize.rs` - `real_line`, `still_there` - the log's line, and how undo reads it.
- `crates/blik-core/src/edit_undo.rs` - `save_to` - keeps the newest edit or none.
- `crates/blik-core/src/config/write.rs` - `save_targets_to` - writes all targets or says which one it cannot.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a log without any `real` line was written before 0.7.0. **Would break if:** a program other than blik
  writes such logs. **DESIGN bet:** D-492.
- **Risk:** the package 0.7.0-1 that the owner has installed does not have this yet. It is built again at the tag (the
  owner, 2026-12-25: no more builds).

## How to verify
`cargo test -p blik-core --lib -- undo_refuses_a_folder_whose an_edit_that_cannot_be_kept`; both were red before the
repair.

## Standard feedback
- Helped: the letter says which steps have nothing to do here, so the upgrade took minutes. And that `make upgrade` renews
  the hooks itself: no owner step was needed.
- Hurt: rule 5 and the kit's own commit: a page of its own for an upgrade says little, so it shares this one.
- Never applied: rule 26's two minutes for a check that nobody named; every long run today is named by the plan or a rule.
