//! `blik theme NAME` through the real binary (T-494): it prints a file that `[ui] theme` accepts.

use std::process::{Command, Output};

fn blik(args: &[&str]) -> Output {
    // the command reads no config and writes nothing; no home of its own is needed
    Command::new(env!("CARGO_BIN_EXE_blik"))
        .args(args)
        .output()
        .expect("blik runs")
}

#[test]
fn a_shipped_theme_is_printed_and_reads_back() {
    for (name, text) in blik_core::config::THEMES {
        let o = blik(&["theme", name]);
        assert!(o.status.success(), "{name}: {o:?}");
        assert_eq!(String::from_utf8(o.stdout).unwrap(), text, "{name}");
        blik_core::config::parse_theme(text, name).unwrap();
    }
    for args in [
        &["theme"][..],
        &["theme", "pink"],
        &["theme", "dark", "grey"],
    ] {
        let o = blik(args);
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        assert!(o.stdout.is_empty(), "{args:?}: nothing for a file");
        let e = String::from_utf8_lossy(&o.stderr).to_string();
        assert!(
            e.contains("high-contrast"),
            "{args:?} names the themes: {e}"
        );
    }
}
