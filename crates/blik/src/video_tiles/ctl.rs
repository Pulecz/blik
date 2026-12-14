//! A controller's own buttons (T-367, DESIGN 40.5, D-361) and the tiles' order on the window's socket
//! (D-362). A controller (a media library organizer) adds a button with `["blik", "button_add", ID, PLACE, ICON, LABEL,
//! MESSAGE]`; a click sends MESSAGE's words back as mpv's `client-message` event: a bar button's on
//! the window's socket, a tile button's on that tile's own socket, where a media library organizer already reads its key
//! bindings' `script-message`.

use blik_core::tiles::ButtonPlace;
use eframe::egui;

use crate::App;

/// A controller's button as blik keeps it: where it sits, its face and its message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ctl {
    pub(crate) id: String,
    /// The bar, or the tiles' rows (every tile, or only those showing a video / a picture, D-373).
    pub(crate) place: ButtonPlace,
    pub(crate) icon: char,
    pub(crate) label: String,
    pub(crate) message: Vec<String>,
    /// Stays in a tile's row on any width (`keep`, D-377).
    pub(crate) keep: bool,
    /// Greyed on the tile it is drawn for (`button_state ID off`, T-402, D-382); set by `tile_ctls`.
    pub(crate) off: bool,
}

impl Ctl {
    /// On the bar; else in the tiles' rows.
    pub(crate) fn bar(&self) -> bool {
        self.place == ButtonPlace::Bar
    }

    /// Its face: the icon in blik's Phosphor font, or the label's first word in a build without it.
    pub(crate) fn face(&self, icons: bool, size: f32) -> egui::RichText {
        if icons {
            egui::RichText::new(self.icon.to_string())
                .size(size)
                .family(egui::FontFamily::Name(crate::chrome::ICON_FAMILY.into()))
        } else {
            egui::RichText::new(self.label.split_whitespace().next().unwrap_or("?"))
        }
    }
}

/// Where a tile button's message goes.
pub(crate) enum To {
    /// The window's socket (a bar button).
    Window,
    /// Tile `i`'s own socket (a plain tile's, or a view tile's view's).
    Tile(usize),
}

impl App {
    /// The controller's buttons for tile `i`'s row, left to right: the window's (every tile with a
    /// socket of its own, since its message goes there), then the tile's own (a plain tile's socket,
    /// or a view tile's view); a `tile-video` / `tile-picture` one only on that kind (D-373).
    pub(crate) fn tile_ctls(&self, i: usize) -> Vec<Ctl> {
        let Some(tile) = self.video_tiles.as_ref().and_then(|t| t.tiles.get(i)) else {
            return Vec::new();
        };
        let video = self.tile_shows_video(i);
        let own: &[Ctl] = match tile.view.as_ref() {
            Some(v) => &v.ctl_buttons,
            None => &tile.ctl,
        };
        let window: &[Ctl] = if self.tile_socket(i).is_some() {
            &self.ctl_buttons
        } else {
            &[]
        };
        // T-402: the IDs this tile's socket greyed (a view tile's are its view's)
        let off = match tile.view.as_ref() {
            Some(v) => &v.ctl_off,
            None => &tile.ctl_off,
        };
        window
            .iter()
            .chain(own)
            .filter(|b| b.place.in_tile(video))
            .map(|b| Ctl {
                off: off.contains(&b.id),
                ..b.clone()
            })
            .collect()
    }

    /// Whether tile `i` shows a video now: a plain tile always (its core plays it), a view tile while
    /// its view shows one (a mixed list moves between pictures and videos).
    pub(crate) fn tile_shows_video(&self, i: usize) -> bool {
        let Some(tile) = self.video_tiles.as_ref().and_then(|t| t.tiles.get(i)) else {
            return false;
        };
        match tile.view.as_ref() {
            Some(v) => v.video_shown().is_some(),
            None => tile.video.is_some(),
        }
    }

    /// Tile `i`'s own socket path, if it has one.
    pub(crate) fn tile_socket(&self, i: usize) -> Option<std::path::PathBuf> {
        #[cfg(feature = "ipc")]
        {
            let tile = self.video_tiles.as_ref()?.tiles.get(i)?;
            let st = match tile.view.as_ref() {
                Some(v) => v.ipc.as_ref(),
                None => tile.ipc.as_ref(),
            }?;
            Some(st.server.path().to_path_buf())
        }
        #[cfg(not(feature = "ipc"))]
        {
            let _ = i;
            None
        }
    }

    /// A controller button's click: its message as mpv's `client-message` event on its socket.
    pub(crate) fn ctl_click(&self, to: To, b: &Ctl) {
        // T-402 (D-382): a greyed button sends nothing (its widget takes no click either)
        if b.off {
            if self.verbose {
                println!("blik: button ctl:{} is off", b.id);
            }
            return;
        }
        if self.verbose {
            match to {
                To::Window => println!("blik: tiles bar click ctl:{}", b.id),
                To::Tile(i) => {
                    let n = self
                        .video_tiles
                        .as_ref()
                        .and_then(|t| t.tiles.get(i))
                        .map_or(0, |x| x.n);
                    println!("blik: tile {n} button ctl:{}", b.id);
                }
            }
        }
        #[cfg(feature = "ipc")]
        {
            let line = blik_core::ipc::event_client_message(&b.message);
            let st = match to {
                To::Window => self.ipc.as_ref(),
                To::Tile(i) => self
                    .video_tiles
                    .as_ref()
                    .and_then(|t| t.tiles.get(i))
                    .and_then(|tile| match tile.view.as_ref() {
                        Some(v) => v.ipc.as_ref(),
                        None => tile.ipc.as_ref(),
                    }),
            };
            if let Some(st) = st {
                st.server.broadcast(&line);
            }
        }
    }
}

#[cfg(feature = "ipc")]
mod socket {
    use blik_core::ipc::{self as proto, ButtonPlace, CtlButton, MAX_BUTTONS, MAX_KEPT};
    use eframe::egui;
    use serde_json::{json, Value};

    use super::Ctl;
    use crate::ipc::Target;
    use crate::{App, Host};

    /// `button_add` into `list`: the same ID replaces its button, a new one past `MAX_BUTTONS` of its
    /// place, or a kept one past `MAX_KEPT` (D-377), is refused.
    fn put(list: &mut Vec<Ctl>, b: CtlButton) -> Result<(), String> {
        let bar = b.place == ButtonPlace::Bar;
        let ctl = Ctl {
            id: b.id,
            place: b.place,
            icon: b.icon,
            label: b.label,
            message: b.message,
            keep: b.keep,
            off: false,
        };
        if ctl.keep && list.iter().filter(|x| x.keep && x.id != ctl.id).count() >= MAX_KEPT {
            return Err(format!("button_add: {MAX_KEPT} kept tile buttons already"));
        }
        if let Some(old) = list.iter_mut().find(|x| x.id == ctl.id) {
            *old = ctl;
            return Ok(());
        }
        if list.iter().filter(|x| x.bar() == bar).count() >= MAX_BUTTONS {
            return Err(format!(
                "button_add: {MAX_BUTTONS} {} buttons already",
                if bar { "bar" } else { "tile" }
            ));
        }
        list.push(ctl);
        Ok(())
    }

    impl App {
        /// The list a socket's buttons go to: the window's own (bar and every tile), a plain tile's,
        /// or a view tile's view's (its socket is the view's window socket). A tile's socket takes
        /// tile buttons only.
        fn ctl_list(&mut self, target: Target, bar: bool) -> Result<&mut Vec<Ctl>, String> {
            let tile_socket =
                matches!(target, Target::Tile(_)) || matches!(self.host, Host::Tile(_));
            if bar && tile_socket {
                return Err(
                    "button_add: a tile's socket adds tile buttons; the bar's go to the window's"
                        .to_string(),
                );
            }
            match target {
                Target::Window => Ok(&mut self.ctl_buttons),
                Target::Tile(n) => self
                    .video_tiles
                    .as_mut()
                    .and_then(|t| t.tiles.iter_mut().find(|x| x.n == n))
                    .map(|x| &mut x.ctl)
                    .ok_or_else(|| format!("button_add: no tile {n}")),
            }
        }

        /// `["blik", "button_add", ...]` (T-367): checked, then kept; a fault is "invalid parameter",
        /// its reason on stderr under `--verbose` (DESIGN 40.5).
        pub(crate) fn button_add(
            &mut self,
            target: Target,
            words: &[String],
            ctx: &egui::Context,
        ) -> Result<Value, String> {
            let icons = self.load_icons(ctx);
            let r = CtlButton::parse(words).and_then(|b| {
                // the carried font has the glyph (checked once it is live; until then the range)
                let font = egui::FontId::new(
                    crate::style::BODY,
                    egui::FontFamily::Name(crate::chrome::ICON_FAMILY.into()),
                );
                if icons && !ctx.fonts_mut(|f| f.has_glyph(&font, b.icon)) {
                    return Err(format!(
                        "button_add: icon U+{:04X} is not in blik's Phosphor font",
                        b.icon as u32
                    ));
                }
                let (id, place, keep) = (b.id.clone(), b.place, b.keep);
                put(self.ctl_list(target, place == ButtonPlace::Bar)?, b)?;
                Ok((id, place, keep))
            });
            match r {
                Ok((id, place, keep)) => {
                    if self.verbose {
                        let kept = if keep { ", keep" } else { "" };
                        println!("blik: button add {id} ({}{kept})", place.name());
                    }
                    ctx.request_repaint();
                    Ok(Value::Null)
                }
                Err(reason) => {
                    if self.verbose {
                        eprintln!("blik: {reason}");
                    }
                    // T-419 (D-390): the reason in the reply, after mpv's word a controller matches
                    Err(format!("{}: {reason}", proto::ERR_PARAM))
                }
            }
        }

        /// `["blik", "button_remove", ID]` (T-367): from the list this socket adds to.
        pub(crate) fn button_remove(
            &mut self,
            target: Target,
            id: &str,
            ctx: &egui::Context,
        ) -> Result<Value, String> {
            let verbose = self.verbose;
            let list = match self.ctl_list(target, false) {
                Ok(l) => l,
                Err(reason) => {
                    if verbose {
                        eprintln!("blik: {reason}");
                    }
                    return Err(proto::ERR_PARAM.to_string());
                }
            };
            let before = list.len();
            list.retain(|b| b.id != id);
            if list.len() == before {
                if verbose {
                    eprintln!("blik: button_remove: no button '{id}'");
                }
                return Err(proto::ERR_PARAM.to_string());
            }
            if verbose {
                println!("blik: button remove {id}");
            }
            ctx.request_repaint();
            Ok(Value::Null)
        }

        /// `["blik", "button_state", ID, "off" | "on"]` (T-402, D-382): on a tile's own socket, that
        /// tile's button ID (its own or one of the window's tile buttons) greyed or lit again; the
        /// window's socket has no tile to grey it on, and an ID no `button_add` made is refused.
        pub(crate) fn button_state(
            &mut self,
            target: Target,
            id: &str,
            on: bool,
            ctx: &egui::Context,
        ) -> Result<Value, String> {
            let verbose = self.verbose;
            let window_ids = |list: &[Ctl]| -> Vec<String> {
                list.iter()
                    .filter(|b| !b.bar())
                    .map(|b| b.id.clone())
                    .collect()
            };
            let r = match (target, self.host) {
                (Target::Tile(n), _) => {
                    let outer = window_ids(&self.ctl_buttons);
                    self.video_tiles
                        .as_mut()
                        .and_then(|t| t.tiles.iter_mut().find(|x| x.n == n))
                        .ok_or_else(|| format!("button_state: no tile {n}"))
                        .map(|t| {
                            let known =
                                outer.iter().any(|x| x == id) || t.ctl.iter().any(|b| b.id == id);
                            (known, &mut t.ctl_off)
                        })
                }
                (Target::Window, Host::Tile(_)) => {
                    let known = self.ctl_outer.iter().any(|x| x == id)
                        || self.ctl_buttons.iter().any(|b| b.id == id && !b.bar());
                    Ok((known, &mut self.ctl_off))
                }
                (Target::Window, _) => Err(
                    "button_state: send it to a tile's socket; the window's has no tile"
                        .to_string(),
                ),
            };
            let r = r.and_then(|(known, off)| {
                if !known {
                    return Err(format!("button_state: no tile button '{id}'"));
                }
                if on {
                    off.remove(id);
                } else {
                    off.insert(id.to_string());
                }
                Ok(())
            });
            match r {
                Ok(()) => {
                    if verbose {
                        println!("blik: button state {id} {}", if on { "on" } else { "off" });
                    }
                    ctx.request_repaint();
                    Ok(Value::Null)
                }
                Err(reason) => {
                    if verbose {
                        eprintln!("blik: {reason}");
                    }
                    Err(proto::ERR_PARAM.to_string())
                }
            }
        }

        /// `blik-tiles-order` (T-367, D-362): each tile's own socket path in place order, `""` for a
        /// tile without one; null without tiles.
        pub(crate) fn tiles_order_value(&self) -> Value {
            let Some(t) = self.video_tiles.as_ref() else {
                return Value::Null;
            };
            json!((0..t.tiles.len())
                .map(|i| self
                    .tile_socket(i)
                    .map_or_else(String::new, |p| p.to_string_lossy().into_owned()))
                .collect::<Vec<_>>())
        }

        /// A set of `blik-tiles-order`: the same paths as now in another order puts the tiles in it;
        /// anything else (a path missing or doubled, a tile without a socket) is "invalid parameter".
        pub(crate) fn tiles_order_set_later(&mut self, paths: &[String]) -> Result<Value, String> {
            let verbose = self.verbose;
            let Value::Array(now) = self.tiles_order_value() else {
                return Err(proto::ERR_UNAVAILABLE.to_string());
            };
            let now: Vec<&str> = now.iter().filter_map(Value::as_str).collect();
            let mut order = Vec::with_capacity(paths.len());
            for p in paths {
                match now.iter().position(|x| !x.is_empty() && x == p) {
                    Some(i) if !order.contains(&i) => order.push(i),
                    _ => {
                        if verbose {
                            eprintln!(
                                "blik: blik-tiles-order: not each tile's socket path once, in a new order"
                            );
                        }
                        return Err(proto::ERR_PARAM.to_string());
                    }
                }
            }
            if order.len() != now.len() {
                if verbose {
                    eprintln!(
                        "blik: blik-tiles-order: {} paths for {} tiles",
                        order.len(),
                        now.len()
                    );
                }
                return Err(proto::ERR_PARAM.to_string());
            }
            if let Some(t) = self.video_tiles.as_mut() {
                t.put_in_order(&order, verbose);
            }
            Ok(Value::Null)
        }

        /// The same from a socket line, the window repainted.
        pub(crate) fn tiles_order_set(
            &mut self,
            paths: &[String],
            ctx: &egui::Context,
        ) -> Result<Value, String> {
            let r = self.tiles_order_set_later(paths);
            ctx.request_repaint();
            r
        }
    }
}
