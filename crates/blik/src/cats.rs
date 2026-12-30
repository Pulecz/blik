//! blik's icon on its window and in the first start's question (T-589): three cats, and the first one winks at a click.

use std::time::{Duration, Instant};

use blik_core::icon::Icon;
use eframe::egui;

use crate::{style, App};

/// How big a cat is in the question, how wide its cell, and how long the wink takes.
const CAT: f32 = 72.0;
const CELL: egui::Vec2 = egui::vec2(120.0, CAT + 34.0);
const WINK: Duration = Duration::from_millis(350);

/// The cats of the first start's question.
#[derive(Default)]
pub(crate) struct Cats {
    /// The question has them: a pick has an effect here.
    pub(crate) ask: bool,
    /// The one that is picked in the question, written with the answer.
    pub(crate) pick: Icon,
    pictures: Vec<egui::TextureHandle>,
    winks_until: Option<Instant>,
}

/// The picture of `icon` for a window, 128 pixels (`scripts/icons.sh` makes it from `pkg/icons`). A Wayland desktop takes
/// the menu entry's instead. Without one eframe shows its own.
pub(crate) fn picture(icon: Icon) -> egui::IconData {
    let png: &[u8] = match icon {
        Icon::BothEyes => include_bytes!("../assets/blik-128.png"),
        Icon::Wink => include_bytes!("../assets/blik-wink-128.png"),
        Icon::OneEye => include_bytes!("../assets/blik-one-eye-128.png"),
    };
    eframe::icon_data::from_png_bytes(png).unwrap_or_default()
}

impl App {
    /// View > Icon: the icon for good, on this window at once.
    pub(crate) fn pick_icon(&mut self, icon: Icon, ctx: &egui::Context) {
        match self.keep_icon(icon, ctx) {
            Ok(said) => self.status = Some(said),
            Err(e) => self.alert(format!("icon: {} for this window only: {e}", icon.says())),
        }
    }

    /// Puts `icon` on the window and writes it down; the words say where.
    pub(crate) fn keep_icon(&mut self, icon: Icon, ctx: &egui::Context) -> Result<String, String> {
        self.icon = icon;
        let data = std::sync::Arc::new(picture(icon));
        ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(data)));
        let file = blik_core::icon::pick(icon);
        if self.verbose {
            match &file {
                Ok(Some(f)) => println!("blik: icon {} written to {}", icon.name(), f.display()),
                Ok(None) => println!("blik: icon {}, the package's own entry", icon.name()),
                Err(e) => println!("blik: icon {} not written: {e}", icon.name()),
            }
        }
        let says = icon.says();
        Ok(match file? {
            Some(f) if cfg!(any(windows, target_os = "macos")) => {
                format!("icon: {says} - saved in {}", f.display())
            }
            Some(f) => format!(
                "icon: {says} - saved in {}; some desktops show it after the next login",
                f.display()
            ),
            None => format!("icon: {says}, the default"),
        })
    }

    /// The second half of the first start's question: the three cats beside each other. Says which was clicked, and where
    /// they stand.
    pub(crate) fn cats_row(&mut self, ui: &mut egui::Ui) -> (Option<Icon>, Vec<egui::Rect>) {
        if self.cats.pictures.is_empty() {
            for icon in Icon::ALL {
                let p = picture(icon);
                let size = [p.width as usize, p.height as usize];
                let image = egui::ColorImage::from_rgba_unmultiplied(size, &p.rgba);
                let how = egui::TextureOptions::LINEAR;
                self.cats
                    .pictures
                    .push(ui.ctx().load_texture(icon.name(), image, how));
            }
        }
        let left = self
            .cats
            .winks_until
            .map(|t| t.saturating_duration_since(Instant::now()));
        let winks = left.is_some_and(|t| !t.is_zero());
        if let Some(left) = left.filter(|_| winks) {
            ui.ctx().request_repaint_after(left);
        }
        let mut clicked = None;
        let mut rects = Vec::new();
        ui.horizontal(|ui| {
            for (i, icon) in Icon::ALL.into_iter().enumerate() {
                let (rect, resp) = ui.allocate_exact_size(CELL, egui::Sense::click());
                let picked = self.cats.pick == icon;
                let states = self.palette.states(self.palette.panel_background);
                // the cats have a dark rim: each stands on a ground of its own
                let fill = match (picked, resp.hovered()) {
                    (true, _) => states.selected,
                    (_, true) => states.hover,
                    _ => states.rest,
                };
                ui.painter().rect_filled(rect, 6.0, crate::color(fill));
                let shown = if winks && icon == Icon::BothEyes {
                    Icon::Wink
                } else {
                    icon
                };
                let top = egui::pos2(rect.center().x, rect.top() + 6.0 + CAT / 2.0);
                let at = egui::Rect::from_center_size(top, egui::Vec2::splat(CAT));
                let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
                let cat = &self.cats.pictures[shown as usize];
                ui.painter().image(cat.id(), at, uv, egui::Color32::WHITE);
                ui.painter().text(
                    egui::pos2(rect.center().x, rect.bottom() - 13.0),
                    egui::Align2::CENTER_CENTER,
                    format!("{}  {}", i + 5, blik_core::names::capital(icon.says())),
                    style::prop(style::BODY),
                    style::text(&self.palette),
                );
                if resp.clicked() {
                    clicked = Some(icon);
                }
                rects.push(rect);
            }
        });
        if clicked == Some(Icon::BothEyes) {
            self.cats.winks_until = Some(Instant::now() + WINK);
            ui.ctx().request_repaint();
            if self.verbose {
                println!("blik: first-run: the cat winks");
            }
        }
        (clicked, rects)
    }

    /// 5-7 or a click in the first start's question: that cat is picked, nothing is written yet.
    pub(crate) fn preview_icon(&mut self, icon: Icon) {
        self.cats.pick = icon;
        if self.verbose {
            println!("blik: first-run: showing icon {}", icon.name());
        }
    }
}
