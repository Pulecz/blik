# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
with exact commands; the owner deletes an item once it is done. Results go to the journal
or DESIGN, never back into this file; `git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | the exact command or the question | what to report back.

## Run now
- **H-23** (2026-10-07, unblocks tag v0.6.15 and the S11 verdict) Install and test 0.6.15:
  resume (journal 0074), open with (journal 0075), and the S11 run on your drone videos
  (spikes/burst_grouping/RUN.md). blik writes only into ~/tmp/blik_test/h23; the spike
  writes only into ~/tmp/blik_test/s11.
  ```
  (cd dist && makepkg -sircf)
  blik ~/tmp/blik_test/PHOTOS
  blik
  blik ~/tmp/blik_test/PHOTOS
  printf '[session]\nresume = false\n' > ~/tmp/blik_test/off.toml
  blik --config ~/tmp/blik_test/off.toml
  rm ~/tmp/blik_test/off.toml
  ```
  - First `blik ~/tmp/blik_test/PHOTOS`: go to the 5th image and press q.
  - Bare `blik`: expect the PHOTOS folder at that 5th image. Press q.
  - Second `blik ~/tmp/blik_test/PHOTOS`: the 5th image again. Press t, open another folder
    in the tree, then open PHOTOS again: the 5th image again. Press q.
  - `blik --config ...off.toml`: expect "no file or directory given ([session] resume =
    false)".

  Open with:
  ```
  printf '\n[open_with]\n' >> ~/.config/blik/config.toml
  printf 'satty = ["satty", "--filename", "{path}", "--output-filename", "{path}"]\n' >> ~/.config/blik/config.toml
  printf 'gimp = { command = ["gimp", "{path}"], copy = true }\n' >> ~/.config/blik/config.toml
  mkdir ~/tmp/blik_test/h23
  cp ~/tmp/blik_test/PHOTOS/P1260112.JPG ~/tmp/blik_test/h23/
  blik ~/tmp/blik_test/h23/P1260112.JPG
  ls ~/tmp/blik_test/h23
  rm -rf ~/tmp/blik_test/h23
  ```
  - In blik, press e: satty opens. Draw a line, press ctrl+s, close satty. Within a second
    blik shows the line.
  - Press o: the list shows satty, gimp "(on a copy)", your desktop image apps, then
    "default app (xdg-open)". Press 2: GIMP opens "P1260112 (edit).JPG", and blik shows that
    copy. Close GIMP, then quit blik.
  - The `ls` lists both files.

  S11 on the drone videos (counts only; at most 5 videos from ~/Videos/drone):
  ```
  cd ~/playground/claude/image_viewer_organizator/spikes/burst_grouping
  cargo build --release
  sh extract.sh ~/tmp/blik_test/s11 ~/Videos/drone
  ./target/release/blik-burst-spike run ~/tmp/blik_test/s11 --fps 30 > ~/tmp/blik_test/s11.txt
  grep -cvE '^[a-z_]+( [a-z_]+=[0-9.]+)*$' ~/tmp/blik_test/s11.txt
  cat ~/tmp/blik_test/s11.txt
  rm -rf ~/tmp/blik_test/s11 ~/tmp/blik_test/s11.txt
  ```
  The `grep -c` line must print 0; paste the `cat` output only then.

  Report back:
  - resume: ok, or what differed;
  - open with: satty reload ok, the gimp copy ok, how many entries `o` listed;
  - the extract line (`videos=... frames=...`) and the `cat` output.

  Then the LLM tags v0.6.15 and writes the S11 verdict.

## Decide
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands. Question: may blik sessions use ssh to it (exarch's key is authorized for
  exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
