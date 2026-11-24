//! The module: libjxl behind a C ABI. Every entry point catches a panic; every buffer it hands out
//! comes back through `free`, so no allocation crosses to the host's allocator.
use s35_abi::{Image, Vtable, ABI, ERROR, OK, PANIC, PANIC_PROBE};
use std::mem::ManuallyDrop;
use std::panic::{catch_unwind, AssertUnwindSafe};

mod decode;

fn write_err(msg: &str, err: *mut u8, cap: usize) {
    if err.is_null() || cap == 0 {
        return;
    }
    let n = msg.len().min(cap - 1);
    // SAFETY: the host passes a buffer of `cap` bytes; at most cap - 1 are written plus a NUL.
    unsafe {
        std::ptr::copy_nonoverlapping(msg.as_ptr(), err, n);
        *err.add(n) = 0;
    }
}

fn into_raw(v: Vec<u8>) -> (*mut u8, usize, usize) {
    let mut v = ManuallyDrop::new(v);
    (v.as_mut_ptr(), v.len(), v.capacity())
}

unsafe extern "C" fn decode(data: *const u8, len: usize, max_mb: usize, out: *mut Image, err: *mut u8, err_cap: usize) -> i32 {
    let r = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: the host passes its file's bytes, `len` long, alive for this call.
        let bytes = unsafe { std::slice::from_raw_parts(data, len) };
        if bytes == PANIC_PROBE {
            panic!("s35: the panic probe");
        }
        decode::decode(bytes, max_mb)
    }));
    match r {
        Ok(Ok(d)) => {
            let (rgba, rgba_len, rgba_cap) = into_raw(d.rgba);
            let (icc, icc_len, icc_cap) = into_raw(d.icc);
            // SAFETY: `out` is the host's Image, written once.
            unsafe {
                *out = Image { width: d.width, height: d.height, rgba, rgba_len, rgba_cap, icc, icc_len, icc_cap };
            }
            OK
        }
        Ok(Err(e)) => {
            write_err(&e, err, err_cap);
            ERROR
        }
        Err(p) => {
            let msg = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned());
            write_err(&format!("panic in the module: {}", msg.unwrap_or_default()), err, err_cap);
            PANIC
        }
    }
}

unsafe extern "C" fn free(image: *mut Image) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: the buffers came from `into_raw` in `decode`, with their own len and capacity; the
        // Image is reset so a second free is a no-op.
        unsafe {
            let im = &mut *image;
            if !im.rgba.is_null() {
                drop(Vec::from_raw_parts(im.rgba, im.rgba_len, im.rgba_cap));
            }
            if !im.icc.is_null() {
                drop(Vec::from_raw_parts(im.icc, im.icc_len, im.icc_cap));
            }
            *im = Image::EMPTY;
        }
    }));
}

static VTABLE: Vtable = Vtable { abi: ABI, decode, free };

/// The one exported symbol: the vtable for `abi`, or null when the host speaks another ABI.
#[no_mangle]
pub extern "C" fn blik_jxl_vtable(abi: u32) -> *const Vtable {
    if abi == ABI {
        &VTABLE
    } else {
        std::ptr::null()
    }
}
