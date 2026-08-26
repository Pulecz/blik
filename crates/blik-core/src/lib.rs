//! blik-core - shared core for the blik image viewer/organizer.
//!
//! STATUS: design-program STUB. No real logic yet. Application code is gated behind the blocking
//! spikes S1-S5 (see DESIGN.md section 6). This file only sketches the toolkit-agnostic seam that the
//! GUI/CLI/TUI front-ends will sit on, so the workspace compiles and the architecture stays legible.

/// A decoded image held in memory: 8-bit RGBA pixels plus dimensions.
///
/// Placeholder shape only. The real type (color depth, animation frames, ICC handling) is decided
/// during spikes S2/S3. Kept dependency-free on purpose for now.
#[derive(Debug, Clone)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    /// Row-major RGBA8; length == width * height * 4. Empty in the stub.
    pub rgba: Vec<u8>,
}

/// The pluggable decode seam (DESIGN.md D-4): every format backend implements this. A future RAW
/// backend (libraw) slots in here without touching callers. Real decoders arrive with the format
/// spike (S3); this trait only fixes the shape.
pub trait Decoder {
    /// Lowercase extensions this decoder claims, e.g. `["jpg", "jpeg"]`.
    fn extensions(&self) -> &'static [&'static str];

    /// Decode raw file bytes into pixels. `Err` carries a human-readable reason for now.
    fn decode(&self, bytes: &[u8]) -> Result<DecodedImage, String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoded_image_len_invariant_holds_for_empty() {
        let img = DecodedImage {
            width: 0,
            height: 0,
            rgba: Vec::new(),
        };
        assert_eq!(img.rgba.len(), (img.width * img.height * 4) as usize);
    }
}
