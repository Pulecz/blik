mod app_icon;
mod epi_integration;
mod event_loop_context;
pub mod run;

#[cfg(target_os = "macos")]
pub(crate) mod macos;

/// File storage which can be used by native backends.
#[cfg(feature = "persistence")]
pub mod file_storage;

pub(crate) mod winit_integration;

#[cfg(feature = "glow")]
mod glow_integration;

#[cfg(feature = "wgpu_no_default_features")]
mod wgpu_integration;

// blik's vendor change 2 (BLIK-NOTE.md, O-13): `--verbose` start timers. Once the app passes its own
// start instant to `set_start_stamps`, the native wgpu start prints `blik: t_<step>=<ms since it>` at
// each step, so blik's toolkit start (main() to App::new) splits into its parts. Leaves with the vendor.
static START_STAMPS: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// Print the native start steps as `blik: t_<step>=<ms since t0>` on stdout (blik's `--verbose`).
pub fn set_start_stamps(t0: std::time::Instant) {
    START_STAMPS.set(t0).ok();
}

#[cfg(feature = "wgpu_no_default_features")]
pub(crate) fn start_stamp(step: &str) {
    if let Some(t0) = START_STAMPS.get() {
        println!("blik: t_{step}={}", t0.elapsed().as_millis());
    }
}
