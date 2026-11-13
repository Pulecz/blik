//! The frames a clip tile's core kept (T-266, D-308, D-311): copies of its target in textures of
//! blik's own, so a step back to one of them shows it without asking mpv. Which frame a copy holds
//! is the clip transport's to say (D-311); the ring only stores and shows them.

use blik_core::clip_screens::RingKeys;
use eframe::glow::{self, HasContext};

/// One kept frame's storage: a texture the size of the core's target and its framebuffer. Plain
/// OpenGL objects, never registered with eframe, so they can be freed.
struct Slot {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
}

pub(super) struct Ring {
    keys: RingKeys,
    size: (i32, i32),
    /// Made at the first frame kept in them.
    slots: Vec<Option<Slot>>,
    /// The kept frame copied into the core's target now; the core draws nothing over it until it is
    /// let go (`Video::show_live`).
    pub(super) showing: Option<i64>,
}

impl Ring {
    pub(super) fn new(frames: usize, size: (i32, i32)) -> Ring {
        Ring {
            keys: RingKeys::new(frames),
            size,
            slots: (0..frames).map(|_| None).collect(),
            showing: None,
        }
    }

    /// The ring holds `frames` frames of `size`.
    pub(super) fn fits(&self, frames: usize, size: (i32, i32)) -> bool {
        self.keys.capacity() == frames && self.size == size
    }

    pub(super) fn has(&self, frame: i64) -> bool {
        self.keys.slot_of(frame).is_some()
    }

    pub(super) fn kept(&self) -> usize {
        self.keys.kept()
    }

    /// The video memory its slots take now.
    pub(super) fn bytes(&self) -> u64 {
        let made = self.slots.iter().flatten().count() as u64;
        let (w, h) = self.size;
        made * u64::from(w.unsigned_abs()) * u64::from(h.unsigned_abs()) * 4
    }

    /// Nothing kept, nothing shown; the slots stay for the next frames at this size.
    pub(super) fn clear(&mut self) {
        self.keys.clear();
        self.showing = None;
    }

    /// Copy the core's target (`from`, at the ring's size) into the slot for `frame`.
    pub(super) fn keep(&mut self, gl: &glow::Context, from: glow::Framebuffer, frame: i64) {
        let Some(i) = self.keys.place(frame) else {
            return;
        };
        let size = self.size;
        let slot = self.slots[i].get_or_insert_with(|| make_slot(gl, size));
        blit(gl, from, slot.fbo, size);
    }

    /// Copy the kept `frame` into the core's target (`into`); false when it is not kept.
    pub(super) fn show(&mut self, gl: &glow::Context, into: glow::Framebuffer, frame: i64) -> bool {
        let Some(slot) = self
            .keys
            .slot_of(frame)
            .and_then(|i| self.slots[i].as_ref())
        else {
            return false;
        };
        blit(gl, slot.fbo, into, self.size);
        self.showing = Some(frame);
        true
    }

    /// Free every slot (on the current context): the ring is going or changing size.
    pub(super) fn free(&mut self, gl: &glow::Context) {
        for slot in self.slots.iter_mut().filter_map(Option::take) {
            // SAFETY: our own objects on the current context, deleted once
            unsafe {
                gl.delete_framebuffer(slot.fbo);
                gl.delete_texture(slot.tex);
            }
        }
        self.clear();
    }
}

fn make_slot(gl: &glow::Context, size: (i32, i32)) -> Slot {
    // SAFETY: plain object creation on the current context
    unsafe {
        let tex = gl.create_texture().expect("a GL texture");
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            size.0,
            size.1,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        let fbo = gl.create_framebuffer().expect("a GL framebuffer");
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(tex),
            0,
        );
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.bind_texture(glow::TEXTURE_2D, None);
        Slot { fbo, tex }
    }
}

/// Copy one framebuffer's pixels into another of the same size, on the GPU.
fn blit(gl: &glow::Context, from: glow::Framebuffer, to: glow::Framebuffer, size: (i32, i32)) {
    // SAFETY: our own framebuffers on the current context; the scissor test (which clips a blit) is
    // put back as found, and eframe's own framebuffer bound again
    unsafe {
        let scissor = gl.is_enabled(glow::SCISSOR_TEST);
        gl.disable(glow::SCISSOR_TEST);
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(from));
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(to));
        gl.blit_framebuffer(
            0,
            0,
            size.0,
            size.1,
            0,
            0,
            size.0,
            size.1,
            glow::COLOR_BUFFER_BIT,
            glow::NEAREST,
        );
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        if scissor {
            gl.enable(glow::SCISSOR_TEST);
        }
    }
}
