//! Plain view math, toolkit-agnostic (no egui types). A front-end maps these onto its own vectors.

/// The scale that fits an `img_w` x `img_h` image inside an `area_w` x `area_h` region (letterboxed - the
/// smaller of the two axis ratios). Returns 1.0 for a degenerate image.
pub fn fit_scale(img_w: u32, img_h: u32, area_w: f32, area_h: f32) -> f32 {
    if img_w == 0 || img_h == 0 {
        return 1.0;
    }
    (area_w / img_w as f32).min(area_h / img_h as f32)
}

/// The zoom/pan the viewer holds on top of fit-to-window. `zoom` multiplies the fit scale (1.0 = exactly
/// fit); `pan` is the pixel offset of the image center from the region center.
#[derive(Debug, Clone, Copy)]
pub struct ViewState {
    pub zoom: f32,
    pub pan: (f32, f32),
}

impl Default for ViewState {
    fn default() -> Self {
        ViewState {
            zoom: 1.0,
            pan: (0.0, 0.0),
        }
    }
}

impl ViewState {
    /// Back to fit-to-window, centered.
    pub fn reset(&mut self) {
        *self = ViewState::default();
    }

    /// Multiply the zoom, clamped to a sane viewer range.
    pub fn zoom_by(&mut self, factor: f32) {
        self.zoom = (self.zoom * factor).clamp(0.05, 50.0);
    }

    /// Add to the pan offset.
    pub fn pan_by(&mut self, dx: f32, dy: f32) {
        self.pan.0 += dx;
        self.pan.1 += dy;
    }
}
