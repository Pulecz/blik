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
        // T-459: a picture that cannot open has no facts to show; its box says why
        if self.open_failure() {
            return;
        }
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
                InfoField::Size => meta.as_ref().map(|m| blik_core::units::bytes(m.len())),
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
