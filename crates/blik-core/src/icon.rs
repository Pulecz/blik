//! Which of the three cats is blik's icon (T-540, T-589).
//!
//! A Linux desktop takes the icon from the menu entry, for the menu and for the window. So the pick is an entry of the
//! user's own, `<data home>/applications/blik.desktop`, which goes before the package's, and nothing else holds it. A copy
//! that blik made says so in its first line; it is made anew when the package's entry has changed, and it goes when the
//! first cat is picked again. In an entry the user wrote only the line with the icon changes. The folder's list of who
//! opens what is made anew each time: GTK's programs leave blik out of "Open with" otherwise, since the entry hides the
//! package's and they look its kinds of files up in the list beside it. On Windows and macOS the pick is a
//! file beside the other things blik remembers, and the window takes it.

use std::path::{Path, PathBuf};

/// Whether the pick is a file of blik's own: there are no menu entries to hold it.
const IN_A_FILE: bool = cfg!(any(windows, target_os = "macos"));

/// One of the three cats.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Icon {
    #[default]
    BothEyes,
    Wink,
    OneEye,
}

/// The first line of an entry that blik wrote.
const OURS: &str = "# blik wrote this for the icon you picked (View, Icon) and renews it when the package's changes";

impl Icon {
    pub const ALL: [Icon; 3] = [Icon::BothEyes, Icon::Wink, Icon::OneEye];

    /// Its name in the icon theme, and of its file.
    pub fn name(self) -> &'static str {
        match self {
            Icon::BothEyes => "blik",
            Icon::Wink => "blik-wink",
            Icon::OneEye => "blik-one-eye",
        }
    }

    /// What it is.
    pub fn says(self) -> &'static str {
        match self {
            Icon::BothEyes => "both eyes",
            Icon::Wink => "a wink",
            Icon::OneEye => "one eye",
        }
    }

    fn from_name(name: &str) -> Option<Icon> {
        Icon::ALL.into_iter().find(|i| i.name() == name.trim())
    }
}

/// Where the pick is kept, and the package's menu entry it is made from.
struct Places {
    own: PathBuf,
    package: Option<PathBuf>,
    /// Makes the list of who opens what in a folder of entries.
    index: fn(&Path) -> Result<(), String>,
}

impl Places {
    fn here() -> Option<Places> {
        if IN_A_FILE {
            let own = crate::config::state_dir()?.join("icon");
            return Some(Places {
                own,
                package: None,
                index,
            });
        }
        let mut entries = crate::open_with::application_dirs()
            .into_iter()
            .map(|d| d.join("blik.desktop"));
        let own = entries.next()?;
        let package = entries.find(|p| p.is_file());
        Some(Places {
            own,
            package,
            index,
        })
    }

    /// Writes the entry `new` and has the list made; without the list the entry is as it was, `old`.
    fn put(&self, old: Option<&str>, new: &str) -> Result<(), String> {
        // a link stays one: what it leads to is written
        let file = std::fs::canonicalize(&self.own).unwrap_or_else(|_| self.own.clone());
        crate::os::replace_private(&file, new)?;
        self.list().inspect_err(|_| {
            let back = match old {
                Some(old) => crate::os::replace_private(&file, old),
                None => std::fs::remove_file(&file).map_err(|e| e.to_string()),
            };
            if let Err(e) = back {
                eprintln!("blik: the menu entry {} stays: {e}", file.display());
            }
        })
    }

    fn list(&self) -> Result<(), String> {
        self.own.parent().map_or(Ok(()), self.index)
    }
}

fn index(dir: &Path) -> Result<(), String> {
    const TOOL: &str = "update-desktop-database";
    let mut tool = std::process::Command::new(TOOL);
    let out = tool.arg(dir).stdin(std::process::Stdio::null()).output();
    let out = out.map_err(|e| format!("{TOOL} (package desktop-file-utils): {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&out.stderr);
    let line = said.lines().next().unwrap_or_default();
    Err(format!("{TOOL}: {}, {line}", out.status))
}

/// The icon that is picked. An entry that blik made is brought up to the package's on the way.
pub fn picked() -> Icon {
    let Some(p) = Places::here() else {
        return Icon::default();
    };
    match IN_A_FILE {
        true => crate::os::read_text(&p.own)
            .ok()
            .and_then(|t| Icon::from_name(&t))
            .unwrap_or_default(),
        false => picked_at(&p),
    }
}

/// Whether a pick has an effect here: on Linux it needs a menu entry, which a blik that was only unpacked has not.
pub fn can_pick() -> bool {
    IN_A_FILE || Places::here().is_some_and(|p| p.package.is_some() || p.own.is_file())
}

/// Picks `icon` for good. Says which file holds it now, `None` where none is needed.
pub fn pick(icon: Icon) -> Result<Option<PathBuf>, String> {
    let p = Places::here().ok_or("no folder for it (is HOME set?)")?;
    if IN_A_FILE {
        crate::os::replace_private(&p.own, icon.name())?;
        return Ok(Some(p.own));
    }
    pick_at(&p, icon)
}

fn picked_at(p: &Places) -> Icon {
    let Ok(text) = crate::os::read_text(&p.own) else {
        return Icon::default();
    };
    let icon = icon_of(&text).and_then(Icon::from_name).unwrap_or_default();
    if text.starts_with(OURS) {
        let package = p
            .package
            .as_deref()
            .and_then(|f| crate::os::read_text(f).ok());
        let new = package.and_then(|t| ours(&t, icon));
        if let Some(new) = new.filter(|new| *new != text) {
            if let Err(e) = p.put(Some(&text), &new) {
                eprintln!("blik: the menu entry is the old one: {e}");
            }
        }
    }
    icon
}

fn pick_at(p: &Places, icon: Icon) -> Result<Option<PathBuf>, String> {
    let said = |e: std::io::Error, f: &Path| format!("{}: {e}", f.display());
    let own = match crate::os::read_text(&p.own) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(said(e, &p.own)),
    };
    let new = match &own {
        // the user's own entry: its icon and nothing else
        Some(text) if !text.starts_with(OURS) => with_icon(text, icon),
        own if icon == Icon::default() => {
            if own.is_some() {
                std::fs::remove_file(&p.own).map_err(|e| said(e, &p.own))?;
                p.list()?;
            }
            return Ok(None);
        }
        _ => {
            let package = p.package.as_deref();
            let package = package.ok_or("blik has no menu entry here; its package brings one")?;
            let text = crate::os::read_text(package).map_err(|e| said(e, package))?;
            ours(&text, icon)
        }
    };
    let new = new.ok_or("the menu entry has no line with an icon")?;
    p.put(own.as_deref(), &new)?;
    Ok(Some(p.own.clone()))
}

/// blik's copy of the package's entry.
fn ours(package: &str, icon: Icon) -> Option<String> {
    with_icon(package, icon).map(|t| format!("{OURS}\n{t}"))
}

/// Where the entry names its icon: in its own group, not in one of an action below it.
fn icon_line(text: &str) -> Option<usize> {
    let mut group = "";
    text.lines().position(|line| {
        if line.starts_with('[') {
            group = line.trim_end();
        }
        let key = line.split_once('=').map(|(k, _)| k.trim());
        group == "[Desktop Entry]" && key == Some("Icon")
    })
}

fn icon_of(text: &str) -> Option<&str> {
    let line = text.lines().nth(icon_line(text)?)?;
    line.split_once('=').map(|(_, v)| v.trim())
}

fn with_icon(text: &str, icon: Icon) -> Option<String> {
    let at = icon_line(text)?;
    let lines = text.lines().enumerate().map(|(i, line)| match i == at {
        true => format!("Icon={}\n", icon.name()),
        false => format!("{line}\n"),
    });
    Some(lines.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACKAGE: &str = include_str!("../../../pkg/blik.desktop");

    fn places(area: &str) -> (crate::testutil::Scratch, Places) {
        let dir = crate::testutil::Scratch::new("icon", area);
        let package = dir.join("usr.desktop");
        std::fs::write(&package, PACKAGE).unwrap();
        let own = dir.join("home/applications/blik.desktop");
        let p = Places {
            own,
            package: Some(package),
            index: |dir| {
                let entry = std::fs::read(dir.join("blik.desktop")).unwrap_or_default();
                std::fs::write(dir.join("listed"), entry).map_err(|e| e.to_string())
            },
        };
        (dir, p)
    }

    fn listed(p: &Places) -> String {
        std::fs::read_to_string(p.own.with_file_name("listed")).unwrap()
    }

    #[test]
    fn a_pick_is_an_entry_of_the_users_own_and_the_first_cat_needs_none() {
        let (_dir, p) = places("pick");
        assert_eq!(picked_at(&p), Icon::BothEyes);
        assert_eq!(pick_at(&p, Icon::BothEyes), Ok(None));
        assert!(
            !p.own.exists(),
            "nothing written for the icon that is there"
        );
        assert_eq!(pick_at(&p, Icon::Wink), Ok(Some(p.own.clone())));
        assert_eq!(picked_at(&p), Icon::Wink);
        let text = std::fs::read_to_string(&p.own).unwrap();
        assert_eq!(text.lines().count(), PACKAGE.lines().count() + 1);
        assert!(text.contains("\nIcon=blik-wink\n") && text.contains("\nExec=blik %F\n"));
        assert_eq!(listed(&p), text, "the list is made after the entry");
        assert_eq!(pick_at(&p, Icon::OneEye), Ok(Some(p.own.clone())));
        assert_eq!(picked_at(&p), Icon::OneEye);
        assert_eq!(pick_at(&p, Icon::BothEyes), Ok(None));
        assert!(!p.own.exists(), "blik's own copy goes");
        assert_eq!(listed(&p), "", "and out of the list");
    }

    #[test]
    fn without_the_list_the_entry_is_as_it_was() {
        let (_dir, mut p) = places("unlisted");
        p.index = |_| Err("no such tool".into());
        assert_eq!(pick_at(&p, Icon::Wink), Err("no such tool".into()));
        assert!(!p.own.exists(), "blik would be missing in Open with");
        let mine = "[Desktop Entry]\nIcon=other\n";
        std::fs::write(&p.own, mine).unwrap();
        assert!(pick_at(&p, Icon::Wink).is_err());
        assert_eq!(std::fs::read_to_string(&p.own).unwrap(), mine);
    }

    #[test]
    fn a_copy_follows_the_package_and_an_entry_the_user_wrote_keeps_its_lines() {
        let (_dir, p) = places("follow");
        pick_at(&p, Icon::Wink).unwrap();
        let newer = PACKAGE.replace("MimeType=", "MimeType=image/new;");
        std::fs::write(p.package.as_ref().unwrap(), &newer).unwrap();
        assert_eq!(picked_at(&p), Icon::Wink);
        let text = std::fs::read_to_string(&p.own).unwrap();
        assert!(text.contains("MimeType=image/new;") && text.contains("Icon=blik-wink"));
        assert_eq!(listed(&p), text);

        let mine = "[Desktop Entry]\nName=Mine\nIcon = other\nExec=blik --x\n\n[Desktop Action a]\nIcon=a\n";
        std::fs::write(&p.own, mine).unwrap();
        assert_eq!(picked_at(&p), Icon::BothEyes, "an icon that is no cat");
        assert_eq!(std::fs::read_to_string(&p.own).unwrap(), mine);
        for (icon, line) in [
            (Icon::OneEye, "Icon=blik-one-eye"),
            (Icon::BothEyes, "Icon=blik"),
        ] {
            pick_at(&p, icon).unwrap();
            let want = mine.replace("Icon = other", line);
            assert_eq!(std::fs::read_to_string(&p.own).unwrap(), want);
        }
    }

    #[test]
    fn without_a_menu_entry_the_pick_says_so() {
        let (_dir, mut p) = places("none");
        p.package = None;
        assert!(pick_at(&p, Icon::Wink)
            .unwrap_err()
            .contains("no menu entry"));
        assert!(!p.own.exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_entry_stays_a_link() {
        let (dir, p) = places("link");
        let kept = dir.join("kept.desktop");
        std::fs::write(&kept, PACKAGE).unwrap();
        std::fs::create_dir_all(p.own.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&kept, &p.own).unwrap();
        pick_at(&p, Icon::Wink).unwrap();
        assert!(p.own.is_symlink());
        assert!(std::fs::read_to_string(&kept)
            .unwrap()
            .contains("Icon=blik-wink"));
    }
}
