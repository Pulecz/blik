//! A config that rule 32 refuses (T-355, D-340): the start stops, naming the file, the line and the
//! key. The command-line commands and the selftests print the lines on stderr and exit 2. A window
//! start prints them too and shows them in a small window of its own, since a start from a launcher
//! has no terminal to read; q, Esc or the close button ends it, and blik exits 2.

use eframe::egui;

use blik_core::config::{LoadedConfig, Palette};

use crate::style;

/// The exit status of a refused config.
pub(crate) const EXIT: i32 = 2;

/// The report on stderr, each line under blik's name; the exit status, or None when the config holds
/// no error.
pub(crate) fn refused(loaded: &LoadedConfig) -> Option<i32> {
    let report = loaded.stop_report()?;
    for line in report.lines() {
        if line.starts_with("blik: ") {
            eprintln!("{line}");
        } else {
            eprintln!("blik: {line}");
        }
    }
    Some(EXIT)
}

/// A window start's stop: the report on stderr, then the window until it is closed; then exit 2.
/// Returns only when the config holds no error.
pub(crate) fn stop_in_window(loaded: &LoadedConfig, verbose: bool) {
    let Some(code) = refused(loaded) else {
        return;
    };
    let lines = loaded.errors.clone();
    let file = loaded
        .path
        .as_ref()
        .map_or("the config file".to_string(), |p| p.display().to_string());
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([960.0, 120.0 + 22.0 * lines.len().min(20) as f32])
            .with_app_id("blik")
            .with_title("blik: the config stops the start")
            .with_icon(crate::cats::picture(blik_core::icon::picked())),
        // the build's own renderer: the file that names one is the file refused
        renderer: if cfg!(feature = "video") {
            eframe::Renderer::Glow
        } else {
            eframe::Renderer::Wgpu
        },
        ..Default::default()
    };
    let run = eframe::run_native(
        "blik",
        options,
        Box::new(move |_cc| {
            Ok(Box::new(Refused {
                lines,
                file,
                verbose,
                said: false,
            }))
        }),
    );
    if let Err(e) = run {
        eprintln!("blik: the window showing the config's errors did not open: {e}");
    }
    std::process::exit(code);
}

struct Refused {
    lines: Vec<String>,
    file: String,
    verbose: bool,
    said: bool,
}

impl eframe::App for Refused {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !self.said {
            self.said = true;
            if self.verbose {
                println!("blik: config refused, {} error(s) shown", self.lines.len());
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Q) || i.key_pressed(egui::Key::Escape)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let p = Palette::default();
        egui::Frame::new()
            .fill(style::color(p.background))
            .inner_margin(16.0)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.label(
                    egui::RichText::new("blik did not start: its config file has errors")
                        .font(style::prop(style::LARGE))
                        .color(style::color(p.alert)),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "Fix these lines in {}, then start blik again.",
                        self.file
                    ))
                    .color(style::text(&p)),
                );
                ui.add_space(8.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for line in &self.lines {
                        ui.label(
                            egui::RichText::new(line)
                                .font(style::mono(style::BODY))
                                .color(style::color(p.alert)),
                        );
                    }
                });
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(
                        "`blik --config /dev/null` starts with the built-in defaults. \
                         q or Esc closes this window.",
                    )
                    .color(style::dim_text(&p)),
                );
            });
    }
}
