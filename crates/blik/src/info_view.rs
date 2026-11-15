//! The `i` info views on a picture (T-106, D-282, DESIGN 29): short (`[info] fields`) -> full
//! (`[info] full_fields`) -> off, in the viewer and the grid. The EXIF fields come from
//! `stats::facts`, read once per picture on a thread (the window never waits on a slow disk); the
//! XMP fields from the sidecar (T-096); the `plugins` field puts the plugins' lines at its place.

use std::path::{Path, PathBuf};

use eframe::egui;

use blik_core::stats::Facts;
use blik_core::{InfoField, ItemId};

use crate::App;

impl App {
    /// `i`: on a picture short -> full -> off; on a video and the tiles on / off (D-274, D-278).
    pub(crate) fn toggle_info(&mut self) {
        let picture = self.video_shown().is_none() && !self.tiles_on();
        let level = if picture {
            match (self.show_info, self.info_full) {
                (false, _) => {
                    self.show_info = true;
                    self.info_full = false;
                    "short"
                }
                (true, false) => {
                    self.info_full = true;
                    "full"
                }
                (true, true) => {
                    self.show_info = false;
                    self.info_full = false;
                    "off"
                }
            }
        } else {
            self.show_info = !self.show_info;
            self.info_full = false;
            if self.show_info {
                "on"
            } else {
                "off"
            }
        };
        if self.verbose {
            println!("blik: info {level}");
        }
    }

    /// The fields the picture's panel shows now: the full list after the second `i`.
    pub(crate) fn info_fields_now(&self) -> Vec<InfoField> {
        if self.info_full {
            self.info_full_fields.clone()
        } else {
            self.info_fields.clone()
        }
    }

    /// The sidecar and the EXIF facts of the shown picture, when a field shown now needs them: the
    /// sidecar read here (a small file, T-096), the EXIF on a thread whose result `poll_info_facts`
    /// takes.
    pub(crate) fn info_wants(&mut self, cur_id: Option<ItemId>, ctx: &egui::Context) {
        let fields = self.info_fields_now();
        let Some(id) = cur_id else {
            return;
        };
        let path: Option<PathBuf> = self
            .playlist
            .current()
            .and_then(|it| it.source.path().map(Path::to_path_buf));
        let Some(path) = path else {
            return;
        };
        let wants_xmp = self.show_xmp
            && fields
                .iter()
                .any(|f| matches!(f, InfoField::Plugins | InfoField::Rating | InfoField::Label));
        if wants_xmp && self.xmp.as_ref().map(|(i, _)| *i) != Some(id) {
            let sidecar = blik_core::xmp::read_sidecar(&path);
            if self.verbose {
                println!(
                    "blik: xmp sidecar {:?}",
                    sidecar.as_ref().and_then(blik_core::xmp::Sidecar::line)
                );
            }
            self.xmp = Some((id, sidecar));
        }
        // the grid has no decode to give the size: the header's, with the EXIF
        let grid_dims = self.mode == blik_core::Mode::Grid && fields.contains(&InfoField::Dims);
        let wants_exif = grid_dims || fields.iter().any(|f| f.reads_exif());
        let have = self.info_facts.as_ref().map(|(i, _)| *i) == Some(id)
            || self.info_facts_rx.as_ref().map(|(i, _)| *i) == Some(id);
        if !wants_exif || have {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("blik-info-exif".into())
            .spawn(move || {
                let facts = blik_core::stats::facts(&path).ok();
                if tx.send(facts).is_ok() {
                    wake.request_repaint();
                }
            });
        match spawned {
            Ok(_) => self.info_facts_rx = Some((id, rx)),
            Err(e) => {
                if self.verbose {
                    println!("blik: info exif read not started: {e}");
                }
                self.info_facts = Some((id, None));
            }
        }
    }

    /// Each frame: the EXIF facts when their thread ends.
    pub(crate) fn poll_info_facts(&mut self) {
        let Some((id, rx)) = &self.info_facts_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(facts) => {
                if self.verbose {
                    let lines: Vec<String> = facts.as_ref().map_or_else(Vec::new, |f| {
                        self.info_full_fields
                            .iter()
                            .filter_map(|field| blik_core::stats::info_line(*field, f))
                            .collect()
                    });
                    println!("blik: info exif {}", lines.join(" | "));
                }
                self.info_facts = Some((*id, facts));
                self.info_facts_rx = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.info_facts = Some((*id, None));
                self.info_facts_rx = None;
            }
        }
    }

    /// The line of an EXIF or XMP field for the shown picture, once its facts are in.
    pub(crate) fn file_info_line(
        &self,
        field: InfoField,
        cur_id: Option<ItemId>,
    ) -> Option<String> {
        match field {
            InfoField::Rating | InfoField::Label => {
                let (id, sidecar) = self.xmp.as_ref()?;
                if !self.show_xmp || Some(*id) != cur_id {
                    return None;
                }
                let s = sidecar.as_ref()?;
                if field == InfoField::Rating {
                    s.rating_line()
                } else {
                    s.label_line()
                }
            }
            f => {
                let (id, facts) = self.info_facts.as_ref()?;
                if Some(*id) != cur_id {
                    return None;
                }
                blik_core::stats::info_line(f, facts.as_ref()?)
            }
        }
    }

    /// The plugins' lines for the shown picture, at the `plugins` field's place. The XMP line is left
    /// out when the panel shows the rating or label fields (the same values).
    pub(crate) fn plugin_lines(&self, cur_id: Option<ItemId>, fields: &[InfoField]) -> Vec<String> {
        let mut lines = Vec::new();
        #[cfg(feature = "wasm")]
        {
            if self.show_shake {
                match &self.shake {
                    Some((id, Ok(l))) if Some(*id) == cur_id && !l.is_empty() => {
                        lines.push(l.clone());
                    }
                    Some((id, Err(e))) if Some(*id) == cur_id => {
                        lines.push(format!("shake: {e}"));
                    }
                    _ => {}
                }
            }
            if self.show_tilt {
                match &self.tilt {
                    Some((id, Ok(Some(l)))) if Some(*id) == cur_id => lines.push(l.clone()),
                    Some((id, Err(e))) if Some(*id) == cur_id => {
                        lines.push(format!("tilt: {e}"));
                    }
                    _ => {}
                }
            }
            if self.show_assess {
                match &self.assess {
                    Some((id, Ok(l))) if Some(*id) == cur_id => lines.push(l.clone()),
                    Some((id, Err(e))) if Some(*id) == cur_id => {
                        lines.push(format!("assess: {e}"));
                    }
                    _ => {}
                }
            }
            if self.show_brisque {
                match &self.brisque {
                    Some((id, Ok(l))) if Some(*id) == cur_id => lines.push(l.clone()),
                    Some((id, Err(e))) if Some(*id) == cur_id => {
                        lines.push(format!("brisque: {e}"));
                    }
                    _ => {}
                }
            }
        }
        let xmp_as_fields = fields
            .iter()
            .any(|f| matches!(f, InfoField::Rating | InfoField::Label));
        if let Some((id, Some(s))) = &self.xmp {
            if self.show_xmp && Some(*id) == cur_id && !xmp_as_fields {
                lines.extend(s.line());
            }
        }
        #[cfg(feature = "wasm")]
        {
            if self.show_screenshot {
                match &self.screenshot {
                    Some((id, Ok(Some(l)))) if Some(*id) == cur_id => lines.push(l.clone()),
                    Some((id, Err(e))) if Some(*id) == cur_id => {
                        lines.push(format!("screenshot: {e}"));
                    }
                    _ => {}
                }
            }
            if self.show_phone {
                match &self.phone {
                    Some((id, Ok(l))) if Some(*id) == cur_id && !l.is_empty() => {
                        lines.push(l.clone());
                    }
                    Some((id, Err(e))) if Some(*id) == cur_id => {
                        lines.push(format!("phone: {e}"));
                    }
                    _ => {}
                }
            }
        }
        let _ = cur_id;
        lines
    }

    /// The grid's panel for the selected picture: the fields of the level but those of the viewer
    /// (zoom, rotation, frame, plugins, colour); the size in pixels from the file's header.
    pub(crate) fn grid_info_lines(&mut self, ctx: &egui::Context) -> Vec<String> {
        let cur_id = self.playlist.current_id();
        self.info_wants(cur_id, ctx);
        let Some(src) = self.playlist.current().map(|it| it.source.clone()) else {
            return Vec::new();
        };
        let fields = self.info_fields_now();
        let meta = fields
            .iter()
            .any(|f| matches!(f, InfoField::Size | InfoField::MTime))
            .then(|| src.path().and_then(|p| std::fs::metadata(p).ok()))
            .flatten();
        let facts = self
            .info_facts
            .as_ref()
            .filter(|(i, _)| Some(*i) == cur_id)
            .and_then(|(_, f)| f.as_ref());
        let mut lines = Vec::new();
        for field in &fields {
            let line = match field {
                InfoField::Name => Some(src.label()),
                InfoField::Index => Some(self.position_text()),
                InfoField::Path => Some(src.location()),
                InfoField::Dims => facts
                    .and_then(|f: &Facts| f.dims)
                    .map(|(w, h)| format!("{w} x {h} px")),
                InfoField::Format => Some(crate::format_line(&src, None)),
                InfoField::Size => meta.as_ref().map(|m| crate::human_bytes(m.len())),
                InfoField::MTime => meta
                    .as_ref()
                    .and_then(|m| m.modified().ok())
                    .map(crate::fmt_mtime_utc),
                InfoField::Zoom
                | InfoField::Rotation
                | InfoField::Frame
                | InfoField::Plugins
                | InfoField::Colour => None,
                f => self.file_info_line(*f, cur_id),
            };
            lines.extend(line);
        }
        lines
    }
}

/// `line` as it fits in `max_w` (T-304): whole when it does, else cut in its middle with `...`, as
/// many characters kept on each side as fit (`width_of` measures a text in the panel's font). A
/// path keeps its start and its file name.
pub(crate) fn fit_middle(line: &str, max_w: f32, width_of: &dyn Fn(&str) -> f32) -> String {
    if width_of(line) <= max_w {
        return line.to_string();
    }
    let chars: Vec<char> = line.chars().collect();
    // the most characters kept that still fit: fewer kept always measure narrower
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if width_of(&cut_middle(&chars, mid)) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    cut_middle(&chars, lo)
}

/// The first and the last of `chars` around `...`, `keep` of them in all (the start gets the odd one).
fn cut_middle(chars: &[char], keep: usize) -> String {
    let keep = keep.min(chars.len());
    let head = keep.div_ceil(2);
    let tail = keep - head;
    let mut s: String = chars[..head].iter().collect();
    s.push_str("...");
    s.extend(&chars[chars.len() - tail..]);
    s
}

#[cfg(test)]
mod fit_tests {
    use super::fit_middle;

    fn chars(s: &str) -> f32 {
        s.chars().count() as f32
    }

    #[test]
    fn a_line_that_fits_stays_whole() {
        assert_eq!(fit_middle("cam.jpg", 7.0, &chars), "cam.jpg");
    }

    #[test]
    fn a_long_path_keeps_its_start_and_its_name() {
        let path = "/home/user/pictures/2026/a-trip/IMG_0001.jpg";
        let got = fit_middle(path, 20.0, &chars);
        assert_eq!(got, "/home/use...0001.jpg");
        assert_eq!(chars(&got), 20.0);
    }

    #[test]
    fn wide_characters_are_measured_not_counted() {
        // a measure that takes each non-ASCII character as two columns
        let wide = |s: &str| {
            s.chars()
                .map(|c| if c.is_ascii() { 1.0 } else { 2.0 })
                .sum::<f32>()
        };
        let got = fit_middle("abc\u{3042}\u{3044}\u{3046}\u{3048}xyz", 10.0, &wide);
        assert!(wide(&got) <= 10.0, "{got}");
        assert!(got.starts_with("abc") && got.contains("..."), "{got}");
    }

    #[test]
    fn nothing_fits_but_the_mark() {
        assert_eq!(fit_middle("abcdef", 3.0, &chars), "...");
    }
}
