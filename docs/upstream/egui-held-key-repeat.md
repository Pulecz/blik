# egui issue: a key typed with shift counts as a repeat the second time

For the owner to post, parked until they ask for it (T-492). In egui's bug form:

https://github.com/emilk/egui/issues/new?template=bug_report.md

Nothing here names blik (D-127).

## Title
A shifted key (`:`, `?`, `+`) is reported with `repeat: true` when shift was released before it

## Description
`InputState` keeps the held keys in `keys_down`, a set of the *logical* keys, and marks a press as a
repeat when its key is in the set (`crates/egui/src/input_state/mod.rs`, seen on 0.38.1 and on main in
December 2026):

```rust
Event::Key { key, pressed, repeat, .. } => {
    if *pressed {
        let first_press = keys_down.insert(*key);
        *repeat = !first_press;
    } else {
        keys_down.remove(key);
    }
}
```

On a US keyboard `:` is shift + `;`. When the user lets go of shift a moment before `;`, which fast
typing does more often than not, the press arrives as `Key::Colon` and the release as `Key::Semicolon`.
`Colon` stays in `keys_down`, so the next press of `:` has `repeat: true`, and `key_down(Key::Colon)` is
true with nothing held. An application that ignores repeats for a command (a toggle, opening a
dialog) loses every second press.

To reproduce, in any eframe app that prints its key events: press shift, press `;`, release shift,
release `;`, and do it again. The second press says `repeat: true`.

`Event::Key` already carries `physical_key`. Keeping the held keys by the physical key, with the
logical key of the press beside it, and giving a release the logical key its press had, fixes both the
flag and `keys_down`. That is what the application does now in `App::raw_input_hook`.

## egui version
0.38.1, eframe with winit 0.30 on Wayland (the code is the same on every platform)
