# Security policy

blik opens image files from anywhere (a crafted image is the attack), fetches http(s) pictures, listens on a local control
socket and runs WASM plugins, so a vulnerability in it can hurt someone who only opened a file or a page. Report one
privately first; the fix ships, then the details are published.

## What is claimed
Narrow, and only for the version named: a crafted image file or URL should not run code in blik or exhaust the machine.
Whoever may write to the control socket can do what you can, start programs through mpv among it: the socket is yours
alone, and nobody else on the machine can open it. It is not "blik is safe on hostile input". The threat model, what blik
trusts and where each input is held, is DESIGN.md section 34.

## What has been checked (0.6.104 .. 0.8.12, 2026-11-14 .. 2027-01-01)
auditer is [fuguhiki](https://github.com/Pulecz/fuguhiki), a tool of the same owner: scanners, and a language model that reads
the code without being told what its author claims. Nobody outside has reviewed blik.

**auditer has read all of blik up to 0.8.12 (2027-01-01), and 0.8.12 has its stamp.** The stamp is the file `.auditer-stamp` in
the root of `main`. It names the commit at which each finding was repaired, or kept for a written reason: the one of the tag
`v0.8.12`. The file came one commit later, so the source of the tag does not have it (D-539). What changed on `main` after that
commit, 0.8.13 with it, is not read yet. A finding that is small (LOW) may wait for the next version (D-537); four did, the
stamp names each, and 0.8.13 repairs them (journal 0607). A stamp belongs to one version: each later one waits for its own.
Whoever has 0.8.11 and programs of their own under `[open_with]` should take 0.8.12. The check script that blik takes from its
standard (`scripts/check-standard.sh`, not a part of the program) is the one that has a stamp of its own.

- Dependencies: `cargo deny check` (licences, RustSec advisories, crates only from crates.io) passes before every release
  since 0.6.102. Its first run found that 0.6.40 .. 0.6.100 had shipped known rustls, rustls-webpki and wasmtime
  advisories, fixed in 0.6.102 (journal 0344). Since 0.6.135 the fuzz targets' own lockfile must follow the main one
  (journal 0435).
- `unsafe`: each of the 419 sites (0.8.12, those for macOS among them) carries a SAFETY note, listed in
  docs/unsafe-inventory.md and checked against the code before every release (`just unsafe-check`, journal 0345).
- Memory: a picture's size is checked against the decode ceiling (`[perf] decode_max_mb`, set to a quarter of the RAM at
  the first start) before any buffer is made: at the image crate's header, at each C decoder's own allocation
  (libjpeg-turbo, libwebp, libheif, libjxl) and across an animation's frames (journals 0347, 0349, 0351); since 0.6.125
  also a HEIF grid's tiles in flight with its picture, and a RAW file's embedded preview (journal 0411); since 0.6.134 a
  JPEG's lossless rotate, flip, optimize and crop (libjpeg-turbo sizes its coefficient arrays from the header), and each
  HEIF grid worker's own libheif context holds a memory budget, its share of the ceiling, so a tile coded larger than its
  grid says is refused by libheif before it allocates (journal 0431); since 0.6.155 a picture without a grid has such a
  budget too (journal 0545). Since 0.7.0 what a decoder keeps for itself is counted as well, all decodes of the program
  share the one ceiling, and a test measures a decode of each kind against the count (journals 0562, 0564, 0565).
- A RAW file's tables and a photo's index of previews name places in the file, and a made-up file can name bad ones: the
  search for a preview has a budget of about four times the file (0.6.135, journal 0435), a place past the file's end is
  no preview (0.6.138, journal 0451), the places waiting to be read are capped, and each preview is read once, at most 16
  for a thumbnail (0.6.148, journal 0510).
- A fault that stops blik's own code on one file (a Rust panic) is that file's error; the threads that load pictures and
  thumbnails go on (0.6.138, journal 0451).
- An SVG reads no file outside itself, and the pictures it embeds are held to the same ceiling (journal 0351); since
  0.6.125 blik decodes each embedded picture itself and hands the SVG renderer a PNG it wrote, so the size checked is the
  size decoded (D-365); since 0.6.134 all of an SVG's embedded pictures share that one ceiling (journal 0431). An https
  picture is fetched once per open (journal 0346). Since 0.6.155 what an SVG would cost is counted before it is drawn
  (D-447, journal 0545): its text (an `.svgz`'s unpacked), its elements, every copy it asks for, its layers and patterns.
- A comic book opens only as zip, rar, rar5, tar or 7z, with no compression filter (0.6.134, journal 0431): libarchive
  runs no outside program (lrzip, grzip, lzop) on a book's bytes and none of its other dozen readers sees them. Since
  0.7.0 a pass through a book ends after 60 seconds, and what it unpacks is counted, whatever sizes the book claims
  (journal 0564).
- URLs (0.6.125, journal 0411): blik follows a redirect itself, and the `--http-header-fields` go only to the first URL's
  scheme, host and port, never to another host or from https to http; a URL's login never reaches the waiting line. Since
  0.6.138 the host ends where the HTTP client ends it, so no spelling of a redirect passes for the first host (journal
  0451); since 0.6.148 the window's title shows no part of a login either (journal 0510), and since 0.6.155 neither do the
  info panel and the log (journal 0545). Since 0.7.0 a video's subtitles, sounds and other files from another server are
  asked for without the login, and an https picture is never fetched from an address without encryption (journals 0563,
  0564, 0565). A server can send blik on to an address in your own network, as a web page can do with a browser: blik asks
  there without the header fields, and nobody but you sees what comes back.
- A rotate, flip or crop, its undo and its redo write to the file they read, or not at all: when another one lies under its
  name by then, both stay as they are (0.8.8, journal 0598). A picture that is a link to another folder is asked about first,
  and a copy takes no companion file that is a link (0.8.8, journal 0599), nor one that becomes a link meanwhile (0.8.9,
  journal 0601). A move to another disk deletes the original only when it is still the file that was copied (0.8.10, journal
  0602), and the PNG copy for a program of yours is deleted only when nothing about it changed (0.8.11, journal 0603). Undo
  deletes a copy or an export only when nobody touched it since, and with `[edit] undo = "memory"` it writes over a picture only
  when its content is what the edit wrote (0.8.12, journal 0605). Where a disk shows one time for a file, as a card, a network
  folder and Windows do, the content decides there too (0.8.13, journal 0607).
- A program of yours gets the name of a file as a word of its own. An entry of `[open_with]` where a shell would read it as a
  part of a command is skipped (0.8.8, journal 0600). Of the shells and interpreters that blik knows, only options it knows are
  taken, and an entry with any other is skipped (0.8.10, D-533, journal 0602); an option and its value count the same in one
  word and in two (0.8.11, journal 0603), and no program that blik knows can hide behind the name of a shell in front of it
  (0.8.12, journal 0605). A program it does not know is yours to judge,
  `gio open` and `kde-open` among them: they open a file with its default app and may go by what is in it.
- Undo puts a file back only into the folder it was taken from: if a link has taken that folder's name since, the file
  stays where it is, and so does one whose folder blik could not note. What makes folders below an output folder follows no
  link there (0.7.0, journals 0564, 0567).
- A video file opens no other file and no address (0.6.155, D-448, journal 0545): a playlist, an HLS list or an EDL named
  as a video is not followed, and the files an `.edl` names are looked at before libmpv gets it.
- A link in a web page (`blik://show?path=...`, 0.8.4, journal 0589) shows a file in the file manager and does nothing else.
  blik follows none until you name folders, looks at nothing outside of them, and answers the page nothing.
- The settings window (0.8.5, journals 0590, 0594 and 0595) writes `config.toml` when you press Save, and nothing else does
  after the first start. The new text is read back and held against the old one before it takes its place, beside the file and
  renamed over it, with the file's own rights. It starts one program, the text editor your desktop has, with that file. Since
  0.8.6 it also writes your own programs for `o` and `e`, from what the system lists for pictures or as you type them; it starts
  none of them.
- What a controller sends for a menu on a tile (0.6.156, journal 0556): its file is read once, up to a cap on its size and
  its lines, before the reply; a line that is not understood refuses the whole menu.
- On Windows (0.6.156, D-456, not a supported system): the libraries are opened by their full path in the `lib` folder
  beside blik.exe, and what those need comes from that folder or from Windows' own, never from the folder blik was started
  in or the PATH. They are built from pinned sources and do not get a distribution's updates: a new blik brings them.
- The default app in `o` gets only names of pictures and videos (Windows 0.8.3, D-514; everywhere 0.8.8, D-528), and the name
  alone says which program that is. Windows and macOS do it that way; on Linux some desktops look into the file, so blik asks
  which program is set for that kind of name and starts it itself (0.8.9, D-531), for an entry of your own with `xdg-open`
  too. Programs of your own get what you give them.
- Fuzzing: 28 cargo-fuzz targets (fuzz/) over blik's own parsers and its wrappers of the decoders, with libFuzzer's
  value profile. All 28 last ran on 2027-01-02, on the code of 0.8.13, for 15 minutes each and image_svg for an hour:
  298 million inputs, no crash. They run again before each release that changes how blik reads files (D-542). What a
  quiet run is worth: 25 of the first 26 found a crash that was planted behind a 3-byte check within 15 minutes, and
  image_svg took 40 (journal 0357; auditer, 2026-11-24). The runs of 2026-11 found T-298, T-299 and T-316, each fixed.
- A pass by auditer (2026-11-24): gitleaks, osv-scanner and shellcheck over the tree, and a model's review of
  0.6.100 .. 0.6.104. The one shipped advisory, rustix's RUSTSEC-2026-0486, is fixed for 0.6.124; the review's seven
  findings are fixed in 0.6.125 (journal 0411). auditer re-reviewed them and fuzzed the targets blik had run least
  (2026-11-28): eleven findings, six fixed in 0.6.134, one read, three accepted below, and the fuzz book target fixed so
  libarchive runs under any runner (journal 0431). Its reviews of 2026-12-18 and 2026-12-19 found the RAW search, the
  stopped threads and the redirect's host above; one of the three came in with a fix of the day before. The review of
  2026-12-22 held those fixes up and found four older weaknesses, fixed in 0.6.148.
- auditer read all of blik before 0.7.0 (2026-12-24): 207 findings of 14 kinds. They were fixed, and it read the fixes: 45
  more, then 11, then 8, then 1. Each is fixed, or stays for a reason that `DESIGN.md` gives (D-474, D-476, D-485, D-487).
- Not an attack, found by blik's own tests: several videos starting at once could crash in libXau, which shares one buffer
  between threads without a lock. blik keeps out of it since 0.6.149 (D-431, journal 0512).

## Limits
- The code was written by language models (the README's first block). These checks give the defence its shape; they prove
  nothing.
- No sandbox. The system C decoders (libjpeg-turbo, libwebp, libheif, libjxl, libarchive) and, in a `video` build, libmpv
  and FFmpeg run inside blik's process with the user's rights. A memory bug in one of them is a bug in blik. blik relies
  on the distribution's updates for them. libjxl sits in blik's own module libblik_jxl.so, opened at the first JPEG XL
  (T-347): from /usr/lib/blik for the package's /usr/bin/blik, from the binary's own folder for any other copy, so a copy
  of blik in a folder others can write takes their module too, as it would take their binary.
- The fuzzing reaches those C libraries through blik's wrappers, but the system copies carry no coverage instrumentation,
  so the fuzzer is blind inside them. Their own projects' fuzzing is what covers their internals.
- What a decoder needs beside the picture is measured with the libraries of today, and a later one may take more. libjxl
  may take as much as the whole ceiling for a picture that is counted with less.
- The filter's `subs:` and `audio:` run `ffprobe` on every video of the folder, and the details list runs it on the
  videos in sight, on all of them when it is sorted by their pixels (0.8.2, D-510). It is told to open local files only and
  gets one path, never a shell line; a fault in it is a fault in a process of its own, with the user's rights (D-443).
- A client of a window's tile socket can name where a new tile's socket is made and which file its log goes to
  (`blik-tile-open`). The socket is the user's own (umask 077), and its client already holds mpv's whole command set,
  `log-file` included (T-428, T-429).
- A list's entries get the socket's `--http-header-fields` when they are all of one server, each sent only to that entry's
  own host: the controller that sets the fields writes the list, and mpv sends them for every entry too (T-430).
- libjxl under the fuzzer grows to about 700 MB over 7.5M inputs with no leak report; its reproducer alone peaks at 43 MB.
  Read as the sanitizer's allocator, not memory blik keeps (T-425); not measured on the shipped build.
- A redirect's `Location` with `../` is sent as written, not resolved; the server resolves it. Which host the headers go
  to is decided on the host and port alone, so this changes no header's way.
- Not fuzzed: videos (libmpv), the WASM plugins' host calls, the http client's handling of a server's reply (only the URL
  text is), and the GUI's input.

## How to report
- On GitHub: the Security tab, "Report a vulnerability" (https://github.com/Pulecz/blik/security/advisories/new). Only
  pulec can read it. Please open no issue for it.

Include what you found, how to reproduce it (a file or a request that triggers it), and which version (`blik --version`).

## What happens next
- A reply that the report was seen; no fix time is promised. The code was vibecoded and may be dangerous by design (see
  the README's first block).
- The fix ships in a commit whose message does not carry the recipe; a release follows.
- About a week after the release the details are published as an advisory, crediting you unless you ask not to be named.

Please do not publish the details before the advisory, or 90 days after your report, whichever comes first.
