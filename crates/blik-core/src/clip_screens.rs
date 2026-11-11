//! Clip screens (T-216, D-291, DESIGN 27): ffmpegger's list of screens, each 2..N clips with a label
//! per clip, the first clip of a screen the reference. blik shows one screen at a time as video tiles
//! and steps through them with PageDown / PageUp; `y` / `=` pick a tile or "no visible difference"
//! (T-219, `pick_line`). Toolkit-agnostic and pure, for the table tests.
//!
//! The file: one clip a line, `PATH<TAB>LABEL` (no tab or an empty label: the file's name), a blank
//! line between screens; a relative path is read from the list's own folder. A screen with one clip,
//! more than the cap or a file that is not there is refused with its line number, before anything
//! opens.

use std::path::Path;

/// The fewest clips a screen holds: a reference and one to compare.
pub const LEAST: usize = 2;

/// One clip of a screen: the file and its label (the reference's without the `REF` prefix).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clip {
    pub path: String,
    pub label: String,
}

/// One screen: its clips, the reference first.
pub type Screen = Vec<Clip>;

/// The label a tile's plate shows: the reference's prefixed `REF`.
pub fn plate_label(i: usize, clip: &Clip) -> String {
    if i == 0 {
        format!("REF  {}", clip.label)
    } else {
        clip.label.clone()
    }
}

/// A pick on one screen (T-219): the tile preferred, or "no visible difference" between them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    /// The tile, 1-based in the screen's order (the reference is 1), and its clip.
    Tile {
        tile: usize,
        clip: Clip,
    },
    Same,
}

/// The picks file's line for a pick on screen `k` (1-based): `K<TAB>T<TAB>LABEL<TAB>PATH`, or
/// `K<TAB>same`. A tab or a line break inside the label becomes a space, so a line stays four fields.
pub fn pick_line(k: usize, pick: &Pick) -> String {
    match pick {
        Pick::Tile { tile, clip } => {
            let label: String = clip
                .label
                .chars()
                .map(|c| {
                    if matches!(c, '\t' | '\n' | '\r') {
                        ' '
                    } else {
                        c
                    }
                })
                .collect();
            format!("{k}\t{tile}\t{label}\t{}", clip.path)
        }
        Pick::Same => format!("{k}\tsame"),
    }
}

/// The screens of a list file's `text`. `base`: the list's folder, for relative paths. `most`: the
/// clips a screen may hold (`[video] tiles`, at most `tiles::MOST`). `is_file`: whether a path names a
/// file (the tests pass their own). The first fault is the error, with its 1-based line number.
pub fn parse(
    text: &str,
    base: Option<&Path>,
    most: usize,
    is_file: impl Fn(&str) -> bool,
) -> Result<Vec<Screen>, String> {
    let mut screens: Vec<Screen> = Vec::new();
    // the screen being read and the line it began on
    let mut cur: Screen = Vec::new();
    let mut began = 0;
    let close = |cur: &mut Screen, began: usize, screens: &mut Vec<Screen>| -> Result<(), String> {
        if cur.is_empty() {
            return Ok(());
        }
        if cur.len() < LEAST {
            return Err(format!(
                "line {began}: screen {} has 1 clip; a screen holds {LEAST} to {most} (the first the reference)",
                screens.len() + 1
            ));
        }
        screens.push(std::mem::take(cur));
        Ok(())
    };
    for (i, raw) in text.lines().enumerate() {
        let line_no = i + 1;
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if line.trim().is_empty() {
            close(&mut cur, began, &mut screens)?;
            continue;
        }
        let (path, label) = match line.split_once('\t') {
            Some((p, l)) => (p, l.trim()),
            None => (line, ""),
        };
        if path.contains("://") {
            return Err(format!(
                "line {line_no}: {path}: clip screens take files, not URLs"
            ));
        }
        let full = match base {
            Some(b) if Path::new(path).is_relative() => b.join(path).to_string_lossy().into_owned(),
            _ => path.to_string(),
        };
        if !is_file(&full) {
            return Err(format!("line {line_no}: no such file: {path}"));
        }
        if cur.is_empty() {
            began = line_no;
        }
        if cur.len() == most {
            return Err(format!(
                "line {line_no}: screen {} has more than {most} clips (a screen holds {LEAST} to {most})",
                screens.len() + 1
            ));
        }
        let label = if label.is_empty() {
            Path::new(path)
                .file_name()
                .map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned())
        } else {
            label.to_string()
        };
        cur.push(Clip { path: full, label });
    }
    close(&mut cur, began, &mut screens)?;
    if screens.is_empty() {
        return Err(
            "the list holds no screen (one clip a line, a blank line between screens)".to_string(),
        );
    }
    Ok(screens)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(_: &str) -> bool {
        true
    }

    fn labels(s: &Screen) -> Vec<&str> {
        s.iter().map(|c| c.label.as_str()).collect()
    }

    #[test]
    fn a_pick_is_one_line_of_tab_fields() {
        let clip = Clip {
            path: "/trial/crf28.mkv".into(),
            label: "CRF 28\t19 MB".into(),
        };
        assert_eq!(
            pick_line(2, &Pick::Tile { tile: 3, clip }),
            "2\t3\tCRF 28 19 MB\t/trial/crf28.mkv"
        );
        assert_eq!(pick_line(1, &Pick::Same), "1\tsame");
    }

    #[test]
    fn screens_split_at_blank_lines_and_labels_follow_the_tab() {
        let text =
            "src.mkv\tsource\ncrf22.mkv\tCRF 22  41 MB  VMAF p1 94.1\n\n\nsrc.mkv\nb/crf28.mkv\t\n";
        let s = parse(text, None, 6, all).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(labels(&s[0]), ["source", "CRF 22  41 MB  VMAF p1 94.1"]);
        // no tab, or an empty label: the file's name
        assert_eq!(labels(&s[1]), ["src.mkv", "crf28.mkv"]);
        assert_eq!(plate_label(0, &s[0][0]), "REF  source");
        assert_eq!(plate_label(1, &s[0][1]), "CRF 22  41 MB  VMAF p1 94.1");
    }

    #[test]
    fn a_relative_path_is_read_from_the_lists_folder() {
        let s = parse(
            "a.mkv\tA\n/abs/b.mkv\tB\n",
            Some(Path::new("/lists")),
            6,
            all,
        )
        .unwrap();
        assert_eq!(s[0][0].path, "/lists/a.mkv");
        assert_eq!(s[0][1].path, "/abs/b.mkv");
    }

    #[test]
    fn a_crlf_list_reads_as_a_plain_one() {
        let s = parse(
            "a.mkv\tA\r\nb.mkv\tB\r\n\r\nc.mkv\r\nd.mkv\r\n",
            None,
            6,
            all,
        )
        .unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[0][1].label, "B");
        assert_eq!(s[1][1].path, "d.mkv");
    }

    #[test]
    fn each_fault_names_its_line() {
        // one clip on a screen: the screen's first line
        let e = parse("a.mkv\nb.mkv\n\nc.mkv\n\nd.mkv\ne.mkv\n", None, 6, all).unwrap_err();
        assert!(e.starts_with("line 4: screen 2 has 1 clip"), "{e}");
        // a last screen of one clip
        let e = parse("a.mkv\nb.mkv\n\nc.mkv\n", None, 6, all).unwrap_err();
        assert!(e.starts_with("line 4: screen 2 has 1 clip"), "{e}");
        // more than the cap: the first clip past it
        let seven = "1.mkv\n2.mkv\n3.mkv\n4.mkv\n5.mkv\n6.mkv\n7.mkv\n";
        let e = parse(seven, None, 6, all).unwrap_err();
        assert!(
            e.starts_with("line 7: screen 1 has more than 6 clips"),
            "{e}"
        );
        let e = parse("1.mkv\n2.mkv\n3.mkv\n", None, 2, all).unwrap_err();
        assert!(
            e.starts_with("line 3: screen 1 has more than 2 clips"),
            "{e}"
        );
        // a missing file
        let only_a = |p: &str| p.ends_with("a.mkv");
        let e = parse("a.mkv\nmissing.mkv\tX\n", None, 6, only_a).unwrap_err();
        assert_eq!(e, "line 2: no such file: missing.mkv");
        // a URL
        let e = parse("a.mkv\nhttps://h/x.mkv\n", None, 6, all).unwrap_err();
        assert!(
            e.starts_with("line 2: https://h/x.mkv: clip screens take files"),
            "{e}"
        );
        // nothing at all
        assert!(parse("\n\n", None, 6, all)
            .unwrap_err()
            .contains("no screen"));
    }
}
