//! The colour table and the focus peaking tried on a picture without writing it.

use crate::App;
#[cfg(feature = "wasm")]
use std::time::Instant;

impl App {
    /// A line that stays until the next command: a failure, a refusal, a wait (H-59).
    /// shift+l (T-093): off, then each LUT in `luts/` by name, then off again; the status line
    /// names it. A preview only: the file on disk never changes.
    pub(crate) fn lut_next(&mut self) {
        #[cfg(feature = "wasm")]
        if self.show_lut {
            let mut warn = None;
            if self.luts.is_none() {
                let Some(dir) = blik_core::lut::dir() else {
                    self.alert("no LUTs: blik has no config folder");
                    return;
                };
                let mut good = Vec::new();
                let mut bad = Vec::new();
                for (name, lut) in blik_core::lut::load_dir(&dir) {
                    match lut {
                        Ok(l) => good.push((name, std::sync::Arc::new(l.block()))),
                        Err(e) => {
                            eprintln!("blik: lut {name}: {e}");
                            bad.push(format!("{name}: {e}"));
                        }
                    }
                }
                // loud; the good ones still cycle
                warn = bad
                    .first()
                    .map(|first| format!("{} LUT(s) not read, first {first}", bad.len()));
                if good.is_empty() {
                    self.alert(warn.unwrap_or_else(|| {
                        format!("no LUTs: put .cube files in {}", dir.display())
                    }));
                    return;
                }
                self.luts = Some(good);
            }
            let n = self.luts.as_ref().map_or(0, Vec::len);
            self.lut_on = match self.lut_on {
                None => Some(0),
                Some(i) if i + 1 < n => Some(i + 1),
                Some(_) => None,
            };
            match self.lut_on {
                Some(i) => {
                    let name = self
                        .luts
                        .as_ref()
                        .map(|l| l[i].0.clone())
                        .unwrap_or_default();
                    let tiled = if self.tiles.is_some() {
                        ", not on a tiled strip"
                    } else {
                        ""
                    };
                    let line = format!("LUT: {name} (preview, not saved{tiled})");
                    match warn {
                        Some(w) => self.alert(format!("{line}; {w}")),
                        None => self.status = Some(line),
                    }
                }
                None => {
                    self.luts = None;
                    self.status = Some("LUT off".to_string());
                }
            }
            return;
        }
        self.alert("LUT preview is off: [plugins] wasm and lut");
    }

    /// The shown frame through the LUT that is on (T-093), shrunk to `max_tex` first so the plugin
    /// works on no more pixels than the screen gets; None when no LUT is on or it failed (the
    /// failure is said, and the LUT turned off).
    pub(crate) fn lut_preview(
        &mut self,
        img: &blik_core::DecodedImage,
    ) -> Option<blik_core::DecodedImage> {
        #[cfg(feature = "wasm")]
        if let Some(i) = self.lut_on {
            let (name, block) = self.luts.as_ref()?.get(i)?.clone();
            let t = Instant::now();
            let mut copy = if img.width > self.max_tex || img.height > self.max_tex {
                blik_core::downscale_to_fit(img, self.max_tex)
            } else {
                img.clone()
            };
            let rt = self.plugin_rt.get_or_insert_with(|| {
                blik_core::plugin::Runtime::new().map_err(|e| e.to_string())
            });
            let res = match rt {
                Ok(rt) => rt.lut(&mut copy, &block).map_err(|e| e.to_string()),
                Err(e) => Err(e.clone()),
            };
            if self.verbose {
                println!(
                    "blik: lut {name} {}x{} {:.1} ms{}",
                    copy.width,
                    copy.height,
                    t.elapsed().as_secs_f64() * 1000.0,
                    res.as_ref()
                        .err()
                        .map(|e| format!(" ({e})"))
                        .unwrap_or_default()
                );
            }
            return match res {
                Ok(_) => Some(copy),
                Err(e) => {
                    self.lut_on = None;
                    self.luts = None;
                    self.alert(format!("LUT {name}: {e}"));
                    None
                }
            };
        }
        #[cfg(not(feature = "wasm"))]
        let _ = img;
        None
    }

    /// shift+f (T-092): focus peaking and clipping on / off; the status line says which colour is what.
    /// A preview only: the file on disk never changes.
    pub(crate) fn peaking_toggle(&mut self) {
        #[cfg(feature = "wasm")]
        if self.show_peaking {
            self.peaking_on = !self.peaking_on;
            self.status = Some(if self.peaking_on {
                let tiled = if self.tiles.is_some() {
                    ", not on a tiled strip"
                } else {
                    ""
                };
                format!(
                    "Focus peaking: sharp edges green, blown red, crushed blue (preview, not saved{tiled})"
                )
            } else {
                "Focus peaking off".to_string()
            });
            return;
        }
        self.alert("Focus peaking is off: [plugins] wasm and peaking");
    }

    /// `img` (the shown frame, or its LUT preview) with focus peaking and clipping marked (T-092),
    /// shrunk to `max_tex` first; None when peaking is off or failed (the failure is said, and
    /// peaking turned off).
    pub(crate) fn peaking_preview(
        &mut self,
        img: &blik_core::DecodedImage,
    ) -> Option<blik_core::DecodedImage> {
        #[cfg(feature = "wasm")]
        if self.peaking_on {
            let t = Instant::now();
            let mut copy = if img.width > self.max_tex || img.height > self.max_tex {
                blik_core::downscale_to_fit(img, self.max_tex)
            } else {
                img.clone()
            };
            let rt = self.plugin_rt.get_or_insert_with(|| {
                blik_core::plugin::Runtime::new().map_err(|e| e.to_string())
            });
            let res = match rt {
                Ok(rt) => rt.peaking(&mut copy).map_err(|e| e.to_string()),
                Err(e) => Err(e.clone()),
            };
            if self.verbose {
                println!(
                    "blik: peaking {}x{} {:.1} ms{}",
                    copy.width,
                    copy.height,
                    t.elapsed().as_secs_f64() * 1000.0,
                    res.as_ref()
                        .err()
                        .map(|e| format!(" ({e})"))
                        .unwrap_or_default()
                );
            }
            return match res {
                Ok(_) => Some(copy),
                Err(e) => {
                    self.peaking_on = false;
                    self.alert(format!("Focus peaking: {e}"));
                    None
                }
            };
        }
        #[cfg(not(feature = "wasm"))]
        let _ = img;
        None
    }
}
