//! The end of a list (T-458, D-413, DESIGN 44.2): next on the last file, or previous on the first, puts up a
//! card that says where the list ends and what the same key does a second time: the next folder beside this
//! one, the list's other end, or nothing (`[view] list_end`). Only a fresh press goes on, never a held key and
//! never a press that follows the one before at a riffle's pace; any other key drops the card.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use blik_core::beside::{beside, Beside, Look};
use blik_core::config::ListEnd;
use blik_core::filter::ListFilter;
use blik_core::input::{Command, Mode};
use blik_core::playlist::ItemId;
use eframe::egui;

use crate::{style, App, Host};

/// A press sooner than this after the one before is still the riffle that ran into the end.
const AGAIN: Duration = Duration::from_millis(300);

/// Where a second press leads.
enum Beyond {
    /// Nowhere, and the card says no more than where the list ends.
    Nothing,
    OtherEnd,
    Looking(Receiver<Beside>),
    /// The folder, and what the card calls it.
    Folder(PathBuf, String),
    /// No folder on that side; how many mounts were passed over.
    NoFolder(usize),
}

pub(crate) struct Card {
    /// Next or previous.
    cmd: Command,
    /// The list and the file it was pressed on.
    at: (u64, Option<ItemId>),
    /// The last press on it, and the count of key presses then: one more and another key was pressed.
    pressed: Instant,
    presses: u64,
    /// "press right" or "click", in front of "again".
    how: String,
    beyond: Beyond,
    /// Set when the card goes: the search ends.
    stop: Arc<AtomicBool>,
    said: Option<String>,
}

impl Drop for Card {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The card's words: `n` files in the list, `far` the key to its other end.
fn words(forward: bool, n: usize, how: &str, far: &str, beyond: &Beyond) -> String {
    let (here, other, side) = if forward {
        ("Last", "first", "after")
    } else {
        ("First", "last", "before")
    };
    let here = if n == 1 {
        "The only one here.".to_string()
    } else {
        format!("{here} of {n}.")
    };
    let back = if n == 1 || far.is_empty() {
        String::new()
    } else {
        format!(" {far}: the {other} one")
    };
    match beyond {
        Beyond::Nothing => here.trim_end_matches('.').to_string(),
        Beyond::OtherEnd => format!("{here} {how} again for the {other} one"),
        Beyond::Looking(_) => format!("{here} Looking for the folder {side} this one ..."),
        Beyond::Folder(_, name) => format!("{here} {how} again for {name}.{back}")
            .trim_end()
            .to_string(),
        Beyond::NoFolder(mounts) => {
            let passed = match mounts {
                0 => String::new(),
                1 => " (a mounted one not looked into)".to_string(),
                m => format!(" ({m} mounted ones not looked into)"),
            };
            format!("{here} No folder with files {side} this one{passed}.{back}")
        }
    }
}

fn folder_name(p: &Path) -> String {
    p.file_name()
        .map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into())
}

impl App {
    /// One picture or video alone, by hand: where the end of the list has a card.
    fn list_end_applies(&self) -> bool {
        self.mode == Mode::Viewer
            && self.compare.is_none()
            && self.collage.is_none()
            && !self.slideshow
            && !self.controlled
            && !self.tiles_on()
            && !self.playlist.is_empty()
    }

    /// Next or previous: a step, or at the list's end its card, or what the card promised.
    pub(crate) fn step_list(&mut self, cmd: Command, ctx: &egui::Context) {
        let forward = cmd == Command::Next;
        let to = self.step_target(if forward { 1 } else { -1 });
        if to != self.playlist.cursor() || !self.list_end_applies() {
            self.list_end = None;
            self.go(to);
            return;
        }
        let at = (self.playlist.generation(), self.playlist.current_id());
        let now = Instant::now();
        let up = self
            .list_end
            .take()
            .filter(|c| c.cmd == cmd && c.at == at && c.presses + 1 >= self.presses);
        let Some(mut card) = up else {
            let how = match self.key_now {
                Some(k) => format!("Press {}", k.config_name()),
                None => "Click".to_string(),
            };
            let stop = Arc::new(AtomicBool::new(false));
            self.list_end = Some(Card {
                cmd,
                at,
                pressed: now,
                presses: self.presses,
                how,
                beyond: self.beyond(forward, &stop, ctx),
                stop,
                said: None,
            });
            return;
        };
        let soon = now.duration_since(card.pressed) < AGAIN;
        (card.pressed, card.presses) = (now, self.presses);
        if self.key_held || soon {
            self.list_end = Some(card);
            return;
        }
        match &card.beyond {
            Beyond::OtherEnd => {
                let last = self.playlist.len().saturating_sub(1);
                self.go(if forward { 0 } else { last });
            }
            Beyond::Folder(dir, _) => {
                let dir = dir.clone();
                self.next_folder(dir, forward);
            }
            _ => self.list_end = Some(card),
        }
    }

    fn beyond(&self, forward: bool, stop: &Arc<AtomicBool>, ctx: &egui::Context) -> Beyond {
        match self.list_end_goes {
            ListEnd::First if self.playlist.len() > 1 => return Beyond::OtherEnd,
            ListEnd::First | ListEnd::Stop => return Beyond::Nothing,
            ListEnd::Folder => {}
        }
        // only a folder's own list has a folder after it: no book, no named files, no filter's pick
        if self.folder_list != Some(self.playlist.generation())
            || self.list_filter.state != ListFilter::All
        {
            return Beyond::Nothing;
        }
        let look = Look {
            forward,
            hidden: self.tree.model.show_hidden,
            recursive: self.cur_recursive,
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let (dir, stop, wake) = (self.cur_dir.clone(), Arc::clone(stop), ctx.clone());
        let spawned = std::thread::Builder::new()
            .name("blik-next-folder".into())
            .spawn(move || {
                let mounts = blik_core::tree::mount_points();
                // nobody reads it once the card is gone
                if tx.send(beside(&dir, look, &mounts, &stop)).is_ok() {
                    wake.request_repaint();
                }
            });
        match spawned {
            Ok(_) => Beyond::Looking(rx),
            Err(e) => {
                eprintln!("blik: the next folder: no thread: {e}");
                Beyond::Nothing
            }
        }
    }

    /// On to `dir`: its first file going forward, its last going back, never the one last seen there.
    fn next_folder(&mut self, dir: PathBuf, forward: bool) {
        if self.disk_busy() {
            return;
        }
        self.load_dir_at(dir.clone(), self.cur_recursive, Some(forward));
        // a view tile has no tree and is no folder of the recent list (D-260)
        if self.host == Host::Window {
            self.tree.reveal(&dir);
            if let Some(e) = self.tree.remember(&dir) {
                self.alert(format!("recent: {e}"));
            }
        }
    }

    /// The card at the bottom's middle of `area`, or nothing once it no longer holds.
    pub(crate) fn draw_list_end(&mut self, painter: &egui::Painter, area: egui::Rect) {
        let at = (self.playlist.generation(), self.playlist.current_id());
        let holds = self.list_end_applies();
        let Some(card) = &mut self.list_end else {
            return;
        };
        if !holds || card.at != at || card.presses != self.presses {
            self.list_end = None;
            if self.verbose {
                println!("blik: list end card gone");
            }
            return;
        }
        if let Beyond::Looking(rx) = &card.beyond {
            match rx.try_recv() {
                Ok(found) => {
                    card.beyond = match found.folder {
                        Some((dir, holds)) => {
                            let name = format!("{}, {}", folder_name(&dir), holds.words());
                            Beyond::Folder(dir, name)
                        }
                        None => Beyond::NoFolder(found.mounts),
                    };
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => card.beyond = Beyond::Nothing,
            }
        }
        let forward = card.cmd == Command::Next;
        let other = if forward {
            Command::First
        } else {
            Command::Last
        };
        let far = self.key_text.get(other.name()).map_or("", String::as_str);
        let line = words(forward, self.playlist.len(), &card.how, far, &card.beyond);
        // above a status line, which stands at the same height
        let lift = if self.status.is_some() {
            7.0 * style::STEP
        } else {
            0.0
        };
        let plate = style::plated(
            painter,
            area.center_bottom() - egui::vec2(0.0, style::MARGIN + lift),
            egui::Align2::CENTER_BOTTOM,
            &line,
            style::mono(style::BODY),
            style::text(&self.palette),
            &self.palette,
        );
        if self.verbose && card.said.as_ref() != Some(&line) {
            println!(
                "blik: list end card at {:.0},{:.0},{:.0},{:.0}: {line}",
                plate.min.x,
                plate.min.y,
                plate.width(),
                plate.height()
            );
            card.said = Some(line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_says_where_it_ends_and_what_comes() {
        let on = |b: &Beyond| words(true, 340, "Press right", "g", b);
        let back = |b: &Beyond| words(false, 340, "Click", "shift+g", b);
        let rocks = Beyond::Folder("/p/rocks".into(), "rocks, 214 pictures".into());
        assert_eq!(on(&Beyond::Nothing), "Last of 340");
        assert_eq!(
            on(&Beyond::OtherEnd),
            "Last of 340. Press right again for the first one"
        );
        assert_eq!(
            on(&rocks),
            "Last of 340. Press right again for rocks, 214 pictures. g: the first one"
        );
        assert_eq!(
            back(&rocks),
            "First of 340. Click again for rocks, 214 pictures. shift+g: the last one"
        );
        assert_eq!(
            on(&Beyond::NoFolder(0)),
            "Last of 340. No folder with files after this one. g: the first one"
        );
        assert_eq!(
            back(&Beyond::NoFolder(2)),
            "First of 340. No folder with files before this one (2 mounted ones not looked into). shift+g: the last one"
        );
        assert_eq!(
            words(true, 1, "Press right", "g", &rocks),
            "The only one here. Press right again for rocks, 214 pictures."
        );
        assert_eq!(
            words(true, 1, "Click", "g", &Beyond::Nothing),
            "The only one here"
        );
    }
}
