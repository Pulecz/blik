//! Windows ends a program by closing its window, which blik's window sees itself: there are no signals to catch.

pub fn install(_wake: impl Fn() + Send + 'static) -> std::io::Result<()> {
    Ok(())
}

pub fn take() -> Option<i32> {
    None
}

pub fn name(_sig: i32) -> &'static str {
    "a signal"
}
