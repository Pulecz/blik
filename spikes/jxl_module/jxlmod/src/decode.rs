// The decode both builds run, shared as source so the module and the linked reference do the same work:
// blik-core's way (decode.rs `jxl`), event by event, the size checked at the basic info.
use jpegxl_rs::decode::{ColorProfileTarget, Event, Events, PixelFormat};
use jpegxl_rs::{decoder_builder, ResizableRunner};
use jpegxl_sys::common::types::JxlDataType;

pub struct Decoded {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub icc: Vec<u8>,
}

fn profile(bytes: &[u8]) -> Vec<u8> {
    let Ok(mut decoder) = decoder_builder().build() else { return Vec::new() };
    let Ok(mut session) = decoder.session(Events::COLOR_ENCODING) else { return Vec::new() };
    let mut input = bytes;
    loop {
        match session.process(&mut input) {
            Ok(Event::ColorEncoding) => return session.icc_profile(ColorProfileTarget::Data).unwrap_or_default(),
            Ok(Event::NeedMoreInput | Event::Success) | Err(_) => return Vec::new(),
            Ok(_) => {}
        }
    }
}

pub fn decode(bytes: &[u8], max_mb: usize) -> Result<Decoded, String> {
    let err = |e: &dyn std::fmt::Display| format!("jxl: {e}");
    if !jpegxl_rs::utils::check_valid_signature(bytes).unwrap_or(false) {
        return Err(err(&"not a JPEG XL file"));
    }
    let runner = ResizableRunner::new(None).ok_or_else(|| err(&"libjxl's thread runner failed"))?;
    let mut decoder = decoder_builder().parallel_runner(&runner).build().map_err(|e| err(&e))?;
    let mut session = decoder.session(Events::FULL_IMAGE).map_err(|e| err(&e))?;
    let rgba8 = PixelFormat { num_channels: 4, ..Default::default() };
    let (mut size, mut rgba) = (None, None);
    let mut input = bytes;
    loop {
        match session.process(&mut input).map_err(|e| err(&e))? {
            Event::BasicInfo(info) => {
                let (w, h) = if info.orientation as u32 >= 5 { (info.ysize, info.xsize) } else { (info.xsize, info.ysize) };
                if (w as usize) * (h as usize) * 4 > max_mb << 20 {
                    return Err(format!("jxl: {w}x{h} is over the {max_mb} MB ceiling"));
                }
                size = Some((w, h));
            }
            Event::NeedImageOutBuffer => session.alloc_image_buffer(rgba8, Some(JxlDataType::Uint8)).map_err(|e| err(&e))?,
            Event::FullImage(Some(image)) => rgba = Some(image.data),
            Event::NeedMoreInput => return Err(err(&"the file ends early")),
            Event::Success => break,
            _ => {}
        }
    }
    let ((width, height), rgba) = size.zip(rgba).ok_or_else(|| err(&"no picture in the file"))?;
    if rgba.len() != width as usize * height as usize * 4 {
        return Err(format!("jxl: {} bytes for {width}x{height}", rgba.len()));
    }
    Ok(Decoded { width, height, rgba, icc: profile(bytes) })
}
