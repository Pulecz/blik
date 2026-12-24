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
