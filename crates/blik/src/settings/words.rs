//! What the buttons, fields and headings of the settings window are called. Each word is a line of docs/names.md (D-526), so
//! that a thing has one name, and one that other programs give it.

macro_rules! words {
    ($($name:ident = $word:literal;)+) => {
        $(pub(super) const $name: &str = $word;)+
        #[cfg(test)]
        const ALL: &[&str] = &[$($word),+];
    };
}

words! {
    // the window
    DEFAULT = "Default";
    NONE = "None";
    CUSTOM = "custom";
    MODIFIED_ONLY = "Modified only";
    RESTART = "Restart required";
    SEARCH = "Search settings";
    SEARCH_KEYS = "Search shortcuts";
    RESET_PAGE = "Reset page";
    RESET_FOUND = "Reset search results";
    RESET_ALL = "Reset all";
    OPEN_FILE = "Open config file";
    // folders
    BROWSE = "Browse...";
    // programs
    ADD_PROGRAM = "Add program...";
    OTHER_PROGRAM = "Other program...";
    NEW_PROGRAM = "New program";
    NAME = "Name";
    COMMAND = "Command";
    OPENS = "Opens";
    ORIGINAL = "Original file";
    COPY = "Copy";
    PNG_COPY = "PNG copy";
    MOVE_UP = "Move up";
    MOVE_DOWN = "Move down";
    REMOVE = "Remove";
    // keys
    SHORTCUTS_IN = "Shortcuts in";
    PRESS_KEY = "Press the new key";
    ESC_CANCELS = "Esc cancels";
    GO_TO = "Go to it";
    CHANGE = "Change";
    REASSIGN = "Reassign";
    OTHER_KEY = "Other key";
    // colours
    HUE = "Hue";
    SATURATION = "Saturation";
    LIGHTNESS = "Lightness";
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lines of docs/names.md under the heading `of`, as `| a | b |` begins.
    fn table(of: &str) -> Vec<&'static str> {
        let text = include_str!("../../../../docs/names.md");
        let part = text.split("\n## ").find(|p| p.starts_with(of));
        let lines = part.unwrap_or_else(|| panic!("no part {of}")).lines();
        lines
            .filter(|l| l.starts_with("| ") && !l.contains("| Called so by |"))
            .collect()
    }

    #[test]
    fn every_button_has_its_name_from_the_table() {
        let rows = table("Buttons and fields of the settings window");
        for word in ALL {
            assert!(
                rows.iter().any(|r| r.starts_with(&format!("| {word} |"))),
                "{word}"
            );
        }
        assert_eq!(rows.len(), ALL.len(), "docs/names.md has a button more");
    }

    #[test]
    fn every_colour_has_its_name_from_the_table() {
        let rows = table("Custom colours");
        let all: Vec<_> = super::super::editor::colour_names().collect();
        for (key, name) in &all {
            let line = format!("| `colors.{key}` | {name} |");
            assert!(rows.iter().any(|r| r.starts_with(&line)), "{line}");
        }
        assert_eq!(rows.len(), all.len(), "docs/names.md has a colour more");
    }
}
