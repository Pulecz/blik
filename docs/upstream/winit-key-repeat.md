# winit issue: Wayland key repeat runs slower than the compositor's rate while the app redraws

For the owner to post (H-109, D-250), in winit's Wayland bug form:

https://github.com/rust-windowing/winit/issues/new?template=bug_wayland.yml

The Title, Description and Winit version boxes take the three sections below; "Debugging
output" stays empty (the cause is in the source, not in the protocol log). Nothing here
names blik (D-127).

## Title
Wayland: key repeat drifts below the compositor's rate when the app redraws every frame
(timer rescheduled with ToDuration)

## Description
While a key is held and the application redraws every frame (vsync / FIFO present), winit's
client-side key repeat on Wayland comes slower than the rate the compositor sent in
`wl_keyboard.repeat_info`. Each repeat is scheduled `gap` after the moment the timer
callback ran, not `gap` after its deadline, so the event loop's lateness is added to every
interval.

The callback in `src/platform_impl/linux/wayland/seat/keyboard/mod.rs` (0.30.13, line 200;
the same code in `winit-wayland/src/seat/keyboard/mod.rs` on master) ends with:

```rust
RepeatInfo::Repeat { gap, .. } => TimeoutAction::ToDuration(gap),
```

and calloop 0.13 turns `ToDuration(d)` into `Instant::now() + d` (`src/sources/timer.rs`
line 125). The callback's first argument is the deadline it was due at (`callback(*deadline,
...)`, line 122), but the closure ignores it (`move |_, _, state|`).

When the app redraws every frame, the loop dispatches its sources about once per frame, so a
timer is served up to one frame late, and that delay starts the next interval. With sway's
default 25 repeats a second (gap 40 ms, delay 600 ms), measured on three machines in an egui
(eframe 0.36.2, winit 0.30.13) image viewer that steps one picture per repeat while an arrow
key is held for 10 s:

- the first repeat came on time, 597-601 ms after the press (its timer runs from the press);
- after that, repeats arrived every 52.0 ms on a 57.7 Hz panel (p5 51, p95 53) and every
  50.0 ms on a 60 Hz panel (p5 49, p95 51), i.e. at the first frame after 40 ms, three
  frames each time, never 40 ms;
- 180-189 repeats in the hold instead of the about 236 the compositor's rate implies, about
  20 % fewer; never more than one repeat in a frame.

With no vsync (a headless compositor) the same app got all 236.

Possible fix, untested (keeps the compositor's phase; after a stall longer than one gap it
starts over from now instead of sending a burst of catch-up repeats):

```rust
.insert_source(timer, move |deadline, _, state| {
    // ...
    match keyboard_state.repeat_info {
        RepeatInfo::Repeat { gap, .. } => {
            let next = deadline + gap;
            let now = Instant::now();
            TimeoutAction::ToInstant(if next > now { next } else { now + gap })
        },
        RepeatInfo::Disable => TimeoutAction::Drop,
    }
})
```

Compositors that send `repeated` key events themselves (wl_keyboard v10 with a rate of 0,
handled on master since #4383) are not affected.

## Winit version
0.30.13 (the same `ToDuration(gap)` on master)
