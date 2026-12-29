//! What winit leaves out on macOS. Cmd+Q, the Dock's Quit and a logout end the process at once, in the middle of a file that
//! is being written: here they close the window instead, which is asked as its close button is (`App::close_asked`). And a
//! window says nothing of its colours, so macOS shows sRGB numbers as the screen's own, too strong on a wide one.

use objc2::ffi::class_addMethod;
use objc2::runtime::{AnyObject, Imp, NSObjectProtocol, Sel};
use objc2::{sel, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSApplicationTerminateReply, NSColorSpace, NSWindowDelegate};

/// Tells macOS that the windows are sRGB, and gives winit's application delegate the answer to "may it quit?".
pub(crate) fn install() {
    let Some(app) = MainThreadMarker::new().map(NSApplication::sharedApplication) else {
        return;
    };
    for window in &app.windows() {
        window.setColorSpace(Some(&NSColorSpace::sRGBColorSpace()));
    }
    let Some(delegate) = app.delegate() else {
        return;
    };
    let object: &AnyObject = (*delegate).as_ref();
    let class = std::ptr::from_ref(object.class()).cast_mut();
    let answer: unsafe extern "C-unwind" fn(&AnyObject, Sel, &NSApplication) -> _ = may_quit;
    // SAFETY: the class is alive as long as the process; the function is called with the arguments the type string names (an
    // unsigned word back, the object, the selector, an object), and a class that has the method already keeps its own
    unsafe {
        let answer = std::mem::transmute::<
            unsafe extern "C-unwind" fn(
                &AnyObject,
                Sel,
                &NSApplication,
            ) -> NSApplicationTerminateReply,
            Imp,
        >(answer);
        class_addMethod(
            class,
            sel!(applicationShouldTerminate:),
            answer,
            c"Q@:@".as_ptr(),
        );
    }
}

/// Every window gets a close; without one there is nothing to wait for.
/// shortcut: a logout is called off and has to be asked for again, `NSTerminateLater` when somebody minds
unsafe extern "C-unwind" fn may_quit(
    _delegate: &AnyObject,
    _selector: Sel,
    app: &NSApplication,
) -> NSApplicationTerminateReply {
    let mut asked = false;
    // the question before the quit has to be seen
    app.unhide(None);
    for window in &app.windows() {
        if let Some(d) = window.delegate() {
            if d.respondsToSelector(sel!(windowShouldClose:)) {
                window.deminiaturize(None);
                window.makeKeyAndOrderFront(None);
                asked |= !d.windowShouldClose(&window);
            }
        }
    }
    if asked {
        NSApplicationTerminateReply::TerminateCancel
    } else {
        NSApplicationTerminateReply::TerminateNow
    }
}
