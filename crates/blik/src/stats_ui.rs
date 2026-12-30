//! The stats plate (T-339, DESIGN 36.3 item 4, D-348): `blik stats`'s report for the marked files,
//! else the list, read on a worker thread (header and EXIF reads, D-107) and shown in a box at its
//! full size from its first frame (T-321), scrolled by the wheel; Esc closes it. The report is the
//! CLI's own text (`stats::Stats::render`): counts and spreads, no file names.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Instant;

use eframe::egui;

use blik_core::stats;

use crate::{style, App};

/// The plate while it is wanted.
pub(crate) enum StatsPlate {
    /// The files are read on the worker.
    Reading {
        files: usize,
        marked: bool,
        started: Instant,
        rx: mpsc::Receiver<String>,
    },
    /// The report is up.
    Shown {
        heading: String,
        report: String,
        /// `--verbose`: the box's frames said so far (T-321's size check).
        frames: u32,
    },
}

impl App {
    /// `stats_report`: read the marked files, else the list, on a worker; the plate when done.
    pub(crate) fn open_stats(&mut self, ctx: &egui::Context) {
        if matches!(self.stats_plate, Some(StatsPlate::Reading { .. })) {
            self.alert("statistics: still reading the files".to_string());
            return;
        }
        let marked = self.playlist.marked_count() > 0;
        let paths: Vec<PathBuf> = self
            .playlist
            .items()
            .iter()
            .filter(|it| !marked || self.playlist.is_marked(it.id))
            .filter_map(|it| it.source.path().map(PathBuf::from))
            .collect();
        if paths.is_empty() {
            self.alert("statistics: nothing to read (only files on disk)".to_string());
            return;
        }
        let files = paths.len();
        let (tx, rx) = mpsc::channel();
        let wake = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("blik-stats".into())
            .spawn(move || {
                let report = stats::gather(&paths).render();
                if tx.send(report).is_ok() {
                    wake.request_repaint();
                }
            });
        if let Err(e) = spawned {
            self.alert(format!("statistics: cannot start: {e}"));
            return;
        }
        self.status = Some(format!("statistics: reading {files} files"));
        if self.verbose {
            println!(
                "blik: stats reading {files} files ({})",
                if marked { "the marked" } else { "the list" }
            );
        }
        self.stats_plate = Some(StatsPlate::Reading {
            files,
            marked,
            started: Instant::now(),
            rx,
        });
    }

    /// Whether the report's box is up: it owns the keyboard then (Esc closes it).
    pub(crate) fn stats_shown(&self) -> bool {
        matches!(self.stats_plate, Some(StatsPlate::Shown { .. }))
    }

    /// Esc on the report's box.
    pub(crate) fn close_stats(&mut self) {
        self.stats_plate = None;
        if self.verbose {
            println!("blik: stats closed");
        }
    }

    /// Each frame: the worker's report when it came, then the box while it is up.
    pub(crate) fn show_stats(&mut self, ctx: &egui::Context) {
        if let Some(StatsPlate::Reading {
            files,
            marked,
            started,
            rx,
        }) = &self.stats_plate
        {
            match rx.try_recv() {
                Ok(report) => {
                    if self.verbose {
                        println!(
                            "blik: stats report of {files} files in {} ms, {} lines",
                            started.elapsed().as_millis(),
                            report.lines().count()
                        );
                        for line in report.lines() {
                            println!("blik: stats | {line}");
                        }
                    }
                    self.status = None;
                    self.stats_plate = Some(StatsPlate::Shown {
                        heading: stats::plate_heading(*files, *marked),
                        report,
                        frames: 0,
                    });
                }
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.stats_plate = None;
                    self.alert("statistics: reading stopped (its thread ended)".to_string());
                    return;
                }
            }
        }
        let id = self.ui_id("stats_plate");
        let verbose = self.verbose;
        let Some(StatsPlate::Shown {
            heading,
            report,
            frames,
        }) = self.stats_plate.as_mut()
        else {
            return;
        };
        let width = (ctx.content_rect().width() * 0.8).min(720.0);
        let list_h = ctx.content_rect().height() * 0.6;
        let lines: Vec<&str> = report.lines().collect();
        let mut sizing = false;
        let modal = style::modal(ctx, id, |ui| {
            sizing = ui.is_sizing_pass();
            ui.set_width(width);
            ui.heading(heading.as_str());
            ui.style_mut().spacing.scroll = egui::style::ScrollStyle::thin();
            let row_h = ui.text_style_height(&egui::TextStyle::Monospace);
            egui::ScrollArea::vertical()
                .max_height(list_h)
                .min_scrolled_height(list_h)
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .show_rows(ui, row_h, lines.len(), |ui, seen| {
                    // only the lines in view: a folder of made-up cameras has one each (T-566)
                    for line in &lines[seen] {
                        let words = egui::RichText::new(*line).monospace();
                        ui.add(egui::Label::new(words).truncate());
                    }
                });
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("Esc closes. The same report as blik stats FILES.")
                    .color(ui.visuals().weak_text_color()),
            );
        });
        if verbose && !sizing && !ctx.will_discard() && *frames < 12 {
            let ppp = ctx.pixels_per_point();
            let r = modal.response.rect;
            *frames += 1;
            println!(
                "blik: stats frame {} {}x{} at {},{}",
                frames,
                (r.width() * ppp).round(),
                (r.height() * ppp).round(),
                (r.min.x * ppp).round(),
                (r.min.y * ppp).round()
            );
        }
        if modal.should_close() {
            self.close_stats();
        }
    }
}
