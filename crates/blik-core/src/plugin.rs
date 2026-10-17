//! WASM plugins (T-090, DESIGN 14.1; D-143, D-160, D-167): blik's own plugins, compiled to
//! wasm32-unknown-unknown when blik is built (build.rs) and embedded here, run under wasmtime (spike
//! S19). Three contracts - measure (a frame in, numbers out), pixel (a frame in, the same frame
//! changed), metadata (EXIF fields in, a string out) - and three imports, nothing else: `params_get`,
//! `log`, `progress`. Every call gets a fresh instance, a memory cap and a deadline; a trap or the
//! deadline ends that call with an error and never blik.
#![allow(
    let_underscore_drop,
    reason = "T-112: each `let _ =` here drops a value with a destructor (often an error) and is reviewed there"
)]

use crate::DecodedImage;
use std::fmt;
use std::time::Duration;

/// Whether this build has the WASM runtime (the `wasm` feature).
pub const COMPILED: bool = cfg!(feature = "wasm");

/// The plugins blik ships, by their `[plugins]` key (build.rs `PLUGINS` builds the same ones).
pub const BUILT_IN: &[&str] = &["histogram", "shake"];

/// The longest side of the copy a measure plugin gets (DESIGN 14.1: the histogram of a fit-size copy).
pub const MEASURE_SIDE: u32 = 512;

/// A call's memory cap and deadline (DESIGN 14.1).
pub const MEMORY_CAP: usize = 256 << 20;
pub const DEADLINE: Duration = Duration::from_secs(2);

/// What a plugin does with blik's data (DESIGN 14.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contract {
    Measure,
    Pixel,
    Metadata,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PluginError {
    /// This build has no WASM runtime.
    NotCompiled,
    /// No plugin of that name.
    Unknown(String),
    /// The module would not compile or instantiate, or lacks an export of its contract.
    Load(String),
    /// The plugin crashed (a trap: `unreachable`, a panic, out of memory, a bad pointer).
    Trap(String),
    /// The plugin ran past the deadline and was stopped.
    Timeout,
    /// The plugin returned an error status.
    Refused(i32),
}

impl fmt::Display for PluginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PluginError::NotCompiled => write!(f, "WASM plugins not compiled in"),
            PluginError::Unknown(n) => write!(f, "no plugin named {n}"),
            PluginError::Load(e) => write!(f, "cannot load: {e}"),
            PluginError::Trap(e) => write!(f, "crashed: {e}"),
            PluginError::Timeout => write!(f, "stopped after {} s", DEADLINE.as_secs()),
            PluginError::Refused(s) => write!(f, "refused (status {s})"),
        }
    }
}

/// A plugin's result and the lines it logged (for `--verbose`).
#[derive(Debug, PartialEq)]
pub struct Output<T> {
    pub value: T,
    pub log: Vec<String>,
}

/// An RGB histogram (T-098): 256 counts per channel.
#[derive(Clone, Debug, PartialEq)]
pub struct Histogram {
    pub r: Vec<u32>,
    pub g: Vec<u32>,
    pub b: Vec<u32>,
}

impl Histogram {
    #[cfg(feature = "wasm")]
    fn from_values(v: &[f32]) -> Option<Self> {
        if v.len() != 768 {
            return None;
        }
        let counts = |s: &[f32]| s.iter().map(|&x| x as u32).collect::<Vec<_>>();
        Some(Histogram {
            r: counts(&v[..256]),
            g: counts(&v[256..512]),
            b: counts(&v[512..]),
        })
    }

    /// The tallest bin over all channels (for drawing).
    pub fn peak(&self) -> u32 {
        self.r
            .iter()
            .chain(&self.g)
            .chain(&self.b)
            .copied()
            .max()
            .unwrap_or(0)
    }
}

/// A copy of `img` whose long side is at most `side` (nearest pixel; a measure plugin's input).
pub fn shrink(img: &DecodedImage, side: u32) -> DecodedImage {
    let long = img.width.max(img.height);
    if long <= side || img.width == 0 || img.height == 0 {
        return img.clone();
    }
    let w = (img.width as u64 * side as u64 / long as u64).max(1) as u32;
    let h = (img.height as u64 * side as u64 / long as u64).max(1) as u32;
    let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h {
        let sy = (y as u64 * img.height as u64 / h as u64) as usize;
        for x in 0..w {
            let sx = (x as u64 * img.width as u64 / w as u64) as usize;
            let i = (sy * img.width as usize + sx) * 4;
            rgba.extend_from_slice(&img.rgba[i..i + 4]);
        }
    }
    DecodedImage {
        width: w,
        height: h,
        rgba,
    }
}

#[cfg(feature = "wasm")]
pub use rt::Runtime;

#[cfg(feature = "wasm")]
mod rt {
    use super::{Contract, Histogram, Output, PluginError, DEADLINE, MEASURE_SIDE, MEMORY_CAP};
    use crate::DecodedImage;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::time::Duration;
    use wasmtime::{
        Caller, Config, Engine, Instance, Linker, Memory, Module, Store, StoreLimits,
        StoreLimitsBuilder, Trap,
    };

    const HISTOGRAM: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/histogram.wasm"));
    const SHAKE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/shake.wasm"));

    struct Host {
        limits: StoreLimits,
        params: Vec<(String, f64)>,
        log: Vec<String>,
    }

    /// The engine, the plugins' bytes and their modules (each compiled on its first use).
    pub struct Runtime {
        engine: Engine,
        sources: Vec<(String, Contract, Vec<u8>)>,
        modules: Mutex<HashMap<String, Module>>,
        deadline: Duration,
        memory_cap: usize,
    }

    impl Runtime {
        /// blik's own plugins. Cheap: nothing is compiled until a plugin is first called.
        pub fn new() -> Result<Self, PluginError> {
            Self::with_modules(vec![
                ("histogram".into(), Contract::Measure, HISTOGRAM.to_vec()),
                ("shake".into(), Contract::Metadata, SHAKE.to_vec()),
            ])
        }

        /// Any modules (tests: small WAT modules). `bytes` is a .wasm binary.
        pub fn with_modules(
            sources: Vec<(String, Contract, Vec<u8>)>,
        ) -> Result<Self, PluginError> {
            let mut config = Config::new();
            config.epoch_interruption(true);
            let engine = Engine::new(&config).map_err(|e| PluginError::Load(e.to_string()))?;
            Ok(Runtime {
                engine,
                sources,
                modules: Mutex::new(HashMap::new()),
                deadline: DEADLINE,
                memory_cap: MEMORY_CAP,
            })
        }

        /// A shorter deadline or a smaller memory cap (tests).
        pub fn limits(mut self, deadline: Duration, memory_cap: usize) -> Self {
            self.deadline = deadline;
            self.memory_cap = memory_cap;
            self
        }

        fn module(&self, name: &str, want: Contract) -> Result<Module, PluginError> {
            let (_, contract, bytes) = self
                .sources
                .iter()
                .find(|(n, ..)| n == name)
                .ok_or_else(|| PluginError::Unknown(name.into()))?;
            if *contract != want {
                return Err(PluginError::Load(format!(
                    "{name} is a {contract:?} plugin, not {want:?}"
                )));
            }
            let mut modules = self.modules.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(m) = modules.get(name) {
                return Ok(m.clone());
            }
            let m =
                Module::new(&self.engine, bytes).map_err(|e| PluginError::Load(e.to_string()))?;
            modules.insert(name.into(), m.clone());
            Ok(m)
        }

        /// A fresh store and instance with the three imports and the memory cap.
        fn instantiate(
            &self,
            module: &Module,
            params: &[(&str, f64)],
        ) -> Result<(Store<Host>, Instance, Memory), PluginError> {
            let host = Host {
                limits: StoreLimitsBuilder::new()
                    .memory_size(self.memory_cap)
                    .instances(1)
                    .build(),
                params: params.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
                log: Vec::new(),
            };
            let mut store = Store::new(&self.engine, host);
            store.limiter(|h| &mut h.limits);
            store.set_epoch_deadline(1);
            let mut linker = Linker::<Host>::new(&self.engine);
            let load = |e: wasmtime::Error| PluginError::Load(e.to_string());
            linker
                .func_wrap(
                    "blik",
                    "params_get",
                    |mut caller: Caller<'_, Host>, ptr: i32, len: i32| -> f64 {
                        let name = read_str(&mut caller, ptr, len);
                        caller
                            .data()
                            .params
                            .iter()
                            .find(|(k, _)| Some(k.as_str()) == name.as_deref())
                            .map_or(f64::NAN, |(_, v)| *v)
                    },
                )
                .map_err(load)?;
            linker
                .func_wrap(
                    "blik",
                    "log",
                    |mut caller: Caller<'_, Host>, ptr: i32, len: i32| {
                        if let Some(line) = read_str(&mut caller, ptr, len) {
                            if caller.data().log.len() < 100 {
                                caller.data_mut().log.push(line.chars().take(200).collect());
                            }
                        }
                    },
                )
                .map_err(load)?;
            linker
                .func_wrap("blik", "progress", |_: Caller<'_, Host>, _: f32| {})
                .map_err(load)?;
            let instance = self.guarded(&mut store, |s| linker.instantiate(s, module))?;
            let memory = instance
                .get_memory(&mut store, "memory")
                .ok_or_else(|| PluginError::Load("no exported memory".into()))?;
            Ok((store, instance, memory))
        }

        /// Run `f` with the deadline armed: a watchdog thread, alive only for this call (idle stays
        /// at 0 %), bumps the engine's epoch once the deadline passes, which traps the plugin.
        fn guarded<R>(
            &self,
            store: &mut Store<Host>,
            f: impl FnOnce(&mut Store<Host>) -> wasmtime::Result<R>,
        ) -> Result<R, PluginError> {
            store.set_epoch_deadline(1);
            let (done, wait) = std::sync::mpsc::channel::<()>();
            let engine = self.engine.clone();
            let deadline = self.deadline;
            let watchdog = std::thread::spawn(move || {
                if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(deadline)
                {
                    engine.increment_epoch();
                }
            });
            let result = f(store);
            let _ = done.send(());
            let _ = watchdog.join();
            result.map_err(|e| match e.downcast_ref::<Trap>() {
                Some(Trap::Interrupt) => PluginError::Timeout,
                _ => PluginError::Trap(format!("{e:#}").lines().next().unwrap_or("").into()),
            })
        }

        /// Copy `bytes` into the instance's memory at a fresh `alloc`.
        fn put(
            &self,
            store: &mut Store<Host>,
            instance: &Instance,
            memory: &Memory,
            bytes: &[u8],
        ) -> Result<i32, PluginError> {
            let alloc = instance
                .get_typed_func::<i32, i32>(&mut *store, "alloc")
                .map_err(|e| PluginError::Load(format!("alloc: {e}")))?;
            let len = i32::try_from(bytes.len().max(1))
                .map_err(|_| PluginError::Load("input too large".into()))?;
            let ptr = self.guarded(store, |s| alloc.call(s, len))?;
            memory
                .write(&mut *store, ptr as u32 as usize, bytes)
                .map_err(|e| PluginError::Trap(format!("alloc gave a bad pointer: {e}")))?;
            Ok(ptr)
        }

        /// The measure contract: `img` (shrunk to `MEASURE_SIDE`) in, up to `cap` numbers out.
        pub fn measure(
            &self,
            name: &str,
            img: &DecodedImage,
            cap: u32,
            params: &[(&str, f64)],
        ) -> Result<Output<Vec<f32>>, PluginError> {
            let module = self.module(name, Contract::Measure)?;
            let small = super::shrink(img, MEASURE_SIDE);
            let (mut store, instance, memory) = self.instantiate(&module, params)?;
            let px = self.put(&mut store, &instance, &memory, &small.rgba)?;
            let out = self.put(&mut store, &instance, &memory, &vec![0u8; cap as usize * 4])?;
            let measure = instance
                .get_typed_func::<(i32, i32, i32, i32, i32), i32>(&mut store, "measure")
                .map_err(|e| PluginError::Load(format!("measure: {e}")))?;
            let (w, h) = (small.width as i32, small.height as i32);
            let n = self.guarded(&mut store, |s| measure.call(s, (px, w, h, out, cap as i32)))?;
            if n < 0 || n as u32 > cap {
                return Err(PluginError::Refused(n));
            }
            let mut raw = vec![0u8; n as usize * 4];
            memory
                .read(&store, out as u32 as usize, &mut raw)
                .map_err(|e| PluginError::Trap(e.to_string()))?;
            let value = raw
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect();
            Ok(Output {
                value,
                log: std::mem::take(&mut store.data_mut().log),
            })
        }

        /// The pixel contract: `img` changed in place (same size), for viewing only.
        pub fn pixel(
            &self,
            name: &str,
            img: &mut DecodedImage,
            params: &[(&str, f64)],
        ) -> Result<Output<()>, PluginError> {
            let module = self.module(name, Contract::Pixel)?;
            let (mut store, instance, memory) = self.instantiate(&module, params)?;
            let px = self.put(&mut store, &instance, &memory, &img.rgba)?;
            let pixel = instance
                .get_typed_func::<(i32, i32, i32), i32>(&mut store, "pixel")
                .map_err(|e| PluginError::Load(format!("pixel: {e}")))?;
            let (w, h) = (img.width as i32, img.height as i32);
            let status = self.guarded(&mut store, |s| pixel.call(s, (px, w, h)))?;
            if status < 0 {
                return Err(PluginError::Refused(status));
            }
            let mut out = vec![0u8; img.rgba.len()];
            memory
                .read(&store, px as u32 as usize, &mut out)
                .map_err(|e| PluginError::Trap(e.to_string()))?;
            img.rgba = out;
            Ok(Output {
                value: (),
                log: std::mem::take(&mut store.data_mut().log),
            })
        }

        /// The metadata contract: `key=value` lines in, a UTF-8 string (at most 4 KiB) out.
        pub fn metadata(
            &self,
            name: &str,
            fields: &str,
            params: &[(&str, f64)],
        ) -> Result<Output<String>, PluginError> {
            const CAP: i32 = 4096;
            let module = self.module(name, Contract::Metadata)?;
            let (mut store, instance, memory) = self.instantiate(&module, params)?;
            let inp = self.put(&mut store, &instance, &memory, fields.as_bytes())?;
            let out = self.put(&mut store, &instance, &memory, &[0u8; CAP as usize])?;
            let metadata = instance
                .get_typed_func::<(i32, i32, i32, i32), i32>(&mut store, "metadata")
                .map_err(|e| PluginError::Load(format!("metadata: {e}")))?;
            let len = fields.len() as i32;
            let n = self.guarded(&mut store, |s| metadata.call(s, (inp, len, out, CAP)))?;
            if !(0..=CAP).contains(&n) {
                return Err(PluginError::Refused(n));
            }
            let mut raw = vec![0u8; n as usize];
            memory
                .read(&store, out as u32 as usize, &mut raw)
                .map_err(|e| PluginError::Trap(e.to_string()))?;
            Ok(Output {
                value: String::from_utf8_lossy(&raw).into_owned(),
                log: std::mem::take(&mut store.data_mut().log),
            })
        }

        /// The shake-risk plugin (T-100) on a picture's EXIF lines (`stats::shake_fields`): one line,
        /// or empty when there is no risk or not enough EXIF to tell.
        pub fn shake(&self, fields: &str) -> Result<Output<String>, PluginError> {
            self.metadata("shake", fields, &[])
        }

        /// The histogram plugin (T-098) on `img`.
        pub fn histogram(&self, img: &DecodedImage) -> Result<Output<Histogram>, PluginError> {
            let out = self.measure("histogram", img, 768, &[])?;
            let value = Histogram::from_values(&out.value)
                .ok_or(PluginError::Refused(out.value.len() as i32))?;
            Ok(Output {
                value,
                log: out.log,
            })
        }
    }

    /// A UTF-8 string the plugin passed by pointer and length, if it lies inside its memory.
    fn read_str(caller: &mut Caller<'_, Host>, ptr: i32, len: i32) -> Option<String> {
        let memory = caller.get_export("memory")?.into_memory()?;
        let data = memory.data(&*caller);
        let (start, len) = (ptr as u32 as usize, len.clamp(0, 4096) as usize);
        let bytes = data.get(start..start.checked_add(len)?)?;
        Some(String::from_utf8_lossy(bytes).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrink_keeps_the_aspect_and_the_long_side() {
        let img = DecodedImage {
            width: 2000,
            height: 1000,
            rgba: vec![7; 2000 * 1000 * 4],
        };
        let s = shrink(&img, 512);
        assert_eq!((s.width, s.height), (512, 256));
        assert_eq!(s.rgba.len(), 512 * 256 * 4);
        let small = DecodedImage {
            width: 3,
            height: 2,
            rgba: vec![1; 24],
        };
        let same = shrink(&small, 512);
        assert_eq!((same.width, same.height, &same.rgba), (3, 2, &small.rgba));
    }

    #[cfg(not(feature = "wasm"))]
    #[test]
    fn without_the_feature_nothing_is_compiled_in() {
        const { assert!(!COMPILED) };
        assert_eq!(
            PluginError::NotCompiled.to_string(),
            "WASM plugins not compiled in"
        );
    }

    #[cfg(feature = "wasm")]
    mod wasm {
        use super::super::*;
        use std::time::{Duration, Instant};

        fn frame(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> DecodedImage {
            let mut rgba = Vec::new();
            for y in 0..h {
                for x in 0..w {
                    rgba.extend_from_slice(&f(x, y));
                }
            }
            DecodedImage {
                width: w,
                height: h,
                rgba,
            }
        }

        fn rt(mods: &[(&str, Contract, &str)]) -> Runtime {
            Runtime::with_modules(
                mods.iter()
                    .map(|(n, c, wat)| (n.to_string(), *c, wat::parse_str(wat).unwrap()))
                    .collect(),
            )
            .unwrap()
            .limits(Duration::from_millis(300), 16 << 20)
        }

        /// A bump allocator every test module shares: memory starts at 64 KiB.
        const ALLOC: &str = r#"
            (memory (export "memory") 2)
            (global $top (mut i32) (i32.const 1024))
            (func (export "alloc") (param $n i32) (result i32)
              (local $p i32)
              (local.set $p (global.get $top))
              (global.set $top (i32.add (global.get $top) (local.get $n)))
              (if (i32.gt_u (global.get $top) (i32.mul (memory.size) (i32.const 65536)))
                (then (drop (memory.grow (i32.const 64)))))
              (local.get $p))
        "#;

        #[test]
        fn the_histogram_plugin_counts_one_colour_and_a_ramp() {
            let rt = Runtime::new().unwrap();
            let one = frame(40, 30, |_, _| [200, 100, 50, 255]);
            let h = rt.histogram(&one).unwrap().value;
            assert_eq!((h.r[200], h.g[100], h.b[50]), (1200, 1200, 1200));
            assert_eq!(h.r.iter().sum::<u32>(), 1200);
            assert_eq!(h.peak(), 1200);
            // a ramp: 256 columns, each value once per row; a transparent row is not counted
            let ramp = frame(256, 4, |x, y| {
                [x as u8, 255 - x as u8, 7, if y == 3 { 0 } else { 255 }]
            });
            let h = rt.histogram(&ramp).unwrap().value;
            assert!(h.r.iter().all(|&c| c == 3), "each red value three times");
            assert!(h.g.iter().all(|&c| c == 3));
            assert_eq!(h.b[7], 768);
            // a big frame is measured on its 512 px copy
            let big = frame(2048, 1024, |_, _| [9, 9, 9, 255]);
            assert_eq!(rt.histogram(&big).unwrap().value.r[9], 512 * 256);
        }

        #[test]
        fn each_contract_runs_and_the_imports_work() {
            let measure = format!(
                r#"(module
                  (import "blik" "params_get" (func $p (param i32 i32) (result f64)))
                  (import "blik" "log" (func $log (param i32 i32)))
                  {ALLOC}
                  (data (i32.const 0) "gainhello")
                  (func (export "measure") (param i32 i32 i32 i32 i32) (result i32)
                    (call $log (i32.const 4) (i32.const 5))
                    (f32.store (local.get 3) (f32.demote_f64 (call $p (i32.const 0) (i32.const 4))))
                    (f32.store (i32.add (local.get 3) (i32.const 4)) (f32.convert_i32_u (i32.mul (local.get 1) (local.get 2))))
                    (i32.const 2)))"#
            );
            let pixel = format!(
                r#"(module {ALLOC}
                  (func (export "pixel") (param $p i32) (param $w i32) (param $h i32) (result i32)
                    (local $i i32) (local $end i32)
                    (local.set $end (i32.add (local.get $p) (i32.mul (i32.mul (local.get $w) (local.get $h)) (i32.const 4))))
                    (local.set $i (local.get $p))
                    (block $done (loop $next
                      (br_if $done (i32.ge_u (local.get $i) (local.get $end)))
                      (i32.store8 (local.get $i) (i32.sub (i32.const 255) (i32.load8_u (local.get $i))))
                      (local.set $i (i32.add (local.get $i) (i32.const 4)))
                      (br $next)))
                    (i32.const 0)))"#
            );
            let metadata = format!(
                r#"(module {ALLOC}
                  (func (export "metadata") (param $in i32) (param $n i32) (param $out i32) (param $cap i32) (result i32)
                    (memory.copy (local.get $out) (local.get $in) (local.get $n))
                    (local.get $n)))"#
            );
            let rt = rt(&[
                ("m", Contract::Measure, &measure),
                ("p", Contract::Pixel, &pixel),
                ("d", Contract::Metadata, &metadata),
            ]);
            let img = frame(6, 5, |x, _| [x as u8 * 10, 0, 0, 255]);
            let out = rt.measure("m", &img, 4, &[("gain", 2.5)]).unwrap();
            assert_eq!(out.value, vec![2.5, 30.0]);
            assert_eq!(out.log, vec!["hello".to_string()]);
            let unset = rt.measure("m", &img, 4, &[]).unwrap();
            assert!(unset.value[0].is_nan(), "an unset parameter is NaN");
            let mut inv = img.clone();
            rt.pixel("p", &mut inv, &[]).unwrap();
            assert_eq!(inv.rgba[4], 245, "red inverted");
            assert_eq!(inv.rgba[5], 0, "green untouched");
            let text = rt
                .metadata("d", "ExposureTime=1/30\nFocalLength=50", &[])
                .unwrap();
            assert_eq!(text.value, "ExposureTime=1/30\nFocalLength=50");
            assert!(matches!(
                rt.measure("p", &img, 4, &[]),
                Err(PluginError::Load(_))
            ));
            assert_eq!(
                rt.measure("nope", &img, 4, &[]),
                Err(PluginError::Unknown("nope".into()))
            );
        }

        #[test]
        fn shake_flags_a_shutter_slower_than_one_over_the_focal_length() {
            let rt = Runtime::new().unwrap();
            let shake = |f: &str| rt.shake(f).unwrap().value;
            // the edge: 1/50 at 50 mm holds, 1/40 at 50 mm does not
            assert_eq!(shake("ExposureTime=1/50\nFocalLengthIn35mmFilm=50"), "");
            assert_eq!(
                shake("ExposureTime=1/40\nFocalLengthIn35mmFilm=50"),
                "shake risk: 1/40 s at 50 mm"
            );
            // the 35 mm equivalent wins over the lens's own focal length
            assert_eq!(
                shake("ExposureTime=1/30\nFocalLengthIn35mmFilm=50\nFocalLength=4.2"),
                "shake risk: 1/30 s at 50 mm"
            );
            assert_eq!(
                shake("ExposureTime=1/30\nFocalLengthIn35mmFilm=24\nFocalLength=4.2"),
                ""
            );
            // no 35 mm field: the lens's focal length, said
            assert_eq!(
                shake("ExposureTime=1/30\nFocalLength=50"),
                "shake risk: 1/30 s at 50 mm (no 35 mm focal length)"
            );
            // cameras write 10/300 as well as 1/30; a long exposure reads in seconds
            assert_eq!(
                shake("ExposureTime=10/300\nFocalLengthIn35mmFilm=50"),
                "shake risk: 1/30 s at 50 mm"
            );
            assert_eq!(
                shake("ExposureTime=5/2\nFocalLengthIn35mmFilm=28"),
                "shake risk: 2.5 s at 28 mm"
            );
            // not enough EXIF to tell: nothing
            assert_eq!(shake("FocalLengthIn35mmFilm=50"), "");
            assert_eq!(shake("ExposureTime=1/30"), "");
            assert_eq!(shake("ExposureTime=0/1\nFocalLength=50"), "");
            assert_eq!(shake(""), "");
        }

        #[test]
        fn a_crash_a_hang_and_a_memory_hog_end_the_call_not_blik() {
            let crash = format!(
                r#"(module {ALLOC} (func (export "measure") (param i32 i32 i32 i32 i32) (result i32) unreachable))"#
            );
            let hang = format!(
                r#"(module {ALLOC} (func (export "measure") (param i32 i32 i32 i32 i32) (result i32) (loop $l (br $l)) (i32.const 0)))"#
            );
            let hog = format!(
                r#"(module {ALLOC} (func (export "measure") (param i32 i32 i32 i32 i32) (result i32)
                  (if (i32.lt_s (memory.grow (i32.const 4096)) (i32.const 0)) (then unreachable))
                  (i32.const 0)))"#
            );
            let refuse = format!(
                r#"(module {ALLOC} (func (export "measure") (param i32 i32 i32 i32 i32) (result i32) (i32.const -3)))"#
            );
            let rt = rt(&[
                ("crash", Contract::Measure, &crash),
                ("hang", Contract::Measure, &hang),
                ("hog", Contract::Measure, &hog),
                ("refuse", Contract::Measure, &refuse),
            ]);
            let img = frame(4, 4, |_, _| [1, 2, 3, 255]);
            assert!(matches!(
                rt.measure("crash", &img, 4, &[]),
                Err(PluginError::Trap(_))
            ));
            let t = Instant::now();
            assert_eq!(rt.measure("hang", &img, 4, &[]), Err(PluginError::Timeout));
            assert!(
                t.elapsed() < Duration::from_secs(2),
                "stopped at the deadline"
            );
            assert!(matches!(
                rt.measure("hog", &img, 4, &[]),
                Err(PluginError::Trap(_))
            ));
            assert_eq!(
                rt.measure("refuse", &img, 4, &[]),
                Err(PluginError::Refused(-3))
            );
            // the runtime is still good after all of that
            assert!(rt.measure("refuse", &img, 4, &[]).is_err());
            let ok = Runtime::new().unwrap();
            assert_eq!(ok.histogram(&img).unwrap().value.r[1], 16);
        }
    }
}
