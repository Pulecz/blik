//! The reference: the module's decode source, linked to libjxl directly.
#[path = "../../jxlmod/src/decode.rs"]
mod decode;

use std::time::Instant;

fn main() {
    let a = Args::parse();
    if a.none {
        return;
    }
    for f in &a.files {
        let bytes = std::fs::read(f).expect("read");
        let mut runs = Vec::with_capacity(a.repeat);
        let mut last = None;
        for _ in 0..a.repeat {
            let t = Instant::now();
            let d = decode::decode(&bytes, 4096);
            runs.push(t.elapsed().as_micros());
            last = Some(d);
        }
        match last.expect("one run") {
            Ok(d) => {
                report(f, d.width, d.height, &mut runs);
                write_out(&a.out, f, &d.rgba, &d.icc);
            }
            Err(e) => println!("file {} error {e}", name(f)),
        }
    }
}

struct Args {
    repeat: usize,
    out: Option<String>,
    none: bool,
    files: Vec<String>,
}

impl Args {
    fn parse() -> Args {
        let mut a = Args { repeat: 1, out: None, none: false, files: Vec::new() };
        let mut it = std::env::args().skip(1);
        while let Some(x) = it.next() {
            match x.as_str() {
                "--repeat" => a.repeat = it.next().and_then(|n| n.parse().ok()).expect("--repeat N"),
                "--out" => a.out = it.next(),
                "--none" => a.none = true,
                _ => a.files.push(x),
            }
        }
        a
    }
}

fn name(f: &str) -> &str {
    f.rsplit('/').next().unwrap_or(f)
}

fn report(f: &str, w: u32, h: u32, runs: &mut [u128]) {
    runs.sort_unstable();
    println!("file {} {w}x{h} runs {} median_us {} min_us {}", name(f), runs.len(), runs[runs.len() / 2], runs[0]);
}

fn write_out(out: &Option<String>, f: &str, rgba: &[u8], icc: &[u8]) {
    if let Some(dir) = out {
        std::fs::write(format!("{dir}/{}.rgba", name(f)), rgba).expect("write rgba");
        std::fs::write(format!("{dir}/{}.icc", name(f)), icc).expect("write icc");
    }
}
