# blik's working rules, in full

Moved out of CLAUDE.md on 2026-12-14 (standard 2.30.0, rule 42). CLAUDE.md names each rule in
one line with its id; the text that binds is here, read before the work a rule names. The
standard's own rules are in docs/rules.md; a rule below is blik's form of one of them or
blik's own. The close block's form is the standard's rule 18 (docs/rules.md).

## Hard rules (each with its reason)
- Change-size ladder: tier 1 trivial = commit with Reasoning only; tier 2 feature = `done
  when` agreed first, then code + journal entry; tier 3 risky = PASS spike first. The LLM
  proposes the tier, the owner rules, the commit body names it.
- SPIKE GATE: no tier 2 code without a DESIGN section; no tier 3 code without a PASS spike
  in spikes/<name>/ (own crate, RUN.md + RESULTS.md with `Verdict: PASS|FAIL`). Spike code
  is NEVER promoted - lift numbers and patterns, write app code fresh. Reason: S9 found the
  turbojpeg crop doc states the opposite of the real behaviour (journal 0031); code built
  on the doc would have cut the wrong region of every rotated photo.
- Before the first spike or tier 2/3 work in a new area: DESIGN section 1's `Searches:` line
  lists the searches (query, date; the web, the platform's package repository, code hosts),
  every tool they name is a row (docs/research/SURVEY.md), (R) until read, never dropped, and the closest
  tool is read from its own repository (standard rule 31); many unrelated hits become
  cluster rows with their filter, and where nothing comparable can exist the line reads
  `Searches: none run (<reason>)`. Reason: a closest tool named by the first search was
  dropped, and five spikes ran before the owner found it (2026-10-21).
- Every decision is a `D-nnn` row in the DESIGN "Decisions ledger"; cite ids, not section
  numbers; another repo's decision is cited `<repo>:D-nnn`. A new dependency, network call,
  credential or file outside the repo needs its `D-nnn` before code. Prefer proven crates;
  minimize and pin dependencies.
- Every recorded benchmark is a `B-n`, a row in the table under "Benchmarks by id" in
  docs/BENCHMARKS.md (id, date, builds compared, machines, result, journal), cited
  `image_viewer_organizator:B-n` elsewhere and in the title of the handoff that asks for it;
  another document's look-alike ids carry its prefix (`review:B-6`). Spikes keep their S-n
  (owner 2026-10-24). Reason: bench asks cited by ordinal drifted apart (standard rule 16).
- Plans and audits are grounded: every file, function, API or command a plan names is
  verified to exist or marked NEW; every recorded defect cites evidence or is marked
  UNVERIFIED. A plan with more than a few commits is written as `- [ ] step (~N min)` lines
  in the plan file when it is approved, the estimate on the step's first line and alone in
  its parentheses (a note goes after them), ticked `- [x]` as steps are done, with `done N of M, now:
  <step> (~X min, Y in)` in chat every few commits; the plan-progress mod draws its band
  from those lines.
  The session-close block is not a plan step (the checklist covers the work, the block
  reports it). Tick with the Edit tool, never a shell edit the harness's file tracking
  cannot see; the plan-approval call goes after a confirmed successful plan write, never in
  the same parallel batch.
- Estimates (D-137, standard rule 26): every plan step and every task the owner calls small
  gets a minutes estimate before it starts, in its plan line (`- [ ] 3. ... (~10 min)`). It
  estimates the session's own work; the owner's wait is reported apart (the plan-progress
  mod measures both). Calibrate against the last close block's `Estimates:` line, and divide
  the raw guess by 2.5 (owner 2026-10-12: "17m45s not 44 minutes"); the fleet's calibration
  is the one on rule 26's line in CLAUDE.md (the plan-progress mod reads it there). A release step (bump, `just build`, installed-test, the hNN.sh and its
  replay) is estimated at 30 minutes or more, never at the run where
  nothing fails (owner 2026-12-23; bump to tag took 8 to 24 minutes for 0.6.147 to 0.6.154, over 26 for 0.6.155, with one
  failed part to explain; it was 15 minutes since 2026-11-08: "the release tasks clearly takes
  at least 15+ minutes, never estimate less"; 0.6.74's took 15.6 against ~12). A bench run's
  minutes are its measured duration. A step off by more
  than twice its estimate, either way, or 15 minutes over, is one clause of the progress
  line (over: what grew and the new estimate; under: the ratio, the rest re-estimated) and
  the work goes on: the owner stops a plan, the session does not, and a complaint about time
  asks for estimates and reports, never a stop; a ruling on cost, size, cadence or measurement
  says what to record, never when to stop: work the owner asked for is never pushed to "a fresh
  session", and "continue" means in this session. A plan's questions are asked before it is
  approved, a yes a step will need written into the plan; a choice made while building that
  keeps a step's stated outcome is the session's call, logged with its reason, never asked.
  Mid-plan only a serious question is asked (a step cannot reach its outcome, or a change the
  owner could not see at planning to a key, a default, a file blik writes or a documented
  behaviour), said to be a planning miss: at once when its answer could change what other
  steps build, otherwise after the steps that do not depend on it. Nothing is asked at a
  plan's end: scope that grows (a check that turns into a fix and a release) is never added by
  the session, and it, problems found and open choices go into the end summary for the next
  plan; no answer adds a step. A defect a step's own test finds is that step's work (standard
  rule 26, 2.23.0). The progress
  line reads `done N of M, now: <step> (~X min, Y in)`. Reason: 2026-10-11, the IPC plan
  said "about 4 h" and took 33 minutes; the owner: "you said it's going to take hours, you
  took 33m 24s"; unda's session ran 2 h unestimated the same day (its handoff to the
  standard).
- EXECUTION MODEL (standard rule 4): real-device work is a conversation. What the session
  can reach on this machine it runs itself (bench chunks on DP-1, headless tests, sandbox
  selftests), dry-run first where the tool allows, and reads the logs; the owner's part is
  an `H-n` item of numbered steps with each command in its own fenced block (a long one split
  with ` \` continuation lines; standard 2.23.0), printed in chat when created and
  continued with "step N of M": only what the owner's hands or judgement must do (a GUI
  check, root, a reboot, closing windows), never a pointer to RUN.md. A system action
  (suspend, reboot, unplug, install) is named and agreed alone before it enters a step. Each
  step carries literal values, never a variable, alias or function from an earlier step or
  session, and restates what the owner already gave; a secret is restated in chat only,
  never in a tracked file. The owner's REAL photo folders stay the owner's: code goes to the
  data, counts come back (global rule). Every display-taking bench run needs the owner's
  explicit go for THAT run - never a plan's last step.
- OWNER TESTS ARE SCRIPTS (D-096): a package test is `hNN.sh` in the repo root (gitignored
  with its `hNN.log`): `#!/bin/sh`, `set -e`, works only in `~/tmp/blik_test/hNN`, echoes each
  step, waits for Enter at GUI steps, tees everything to `hNN.log`, which the agent reads; real
  photos give counts only. Reason: copy-pasting commands from chat cost the owner six items a day.
  One short script per feature (D-353): `hNN-<feature>.sh`, one blik start, at most 8 numbered
  actions (one key or one click per line), the CHECKs printed as soon as blik quits; a FAIL shows
  blik's last own lines and offers "run this step again? [y/n]" in a new run folder; a y/n
  question only where a count cannot see; a CHECK counts the step's outcome, never the exact
  keys typed (h165-palette FAILed on "swap" where "swap the panes" was asked); the replay runs
  each script's exact blik command line (relative paths and cwd included). Reason: h164 held
  16 steps; the owner redid it twice over misreads ("let's never do this again!"), and the
  replay's absolute paths hid T-361.
  A script that compares a look (blik against mpv or another player) opens both at once, side by
  side, paused on the same frame, never one after the other (D-386); the replay sends every socket
  line the way the script sends it, read with the script's own parse. Reason: h177 made the owner
  quit blik before mpv opened (2026-11-27: "I wanted to compare blik's window next to mpv side by
  side"); h176's replay read the curve another way and passed where the owner's run FAILed
  (POSTMORTEM 2026-11-27).
  A script says at its start what is compared and which answer means that blik is right, and at its end
  what the answer given means. Where knowing that would steer a blind answer, only the end says it.
  Reason: h194 asked whether two pictures look the same and ended with "You said: n" (the owner,
  2026-12-23: "What is the h-194 about? both look same.").
  An hNN.sh holds only the version check and the owner's GUI steps (D-188): the headless suites
  are `just installed-test` (chrome, dialog, look, video on video changes, D-249; once per
  version), which the AGENT runs on the packaged binary it built, alongside the owner's test
  (D-297: the package and the hNN.sh go to the owner at once; the suites gate only the tag),
  never the owner (owner 2026-10-17: "I don't want to wait 300s when I have to
  verify the funcionalit").
  Every key route is replayed headless before handing over; a count the owner may repeat is
  checked with `>=`. A count is per feature, never per tile or per step, and checks `>= 1`;
  before handover the scripted route AND a minimal route (each feature's key once, in another
  order) are both replayed on the package and both print CHECK ok; an answer that is neither
  y nor n is asked again. Reason: h110, h111 and h113 printed false CHECK FAILs on one day
  (POSTMORTEM 2026-11-08); the owner: "Just do the test properly, at least next round".
  A version mismatch stops the script (exit 1) with the `sudo pacman -U`
  line to run first. Reason: h97 went on past its failed check, and the GUI step on the old
  binary read as "h97 broken" (POSTMORTEM 2026-11-06).
  A rerun of an hNN.sh never deletes an earlier run: each run writes
  `~/tmp/blik_test/hNN/run-N/`, and hNN.log is appended under a run header. Reason: h141's
  rerun deleted the only logs of the run that reproduced T-285 (POSTMORTEM 2026-11-14).
  The log filter passes whole lines only, so a question ends with a newline. A helper that
  forks into the background (wl-copy) gets `> /dev/null 2>&1`, or it holds the log pipe and
  `tee` waits. The redaction hides from a path to the end of its line: `(^| )/.*`. Reason: h34
  hid its y / n question until Enter, and ran ~20 s after "done" until the clipboard changed
  (journal 0111). A free-text question says "no file names" and asks again when the answer
  holds a `/`; it asks for numbers and words, never "which one" in a form a path answers.
  Reason: h116's `(^| )/[^ ]+` stopped at the first space of a typed path, and three private
  video titles reached the session (POSTMORTEM 2026-11-10).
- `TASKS.md` is the LLM's work, `TODO_human.md` the owner's queue. A done `H-n` is deleted
  in the commit that folds its result into the journal or DESIGN; an `H-n` the owner puts off
  moves to `## Parked` unchanged. Reason: ds's 512-line
  TODO_human turned into a log nobody could scan (standard rule 21).
- A TASKS row is one measured result or one feature, sized in session time (S under an
  hour, M up to half a working day, L up to one working day, nothing bigger). A done when
  that lists several independent results is split when written, the split shown to the
  owner; a FAIL found while measuring gets its own row, and the measuring row's status becomes
  `waits on T-nnn`; a row opened mid-flight is announced with its size. A row past a working
  day, or at its third journal entry, pauses the work, never the session: report its real size,
  split the rest, go on (standard rule 30). Reason: a row sized L grew to 54 commits and
  19 journal entries before the owner asked its size (2026-10-23).
- Owner items are self-contained: an `H-n`, a chat question or a final report carries in
  its own text everything the owner needs to run or decide - commands in full, and for a
  decision the proposal, each option and the done-when written out. Never "see DESIGN N /
  TASKS / TODO_human" in place of content. Reason: 2026-10-11, H-51 asked to agree T-063's
  done-when while its command table was only in DESIGN 15: "I never want to open multiple
  terminals for project just to read what you already wrote, that is EXTREMELY INEFFECTIVE".
- NEVER chmod / chown anything - the owner's files or the harness's copies. Sandboxes are
  disposable copies with an integrity check (bench/README.md). Reason: 0444/0555 bench
  copies broke the owner's own `--calibrate` (2026-09-01, D-033).
- GUI proofs: fullscreen on DP-1, a focus guard (focused app_id + fullscreen) before EVERY
  synthetic key or pointer action, scratch config/state dirs (never the owner's real
  configs), screenshots deleted after reading. Reason: a stray synthetic key lands in
  whatever window has focus.
- RESEARCH docs carry findings, DESIGN carries verdicts. docs/research/RESEARCH_*.md are LIVING
  inventories (D-028): keep `Last verified:` + `Changelog:` current; a code change that
  flips a `blik: HAVE/PARTIAL/MISSING` line updates that file in the same commit.
- External reviews (LLM chats, human critiques) are folded into a journal entry (taken /
  not taken, each with a reason, attribution, date) plus DESIGN edits; the raw transcript
  is then deleted. Reason: transcripts rot and get re-read instead of DESIGN.
- Fail loudly: strict config, no silent fallbacks, no swallowed errors.
- A human-edited config file (config.toml, TOML by D-011; standard rule 32): comments, strict
  parsing, a seeded template with every setting at its default commented out (`##` prose,
  `# ` setting, said in its first lines) and a test that turns them all on and gets the
  defaults; records as `[x.NAME]` in file order, read order-keeping (toml's `preserve_order`).
  blik's form (D-340, T-355): a never-known key, a wrong type or a duplicate stops the start
  with the file, the line and the key; a key an older blik knew warns and is ignored, so an
  upgrade never stops a working config (a media library organizer's fallback, POSTMORTEM
  2026-11-20). Built
  (T-355, DESIGN 39; a window start shows the errors in a window too, D-351).
  File ops never overwrite an existing file (D-019) - encoded in `fileops`, unit-tested.
- MEASURE RELEASE: judge performance only on `--release` builds (an egui/wgpu debug build
  is ~5x slower per frame; D-009, from music_player docs/EGUI_CPU.md).
- The target/ cap: builds go through the justfile, whose building recipes run
  scripts/target-cap.sh first (target/, fuzz/target or dist/src at 20 GB or more is cleaned);
  a raw cargo build skips it, so `du -s target` before one. Reason: target/ filled the root
  filesystem three times (43 GB, 51 GB, 38 GB; POSTMORTEM 2026-11-24); the owner: "when cargo
  runs over 20gb you have to run cargo clean allready". The same script starts no build while
  bench/scratch holds 10 GB or more (SCRATCH_CAP_GB) and names its largest folders: delete what a
  script makes again, move the rest off this disk (POSTMORTEM 2026-12-23).
- `just docs-check` (from `standard.just`) passes before a commit that touches docs. It
  reads docs only; never chain tests or lint into it - code checks are `just check` /
  `just test` / clippy / `just fmt-check`. A commit the pre-commit fast pass blocks (exit 1)
  is fixed, or its hit accepted after a look with `own fast accept ... --reason` (the
  standard's README, rule 17; D-193); exit 2 is reported, never bypassed with `--no-verify`.
- justfile default recipe is `help`; bare `just` never builds or runs (D-104; `make X` in
  older journals and ledger rows is `just X` now).
- ASCII only in code, docs and output (hyphen-minus, `->`, no smart quotes; `just
  ascii-check`; config files and their `.example` templates count as code); only test-data
  strings are exempt. Stricter than the standard (which
  allows unicode in docs): blik's own rule, kept (D-045). No invented abbreviations; "land"
  never means a change arrives, is merged or ships ("is done", "goes into", "ships in"); a
  physical landing stays.
  Prose width: docs-check enforces the standard's 128; blik docs are wrapped at 92.
- Shell scripts are `#!/bin/sh` or `#!/bin/bash`; no zsh-only syntax; quote globs that
  must not expand (`--include='*.rs'`); loops go in a script file, not a one-liner. A
  command left running unattended (background, `nohup`, a long test suite) gets `</dev/null`,
  so a prompt fails at once instead of waiting forever.
- Work for a sibling repo goes into `<sibling>/image_viewer_organizator_handoff.md` (shape:
  `../llm_vibecoding_standard/templates/handoff.md`); never edit a sibling's other files.
  A pending handoff from this repo already there is rewritten: state the replacement,
  carry still-standing content forward (`## Still standing`), never stack or silently
  drop an unapplied ask.
- Ask before launching subagents; do not propose them either.
- A choice offered to the owner: every option states its case against, the recommended one
  included; the premises are verified first or marked UNVERIFIED; check for an option that
  combines the others before asking (standard rule 29). More than two question modals in a
  row are labelled "modal N of M"; before more than three modals or twelve questions, one line
  gives the counts and the owner's time and offers the bulk path first (the list with a
  recommendation and case against each, accepted whole, only the argued items to modals).
  Reason: the owner had to question two recommendations in one session to find they did not
  hold (2026-10-18); 26 modals in one sitting with no warning (2026-11-22, the standard).
- An owner's question or correction is answered in the turn's first message, before any tool
  call; a lookup it needs is said, done alone, answered, and the turn ends. While the owner
  clarifies, no plan write and no work on an unconfirmed reading; what the owner must read is
  in the first or last message, never only between tool calls (standard rule 33). Reason:
  owner questions went unanswered behind tool calls and a plan was written on an unconfirmed
  reading (2026-11-22, the standard).
- A failure that reached a person or did damage gets a short POSTMORTEM entry in the commit
  that fixes it; a failed direction a full one; normal work (a test failing before done, a
  typo, a rerun) none (standard rule 28). Reason: failures were mentioned in sessions and
  never written down.
- A generated `STATUS.md` (a dashboard's summary, written by a local model) is a hint, never
  the project's record; never commit it, it sits in `.gitignore`. Reason: its text can claim
  more than the repo backs, and a tracked copy keeps the tree dirty.
- No first-person authorship for the owner in any file, commit or text for others (standard
  rule 27): the owner had blik written by the models in the `Co-Authored-By` trailers, never
  "wrote it" or "built it" themselves. Reason: owner, 2026-10-11, people taking credit for
  the models' work "are infuriating me"; the release precheck refuses it.
- Never kill a process by name or pattern (`pkill`, `killall`, `kill $(pgrep ...)`); kill only
  a pid recorded at start, or its process group. Reason: 2026-10-08, `pkill -x foot` closed
  every terminal of the owner and the session with them (journal 0098); `docs-check` fails on
  these forms.
- Sharing the box (bench_kit:D-022): before any check that loads the machine (a build, a test
  suite, a selftest, a rig check, a batch) run `python -I ../bench_kit/tools/marker.py` (0
  free, 3 a timed run is live: start nothing heavy, wait or ask the owner, 4 busy checks
  only, 5 a bench plan is on: start nothing heavy); builds and tests run under `python -I
  ../bench_kit/tools/busy.py -- CMD` (e.g. `-- just test`), which refuses while another
  session's timed run or plan mark holds the box. A session running several benchmarks in a
  row holds `marker.py plan --start "<what>"` ... `plan --end` over them (bench_kit 0.2.12,
  bench_kit:D-034). A multi-run DP-1 benchmark goes to bench_kit whole, by handoff, never split
  between a blik session and a kit session (owner 2026-10-13: "Simply handoff the plan to do
  45+40 minutes run in bench_kit"). Reason: owner 2026-10-11, "bench_kit needs to know about
  this if two sessions are running any kind of checks at the same time"; a build at 10:40 that
  day could have run inside a timed run.

## Rust experience KB
Before writing Rust that handles external input, async/tokio lifecycles,
counters/acks, config parsing, or tests, grep the index in
~/playground/claude/rust_lesson_learned/README.md and follow the matching
lesson. Copy the [lints] block from its lints.md into Cargo.toml.
After fixing a bug here that shipped, cost real debugging time or was
caught just before it shipped, or after the owner corrects how Rust is
written, run or tested here, add a KB lesson per that README's "Adding
lessons" and commit it in the KB repo, separately from this repo's commits.
Do not ask first: a lesson that meets the bar needs no separate yes, and
more stories make stronger lessons. Anything else for the KB (a fix to a
story it lists as `tracked`, a correction) goes into a `## Rust KB feedback` section of this repo's journal
entry, or, with no journal here, a paragraph starting `Rust KB feedback:` in
a commit message; never a handoff file in the KB's root: the KB pulls it
with `make intake`.

## Python experience KB
Before writing Python, shebangs, Makefile recipes or command lines that run
Python, grep the index in ~/playground/claude/python_lesson_learned/README.md
and follow the matching lesson. The interpreter is `python`, never the
3-suffixed name (`git grep -n 'python[3]'` prints nothing).
After fixing a Python bug here that shipped or cost real debugging time, or
after the owner corrects how Python is written, run, packaged or tested here,
add a KB lesson per that README's "Adding lessons" and commit it in the KB
repo, separately from this repo's commits; a lesson that meets the bar needs no
separate yes. Anything else for the KB (a status change, a correction) goes
into a `## Python KB feedback` section of this repo's journal entry, or, with
no journal here, a paragraph starting `Python KB feedback:` in a commit
message; never a handoff file in the KB's root: the KB pulls it with `make
intake`.

## GUI experience KB
Before writing code that builds or styles widgets, paints custom pixels or video, opens,
closes or tears down a window, follows the desktop theme or scaling, uses the clipboard or
drag and drop, or tests any of it, grep the index in
~/playground/claude/gui_lessons_learned/README.md and follow the matching lesson.
Before changing how the GUI looks or behaves (keys, layout, colours, dialogs, errors, saving),
read ~/playground/claude/gui_lessons_learned/house-style.md: its lines hold here unless this
repo's DESIGN has a decision row that departs from one.
After fixing a GUI bug here that shipped or cost real debugging time, or after the owner
corrects how the GUI looks or behaves, add a KB lesson per that README's "Adding lessons" and
commit it in the KB repo, separately from this repo's commits; a lesson that meets the bar
needs no separate yes. Anything else for the KB (a status change, a correction, a house-style
point) goes into a `## GUI KB feedback` section of this repo's journal entry, never a handoff
file in the KB's root: the KB pulls it with `make intake`.

## Git
- Commit each self-contained change unasked; Conventional Commits (feat / fix / docs /
  refactor / perf / test / chore, `spike:` for prototypes); one logical change per commit.
- Body has a `Reasoning:` section with the labels `What was wrong:`, `Evidence:`, `Ruled
  out:` and a `Tier: 1|2|3` line; ends with the Co-Authored-By trailer of the model.
- `git add` explicit paths, never `-A`. Push only when asked.
- Release (D-032, D-052, /pkgbuild skill + make-dist.md): a shipped-bug fix or finished
  milestone gets its `chore(release)` bump unasked (Cargo.toml + Cargo.lock + dist/PKGBUILD
  pkgver, pkgrel=1, and pkg/rpm/blik.spec with a changelog entry, also when only the Arch package is
  built: GitHub builds the rpms from any tag, and an old number there stops them, T-628; packaging-only change = pkgrel + 1; `just deny`, `just unsafe-check` and
  `just clippy-features` pass first, since 0.6.40 .. 0.6.100 shipped known rustls / wasmtime
  advisories, journal 0344, 0345's inventory is read at each new site, and a `video` build
  without `ipc` did not compile from T-332 to T-383, D-366) -> the agent runs `namcap
  dist/PKGBUILD`, then `just build` (D-228: `just dist`, then `makepkg -f -C -c` in dist/, no
  root; only the agent runs makepkg there, since two runs in one dist/ clobbered each other on
  2026-09-01; its check() is the package's test gate, no `just test-package` before it, D-258),
  namcap on the built package -> `just pkg-extract` (T-466: the package unpacked into
  bench/scratch/pkg-VERSION, the older ones but the newest two removed) -> at once the `sudo
  pacman -U` line, the hNN.sh and the handoffs; the OWNER runs only `sudo pacman -U` on the
  named package and tests it while the agent runs `just installed-test` on
  bench/scratch/pkg-VERSION/usr/bin/blik and the hNN routes' replay (D-297) -> tag vX.Y.Z
  on the commit the package was built from once the suites and replays are green, without
  asking and without waiting for the owner's install (D-399: no "ok for the tag" item; the
  owner's word that something looked wrong holds it back). Never tag on `cargo run` alone
  (v0.4.2 was tagged before its package existed). Reason for 'unasked': the T-001 fix sat
  behind a 0.6.0 `make dist` (journal 0040; now `just dist`). Risky directions branch from a tag.

## Journal
- Every tier 2 / 3 change and every spike result gets `docs/journal/NNNN-slug.md` from
  `docs/journal/TEMPLATE.md`, committed WITH the code; add the `JOURNAL.md` index row.
- Plain-English teaching for an owner who does not read Rust fluently; cite commits and
  D-nnn, never restate the diff; each entry carries the assumptions + risks ledger.

## Tests
- `just wide-test [compare] [wide] [hdr]` (T-460, T-526; 45 s in all, this PC only: Vulkan and wlroots' headers) when
  wide.rs, wide_colour.rs, colour.rs, hdr.rs, video/hdr.rs or a video's drawing moved: wide colours and HDR's light read
  from an HDR screen of its own headless sway.
- New logic ships with tests (blik-core unit tests; `--selftest*` on generated sandboxes).
- Code commits: `just test` (the package's feature set, heif + libwebp + wasm included),
  `just test-minimal` (the `--no-default-features` build, D-087), `just clippy` (`cargo clippy
  --workspace --all-targets` with `--features blik/heif,blik/libwebp,blik/wasm` and with
  `--no-default-features`, zero warnings), `just fmt-check`; a commit that adds or moves a feature
  gate also `just clippy-features` (each feature alone, 38 s, D-366). Docs-only and justfile-only
  commits skip them; `just docs-check` + `just ascii-check` cover those.
- One run per suite (D-258): the headless suites (plugin, ipc, window, answer, compare, collage, video, chrome,
  dialog, look) run once per release, on the packaged binary through `just installed-test`, which
  picks the suites whose area changed since the last tag (`DRY=1` prints the pick); not also on
  the dev build. A suite run while a feature is built (its own new cases) is part of the build,
  not a release check. Reason: the owner, 2026-11-08: "every release, 20 minutes of tests,
  this is getting crazy" (0.6.73 measured 14 min; the same 546 tests ran three times, plugin-test
  four).
- Videos (D-199): every build and `just test` keep the package's features (`video` adds no
  crate, and glow is the default renderer only with it). `just video-test` runs for changes to
  video code (crates/blik/src/video.rs, blik-core `videotools`, main.rs's video parts,
  scripts/video-test.py), `PARTS=...` for the parts touched; its `load` part (4K60 / 1080p60
  playback against mpv, about half the suite) only by name, `PARTS=load just video-test`, when
  how a video plays changes (video.rs's render path, the repaint over a video, eframe / glow).
  Reason: the owner, 2026-10-24: "8 minutes for video test, that's rough".
- The release's video suite (`just installed-test`'s video part) runs on this PC while it takes
  under 5 minutes (D-231; 0.6.61: 247 s); past that, trim it or ask the owner. Reason: the
  owner, 2026-11-06: "keep running video tests for next releases here, as long as it takes less
  than 5 minutes it's fine". It runs only for a release that changes video code (D-249):
  `VIDEO=auto` (default) checks the video files since the last tag, `VIDEO=1` forces it for
  main.rs's video parts or an eframe / glow / libmpv bump, a skip is printed. Reason: the
  owner, 2026-11-07: "skipping the lenghty video tests for each release".
  Inside the suite each part runs only when its own files changed since the last tag (D-263,
  `PART_AREAS` in scripts/video-test.py; `VIDEO=all` runs every part, `DRY=1` prints the pick)
  and its seconds print, the slowest first. Reason: 0.6.75's suite took 312 s; the owner,
  2026-11-08: "Time parts, skip by area".
  In main.rs, config.rs, prefetch.rs, thumbs.rs and scan.rs only a changed item (arm, closure,
  field, statement) that names video counts; comments and tests count nothing (D-289, rule B).
  Reason: 0.6.84's image-only changes ran 22 parts for 329 s (the owner, 2026-11-11: "Item level,
  all files").
- A decoder behind a cargo feature ships with fixture tests that `just test` runs (D-051).
  Reason: v0.4.2-v0.6.0 refused every HEIF/AVIF; the guard was only compile-checked
  (POSTMORTEM 2026-10-06).

## Docs-sync
A change that affects DESIGN, README, ROADMAP, TASKS, TODO_human, spikes/README or the
journal updates them in the same commit; contradicted older text is marked superseded in
that commit, pointing to the new place.

## Commands
- `just` / `just help` - list recipes. `just docs-check` - docs consistency (the standard).
- `just check` / `just test` / `just fmt` / `just fmt-check` - cargo over the workspace;
  `just test-minimal` the minimal build, `just test-features` each feature alone (scripts/test-features.sh),
  `just test-slow` the unit tests on one core, before a tag whose packages GitHub builds (T-562),
  `just clippy-features` clippy on each feature alone, every release (D-366).
- `just test-sets` - the unit tests' local copy of the CC0 RAW set, bench/local/public-raw (D-327);
  `just test` fails without it.
- `just hook` - pre-commit (docs-check) + commit-msg (tier 1 bound) hooks; the OWNER's to
  run (it chmods, TODO_human). A hook refuses the two scripts it starts once they changed, until `just hook` accepts
  them; an upgrade of the standard renews the hooks itself.
- `just names-check` - a private project's name in any file or path fails, by file and line (D-388; the map is the owner's).
- `just ascii-check` - non-ASCII in tracked *.rs / *.md / *.toml fails; names-check runs with it.
- `just windows-zip` - blik for Windows with its libraries and licences as one zip, made in a container, about a
  minute (10 the first time; `just windows-build` is the folder alone); `just windows-test` - what
  people use, by keys and mouse, from that zip on the Windows PC, 2.5 min at most (T-541, T-547, T-548, T-616); its parts
  one by one with `--part`, and `--break PART` must fail. What it changes in that PC's account it puts back, also when it
  breaks off (`--cut bin`, `--cut links`), and each run compares before and after (T-639). Both for a change to paths, file
  operations, videos, the window or os.rs, and at the public release, not at others (D-458).
- `just rpm TAG`, `just deb TAG`, `just nix-check TAG` - the packages for Fedora, openSUSE, Debian and Nix, built from a
  tag in containers and tried in fresh ones (DESIGN 51). ONLY at the public release (D-458, the owner): every other release
  is the Arch package alone. Before the run the version in `pkg/rpm/blik.spec` is raised, with a changelog line. They run on
  testpc, side by side.
- `bash scripts/release-file.sh KIND TAG` - one package as people download it, built, tried and named, in target/release-files;
  GitHub runs it on a release's tag (D-459).
- `just pkg-extract` - dist's package of this version unpacked into bench/scratch/pkg-VERSION, every
  older pkg-* there but the newest two removed; its scratch-tree selftest first (T-466).
- `just installed-test [BLIK]` - the headless suites against /usr/bin/blik (or BLIK), once per
  version; the agent's, on the packaged binary, alongside the owner's test (D-188, D-297). It
  reads the rig's load check first (`scripts/rig-preflight.py`: foreign busy cores, not load1).
  The video part only on video changes (`VIDEO=auto|1|all|0`, D-249, D-263), the plugin / ipc / compare /
  collage / settings parts by their areas (D-258; `SUITES="..."` forces a list, `DRY=1` prints it).
- `just clean` - the workspace and every spike's own target/ (nested ones too). `just clean-scratch` lists
  bench/scratch, with `yes` it deletes it; what has to stay (a drawing the owner is to see) lies in bench/local.
- `just dist` - the committed tree into dist/blik-<ver>.tar.gz (refuses dirty / drifted;
  `ALLOW_DIRTY=1 just dist`); `just build` (dist + `makepkg -f -C -c`) and `just install` (build +
  PRINT the `sudo pacman -U` line) are the agent's (D-228); the install is the owner's.
- `just bench` - PRINTS the benchmark commands (owner's go per run).
