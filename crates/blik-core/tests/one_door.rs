//! Rules the sources keep, read from the sources (T-569, D-467).

use std::path::{Path, PathBuf};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let path = e.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The code of both crates without their tests: file, line number, line.
fn code() -> Vec<(String, usize, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = Vec::new();
    for c in ["blik-core/src", "blik/src"] {
        sources(&root.join(c), &mut files);
    }
    let mut out = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        let name = f
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        // a file's tests stand at its end
        let tests = [
            "\n#[cfg(test)]\nmod ",
            "\n#[cfg(test)]\npub(crate) mod ",
            "\n#[cfg(all(test",
        ];
        let end = tests.iter().filter_map(|t| text.find(t)).min();
        let code = text.get(..end.unwrap_or(text.len())).unwrap_or(&text);
        for (i, line) in code.lines().enumerate() {
            if !line.trim_start().starts_with("//") {
                out.push((name.clone(), i + 1, line.to_string()));
            }
        }
    }
    out
}

/// Files are read through `os::open_file` and its three readers: they refuse a FIFO and a device and never wait.
/// What the user names on the command line and in the config may be a pipe; those files are listed here.
#[test]
fn files_are_opened_through_one_door() {
    let plain = [
        "fs::read(",
        "fs::read_to_string(",
        "File::open(",
        "ImageReader::open(",
        "fs::copy(",
    ];
    let may = [
        "blik-core/src/os.rs",
        "blik-core/src/manual.rs", // tests alone
        "blik-core/src/testutil.rs",
        "blik-core/src/config/read.rs", // the user's config: /dev/null and a pipe are fine
        "blik-core/src/config/theme.rs",
        "blik-core/src/config/write.rs",
        "blik/src/app/launch.rs", // --playlist, --clip-screens: the command line
        "blik/src/cli.rs",        // --files-from
        "blik/src/app/selftests.rs",
    ];
    let found: Vec<String> = code()
        .into_iter()
        .filter(|(f, _, l)| {
            !may.contains(&f.as_str())
                && plain.iter().any(|p| l.contains(p))
                && !l.contains("\"/proc/")
        })
        .map(|(f, n, l)| format!("{f}:{n}: {}", l.trim()))
        .collect();
    assert!(
        found.is_empty(),
        "read through blik_core::os:\n{}",
        found.join("\n")
    );
}

fn none_but(may: &[&str], words: &[&str], instead: &str) {
    let found: Vec<String> = code()
        .into_iter()
        .filter(|(f, _, l)| !may.contains(&f.as_str()) && words.iter().any(|w| l.contains(w)))
        .map(|(f, n, l)| format!("{f}:{n}: {}", l.trim()))
        .collect();
    assert!(found.is_empty(), "{instead}:\n{}", found.join("\n"));
}

/// What blik prints is made plain by its own `println!` (T-572, D-470); the way around it is not taken.
#[test]
fn nothing_is_printed_past_say() {
    let ways = ["std::print", "std::eprint", "stdout()", "stderr()", "dbg!("];
    let may = ["blik-core/src/say.rs", "blik-core/src/svg_helper.rs"]; // the helper talks to blik over them
    none_but(&may, &ways, "print through blik's println!");
    // the macros reach a file only below these two lines
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    for (file, line) in [
        ("blik-core/src/lib.rs", "#[macro_use]\npub mod say;"),
        ("blik/src/main.rs", "#[macro_use]\nextern crate blik_core;"),
    ] {
        let text = std::fs::read_to_string(root.join(file)).unwrap();
        let first = text
            .find("\nmod ")
            .into_iter()
            .chain(text.find("\npub mod a"))
            .min();
        let at = text
            .find(line)
            .unwrap_or_else(|| panic!("{file} lost `{line}`"));
        assert!(
            first.is_some_and(|f| at < f),
            "{file}: `{line}` stands before every other module"
        );
    }
}

/// `Duration::from_secs_f64` panics on a NaN, a number below 0 and a huge one (T-573).
#[test]
fn a_time_to_wait_comes_from_units() {
    let ways = ["from_secs_f64(", "from_secs_f32("];
    none_but(
        &["blik-core/src/units.rs"],
        &ways,
        "use blik_core::units::wait",
    );
}

/// T-575: in a release build too, a number that runs over its type ends the decode of that file.
#[test]
fn the_release_build_checks_its_numbers() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
    let text = std::fs::read_to_string(root).unwrap();
    assert!(text.contains("[profile.release.package.blik-core]\noverflow-checks = true\n"));
}
