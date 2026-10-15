# 0158 - CONTRIBUTING, AGENTS, SECURITY and the GitHub templates (public_release_standard)

- **Date:** 2026-10-16
- **Commits:** this commit
- **Tier:** 1 (documents and a two-line recipe file; no Rust)
- **Decisions:** D-173 (the files adopted, SECURITY's private-report variant); D-170, D-172
- **Done when (the handoff):** the templates copied with every placeholder filled, the
  `release.just` import, a D-row for the SECURITY variant; T-108's own done-when also needs
  the owner's read

> Plain English for an owner who does not read Rust fluently.

## What + why
public_release_standard's handoff (2026-10-15) quoted the critique of this repo's session
("no CONTRIBUTING.md ... A public tracker can flood quickly") and your words: "blik doesn't
have CONTRIBUTING.md yet and it needs it". Every repo going public carries the same set
(public_release_standard D-021). New in the repo root:
- **CONTRIBUTING.md:** what a reporter and a contributor can expect, and one PR baseline for
  humans and agents (tests, benchmark numbers for speed claims, how it was tested, the
  issue, origin and licence with a sign-off); vibecoded PRs on the same terms.
- **AGENTS.md:** the pointer for Codex, Gemini CLI and other agents: CLAUDE.md's rules apply
  to every agent.
- **SECURITY.md:** report privately. blik opens image files from anywhere, fetches http(s)
  pictures, listens on a local socket and runs WASM plugins, so a crafted image is the
  attack (public_release_standard D-022).
- **.github/pull_request_template.md and .github/ISSUE_TEMPLATE/bug.md:** the baseline as
  tick boxes; the bug form asks for `blik --version` and the GPU with its driver.
- **release.just**, imported by the justfile: `just release-check` says "not written yet"
  until that standard's T-002 lands.

The zabagit and GitHub addresses do not exist yet, so those lines say they come with the
first public push (T-069); the security mail line waits on that standard's Q-16.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the templates' wording fits blik as is (T-108 waits on your read). **Would
  break if:** you want a different promise to reporters, or the README's "first block" the
  files point to (that standard's T-003) says otherwise.
- **Assumed:** "Supported: Arch Linux" stays true until a Windows build exists (S18 not
  run).

## How to verify
- `just release-check` prints "not written yet" and exits 1.
- `grep -n '<[a-z][a-z ]*>' CONTRIBUTING.md AGENTS.md SECURITY.md .github -r` prints
  nothing.

## Report back (public_release_standard T-004)
blik has CONTRIBUTING.md, AGENTS.md, SECURITY.md (private variant), both .github templates
and release.just with its import, from templates at public_release_standard 0e079ca (D-173);
the addresses and the security mail wait on the first push and Q-16.
