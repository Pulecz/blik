# 0586 - GitHub builds and tests the Mac version

- **Date:** 2026-12-29
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-515 (the Mac in 0.8: built by oneself, GitHub builds and tests)
- **Done when:** the Mac's job is green in the private trial repo; the five packages there are T-628's other half

## What + why
Nothing on this PC can compile Mac code, so a mistake in it would have been found by the first person who builds it. Now
`.github/workflows/macos.yml` does what README.md says, on GitHub's Mac, for each release tag and by hand. It uploads nothing.

It ran in a private repo that holds the code alone: no documents, no history. Four runs:

| run | result | what it found |
|---|---|---|
| 1 | hung | the manual's test waited for documents that were not there: such tests are left out by name |
| 2 and 3 | tests failed | the three below |
| 4 | green | build 8.5 min, tests 10 min, side by side |

**What it found in blik:**
- Homebrew's `ffmpeg` has no encoder for WebP. The video tool said only "Error opening output files: Encoder not found". Now
  it gives the line that names the encoder. The test leaves WebP out where ffmpeg cannot make it.
- The memory limit of the SVG helper: macOS looks at the memory every 5 ms, and a drawing of 2000 x 2000 was done before the
  first look. The test draws 4000 x 4000 now, and takes a cut-off answer as a refusal, which is how blik reads it.
- A file marked twice below a linked folder was turned twice (repaired with journal 0584).

README.md names the Homebrew way now, beside MacPorts.

## Concepts explained (Rust / Wayland / GPU / terminal)
**Two jobs instead of one.** A job on GitHub is a fresh machine. Building for release and testing need different builds of the
same code, so they gain nothing from sharing one. Side by side, the answer comes in ten minutes.

## Key files walked
- `.github/workflows/macos.yml`, `scripts/macos-test.sh` - the same three steps on GitHub and on a Mac of one's own.
- `crates/blik-core/src/videotools.rs` - `reason_in`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** GitHub keeps `macos-26`. **Would break if:** it retires it: the job then says so.
- **Not tried:** Homebrew's own `rust` (GitHub's Mac has Rust already), an Intel Mac, the wasm plugins on a Mac, and the
  window itself: GitHub's Mac runs the tests, no one looks at a screen there.
- `release.yml` clones with the job's own token now, since a private repo answers no one else. It has not run yet (T-628).

## How to verify
On a Mac: `bash scripts/macos-test.sh deps`, then `build`, then `test`.
