//! The host: links no libjxl. At the first JPEG XL it opens the module with dlopen (RTLD_NOW |
//! RTLD_LOCAL); a missing module, a libjxl that does not resolve or another ABI pauses JPEG XL with
//! one line, and the host goes on.
use s35_abi::{Image, Vtable, ABI, ENTRY, OK, PANIC_PROBE};
use std::ffi::{CStr, CString};
use std::time::Instant;

enum Module {
    Unopened,
    Paused,
    Open(&'static Vtable),
}

fn dlerror() -> String {
    // SAFETY: dlerror returns null or a NUL-terminated string valid until the next dl call.
    unsafe {
        let e = libc::dlerror();
        if e.is_null() { "unknown dl error".into() } else { CStr::from_ptr(e).to_string_lossy().into_owned() }
    }
}

fn module_path() -> String {
    std::env::var("S35_MODULE").unwrap_or_else(|_| {
        let exe = std::env::current_exe().expect("exe");
        exe.with_file_name("libjxlmod.so").to_string_lossy().into_owned()
    })
}

fn open() -> Result<&'static Vtable, String> {
    let path = CString::new(module_path()).map_err(|e| e.to_string())?;
    // SAFETY: a NUL-terminated path; the handle is kept for the process's life (never dlclosed).
    let h = unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if h.is_null() {
        return Err(dlerror());
    }
    // SAFETY: ENTRY is NUL-terminated; the symbol's type is the module's `blik_jxl_vtable`.
    let sym = unsafe { libc::dlsym(h, ENTRY.as_ptr().cast()) };
    if sym.is_null() {
        return Err(dlerror());
    }
    // SAFETY: the symbol is `extern "C" fn(u32) -> *const Vtable` (s35-abi).
    let entry: extern "C" fn(u32) -> *const Vtable = unsafe { std::mem::transmute(sym) };
    let abi = std::env::var("S35_ABI").ok().and_then(|v| v.parse().ok()).unwrap_or(ABI);
    let vt = entry(abi);
    if vt.is_null() {
        return Err(format!("the module speaks another ABI than {abi}"));
    }
    // SAFETY: the module's static vtable lives as long as the never-closed handle.
    Ok(unsafe { &*vt })
}

fn module(m: &mut Module) -> Option<&'static Vtable> {
    if let Module::Unopened = m {
        *m = match open() {
            Ok(vt) => Module::Open(vt),
            Err(e) => {
                println!("JPEG XL paused: {e} (a blik rebuild brings it back)");
                Module::Paused
            }
        };
    }
    match m {
        Module::Open(vt) => Some(vt),
        _ => None,
    }
}

fn call(vt: &Vtable, bytes: &[u8]) -> Result<Image, (i32, String)> {
    let mut img = Image::EMPTY;
    let mut err = [0u8; 512];
    // SAFETY: the bytes and the error buffer outlive the call; `img` is written by the module.
    let rc = unsafe { (vt.decode)(bytes.as_ptr(), bytes.len(), 4096, &mut img, err.as_mut_ptr(), err.len()) };
    if rc == OK {
        Ok(img)
    } else {
        let msg = CStr::from_bytes_until_nul(&err).map(|c| c.to_string_lossy().into_owned()).unwrap_or_default();
        Err((rc, msg))
    }
}

fn main() {
    let a = Args::parse();
    if a.none {
        return;
    }
    let mut m = Module::Unopened;
    if a.panic_probe {
        if let Some(vt) = module(&mut m) {
            match call(vt, PANIC_PROBE) {
                Ok(_) => println!("panic probe: decoded?"),
                Err((rc, msg)) => println!("panic probe: rc {rc}, {msg}; the host goes on"),
            }
        }
    }
    for f in &a.files {
        let bytes = std::fs::read(f).expect("read");
        if !f.ends_with(".jxl") {
            println!("file {} not a JPEG XL, skipped", name(f));
            continue;
        }
        let Some(vt) = module(&mut m) else {
            println!("file {} paused", name(f));
            continue;
        };
        let mut runs = Vec::with_capacity(a.repeat);
        let mut last = None;
        for i in 0..a.repeat {
            let t = Instant::now();
            let r = call(vt, &bytes);
            runs.push(t.elapsed().as_micros());
            if i + 1 < a.repeat {
                if let Ok(mut img) = r {
                    // SAFETY: an Image the module filled, given back once.
                    unsafe { (vt.free)(&mut img) };
                }
            } else {
                last = Some(r);
            }
        }
        match last.expect("one run") {
            Ok(mut img) => {
                // SAFETY: the module's buffers, read before they are given back.
                let (rgba, icc) = unsafe {
                    (std::slice::from_raw_parts(img.rgba, img.rgba_len), std::slice::from_raw_parts(img.icc, img.icc_len))
                };
                report(f, img.width, img.height, &mut runs);
                write_out(&a.out, f, rgba, icc);
                // SAFETY: given back once; the slices above are not used after this.
                unsafe { (vt.free)(&mut img) };
            }
            Err((rc, e)) => println!("file {} error rc {rc} {e}", name(f)),
        }
    }
}

struct Args {
    repeat: usize,
    out: Option<String>,
    none: bool,
    panic_probe: bool,
    files: Vec<String>,
}

impl Args {
    fn parse() -> Args {
        let mut a = Args { repeat: 1, out: None, none: false, panic_probe: false, files: Vec::new() };
        let mut it = std::env::args().skip(1);
        while let Some(x) = it.next() {
            match x.as_str() {
                "--repeat" => a.repeat = it.next().and_then(|n| n.parse().ok()).expect("--repeat N"),
                "--out" => a.out = it.next(),
                "--none" => a.none = true,
                "--panic-probe" => a.panic_probe = true,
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
