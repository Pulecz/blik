//! The words under a cell of the grid (T-514, D-422): `[grid] name_format`, plain text with `{tokens}`.

use std::path::Path;

use crate::organize::CaptureDate;

/// What the tokens tell of one picture, `None` where it is not known (yet).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub bytes: Option<u64>,
    pub dims: Option<(u32, u32)>,
    /// When it was taken; without EXIF the file's own time.
    pub taken: Option<CaptureDate>,
}

/// The part of the facts that stands in the file and its header. Reads the file: off the window's thread.
pub fn read(path: &Path) -> Facts {
    let Ok(f) = crate::stats::facts(path) else {
        return Facts::default();
    };
    Facts {
        bytes: Some(f.bytes),
        // turned as it is shown; a RAW's comes from its container, a video's from ffprobe
        dims: match crate::scan::is_video(path) {
            true => crate::videotools::shown_size(path),
            false => crate::sizes::shown_size(path).or(f.dims),
        },
        taken: f.date.or_else(|| crate::organize::mtime_date(path)),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Token {
    Name,
    Ext,
    Size,
    Dims,
    Date,
    Time,
    Rating,
    Label,
}

const TOKENS: [(&str, Token); 8] = [
    ("name", Token::Name),
    ("ext", Token::Ext),
    ("size", Token::Size),
    ("dims", Token::Dims),
    ("date", Token::Date),
    ("time", Token::Time),
    ("rating", Token::Rating),
    ("label", Token::Label),
];

#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    Text(String),
    Token(Token),
}

/// A `name_format` taken apart once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Format {
    parts: Vec<Part>,
}

impl Default for Format {
    /// `{name}`.
    fn default() -> Format {
        Format {
            parts: vec![Part::Token(Token::Name)],
        }
    }
}

impl Format {
    /// Take `text` apart; an unknown token, a brace left open and a format that names nothing say so.
    pub fn parse(text: &str) -> Result<Format, String> {
        let mut parts = Vec::new();
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('{') {
            if !before.is_empty() {
                parts.push(Part::Text(before.to_string()));
            }
            let Some((word, behind)) = after.split_once('}') else {
                return Err(format!("{{{after} has no closing brace"));
            };
            let Some((_, token)) = TOKENS.iter().find(|(w, _)| *w == word) else {
                let all: Vec<String> = TOKENS.iter().map(|(w, _)| format!("{{{w}}}")).collect();
                return Err(format!("{{{word}}} is none of {}", all.join(" ")));
            };
            parts.push(Part::Token(*token));
            rest = behind;
        }
        if !rest.is_empty() {
            parts.push(Part::Text(rest.to_string()));
        }
        if parts.iter().any(|p| matches!(p, Part::Token(_))) {
            Ok(Format { parts })
        } else {
            Err("it names no token, so every picture would say the same".into())
        }
    }

    fn has(&self, any: &[Token]) -> bool {
        self.parts
            .iter()
            .any(|p| matches!(p, Part::Token(t) if any.contains(t)))
    }

    /// Whether a token needs [`read`].
    pub fn reads_files(&self) -> bool {
        self.has(&[Token::Size, Token::Dims, Token::Date, Token::Time])
    }

    /// Whether a token stands in the XMP file beside the picture.
    pub fn reads_sidecars(&self) -> bool {
        self.has(&[Token::Rating, Token::Label])
    }

    /// The words for the picture called `name`. A token that is not known leaves no gap.
    pub fn fill(&self, name: &str, f: &Facts, rating: Option<i32>, label: Option<&str>) -> String {
        let mut out = String::new();
        for part in &self.parts {
            match part {
                Part::Text(t) => out.push_str(t),
                Part::Token(t) => out.push_str(&match t {
                    Token::Name => name.to_string(),
                    Token::Ext => match name.rsplit_once('.') {
                        Some((stem, ext)) if !stem.is_empty() => ext.to_string(),
                        _ => String::new(),
                    },
                    Token::Size => f.bytes.map(crate::units::bytes).unwrap_or_default(),
                    Token::Dims => f.dims.map(|(w, h)| format!("{w}x{h}")).unwrap_or_default(),
                    Token::Date => f
                        .taken
                        .map(|d| format!("{:04}-{:02}-{:02}", d.year, d.month, d.day))
                        .unwrap_or_default(),
                    Token::Time => f
                        .taken
                        .map(|d| format!("{:02}:{:02}", d.hour, d.minute))
                        .unwrap_or_default(),
                    Token::Rating => match rating {
                        Some(1) => "1 star".to_string(),
                        Some(n) if (2..=5).contains(&n) => format!("{n} stars"),
                        _ => String::new(),
                    },
                    Token::Label => label.unwrap_or_default().trim().to_string(),
                }),
            }
        }
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        Facts {
            bytes: Some(3 << 20),
            dims: Some((4000, 3000)),
            taken: Some(CaptureDate {
                year: 2026,
                month: 10,
                day: 3,
                hour: 7,
                minute: 5,
                second: 9,
            }),
        }
    }

    #[test]
    fn every_token_says_its_fact() {
        let all = Format::parse("{name}|{ext}|{size}|{dims}|{date}|{time}|{rating}|{label}");
        assert_eq!(
            all.unwrap().fill("a b.JPG", &facts(), Some(3), Some("Red")),
            "a b.JPG|JPG|3.0 MiB|4000x3000|2026-10-03|07:05|3 stars|Red"
        );
        let one = Format::parse("{rating}").unwrap();
        for (r, want) in [
            (None, ""),
            (Some(-1), ""),
            (Some(0), ""),
            (Some(1), "1 star"),
        ] {
            assert_eq!(one.fill("a", &facts(), r, None), want);
        }
    }

    #[test]
    fn what_is_not_known_leaves_no_gap() {
        let f = Format::parse("{name}  {size} {dims} {date}").unwrap();
        assert_eq!(f.fill("a.jpg", &Facts::default(), None, None), "a.jpg");
        let sized = Facts {
            bytes: Some(10),
            ..Facts::default()
        };
        assert_eq!(f.fill("a.jpg", &sized, None, None), "a.jpg 10 B");
        assert_eq!(
            Format::parse("{ext}")
                .unwrap()
                .fill(".hidden", &sized, None, None),
            ""
        );
    }

    #[test]
    fn a_format_that_cannot_be_read_says_why() {
        for (text, why) in [
            ("{nmae}", "{nmae} is none of {name} {ext}"),
            ("{name", "{name has no closing brace"),
            ("photo", "names no token"),
            ("", "names no token"),
        ] {
            let e = Format::parse(text).unwrap_err();
            assert!(e.contains(why), "{text}: {e}");
        }
        assert_eq!(Format::parse("{name}").unwrap(), Format::default());
    }

    #[test]
    fn only_what_is_asked_is_read() {
        let needs = |t: &str| {
            let f = Format::parse(t).unwrap();
            (f.reads_files(), f.reads_sidecars())
        };
        assert_eq!(needs("{name} {ext}"), (false, false));
        assert_eq!(needs("{name} {time}"), (true, false));
        assert_eq!(needs("{label}"), (false, true));
    }
}
