//! Brightness and contrast of what is on screen (T-554, DESIGN 50): a curve over the colours of a texture. The
//! decoded picture, its file, the histogram and every copy know nothing of it.

use crate::DecodedImage;

/// What a key press adds or takes.
pub const STEP: i32 = 5;
/// The most either way, as mpv has it.
const MOST: i32 = 100;

/// mpv's two numbers, -100 to 100: contrast multiplies (100 doubles, -100 is black), brightness adds (100 is the
/// whole range), black staying black under contrast alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tone {
    pub brightness: i32,
    pub contrast: i32,
}

impl Tone {
    /// The picture as it is.
    pub fn is_plain(self) -> bool {
        self == Tone::default()
    }

    pub fn plus(self, brightness: i32, contrast: i32) -> Tone {
        Tone {
            brightness: (self.brightness + brightness).clamp(-MOST, MOST),
            contrast: (self.contrast + contrast).clamp(-MOST, MOST),
        }
    }

    fn curve(self) -> [u8; 256] {
        let gain = (100 + self.contrast) as f32 / 100.0;
        let add = self.brightness as f32 * 255.0 / 100.0;
        std::array::from_fn(|v| (v as f32 * gain + add).round().clamp(0.0, 255.0) as u8)
    }

    /// RGBA pixels as this shows them; how much shows through stays.
    pub fn over(self, rgba: &mut [u8]) {
        let curve = self.curve();
        for px in rgba.as_chunks_mut::<4>().0 {
            for v in &mut px[..3] {
                *v = curve[usize::from(*v)];
            }
        }
    }

    /// A copy of `img` as this shows it.
    pub fn picture(self, img: &DecodedImage) -> DecodedImage {
        let mut out = img.clone();
        let threads = crate::colour::threads_for(img);
        let done = crate::srgb::in_bands(&mut out.rgba, img.width as usize * 4, threads, |band| {
            self.over(band);
            Ok(())
        });
        debug_assert!(done.is_ok(), "a curve never fails: {done:?}");
        out
    }

    /// `brightness +10, contrast -5`.
    pub fn words(self) -> String {
        format!(
            "brightness {:+}, contrast {:+}",
            self.brightness, self.contrast
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(t: Tone, v: u8) -> u8 {
        let mut px = [v, v, v, 7];
        t.over(&mut px);
        assert_eq!((px[0], px[1], px[3]), (px[2], px[2], 7));
        px[0]
    }

    #[test]
    fn contrast_multiplies_and_brightness_adds_as_mpv_does() {
        let plain = Tone::default();
        assert!((0..=255).all(|v| seen(plain, v) == v));
        let more = plain.plus(0, 50);
        assert_eq!([0, 40, 100, 200].map(|v| seen(more, v)), [0, 60, 150, 255]);
        let less = plain.plus(0, -50);
        assert_eq!([0, 40, 255].map(|v| seen(less, v)), [0, 20, 128]);
        let light = plain.plus(20, 0);
        assert_eq!([0, 100, 250].map(|v| seen(light, v)), [51, 151, 255]);
        assert_eq!([10, 100].map(|v| seen(plain.plus(-20, 0), v)), [0, 49]);
    }

    #[test]
    fn it_stops_at_a_hundred_and_steps_back_from_there() {
        let mut t = Tone::default();
        for _ in 0..30 {
            t = t.plus(STEP, -STEP);
        }
        assert_eq!(
            t,
            Tone {
                brightness: 100,
                contrast: -100
            }
        );
        assert_eq!(t.words(), "brightness +100, contrast -100");
        assert_eq!(t.plus(-STEP, 0).brightness, 95);
        assert!(!t.is_plain());
    }

    #[test]
    fn a_large_picture_is_the_same_in_bands() {
        let (width, height) = (3000, 2000);
        let rgba: Vec<u8> = (0..width * height * 4).map(|i| (i % 251) as u8).collect();
        let img = DecodedImage {
            width,
            height,
            rgba,
        };
        let t = Tone::default().plus(15, 40);
        let mut whole = img.rgba.clone();
        t.over(&mut whole);
        assert!(t.picture(&img).rgba == whole);
    }
}
