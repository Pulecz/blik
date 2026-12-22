//! The keys held now, by where they sit on the keyboard (T-492).
//!
//! egui keeps the held keys in a set under the sign each one types, and calls a press of a name already in
//! that set a repeat. A key that types another sign with shift gets two names: `:` goes down as `Colon` and,
//! with shift let go a moment earlier, comes up as `Semicolon`. `Colon` then counts as held, and the next
//! `:` is a repeat, which blik ignores for every command that is not made to repeat. So a key keeps the name
//! it went down with until it comes up, before egui sees the events.

use eframe::egui::{Event, Key};

/// The physical keys that are down, each with the name of its press.
#[derive(Default)]
pub(crate) struct HeldKeys(Vec<(Key, Key)>);

impl HeldKeys {
    /// Gives every key event of this frame the name its key went down with.
    pub(crate) fn rename(&mut self, events: &mut [Event]) {
        for event in events {
            match event {
                Event::Key {
                    key,
                    physical_key: Some(place),
                    pressed,
                    ..
                } => {
                    // shift+1 is the sign `!` on most keyboards, the one digit whose shifted sign egui
                    // has a name for; the others come as their digit, and so does this one
                    if (*key, *place) == (Key::Exclamationmark, Key::Num1) {
                        *key = Key::Num1;
                    }
                    let at = self.0.iter().position(|(p, _)| p == place);
                    match (at, *pressed) {
                        (Some(i), true) => *key = self.0[i].1,
                        (Some(i), false) => *key = self.0.swap_remove(i).1,
                        (None, true) => self.0.push((*place, *key)),
                        (None, false) => {}
                    }
                }
                // the releases of a window without the focus go to another one
                Event::WindowFocused(false) => self.0.clear(),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, Modifiers, RawInput};

    fn key(key: Key, place: Key, pressed: bool) -> Event {
        Event::Key {
            key,
            physical_key: Some(place),
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    /// The presses egui hands out for `frames` of events, each `(name, repeat)`.
    fn presses(frames: Vec<Vec<Event>>) -> Vec<(Key, bool)> {
        let ctx = Context::default();
        let mut held = HeldKeys::default();
        let mut out = Vec::new();
        for mut events in frames {
            held.rename(&mut events);
            let raw = RawInput {
                events,
                ..Default::default()
            };
            let mut full = ctx.run_ui(raw, |ui| {
                ui.input(|i| {
                    for e in &i.events {
                        if let Event::Key {
                            key,
                            pressed: true,
                            repeat,
                            ..
                        } = e
                        {
                            out.push((*key, *repeat));
                        }
                    }
                });
            });
            full.textures_delta.clear(); // nothing draws here
        }
        out
    }

    #[test]
    fn a_sign_typed_with_shift_is_fresh_each_time_in_both_release_orders() {
        for (sign, place) in [
            (Key::Colon, Key::Semicolon),
            (Key::Questionmark, Key::Slash),
            (Key::Plus, Key::Equals),
            (Key::OpenCurlyBracket, Key::OpenBracket),
        ] {
            for released_as in [sign, place] {
                let once = vec![key(sign, place, true), key(released_as, place, false)];
                let got = presses(vec![once.clone(), once.clone(), once]);
                assert_eq!(got, vec![(sign, false); 3], "released as {released_as:?}");
            }
        }
    }

    #[test]
    fn a_held_key_repeats_under_its_first_name() {
        let down = |k| vec![key(k, Key::Semicolon, true)];
        // shift let go while the key stays down: still the same press
        let got = presses(vec![
            down(Key::Colon),
            down(Key::Colon),
            down(Key::Semicolon),
        ]);
        assert_eq!(
            got,
            [(Key::Colon, false), (Key::Colon, true), (Key::Colon, true)]
        );
    }

    #[test]
    fn a_window_that_lost_the_focus_holds_nothing() {
        let mut held = HeldKeys::default();
        held.rename(&mut [key(Key::Colon, Key::Semicolon, true)]);
        held.rename(&mut [Event::WindowFocused(false)]);
        let mut next = [key(Key::Semicolon, Key::Semicolon, true)];
        held.rename(&mut next);
        assert_eq!(next[0], key(Key::Semicolon, Key::Semicolon, true));
    }

    #[test]
    fn shift_1_is_the_digit() {
        let mut held = HeldKeys::default();
        let mut events = [
            key(Key::Exclamationmark, Key::Num1, true),
            key(Key::Exclamationmark, Key::Num1, false),
        ];
        held.rename(&mut events);
        assert_eq!(events[0], key(Key::Num1, Key::Num1, true));
        assert_eq!(events[1], key(Key::Num1, Key::Num1, false));
        // a keyboard with `!` on a key of its own keeps it
        let mut own = [key(Key::Exclamationmark, Key::Slash, true)];
        held.rename(&mut own);
        assert_eq!(own[0], key(Key::Exclamationmark, Key::Slash, true));
    }
}
