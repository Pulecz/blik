//! The plugin side of spike S19: the blur as a .wasm module. The host writes the frame into this
//! module's memory at the address `alloc` returns, calls `process`, and reads the frame back.

#[path = "../../filter.rs"]
mod filter;

#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len);
    let p = v.as_mut_ptr();
    core::mem::forget(v);
    p
}

/// Blur the RGBA frame of `w` x `h` at `ptr` in place.
///
/// # Safety
/// `ptr` came from `alloc(w * h * 4)` and the host wrote the frame there.
#[no_mangle]
pub unsafe extern "C" fn process(ptr: *mut u8, w: usize, h: usize) {
    let px = core::slice::from_raw_parts_mut(ptr, w * h * 4);
    let mut tmp = vec![0u8; w * h * 4];
    filter::blur(px, &mut tmp, w, h);
}
