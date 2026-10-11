//! The host side of spike S19: the same blur natively, under wasmtime (Cranelift JIT) and under wasmi
//! (an interpreter), on a generated frame; prints the times as JSON (to `--stats FILE` for cmdbench).
//! Throwaway code: blik never imports it (CLAUDE.md, the spike gate).

#[path = "../../filter.rs"]
mod filter;

use std::time::Instant;

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

/// A deterministic 6000 x 4000 RGBA frame (24 MP).
fn frame(w: usize, h: usize) -> Vec<u8> {
    let mut v = vec![0u8; w * h * 4];
    let mut s = 0x2545f4914f6cdd1du64;
    for b in v.iter_mut() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        *b = (s >> 56) as u8;
    }
    v
}

fn checksum(v: &[u8]) -> u64 {
    v.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}

struct Times {
    engine_ms: f64,
    compile_ms: f64,
    instantiate_ms: f64,
    copy_in_ms: f64,
    filter_ms: f64,
    copy_out_ms: f64,
}

#[cfg(feature = "wt")]
fn run_wasmtime(wasm: &[u8], px: &mut [u8], w: usize, h: usize) -> Result<Times, String> {
    use wasmtime::*;
    let t = Instant::now();
    let engine = Engine::default();
    let engine_ms = ms(t);
    let t = Instant::now();
    let module = Module::new(&engine, wasm).map_err(|e| e.to_string())?;
    let compile_ms = ms(t);
    let t = Instant::now();
    let mut store = Store::new(&engine, ());
    let inst = Instance::new(&mut store, &module, &[]).map_err(|e| e.to_string())?;
    let mem = inst.get_memory(&mut store, "memory").ok_or("no memory")?;
    let alloc = inst.get_typed_func::<u32, u32>(&mut store, "alloc").map_err(|e| e.to_string())?;
    let process = inst.get_typed_func::<(u32, u32, u32), ()>(&mut store, "process").map_err(|e| e.to_string())?;
    let instantiate_ms = ms(t);
    let t = Instant::now();
    let ptr = alloc.call(&mut store, px.len() as u32).map_err(|e| e.to_string())?;
    mem.write(&mut store, ptr as usize, px).map_err(|e| e.to_string())?;
    let copy_in_ms = ms(t);
    let t = Instant::now();
    process.call(&mut store, (ptr, w as u32, h as u32)).map_err(|e| e.to_string())?;
    let filter_ms = ms(t);
    let t = Instant::now();
    mem.read(&store, ptr as usize, px).map_err(|e| e.to_string())?;
    Ok(Times { engine_ms, compile_ms, instantiate_ms, copy_in_ms, filter_ms, copy_out_ms: ms(t) })
}

#[cfg(feature = "wi")]
fn run_wasmi(wasm: &[u8], px: &mut [u8], w: usize, h: usize) -> Result<Times, String> {
    use wasmi::*;
    let t = Instant::now();
    let engine = Engine::default();
    let engine_ms = ms(t);
    let t = Instant::now();
    let module = Module::new(&engine, wasm).map_err(|e| e.to_string())?;
    let compile_ms = ms(t);
    let t = Instant::now();
    let mut store = Store::new(&engine, ());
    let linker = Linker::<()>::new(&engine);
    let inst = linker.instantiate_and_start(&mut store, &module).map_err(|e| e.to_string())?;
    let mem = inst.get_memory(&store, "memory").ok_or("no memory")?;
    let alloc = inst.get_typed_func::<u32, u32>(&store, "alloc").map_err(|e| e.to_string())?;
    let process = inst.get_typed_func::<(u32, u32, u32), ()>(&store, "process").map_err(|e| e.to_string())?;
    let instantiate_ms = ms(t);
    let t = Instant::now();
    let ptr = alloc.call(&mut store, px.len() as u32).map_err(|e| e.to_string())?;
    mem.write(&mut store, ptr as usize, px).map_err(|e| e.to_string())?;
    let copy_in_ms = ms(t);
    let t = Instant::now();
    process.call(&mut store, (ptr, w as u32, h as u32)).map_err(|e| e.to_string())?;
    let filter_ms = ms(t);
    let t = Instant::now();
    mem.read(&store, ptr as usize, px).map_err(|e| e.to_string())?;
    Ok(Times { engine_ms, compile_ms, instantiate_ms, copy_in_ms, filter_ms, copy_out_ms: ms(t) })
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let arg = |i: usize| a.get(i).cloned().unwrap_or_default();
    let stats = a.iter().position(|x| x == "--stats").and_then(|i| a.get(i + 1).cloned());
    let mode = arg(1);
    if mode == "noop" {
        return; // the start cost of a host with or without a runtime linked in
    }
    let (w, h) = (6000usize, 4000usize);
    let mut px = frame(w, h);
    let wasm = std::fs::read(arg(2)).unwrap_or_default();
    let t = Instant::now();
    let r: Result<Times, String> = match mode.as_str() {
        "native" => {
            let t = Instant::now();
            let mut tmp = vec![0u8; px.len()];
            filter::blur(&mut px, &mut tmp, w, h);
            Ok(Times { engine_ms: 0.0, compile_ms: 0.0, instantiate_ms: 0.0, copy_in_ms: 0.0, filter_ms: ms(t), copy_out_ms: 0.0 })
        }
        #[cfg(feature = "wt")]
        "wasmtime" => run_wasmtime(&wasm, &mut px, w, h),
        #[cfg(feature = "wi")]
        "wasmi" => run_wasmi(&wasm, &mut px, w, h),
        other => Err(format!("mode {other} not built (native, wasmtime, wasmi, noop)")),
    };
    let total = ms(t);
    match r {
        Ok(t) => {
            let j = format!(
                "{{\"engine_ms\":{:.2},\"compile_ms\":{:.2},\"instantiate_ms\":{:.2},\"copy_in_ms\":{:.2},\"filter_ms\":{:.2},\"copy_out_ms\":{:.2},\"internal_ms\":{:.2},\"checksum\":\"{:016x}\"}}",
                t.engine_ms, t.compile_ms, t.instantiate_ms, t.copy_in_ms, t.filter_ms, t.copy_out_ms, total, checksum(&px)
            );
            match stats {
                Some(p) => std::fs::write(p, j).expect("stats"),
                None => println!("{j}"),
            }
        }
        Err(e) => {
            eprintln!("wasm-host: {e}");
            std::process::exit(1);
        }
    }
}
