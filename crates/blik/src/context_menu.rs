//! The right-click menus (T-507; D-426, DESIGN 45.2). On a picture and on a single video under blik's
//! strip: a right click where that button has no other work, ctrl + right click everywhere; in the grid
//! ctrl + right click, since a right click marks there. Its rows are blik-core's registry's
//! (`chrome::context_items`), drawn and run as the menu bar's. The folder tree's menu has the same look,
//! the nine targets as rows of its own.

use std::path::Path;

use blik_core::chrome::{self, Item};
use blik_core::input::{Command, Mode, MouseButton};
use blik_core::ItemId;
use eframe::egui;

use crate::{style, App};

/// An open menu: what it opened on, and where.
pub(crate) struct ContextMenu {
    at: egui::Pos2,
    /// The picture its rows act on: the menu closes when another one comes up (a slideshow's step, a
    /// video's end), so a row never acts on a picture the user did not click.
    of: Option<ItemId>,
    grid: bool,
    /// The mode it opened in: the rows show that one's keys.
    mode: Mode,
    opening: bool,
    said: String,
}

/// What a row asks for.
enum Pick {
    Run(Command),
    /// Move (false) or copy (true) into a folder picked in the file picker.
    Folder(bool),
}

/// A row of the tree's menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TreePick {
    Open,
    OpenAll,
    Toggle,
    Target(u8),
    NewFolder,
}

/// Each row's words, place and state as drawn, for `--verbose` (the look test clicks them).
pub(crate) type Rows = Vec<(String, egui::Rect, bool)>;

/// ctrl at the last right press among one frame's events: the click comes at the release, when ctrl may be
/// up again (as a shift click's, D-355).
pub(crate) fn right_press_ctrl(events: &[egui::Event]) -> Option<bool> {
    events.iter().rev().find_map(|e| match e {
        egui::Event::PointerButton {
            button: egui::PointerButton::Secondary,
            pressed: true,
            modifiers,
            ..
        } => Some(modifiers.ctrl || modifiers.mac_cmd),
        _ => None,
    })
}

/// "Move to", or whose move it is when marked pictures go instead of the one under the pointer.
fn whose(verb: &str, rest: &str, marked: Option<usize>) -> String {
    match marked {
        Some(n) => format!("{verb} the {n} marked {rest}"),
        None => format!("{verb} {rest}"),
    }
}

fn last_part(dir: &Path) -> String {
    dir.file_name().map_or_else(
        || dir.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

pub(crate) fn log_rows(what: &str, menu: egui::Rect, rows: &Rows, ppp: f32, said: &mut String) {
    let px = |r: egui::Rect| {
        format!(
            "{},{},{},{}",
            (r.min.x * ppp).round(),
            (r.min.y * ppp).round(),
            (r.width() * ppp).round(),
            (r.height() * ppp).round()
        )
    };
    let each: Vec<String> = rows
        .iter()
        .map(|(t, r, on)| format!("{t} at {}{}", px(*r), if *on { "" } else { " off" }))
        .collect();
    let line = format!("{what} at {}: {}", px(menu), each.join("; "));
    if *said != line {
        println!("blik: {line}");
        *said = line;
    }
}

impl App {
    /// Whether this right click is the menu's: always with ctrl, without it where `free` says that the
    /// button has no other work.
    pub(crate) fn right_opens_menu(&mut self, ctx: &egui::Context, free: bool) -> bool {
        if let Some(ctrl) = ctx.input(|i| right_press_ctrl(&i.events)) {
            self.right_ctrl = ctrl;
        }
        free || self.right_ctrl || ctx.input(|i| i.modifiers.ctrl || i.modifiers.mac_cmd)
    }

    /// Whether a right click on a picture has no work of its own.
    pub(crate) fn right_is_free(&self) -> bool {
        let profile = self.keymap.profile();
        blik_core::input::picture_click(profile, self.mouse_click_navigates, MouseButton::Right)
            .is_none()
    }

    /// The menu for the current picture, its corner at `at`.
    pub(crate) fn open_context_menu(&mut self, at: egui::Pos2, ctx: &egui::Context) {
        if self.playlist.is_empty() {
            return;
        }
        self.context_menu = Some(ContextMenu {
            at,
            of: self.playlist.current_id(),
            grid: self.mode == Mode::Grid,
            mode: self.key_mode(),
            opening: true,
            said: String::new(),
        });
        ctx.request_repaint();
    }

    /// The open menu each frame; a click outside, Esc or a row closes it.
    pub(crate) fn show_context_menu(&mut self, ctx: &egui::Context) {
        let Some(mut m) = self.context_menu.take() else {
            return;
        };
        let id = self.ui_id("context_menu");
        if self.playlist.current_id() != m.of {
            egui::Popup::close_id(ctx, id);
            if self.verbose {
                println!("blik: menu closed: another picture");
            }
            return;
        }
        let path = self.playlist.current().and_then(|it| it.source.path());
        let video = cfg!(feature = "video") && path.is_some_and(blik_core::scan::is_video);
        let items = chrome::context_items(m.grid, video);
        let mut rows = Rows::new();
        let mut pick = None;
        let set = std::mem::take(&mut m.opening).then_some(egui::SetOpenCommand::Bool(true));
        let shown = egui::Popup::new(id, ctx.clone(), m.at, egui::LayerId::background())
            .kind(egui::PopupKind::Menu)
            .layout(egui::Layout::top_down_justified(egui::Align::Min))
            .style(egui::containers::menu::menu_style)
            .open_memory(set)
            .show(|ui| self.context_rows(ui, &items, &m, &mut rows, &mut pick));
        if let Some(r) = &shown {
            if self.verbose && set.is_none() {
                let ppp = ctx.pixels_per_point();
                log_rows("menu", r.response.rect, &rows, ppp, &mut m.said);
            }
        }
        if egui::Popup::is_id_open(ctx, id) {
            self.context_menu = Some(m);
        } else if self.verbose {
            println!("blik: menu closed");
        }
        match pick {
            Some(Pick::Run(cmd)) => {
                if self.verbose {
                    println!("blik: menu picked {}", cmd.name());
                }
                self.execute(cmd, ctx);
            }
            Some(Pick::Folder(copy)) => self.open_send_dialog(copy, ctx),
            None => {}
        }
    }

    fn context_rows(
        &self,
        ui: &mut egui::Ui,
        items: &[Item],
        m: &ContextMenu,
        rows: &mut Rows,
        pick: &mut Option<Pick>,
    ) {
        let ids = self.cull_ids();
        let marked = (ids.first().copied() != m.of || ids.len() > 1).then_some(ids.len());
        let mut subs: Vec<&str> = Vec::new();
        for item in items {
            match item {
                Item::Separator => {
                    ui.separator();
                }
                Item::Cmd(None, cmd) => {
                    let words = match cmd {
                        Command::ToggleGrid => "Open".to_string(),
                        Command::MarkToggle => {
                            let on = m.of.is_some_and(|id| self.playlist.is_marked(id));
                            if on { "Unmark" } else { "Mark" }.to_string()
                        }
                        Command::Trash => whose("Move", "to the trash", marked),
                        c => c.label(),
                    };
                    self.context_row(ui, *cmd, words, m, rows, pick);
                }
                Item::Cmd(Some(sub), _) => {
                    if subs.contains(sub) {
                        continue;
                    }
                    subs.push(sub);
                    let copy = *sub == chrome::COPY_TO;
                    let sends = copy || *sub == chrome::MOVE_TO;
                    let words = match (copy, sends) {
                        (true, _) => whose("Copy", "to", marked),
                        (_, true) => whose("Move", "to", marked),
                        _ => (*sub).to_string(),
                    };
                    let mut inner = Rows::new();
                    let r = ui.menu_button(words.as_str(), |ui| {
                        for i in items {
                            let Item::Cmd(Some(s), cmd) = i else { continue };
                            // a slot without a folder is no row here: `Choose a folder...` stands for it
                            if s == sub && (!sends || self.entry_refused(*cmd).is_none()) {
                                let words = match self.entry_label(*cmd).split_once(": ") {
                                    Some((n, name)) => format!("{n}  {name}"),
                                    None => cmd.label(),
                                };
                                self.context_row(ui, *cmd, words, m, &mut inner, pick);
                            }
                        }
                        if sends {
                            if !inner.is_empty() {
                                ui.separator();
                            }
                            let r = ui.button("Choose a folder...");
                            inner.push(("Choose a folder...".to_string(), r.rect, true));
                            if r.clicked() {
                                *pick = Some(Pick::Folder(copy));
                                ui.close();
                            }
                        }
                    });
                    rows.push((words, r.response.rect, true));
                    rows.append(&mut inner);
                }
            }
        }
    }

    /// One command's row; greyed with its reason on hover where `execute` would refuse it.
    fn context_row(
        &self,
        ui: &mut egui::Ui,
        cmd: Command,
        words: String,
        m: &ContextMenu,
        rows: &mut Rows,
        pick: &mut Option<Pick>,
    ) {
        let refused = self.refusal(cmd);
        // a target's row starts with its digit: the same digit as its key would only say it twice
        let key = self.keys.of(m.mode, cmd);
        let twice = words.split_once("  ").is_some_and(|(n, _)| n == key);
        let key = if twice { "" } else { key };
        let button = egui::Button::new(self.inked(cmd, egui::RichText::new(&words)))
            .shortcut_text(key)
            .selected(cmd == Command::ToggleInfo && self.show_info);
        let mut r = ui.add_enabled(refused.is_none(), button);
        if let Some(why) = &refused {
            r = r.on_disabled_hover_text(why);
        }
        rows.push((words, r.rect, refused.is_none()));
        if r.clicked() {
            *pick = Some(Pick::Run(cmd));
            ui.close();
        }
    }

    /// The rows of a tree folder's menu (`dir`, open in the tree or not). A target's row names the folder
    /// it holds now; the digit is its key on the row too.
    pub(crate) fn tree_menu_rows(
        &self,
        ui: &mut egui::Ui,
        dir: &Path,
        branch: Option<bool>,
    ) -> Option<TreePick> {
        let key = |c: Command| self.keys.of(Mode::Tree, c);
        let mut pick = None;
        let mut rows = Rows::new();
        let mut row = |ui: &mut egui::Ui, words: String, key: &str, on: bool, p: TreePick| {
            let r = ui.add(
                egui::Button::new(words.as_str())
                    .shortcut_text(key)
                    .selected(on),
            );
            rows.push((words, r.rect, true));
            if r.clicked() {
                pick = Some(p);
                ui.close();
            }
            r
        };
        let open_all = "Open with its folders".to_string();
        row(
            ui,
            "Open".into(),
            key(Command::TreeOpen),
            false,
            TreePick::Open,
        );
        let k = key(Command::TreeOpenRecursive);
        row(ui, open_all, k, false, TreePick::OpenAll);
        // a folder without folders has no branch
        if let Some(open) = branch {
            let (words, k) = match open {
                true => ("Collapse", key(Command::TreeCollapse)),
                false => ("Expand", key(Command::TreeExpand)),
            };
            row(ui, words.into(), k, false, TreePick::Toggle);
        }
        ui.separator();
        ui.label(egui::RichText::new("Make it a target").size(style::SMALL));
        for n in 1..=9u8 {
            let held = self.targets[usize::from(n) - 1].as_deref();
            let words = match held {
                Some(h) if h == dir => format!("{n}  this folder"),
                Some(h) => format!("{n}  now {}", last_part(h)),
                None => n.to_string(),
            };
            let r = row(ui, words, "", held == Some(dir), TreePick::Target(n));
            if let Some(h) = held {
                r.on_hover_text(h.display().to_string());
            }
        }
        ui.separator();
        let k = key(Command::TreeNewFolder);
        row(ui, "New folder...".into(), k, false, TreePick::NewFolder);
        self.say_rows(ui, "tree menu", &rows);
        pick
    }

    /// `rows` of the menu `ui` draws, for `--verbose`, once per opening and change.
    pub(crate) fn say_rows(&self, ui: &egui::Ui, what: &str, rows: &Rows) {
        if self.verbose {
            let id = ui.scope_id().with("said");
            let pass = ui.ctx().cumulative_pass_nr();
            let last: Option<(u64, String)> = ui.data(|d| d.get_temp(id));
            // opened again it says them again
            let mut said = last
                .filter(|(at, _)| at + 1 >= pass)
                .map_or_else(String::new, |(_, said)| said);
            let ppp = ui.ctx().pixels_per_point();
            log_rows(what, ui.min_rect(), rows, ppp, &mut said);
            ui.data_mut(|d| d.insert_temp(id, (pass, said)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, Pos2};

    #[test]
    fn a_ctrl_let_go_before_the_release_still_opens_the_menu() {
        let button = |button, pressed, modifiers| Event::PointerButton {
            pos: Pos2::ZERO,
            button,
            pressed,
            modifiers,
        };
        let right = PointerButton::Secondary;
        let click = [
            button(right, true, Modifiers::CTRL),
            button(right, false, Modifiers::NONE),
        ];
        assert_eq!(right_press_ctrl(&click), Some(true));
        assert_eq!(
            right_press_ctrl(&click[1..]),
            None,
            "a release says nothing"
        );
        let left = [button(PointerButton::Primary, true, Modifiers::CTRL)];
        assert_eq!(right_press_ctrl(&left), None);
    }

    #[test]
    fn a_row_says_when_it_acts_on_the_marked_ones() {
        assert_eq!(whose("Move", "to", None), "Move to");
        assert_eq!(whose("Move", "to", Some(3)), "Move the 3 marked to");
        assert_eq!(
            whose("Move", "to the trash", Some(1)),
            "Move the 1 marked to the trash"
        );
    }
}
