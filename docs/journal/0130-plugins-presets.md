# 0130 - plugins and build presets (T-066)

- **Date:** 2026-10-11
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-128 (plugins = features + runtime switches + PKGBUILD presets), D-132 (the
  socket only when asked, or `[ipc] server = "auto"`)
- **Done when:** T-066: each preset builds and its tests pass (`just test-features` covers the
  sets), `[plugins] ipc = false` keeps the socket closed, `--version` names the features.

> Plain English for an owner who does not read Rust fluently.

## What + why
blik's optional parts are cargo features (D-128). This entry finishes the switches around
them.

**`blik --version`** now names the features a build has, so a bug report says which blik it
came from, for example `blik 0.6.31 (features: turbo avif-out heif libwebp png-squeeze jxl ipc
http)`. The version is still the second word, so the hNN.sh checks keep working.

**`[plugins] ipc = false`** turns the control socket off. `--input-ipc-server` then exits at
once with a line saying the config turned it off. The media library organizer falls back to
mpv when blik does not start, as it does for a build without `ipc`.

**`[ipc] server = "auto"`** gives every blik a socket without the flag, at
`$XDG_RUNTIME_DIR/blik/blik-<pid>.sock`, for a script that wants to drive whichever blik is
open. Details:
- the folder is made owner-only when it is created;
- the start is a normal one (your folder or session), not the waiting start of the flag;
- if the socket cannot be made, blik says why and starts without it;
- the default stays `off` (D-132: the socket only when asked).

**dist/PKGBUILD** gets `_preset=all` at the top:
- `default` is cargo's default set, which leaves out heif and libwebp;
- `minimal` is no optional feature, the pure-Rust viewer;
- `_features=(...)` still lists features exactly and wins over the preset;
- `check()` tests the same set;
- a misspelt preset stops makepkg with a line naming the three;
- the README has the table of what each preset needs.

## Key files walked
- `crates/blik-core/src/config.rs`: `plugins_ipc`, `ipc_server_auto`, and a test.
- `crates/blik/src/main.rs`:
  - `features_line` for `--version`;
  - `auto_socket_path`;
  - the refusal before the socket is bound, and the auto socket after the flag's.
- `crates/blik-core/default-config.toml`: `[plugins] ipc`, `[ipc] server`.
- `dist/PKGBUILD`: the preset switch. `README.md`: the table.
- `scripts/ipc-test.py`: 7 more checks (115).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a socket per pid in the runtime folder is enough to find a blik. **Would break
  if:** a script must pick one of several running bliks; it can list the folder, but nothing
  names which window is which. **DESIGN bet:** D-132.
- **Assumed:** the `default` preset's missing depends are the owner's to drop. **Would break
  if:** someone builds `minimal` and keeps the depends; it still works and installs libraries
  it does not use.

## The owner's package test (H-55, 2026-10-11)
The owner built 0.6.31 with the new `_preset=all` switch and installed it. `blik --version`
printed 0.6.31 and `(features: turbo avif-out heif libwebp png-squeeze jxl ipc http)`; the
IPC test against the installed blik passed 117 of 117 (the plugin switch, the auto socket).
namcap on the package: the four known `W:` lines only. Tag v0.6.31 on beaa08b.

## How to verify
`just ipc-test` (115), `just test`, `just test-minimal`, `just test-features`, clippy on both
feature sets, `just fmt-check`; `blik --version`. Yours: H-55 (with 0.6.31).
