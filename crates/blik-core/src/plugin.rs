//! WASM plugins (T-090, DESIGN 14.1; D-143, D-160, D-167): blik's own plugins, compiled to
//! wasm32-unknown-unknown when blik is built (build.rs) and embedded here, run under wasmtime (spike
//! S19). Three contracts - measure (a frame in, numbers out), pixel (a frame in, the same frame
//! changed), metadata (EXIF fields in, a string out) - and four imports, nothing else: `params_get`,
//! `data_get` (D-221), `log`, `progress`. Every call gets a fresh instance, a memory cap and a deadline; a trap or the
//! deadline ends that call with an error and never blik.

use crate::DecodedImage;
use std::fmt;
use std::time::Duration;

/// Whether this build has the WASM runtime (the `wasm` feature).
pub const COMPILED: bool = cfg!(feature = "wasm");

/// The plugins blik ships, by their `[plugins]` key (build.rs `PLUGINS` builds the same ones).
pub const BUILT_IN: &[&str] = &[
    "histogram",
    "shake",
    "tilt",
    "phone",
    "genre",
    "colours",
    "screenshot",
    "lut",
    "peaking",
    "assess",
    "brisque",
];

/// The longest side of the copy a measure plugin gets (DESIGN 14.1: the histogram of a fit-size copy).
pub const MEASURE_SIDE: u32 = 512;

/// The tilt plugin's copy (T-099): a line under a degree off level rises only a pixel or two over
/// 512 px, so it reads level; 1024 px tells it apart. The copy is averaged (`shrink_area`): a
/// nearest-pixel copy skips a column or row every few pixels, and in fine texture each skip is a
/// perfectly upright or level seam that outvotes the picture's own lines.
pub const TILT_SIDE: u32 = 1024;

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

/// A picture's tilt (T-099): degrees its dominant lines run clockwise of level or upright (negative:
/// counter-clockwise), and how sure, 0 (no dominant lines) to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tilt {
    pub degrees: f32,
    pub confidence: f32,
}

impl Tilt {
    /// Below this confidence the lines are not dominant enough to tell (a field, foliage, noise).
    pub const CONFIDENT: f32 = 0.2;
    /// A tilt smaller than this reads as level (the measure's own spread is about 0.2 degrees).
    pub const LEVEL: f32 = 0.4;

    /// The `i` overlay's hint, e.g. "tilted 2.3 degrees clockwise"; none when level or unsure.
    pub fn line(&self) -> Option<String> {
        if self.confidence < Self::CONFIDENT || self.degrees.abs() < Self::LEVEL {
            return None;
        }
        let way = if self.degrees > 0.0 {
            "clockwise"
        } else {
            "counter-clockwise"
        };
        Some(format!("tilted {:.1} degrees {way}", self.degrees.abs()))
    }
}

/// How much a picture looks like a screen (T-102): the share of exactly flat pixels and of sharp
/// luma steps, both 0 to 1 (plugins/screenshot).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub flat: f32,
    pub edges: f32,
}

impl Screen {
    /// Flat fills crossed by sharp edges: `flat * edges` at least this. Both alone fail: a dark
    /// photo saved small as JPEG is 0.39 flat (its blacks merge), a textured one 0.23 edges, and
    /// JPEG trades a screen's flat for edges (ringing). The product: the CC0 camera photos at most
    /// 0.0026; generated screens of text 0.12 drawn, 0.014 to 0.034 saved as JPEG 75 (journal
    /// 0213). The bar sits about 2.3 times from each side.
    pub const SCORE: f32 = 0.006;

    /// A screenshot: flat fills crossed by sharp edges, and no camera EXIF (`camera`: the file has
    /// a camera's Make, Model, exposure or focal length, `stats::camera_exif`).
    pub fn is_screenshot(&self, camera: bool) -> bool {
        !camera && self.flat * self.edges >= Self::SCORE
    }

    /// The `i` overlay's line, e.g. "looks like a screenshot: 84 % flat, no camera EXIF".
    pub fn line(&self, camera: bool) -> Option<String> {
        self.is_screenshot(camera).then(|| {
            format!(
                "looks like a screenshot: {:.0} % flat, no camera EXIF",
                self.flat * 100.0
            )
        })
    }
}

/// A picture's assessment (T-091, plugins/assess): Luminary's numbers on the 512 px area-averaged
/// copy (D-252). No threshold until Luminary's calibration (its O-4): raw numbers only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Assess {
    /// The variance of the luma's Laplacian; higher is sharper.
    pub sharpness: f32,
    /// The mean luma, 0 to 255.
    pub brightness: f32,
    /// The share of pixels at luma 250 or more.
    pub blown: f32,
    /// The share of pixels at luma 5 or less.
    pub crushed: f32,
    /// The median absolute deviation of each channel's Laplacian, R, G, B.
    pub noise: [f32; 3],
}

impl Assess {
    /// The `i` overlay's line, e.g. "sharp 412, mean 118, blown 0.3 %, crushed 1.2 %, noise 2 / 1 / 3".
    pub fn line(&self) -> String {
        let [r, g, b] = self.noise;
        format!(
            "sharp {:.0}, mean {:.0}, blown {:.1} %, crushed {:.1} %, noise {r:.0} / {g:.0} / {b:.0}",
            self.sharpness,
            self.brightness,
            self.blown * 100.0,
            self.crushed * 100.0
        )
    }
}

/// The brisque plugin's line when the score is not a number: a picture with no texture (one flat
/// colour) leaves the fits nothing to measure.
pub const BRISQUE_FLAT: &str = "BRISQUE not rated (no texture)";

/// The `i` overlay's BRISQUE line (T-199), e.g. "BRISQUE 23.4 (0 best, 100 worst)".
pub fn brisque_line(score: f32) -> String {
    if score.is_finite() {
        format!("BRISQUE {score:.1} (0 best, 100 worst)")
    } else {
        BRISQUE_FLAT.to_string()
    }
}

/// One of a picture's dominant colours (T-103): the colour and its share of the opaque pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swatch {
    pub rgb: [u8; 3],
    /// 0 to 1.
    pub share: f32,
}

/// Up to five swatches, the largest share first.
#[cfg(feature = "wasm")]
fn swatches_from_values(v: &[f32]) -> Option<Vec<Swatch>> {
    if !v.len().is_multiple_of(4) || v.len() > 20 {
        return None;
    }
    let byte = |x: f32| x.round().clamp(0.0, 255.0) as u8;
    Some(
        v.as_chunks::<4>()
            .0
            .iter()
            .map(|s| Swatch {
                rgb: [byte(s[0]), byte(s[1]), byte(s[2])],
                share: s[3].clamp(0.0, 1.0),
            })
            .collect(),
    )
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

/// A copy of `img` whose long side is at most `side`, each pixel the average of the pixels it covers
/// (the tilt plugin's input: no seams, unlike `shrink`).
pub fn shrink_area(img: &DecodedImage, side: u32) -> DecodedImage {
    let long = img.width.max(img.height);
    if long <= side || img.width == 0 || img.height == 0 {
        return img.clone();
    }
    let w = (img.width as u64 * side as u64 / long as u64).max(1) as u32;
    let h = (img.height as u64 * side as u64 / long as u64).max(1) as u32;
    let span = |i: u32, n: u32, of: u32| {
        let a = (i as u64 * of as u64 / n as u64) as usize;
        let b = ((i as u64 + 1) * of as u64 / n as u64) as usize;
        a..b.max(a + 1)
    };
    let cols: Vec<_> = (0..w).map(|x| span(x, w, img.width)).collect();
    let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
    let mut acc = vec![[0u32; 4]; w as usize];
    for y in 0..h {
        let rows = span(y, h, img.height);
        acc.iter_mut().for_each(|a| *a = [0; 4]);
        for sy in rows.clone() {
            let line = &img.rgba[sy * img.width as usize * 4..(sy + 1) * img.width as usize * 4];
            for (a, c) in acc.iter_mut().zip(&cols) {
                for p in line[c.start * 4..c.end * 4].as_chunks::<4>().0 {
                    for k in 0..4 {
                        a[k] += p[k] as u32;
                    }
                }
            }
        }
        for (a, c) in acc.iter().zip(&cols) {
            let n = (rows.len() * c.len()) as u32;
            rgba.extend(a.iter().map(|v| (v / n) as u8));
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
    use super::{
        swatches_from_values, Assess, Contract, Histogram, Output, PluginError, Screen, Swatch,
        Tilt, MEASURE_SIDE, MEMORY_CAP, TILT_SIDE,
    };
    use crate::DecodedImage;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::time::Duration;
    use wasmtime::{
        Caller, Config, Engine, Instance, Linker, Memory, Module, Store, StoreLimits,
        StoreLimitsBuilder, Trap,
    };

    /// A plugin's time. blik-core's own tests of the real plugins wait longer: they run unoptimised, on a build
    /// machine that may be full (T-562).
    #[cfg(not(test))]
    const AT_FIRST: Duration = super::DEADLINE;
    #[cfg(test)]
    const AT_FIRST: Duration = crate::testutil::PATIENCE;

    const HISTOGRAM: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/histogram.wasm"));
    const SHAKE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/shake.wasm"));
    const TILT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/tilt.wasm"));
    const PHONE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/phone.wasm"));
    const GENRE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/genre.wasm"));
    const COLOURS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/colours.wasm"));
    const SCREENSHOT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/screenshot.wasm"));
    const LUT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/lut.wasm"));
    const PEAKING: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/peaking.wasm"));
    const ASSESS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/assess.wasm"));
    const BRISQUE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/brisque.wasm"));

    struct Host {
        limits: StoreLimits,
        params: Vec<(String, f64)>,
        /// The named byte blocks this call hands the plugin (`data_get`, D-221).
        data: Vec<(String, Vec<u8>)>,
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
                ("tilt".into(), Contract::Measure, TILT.to_vec()),
                ("phone".into(), Contract::Metadata, PHONE.to_vec()),
                ("genre".into(), Contract::Metadata, GENRE.to_vec()),
                ("colours".into(), Contract::Measure, COLOURS.to_vec()),
                ("screenshot".into(), Contract::Measure, SCREENSHOT.to_vec()),
                ("lut".into(), Contract::Pixel, LUT.to_vec()),
                ("peaking".into(), Contract::Pixel, PEAKING.to_vec()),
                ("assess".into(), Contract::Measure, ASSESS.to_vec()),
                ("brisque".into(), Contract::Measure, BRISQUE.to_vec()),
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
                deadline: AT_FIRST,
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

        /// A fresh store and instance with the four imports and the memory cap.
        fn instantiate(
            &self,
            module: &Module,
            params: &[(&str, f64)],
            data: &[(&str, &[u8])],
        ) -> Result<(Store<Host>, Instance, Memory), PluginError> {
            let host = Host {
                limits: StoreLimitsBuilder::new()
                    .memory_size(self.memory_cap)
                    .instances(1)
                    .build(),
                params: params.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
                data: data
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_vec()))
                    .collect(),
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
            // data_get(name, len, ptr, cap) -> n (D-221): the block's full size, copied to `ptr` only
            // when it fits `cap`; -1 when this call has no block of that name; a pointer outside the
            // plugin's memory traps
            linker
                .func_wrap(
                    "blik",
                    "data_get",
                    |mut caller: Caller<'_, Host>,
                     name: i32,
                     len: i32,
                     ptr: i32,
                     cap: i32|
                     -> wasmtime::Result<i32> {
                        let Some(name) = read_str(&mut caller, name, len) else {
                            return Ok(-1);
                        };
                        let Some(i) = caller.data().data.iter().position(|(k, _)| *k == name)
                        else {
                            return Ok(-1);
                        };
                        let n = i32::try_from(caller.data().data[i].1.len())
                            .map_err(|_| wasmtime::Error::msg("data block over 2 GiB"))?;
                        if n > cap {
                            return Ok(n);
                        }
                        let memory = caller
                            .get_export("memory")
                            .and_then(|e| e.into_memory())
                            .ok_or_else(|| wasmtime::Error::msg("no exported memory"))?;
                        let block = std::mem::take(&mut caller.data_mut().data[i].1);
                        let wrote = memory.write(&mut caller, ptr as u32 as usize, &block);
                        caller.data_mut().data[i].1 = block;
                        wrote.map_err(|e| wasmtime::Error::msg(format!("data_get: {e}")))?;
                        Ok(n)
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
            crate::besteffort::join(watchdog, "plugin watchdog");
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
            self.measure_at(name, img, MEASURE_SIDE, cap, params)
        }

        /// The measure contract on a copy of at most `side` px on its long side.
        pub fn measure_at(
            &self,
            name: &str,
            img: &DecodedImage,
            side: u32,
            cap: u32,
            params: &[(&str, f64)],
        ) -> Result<Output<Vec<f32>>, PluginError> {
            let module = self.module(name, Contract::Measure)?;
            let small = super::shrink(img, side);
            let (mut store, instance, memory) = self.instantiate(&module, params, &[])?;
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
            self.pixel_with(name, img, params, &[])
        }

        /// The pixel contract with named byte blocks the plugin reads through `data_get` (D-221).
        pub fn pixel_with(
            &self,
            name: &str,
            img: &mut DecodedImage,
            params: &[(&str, f64)],
            data: &[(&str, &[u8])],
        ) -> Result<Output<()>, PluginError> {
            let module = self.module(name, Contract::Pixel)?;
            let (mut store, instance, memory) = self.instantiate(&module, params, data)?;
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
            let (mut store, instance, memory) = self.instantiate(&module, params, &[])?;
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

        /// The shake-risk plugin (T-100) on a picture's EXIF lines (`stats::exif_fields`): one line,
        /// or empty when there is no risk or not enough EXIF to tell.
        pub fn shake(&self, fields: &str) -> Result<Output<String>, PluginError> {
            self.metadata("shake", fields, &[])
        }

        /// The phone-processing plugin (T-095) on a picture's EXIF lines (`stats::exif_fields`): one
        /// line ("phone processing: Google (HDR+ multi-frame merge)"), or empty for a camera.
        pub fn phone(&self, fields: &str) -> Result<Output<String>, PluginError> {
            self.metadata("phone", fields, &[])
        }

        /// The genre plugin (T-094, D-272) on a picture's EXIF lines (`stats::genre_fields`): one
        /// word for `blik rename`'s `{genre}` ("landscape", "portrait", ..., "uncategorized").
        pub fn genre(&self, fields: &str) -> Result<Output<String>, PluginError> {
            self.metadata("genre", fields, &[])
        }

        /// The tilt plugin (T-099) on `img`.
        pub fn tilt(&self, img: &DecodedImage) -> Result<Output<Tilt>, PluginError> {
            let small = super::shrink_area(img, TILT_SIDE);
            let out = self.measure_at("tilt", &small, TILT_SIDE, 2, &[])?;
            let [degrees, confidence] = out.value[..] else {
                return Err(PluginError::Refused(out.value.len() as i32));
            };
            Ok(Output {
                value: Tilt {
                    degrees,
                    confidence,
                },
                log: out.log,
            })
        }

        /// The LUT plugin (T-093): `img` through `lut` (`lut::Lut::block`), in place; a preview, never
        /// saved.
        pub fn lut(&self, img: &mut DecodedImage, lut: &[u8]) -> Result<Output<()>, PluginError> {
            self.pixel_with("lut", img, &[], &[("lut", lut)])
        }

        /// The focus peaking and clipping plugin (T-092): in-focus edges green, blown highlights red,
        /// crushed shadows blue, in place; a preview, never saved.
        pub fn peaking(&self, img: &mut DecodedImage) -> Result<Output<()>, PluginError> {
            self.pixel("peaking", img, &[])
        }

        /// The screenshot-or-photo plugin (T-102) on `img`: its flat and edge shares.
        pub fn screenshot(&self, img: &DecodedImage) -> Result<Output<Screen>, PluginError> {
            let out = self.measure("screenshot", img, 2, &[])?;
            let [flat, edges] = out.value[..] else {
                return Err(PluginError::Refused(out.value.len() as i32));
            };
            Ok(Output {
                value: Screen { flat, edges },
                log: out.log,
            })
        }

        /// The dominant-colours plugin (T-103) on `img`: up to five swatches, the largest first.
        pub fn colours(&self, img: &DecodedImage) -> Result<Output<Vec<Swatch>>, PluginError> {
            let out = self.measure("colours", img, 20, &[])?;
            let value = swatches_from_values(&out.value)
                .ok_or(PluginError::Refused(out.value.len() as i32))?;
            Ok(Output {
                value,
                log: out.log,
            })
        }

        /// The assess plugin (T-091) on `img`'s 512 px area-averaged copy (D-252): an averaged copy
        /// keeps the edges' contrast that a nearest-pixel copy turns into aliasing.
        pub fn assess(&self, img: &DecodedImage) -> Result<Output<Assess>, PluginError> {
            let small = super::shrink_area(img, MEASURE_SIDE);
            let out = self.measure("assess", &small, 7, &[])?;
            let [sharpness, brightness, blown, crushed, r, g, b] = out.value[..] else {
                return Err(PluginError::Refused(out.value.len() as i32));
            };
            Ok(Output {
                value: Assess {
                    sharpness,
                    brightness,
                    blown,
                    crushed,
                    noise: [r, g, b],
                },
                log: out.log,
            })
        }

        /// The brisque plugin (T-199, D-287) on `img`'s 512 px area-averaged copy, the one assess
        /// reads: OpenCV's BRISQUE score, 0 best to 100 worst, NaN for a picture with no texture
        /// (`brisque_line`). The plugin also returns its 36 features, which blik does not show.
        pub fn brisque(&self, img: &DecodedImage) -> Result<Output<f32>, PluginError> {
            let small = super::shrink_area(img, MEASURE_SIDE);
            let out = self.measure("brisque", &small, 37, &[])?;
            let (37, Some(&score)) = (out.value.len(), out.value.first()) else {
                return Err(PluginError::Refused(out.value.len() as i32));
            };
            Ok(Output {
                value: score,
                log: out.log,
            })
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

    #[test]
    fn shrink_area_averages_and_leaves_no_seams() {
        // 7 columns into 3: columns of 0 and 210 alternate; each copy pixel is its columns' average
        let img = DecodedImage {
            width: 7,
            height: 1,
            rgba: (0..7)
                .flat_map(|i| {
                    let v = if i % 2 == 0 { 0 } else { 210 };
                    [v, v, v, 255]
                })
                .collect(),
        };
        let s = shrink_area(&img, 3);
        assert_eq!((s.width, s.height), (3, 1));
        // spans of 7 / 3: columns 0..2, 2..4, 4..7 -> (0 + 210) / 2, (0 + 210) / 2, (0 + 210 + 0) / 3
        let row: Vec<u8> = s.rgba.chunks(4).map(|p| p[0]).collect();
        assert_eq!(row, vec![105, 105, 70]);
        assert!(s.rgba.chunks(4).all(|p| p[3] == 255));
        // a smooth ramp stays smooth: no step bigger than the ramp's own
        let ramp = DecodedImage {
            width: 1000,
            height: 10,
            rgba: (0..10_000)
                .flat_map(|i| {
                    let v = ((i % 1000) / 4) as u8;
                    [v, v, v, 255]
                })
                .collect(),
        };
        let s = shrink_area(&ramp, 300);
        let row: Vec<i32> = s.rgba.chunks(4).take(300).map(|p| p[0] as i32).collect();
        assert!(row.windows(2).all(|w| (w[1] - w[0]).abs() <= 2), "{row:?}");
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
            .limits(crate::testutil::PATIENCE, 16 << 20)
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

        /// A grey frame drawn by `f` (x, y in pixels, 0..255) over 3 x 3 samples per pixel, so its
        /// edges are smooth as a camera's are.
        fn smooth(w: u32, h: u32, f: impl Fn(f32, f32) -> f32) -> DecodedImage {
            frame(w, h, |x, y| {
                let mut sum = 0.0;
                for sy in 0..3 {
                    for sx in 0..3 {
                        sum += f(
                            x as f32 + (sx as f32 + 0.5) / 3.0,
                            y as f32 + (sy as f32 + 0.5) / 3.0,
                        );
                    }
                }
                let v = (sum / 9.0).clamp(0.0, 255.0) as u8;
                [v, v, v, 255]
            })
        }

        /// Repeatable noise in -1..1 per whole pixel (an integer hash).
        fn noise(x: f32, y: f32) -> f32 {
            let mut n = (x as u32).wrapping_mul(73_856_093) ^ (y as u32).wrapping_mul(19_349_663);
            n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
            ((n ^ (n >> 16)) & 0xffff) as f32 / 32_768.0 - 1.0
        }

        /// A generated screen: a title bar, a sidebar and rows of glyph-like strokes in `ink` on
        /// `bg`, the way a file manager or an editor looks.
        fn screen(w: u32, h: u32, bg: [u8; 3], ink: [u8; 3]) -> DecodedImage {
            let bar = [bg[0] / 2 + 40, bg[1] / 2 + 40, bg[2] / 2 + 50];
            let side = [
                bg[0].saturating_sub(16),
                bg[1].saturating_sub(16),
                bg[2].saturating_sub(12),
            ];
            frame(w, h, |x, y| {
                let fill = if y < 24 {
                    bar
                } else if x < 160 {
                    side
                } else {
                    bg
                };
                // text rows 16 px apart, glyph cells 7 x 11, a space about one cell in five
                let (row, gy) = ((y.saturating_sub(30)) / 16, (y.saturating_sub(30)) % 16);
                let (cell, gx) = ((x % 160 + 8) / 7, (x % 160 + 8) % 7);
                let n = (row.wrapping_mul(7_919) ^ cell.wrapping_mul(104_729) ^ (x / 160))
                    .wrapping_mul(2_654_435_761);
                let glyph = y >= 30 && gy < 11 && gx < 6 && n % 5 != 0;
                let stroke = (gx == 1 && n & 2 != 0)
                    || (gx == 4 && n & 4 != 0)
                    || (gy == 0 && n & 8 != 0)
                    || (gy == 5 && n & 16 != 0)
                    || (gy == 10 && n & 32 != 0);
                let [r, g, b] = if glyph && stroke { ink } else { fill };
                [r, g, b, 255]
            })
        }

        /// `img` through a JPEG at `quality` and back, the way screenshots get shared.
        fn jpeg_round_trip(img: &DecodedImage, quality: u8) -> DecodedImage {
            let rgb: Vec<u8> = img
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[1], p[2]])
                .collect();
            let mut buf = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality)
                .encode(&rgb, img.width, img.height, image::ExtendedColorType::Rgb8)
                .unwrap();
            crate::decode::decode_bytes(Some("jpg"), &buf)
                .unwrap()
                .frames
                .remove(0)
                .image
        }

        #[test]
        fn screenshot_tells_generated_screens_from_the_cc0_photos() {
            let rt = Runtime::new().unwrap();
            for (bg, ink) in [
                ([255, 255, 255], [20, 20, 20]),
                ([30, 30, 36], [220, 220, 220]),
                ([240, 240, 235], [40, 40, 140]),
            ] {
                let png = screen(1280, 800, bg, ink);
                for (how, img) in [
                    ("drawn", png.clone()),
                    ("JPEG 75", jpeg_round_trip(&png, 75)),
                ] {
                    let s = rt.screenshot(&img).unwrap().value;
                    assert!(s.is_screenshot(false), "{how} screen on {bg:?}: {s:?}");
                    // a camera's EXIF wins over the pixels
                    assert!(!s.is_screenshot(true), "{how} screen on {bg:?}: {s:?}");
                }
            }
            // the ten CC0 camera photos (testdata/cc0-camera-*.jpg: 384 px copies, nearest pixel as
            // blik's own copy, JPEG 85, no EXIF; bench/sets/SOURCES.toml has their source and
            // author), judged by their pixels alone
            for k in 1..=10 {
                let name = format!("testdata/cc0-camera-{k:02}.jpg");
                let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(&name);
                let bytes = std::fs::read(&path).unwrap();
                let img = crate::decode::decode_bytes(Some("jpg"), &bytes)
                    .unwrap()
                    .frames
                    .remove(0)
                    .image;
                let s = rt.screenshot(&img).unwrap().value;
                assert!(!s.is_screenshot(false), "{name}: {s:?}");
                assert_eq!(s.line(false), None);
            }
            // one flat colour has no edges: no screenshot
            let blank = frame(400, 300, |_, _| [250, 250, 250, 255]);
            let s = rt.screenshot(&blank).unwrap().value;
            assert!(
                s.flat > 0.99 && s.edges == 0.0 && !s.is_screenshot(false),
                "{s:?}"
            );
            let s = Screen {
                flat: 0.836,
                edges: 0.09,
            };
            assert_eq!(
                s.line(false).as_deref(),
                Some("looks like a screenshot: 84 % flat, no camera EXIF")
            );
            assert_eq!(s.line(true), None);
        }

        #[test]
        fn peaking_marks_a_sharp_edge_and_not_a_blurred_one() {
            let rt = Runtime::new().unwrap();
            let green = [0, 255, 0];
            let count = |img: &DecodedImage, c: [u8; 3]| {
                img.rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| p[..3] == c)
                    .count()
            };
            // a step from grey 60 to grey 190 at x = 60, with a blown and a crushed patch
            let sharp = frame(120, 40, |x, y| {
                if (5..8).contains(&x) && (5..8).contains(&y) {
                    [254, 100, 100, 255]
                } else if (10..13).contains(&x) && (20..23).contains(&y) {
                    [1, 2, 2, 255]
                } else if x < 60 {
                    [60, 60, 60, 200]
                } else {
                    [190, 190, 190, 200]
                }
            });
            let mut out = sharp.clone();
            rt.peaking(&mut out).unwrap();
            // the two columns either side of the step, every row but the first and the last
            for y in 1..39 {
                for x in [59, 60] {
                    let i = ((y * 120 + x) * 4) as usize;
                    assert_eq!(out.rgba[i..i + 3], green, "edge at {x},{y}");
                    assert_eq!(out.rgba[i + 3], 200, "alpha kept");
                }
            }
            assert_eq!(count(&out, [255, 0, 0]), 9, "the blown patch");
            assert_eq!(count(&out, [0, 64, 255]), 9, "the crushed patch");
            // flat grey far from any edge stays as it was
            let i = ((30 * 120 + 100) * 4) as usize;
            assert_eq!(out.rgba[i..i + 4], [190, 190, 190, 200]);
            // the same step blurred by a Gaussian of 3 pixels: no green anywhere
            let phi = |z: f64| 0.5 * (1.0 + erf(z / std::f64::consts::SQRT_2));
            let soft = frame(120, 40, |x, _| {
                let v = (60.0 + 130.0 * phi((x as f64 - 59.5) / 3.0)).round() as u8;
                [v, v, v, 255]
            });
            let mut out = soft.clone();
            rt.peaking(&mut out).unwrap();
            assert_eq!(count(&out, green), 0, "a blurred edge is not in focus");
            assert_eq!(out.rgba, soft.rgba);
        }

        /// The error function (Abramowitz and Stegun 7.1.26, error under 1.5e-7): enough for a test
        /// picture's blurred step.
        fn erf(x: f64) -> f64 {
            let s = x.signum();
            let x = x.abs();
            let t = 1.0 / (1.0 + 0.327_591_1 * x);
            let y = 1.0
                - (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t
                    - 0.284_496_736)
                    * t
                    + 0.254_829_592)
                    * t
                    * (-x * x).exp();
            s * y
        }

        #[test]
        fn lut_identity_and_invert_give_the_expected_pixels() {
            let rt = Runtime::new().unwrap();
            let img = frame(64, 48, |x, y| {
                [(x * 4) as u8, (y * 5) as u8, 255 - (x * 3) as u8, 200]
            });
            // identity, at two grid sizes: every pixel back as it was
            for size in [2, 17] {
                let id = crate::lut::build(size, |c| c);
                let mut out = img.clone();
                rt.lut(&mut out, &id.block()).unwrap();
                assert_eq!(out.rgba, img.rgba, "identity {size}");
            }
            // invert: 255 - v per channel, alpha kept
            let inv = crate::lut::build(2, |[r, g, b]| [1.0 - r, 1.0 - g, 1.0 - b]);
            let mut out = img.clone();
            rt.lut(&mut out, &inv.block()).unwrap();
            for (o, i) in out
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .zip(img.rgba.as_chunks::<4>().0)
            {
                assert_eq!(*o, [255 - i[0], 255 - i[1], 255 - i[2], i[3]]);
            }
            // a LUT that is not linear: a 3-point LUT squaring each channel maps 0, about half and
            // 255 to 0, about a quarter and 255
            let sq = crate::lut::build(3, |[r, g, b]| [r * r, g * g, b * b]);
            let mut grey = frame(3, 1, |x, _| {
                [[0, 0, 0, 255], [128, 128, 128, 255], [255, 255, 255, 255]][x as usize]
            });
            rt.lut(&mut grey, &sq.block()).unwrap();
            assert_eq!(grey.rgba.as_chunks::<4>().0[0], [0, 0, 0, 255]);
            assert!(grey.rgba[4].abs_diff(64) <= 1, "{:?}", &grey.rgba[4..8]);
            assert_eq!(grey.rgba.as_chunks::<4>().0[2], [255, 255, 255, 255]);
            // no block, or a malformed one: refused, the picture untouched
            let mut out = img.clone();
            assert_eq!(
                rt.pixel("lut", &mut out, &[]).map(|o| o.value),
                Err(PluginError::Refused(-1))
            );
            assert_eq!(
                rt.lut(&mut out, &[0u8; 12]).map(|o| o.value),
                Err(PluginError::Refused(-1))
            );
            assert_eq!(out.rgba, img.rgba);
        }

        #[test]
        fn colours_finds_the_known_colours_of_a_frame_and_their_shares() {
            let rt = Runtime::new().unwrap();
            // five bands across a 500 px frame: 40, 25, 15, 12 and 8 %
            let bands: [(u32, [u8; 3]); 5] = [
                (200, [200, 30, 30]),
                (325, [30, 160, 60]),
                (400, [40, 60, 200]),
                (460, [240, 220, 40]),
                (500, [20, 20, 20]),
            ];
            let want = [0.40f32, 0.25, 0.15, 0.12, 0.08];
            let colour_at = |x: u32| bands.iter().find(|(end, _)| x < *end).unwrap().1;
            for grain in [0.0f32, 8.0] {
                let img = frame(500, 100, |x, y| {
                    let c = colour_at(x);
                    let n = noise(x as f32, y as f32) * grain;
                    let v = |k: usize| (c[k] as f32 + n).clamp(0.0, 255.0) as u8;
                    [v(0), v(1), v(2), 255]
                });
                let got = rt.colours(&img).unwrap().value;
                assert_eq!(got.len(), 5, "grain {grain}: {got:?}");
                for ((s, (_, c)), share) in got.iter().zip(&bands).zip(want) {
                    let off = (0..3).map(|k| s.rgb[k].abs_diff(c[k])).max().unwrap();
                    assert!(off <= 4, "grain {grain}: {s:?} for {c:?}");
                    assert!(
                        (s.share - share).abs() <= 0.02,
                        "grain {grain}: {s:?} for {share}"
                    );
                }
            }
            // two colours give two swatches
            let two = frame(300, 200, |x, _| {
                if x < 100 {
                    [250, 250, 250, 255]
                } else {
                    [10, 90, 10, 255]
                }
            });
            let got = rt.colours(&two).unwrap().value;
            assert_eq!(
                got.iter().map(|s| s.rgb).collect::<Vec<_>>(),
                [[10, 90, 10], [250, 250, 250]]
            );
            // transparent pixels do not count; nothing opaque gives no swatch
            let half = frame(200, 200, |x, _| {
                if x < 100 {
                    [255, 0, 0, 0]
                } else {
                    [0, 0, 255, 255]
                }
            });
            let got = rt.colours(&half).unwrap().value;
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].rgb, [0, 0, 255]);
            assert!((got[0].share - 1.0).abs() < 1e-6);
            let clear = frame(64, 64, |_, _| [9, 9, 9, 0]);
            assert!(rt.colours(&clear).unwrap().value.is_empty());
        }

        #[test]
        fn tilt_finds_a_turned_horizon_and_a_turned_wall_within_half_a_degree() {
            let rt = Runtime::new().unwrap();
            for a in [-9.0f32, -2.3, 0.0, 0.7, 3.5, 15.0] {
                let (s, c) = a.to_radians().sin_cos();
                // bright sky over dark ground, the horizon through the middle turned clockwise by `a`,
                // both with a little texture
                let horizon = smooth(900, 600, |x, y| {
                    let d = -(x - 450.0) * s + (y - 300.0) * c;
                    (if d < 0.0 { 200.0 } else { 70.0 }) + noise(x, y) * 12.0
                });
                let t = rt.tilt(&horizon).unwrap().value;
                assert!(
                    (t.degrees - a).abs() <= 0.5 && t.confidence >= Tilt::CONFIDENT,
                    "horizon at {a}: {t:?}"
                );
                // a wall of upright boards 50 px wide, turned the same way
                let wall = smooth(800, 800, |x, y| {
                    let d = (x - 400.0) * c + (y - 400.0) * s;
                    if (d / 50.0).floor().rem_euclid(2.0) < 1.0 {
                        180.0
                    } else {
                        90.0
                    }
                });
                let t = rt.tilt(&wall).unwrap().value;
                assert!(
                    (t.degrees - a).abs() <= 0.5 && t.confidence >= Tilt::CONFIDENT,
                    "wall at {a}: {t:?}"
                );
            }
            // the hint's words
            let t = |degrees| Tilt {
                degrees,
                confidence: 0.9,
            };
            assert_eq!(
                t(2.34).line().as_deref(),
                Some("tilted 2.3 degrees clockwise")
            );
            assert_eq!(
                t(-0.7).line().as_deref(),
                Some("tilted 0.7 degrees counter-clockwise")
            );
            assert_eq!(t(0.2).line(), None, "level");
            // no dominant lines: noise, and a flat frame
            let grain = smooth(600, 400, |x, y| 128.0 + noise(x, y) * 90.0);
            let t = rt.tilt(&grain).unwrap().value;
            assert!(t.line().is_none(), "noise: {t:?}");
            let flat = frame(300, 200, |_, _| [90, 90, 90, 255]);
            assert_eq!(rt.tilt(&flat).unwrap().value.line(), None);
        }

        /// The brisque test frames (T-199): four of assess's, which cv2 scored as PNG.
        const BRISQUE_FRAMES: [&str; 4] = ["noise", "sharp", "blurred", "gradient"];

        #[test]
        fn brisque_gives_opencvs_score_on_the_same_pixels() {
            // cv2.quality.QualityBRISQUE (opencv 5.0.0-13, the LIVE model) on these frames written
            // as PNG by `brisque_dump_for_opencv` (scripts/brisque-check.py, journal 0295)
            let want: [(&str, f32); 4] = [
                ("noise", 83.4284),
                ("sharp", 100.0),
                ("blurred", 89.8983),
                ("gradient", 100.0),
            ];
            let rt = Runtime::new().unwrap();
            for (name, want) in want {
                let got = rt.brisque(&assess_frame(name)).unwrap().value;
                // the done-when allows 1 point; wasm's float is deterministic, so a drift here is
                // a change in the arithmetic (the CC0 photos: 0.0234 at most, journal 0295)
                assert!((got - want).abs() < 0.05, "{name}: blik {got}, cv2 {want}");
            }
            // a side under 16 px is refused, never a score from a few pixels
            let thin = frame(15, 40, |x, _| [(x * 17) as u8, 0, 0, 255]);
            assert!(
                matches!(rt.brisque(&thin), Err(PluginError::Refused(-2))),
                "{:?}",
                rt.brisque(&thin)
            );
            // one flat colour has no texture to rate
            let flat = frame(64, 48, |_, _| [128, 128, 128, 255]);
            let flat = rt.brisque(&flat).unwrap().value;
            assert_eq!(brisque_line(flat), BRISQUE_FLAT, "{flat}");
            assert_eq!(brisque_line(23.44), "BRISQUE 23.4 (0 best, 100 worst)");
        }

        /// For scripts/brisque-check.py: with BLIK_BRISQUE_DUMP=DIR, each test frame and the 512 px
        /// area copy of each photo of bench/images/public-camera (when fetched) as DIR/NAME.png, and
        /// blik's score of each in DIR/scores.tsv. Ignored: the script runs it.
        #[test]
        #[ignore]
        fn brisque_dump_for_opencv() {
            let dir = std::path::PathBuf::from(std::env::var("BLIK_BRISQUE_DUMP").unwrap());
            let rt = Runtime::new().unwrap();
            let mut pictures: Vec<(String, DecodedImage)> = BRISQUE_FRAMES
                .iter()
                .map(|n| (n.to_string(), assess_frame(n)))
                .collect();
            let set = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../bench/images/public-camera");
            let mut photos: Vec<_> = std::fs::read_dir(&set)
                .map(|d| d.flatten().map(|e| e.path()).collect())
                .unwrap_or_default();
            photos.retain(|p| p.extension().is_some_and(|e| e == "jpg"));
            photos.sort();
            for p in photos {
                let bytes = std::fs::read(&p).unwrap();
                let frames = crate::decode::decode_bytes(Some("jpg"), &bytes).unwrap();
                let name = p.file_stem().unwrap().to_string_lossy().into_owned();
                pictures.push((name, frames.frames[0].image.clone()));
            }
            let mut tsv = String::new();
            for (name, img) in pictures {
                let score = rt.brisque(&img).unwrap().value;
                let small = shrink_area(&img, MEASURE_SIDE);
                image::RgbaImage::from_raw(small.width, small.height, small.rgba)
                    .unwrap()
                    .save(dir.join(format!("{name}.png")))
                    .unwrap();
                tsv.push_str(&format!("{name}\t{score}\n"));
            }
            std::fs::write(dir.join("scores.tsv"), tsv).unwrap();
        }

        /// The assess test frames (T-091); the same generators as the scratch crate that ran
        /// Luminary's own `assess.rs` functions for the reference numbers (journal 0259).
        fn assess_frame(name: &str) -> DecodedImage {
            let grey = |v: u8| [v, v, v, 255];
            match name {
                "noise" => {
                    let mut s = 1u32;
                    let mut lcg = move || {
                        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        (s >> 24) as u8
                    };
                    let mut rgba = Vec::new();
                    for _ in 0..160 * 120 {
                        rgba.extend_from_slice(&[lcg(), lcg(), lcg(), 255]);
                    }
                    DecodedImage {
                        width: 160,
                        height: 120,
                        rgba,
                    }
                }
                "stripes" => frame(100, 100, |x, _| grey(if x % 2 == 0 { 0 } else { 255 })),
                "gradient" => frame(200, 200, |x, y| [x as u8, y as u8, 128, 255]),
                "sharp" => frame(192, 128, |x, y| {
                    grey(if (x / 16 + y / 16) % 2 == 0 { 40 } else { 220 })
                }),
                "blurred" => {
                    let s = assess_frame("sharp");
                    let (w, h) = (s.width as i32, s.height as i32);
                    frame(s.width, s.height, |x, y| {
                        let (mut acc, mut n) = (0u32, 0u32);
                        for dy in -3i32..=3 {
                            for dx in -3i32..=3 {
                                let (sx, sy) = (x as i32 + dx, y as i32 + dy);
                                if sx >= 0 && sy >= 0 && sx < w && sy < h {
                                    acc += s.rgba[((sy * w + sx) * 4) as usize] as u32;
                                    n += 1;
                                }
                            }
                        }
                        grey((acc / n) as u8)
                    })
                }
                "blown" => frame(100, 100, |_, _| [252, 253, 254, 255]),
                "dark" => frame(100, 100, |_, _| [2, 3, 1, 255]),
                _ => unreachable!("{name}"),
            }
        }

        #[test]
        fn assess_gives_luminarys_own_numbers_on_the_same_pixels() {
            // Luminary's `laplacian_variance`, `exposure_stats` and `channel_noise` (assess.rs at
            // 8491de3, verbatim, image 0.25.10's `to_luma8`, x86_64 release) on these frames, as
            // f32: sharpness, brightness, blown, crushed, noise r, g, b (journal 0259).
            let want: [(&str, [f32; 7]); 7] = [
                (
                    "noise",
                    [
                        61668.457,
                        127.261406,
                        0.00010416667,
                        0.00020833334,
                        259.0,
                        261.0,
                        255.0,
                    ],
                ),
                (
                    "stripes",
                    [260100.0, 127.5, 0.5, 0.5, 1020.0, 1020.0, 1020.0],
                ),
                ("gradient", [1.8455005, 101.55712, 0.0, 0.0, 0.0, 0.0, 0.0]),
                ("sharp", [8185.263, 130.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
                ("blurred", [127.52164, 129.72046, 0.0, 0.0, 0.0, 0.0, 0.0]),
                ("blown", [0.0, 253.0, 1.0, 0.0, 0.0, 0.0, 0.0]),
                ("dark", [0.0, 3.0, 0.0, 1.0, 0.0, 0.0, 0.0]),
            ];
            let rt = Runtime::new().unwrap();
            for (name, want) in want {
                let a = rt.assess(&assess_frame(name)).unwrap().value;
                let got = [
                    a.sharpness,
                    a.brightness,
                    a.blown,
                    a.crushed,
                    a.noise[0],
                    a.noise[1],
                    a.noise[2],
                ];
                assert_eq!(got, want, "{name}");
            }
        }

        #[test]
        fn assess_tells_sharp_from_blurred_and_sees_blown_and_crushed_frames() {
            let rt = Runtime::new().unwrap();
            let a = |name| rt.assess(&assess_frame(name)).unwrap().value;
            let (sharp, blurred) = (a("sharp"), a("blurred"));
            assert!(
                sharp.sharpness > 10.0 * blurred.sharpness,
                "{sharp:?} {blurred:?}"
            );
            assert!(a("blown").blown >= 0.9 && a("blown").crushed == 0.0);
            assert!(a("dark").crushed >= 0.9 && a("dark").blown == 0.0);
            // a frame over 512 px is measured on its area-averaged copy (D-252), not a nearest one
            let big = frame(1024, 768, |x, y| {
                let v = if (x / 7 + y / 5) % 2 == 0 { 30 } else { 230 };
                [v, v, v, 255]
            });
            let small = shrink_area(&big, MEASURE_SIDE);
            assert_eq!((small.width, small.height), (512, 384));
            assert_eq!(
                rt.assess(&big).unwrap().value,
                rt.assess(&small).unwrap().value
            );
            assert_ne!(
                rt.assess(&big).unwrap().value,
                rt.assess(&shrink(&big, MEASURE_SIDE)).unwrap().value
            );
            // the line's words
            let line = Assess {
                sharpness: 412.4,
                brightness: 118.2,
                blown: 0.003,
                crushed: 0.012,
                noise: [2.0, 1.0, 3.0],
            }
            .line();
            assert_eq!(
                line,
                "sharp 412, mean 118, blown 0.3 %, crushed 1.2 %, noise 2 / 1 / 3"
            );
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
        fn genre_follows_luminarys_tree_in_order() {
            let rt = Runtime::new().unwrap();
            let genre = |fields: &str| rt.genre(fields).unwrap().value;
            // Luminary's genre.rs tests at 2a259c6, the same inputs as key=value lines
            assert_eq!(
                genre("FocalLength=24\nISO=3200\nExposureTime=30/1"),
                "astro"
            );
            assert_eq!(genre("FocalLength=35\nISO=6400\nExposureTime=1/2"), "night");
            assert_eq!(
                genre("FocalLength=100\nLensModel=EF100mm f/2.8L Macro IS USM"),
                "macro"
            );
            assert_eq!(
                genre("FocalLength=50\nLensModel=AF-S Micro NIKKOR 60mm"),
                "uncategorized"
            );
            assert_eq!(genre("FocalLength=60\nLensModel=Mikro 60mm"), "macro");
            assert_eq!(
                genre("FocalLength=85\nISO=200\nExposureTime=1/200"),
                "portrait"
            );
            assert_eq!(
                genre("FocalLength=400\nISO=800\nExposureTime=1/1000"),
                "wildlife"
            );
            assert_eq!(
                genre("FocalLength=16\nISO=100\nExposureTime=1/125"),
                "landscape"
            );
            assert_eq!(genre("FocalLength=35\nGPS=1"), "street");
            assert_eq!(
                genre("FocalLength=35"),
                "uncategorized",
                "35 mm without GPS"
            );
            assert_eq!(
                genre("FocalLength=24\nGPS=1"),
                "landscape",
                "24 mm is wide first"
            );
            assert_eq!(genre("FocalLength=30\nGPS=1"), "architecture");
            // 70 mm: not a portrait (85+), so the fast shutter makes it sports
            assert_eq!(genre("FocalLength=70\nExposureTime=1/2000"), "sports");
            // blik's change: the Flash tag's fired bit, where Luminary reads exiftool's maker note
            assert_eq!(genre("FocalLength=35\nFlash=fired"), "event");
            assert_eq!(
                genre("FocalLength=24\nFlash=fired"),
                "event",
                "flash before landscape"
            );
            assert_eq!(genre(""), "uncategorized", "no EXIF");
        }

        #[test]
        fn phone_matches_luminarys_detect_per_vendor() {
            let rt = Runtime::new().unwrap();
            let phone = |make: &str, model: &str, software: &str| {
                let f =
                    format!("Make={make}\nModel={model}\nSoftware={software}\nExposureTime=1/30");
                rt.phone(&f).unwrap().value
            };
            // Luminary's eight tests (comp_photo.rs at b36c2c1): the same vendor, detected or not
            assert_eq!(
                phone("Google", "Pixel 8a", "HDR+ 1.0.540532219zd"),
                "phone processing: Google (HDR+ multi-frame merge)"
            );
            assert_eq!(
                phone("Apple", "iPhone 15 Pro", "17.4.1"),
                "phone processing: Apple (Smart HDR / Deep Fusion)"
            );
            assert_eq!(
                phone("SAMSUNG", "SM-S918B", "S918BXXS4BXA1"),
                "phone processing: Samsung (Multi-frame noise reduction)"
            );
            assert_eq!(
                phone("OnePlus", "OnePlus 7 Pro", "OxygenOS 12.1"),
                "phone processing: OnePlus"
            );
            assert_eq!(phone("Panasonic", "DMC-G80", ""), "");
            assert_eq!(phone("", "", "SilverFast 8"), "");
            assert_eq!(phone("Canon", "EOS R5", ""), "");
            // each vendor's own signature
            assert_eq!(
                phone("Apple", "iPhone 15 Pro", "Apple ProRAW"),
                "phone processing: Apple (ProRAW: demosaiced, not true raw)"
            );
            assert_eq!(
                phone("samsung", "SM-G991B", "G991BXXU5 Scene Optimizer"),
                "phone processing: Samsung (Scene Optimizer AI)"
            );
            assert_eq!(
                phone("OnePlus", "IN2023", "Nightscape"),
                "phone processing: OnePlus (Nightscape multi-frame merge)"
            );
            assert_eq!(phone("Google", "Pixel 8a", "Camera DNG"), "");
            assert_eq!(
                phone("Google", "Pixel 8a", "Google Camera 9.2"),
                "phone processing: Google"
            );
            // a generic phone is named by its make
            assert_eq!(
                phone("Xiaomi", "23078PND5G", "MIUI"),
                "phone processing: Xiaomi"
            );
            // blik's change: Sony's cameras are not phones, its Xperias are
            assert_eq!(phone("SONY", "ILCE-7M3", "ILCE-7M3 v3.10"), "");
            assert_eq!(phone("SONY", "DSC-RX100M7", ""), "");
            assert_eq!(phone("SONY", "ZV-1", ""), "");
            assert_eq!(phone("Sony", "XQ-AT51", ""), "phone processing: Sony");
            // T-205: Handycams and action cams (HDR-), the ILX-LR1, as exiftool's Sony tables name them
            assert_eq!(phone("SONY", "HDR-CX130E", ""), "");
            assert_eq!(phone("SONY", "HDR-AS15", ""), "");
            assert_eq!(phone("SONY", "ILX-LR1", ""), "");
            // older Xperia model codes stay phones
            for model in ["C6903", "D6603", "G8341", "J9110", "SO-51A", "SOG01"] {
                assert_eq!(
                    phone("Sony", model, ""),
                    "phone processing: Sony",
                    "{model}"
                );
            }
            // no EXIF at all
            assert_eq!(rt.phone("").unwrap().value, "");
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
                ("hog", Contract::Measure, &hog),
                ("refuse", Contract::Measure, &refuse),
            ]);
            let img = frame(4, 4, |_, _| [1, 2, 3, 255]);
            assert!(matches!(
                rt.measure("crash", &img, 4, &[]),
                Err(PluginError::Trap(_))
            ));
            let t = Instant::now();
            let short = Runtime::with_modules(vec![(
                "hang".into(),
                Contract::Measure,
                wat::parse_str(&hang).unwrap(),
            )])
            .unwrap()
            .limits(Duration::from_millis(300), 16 << 20);
            assert_eq!(
                short.measure("hang", &img, 4, &[]),
                Err(PluginError::Timeout)
            );
            assert!(
                t.elapsed() < crate::testutil::PATIENCE,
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
