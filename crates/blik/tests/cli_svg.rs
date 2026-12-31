//! The helper process that draws SVGs (T-567, D-465), on the built program: what ends it costs one picture.
#![cfg(unix)]

mod common;
#[path = "../../blik-core/src/temp_root.rs"]
mod temp_root;

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

const BLIK: &str = env!("CARGO_BIN_EXE_blik");

fn scratch(name: &str) -> PathBuf {
    let d = temp_root::temp_root().join(format!("svg-{name}"));
    common::remove_tree(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn svg(inside: &str) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" \
         width=\"64\" height=\"64\">{inside}</svg>"
    )
}

/// auditer 4e89349b: patterns that name each other without end took the whole program with them.
#[test]
fn a_ring_of_patterns_costs_its_own_picture_alone() {
    let d = scratch("ring");
    let ring: String = (0..3)
        .map(|i| {
            format!(
                "<pattern id=\"p{i}\" width=\"9\" height=\"9\" patternUnits=\"userSpaceOnUse\">\
                 <rect width=\"9\" height=\"9\" fill=\"url(#p{})\"/></pattern>",
                (i + 1) % 3
            )
        })
        .collect();
    let ring = svg(&format!(
        "{ring}<rect width=\"64\" height=\"64\" fill=\"url(#p0)\"/>"
    ));
    let good = svg("<rect width=\"64\" height=\"64\" fill=\"red\"/>");
    for (name, text) in [("a.svg", &good), ("b.svg", &ring), ("c.svg", &good)] {
        std::fs::write(d.join(name), text).unwrap();
    }
    let o = Command::new(BLIK)
        .args(["check", "--jobs", "1"])
        .arg(&d)
        .env("XDG_CONFIG_HOME", &d)
        .env("XDG_STATE_HOME", &d)
        .env("XDG_CACHE_HOME", &d)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let said = [o.stdout, o.stderr].concat();
    let said = String::from_utf8_lossy(&said).into_owned();
    assert!(o.status.code().is_some(), "blik ended by a signal: {said}");
    assert!(said.contains("b.svg") && said.contains("svg: "), "{said}");
    assert!(!said.contains("a.svg") && !said.contains("c.svg"), "{said}");
    common::remove_tree(&d);
}

/// The helper itself, spoken to as blik does: `most` MB for a picture of 4000 x 4000. macOS' own look at the memory comes
/// every 5 ms, which a smaller one was done before.
fn helper(most: u64) -> (Vec<u8>, bool) {
    let text = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4000\" height=\"4000\">\
                <rect width=\"4000\" height=\"4000\" fill=\"#ff0000\"/></svg>";
    let mut child = Command::new(BLIK)
        .env("BLIK_SVG_HELPER", "1")
        .env("RAYON_NUM_THREADS", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut to = child.stdin.take().unwrap();
    for n in [text.len() as u64, 2048, most] {
        to.write_all(&n.to_le_bytes()).unwrap();
    }
    to.write_all(text.as_bytes()).unwrap();
    drop(to);
    let mut out = Vec::new();
    child.stdout.take().unwrap().read_to_end(&mut out).unwrap();
    (out, child.wait().unwrap().success())
}

#[test]
fn the_system_holds_the_helper_to_its_memory() {
    let (out, well) = helper(256);
    assert!(well);
    let whole = 24 + 4000 * 4000 * 4;
    assert_eq!(out.len(), whole);
    assert_eq!(&out[24..28], &[255, 0, 0, 255]);
    let (out, well) = helper(8);
    assert!(
        !well && out.len() < whole,
        "64 MB of pixels in 8 MB: {} bytes",
        out.len()
    );
}
