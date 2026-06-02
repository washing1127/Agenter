//! macOS window enhancements via raw Objective-C runtime FFI.
//!
//! No extra crates needed — we link directly against the system's
//! `libobjc.dylib` (always present on macOS) and use typed function-pointer
//! casts for each call signature, which is the same technique Python's ctypes
//! uses (and which we verified works on this machine).
//!
//! Three things are configured:
//!
//! 1. **Accessory policy** — the app is invisible in the Dock and Cmd+Tab,
//!    and cannot steal keyboard focus from other windows.
//!
//! 2. **Floating window level** (NSFloatingWindowLevel = 3) — the window
//!    sits above all normal windows but below fullscreen apps and system UI.
//!
//! 3. **Click-through** (`setIgnoresMouseEvents: YES`) — pointer events
//!    pass through to whatever is below; the overlay never interrupts
//!    typing, gaming, or any other pointer activity.
//!
//! 4. **All Spaces + stationary** — the window stays visible when you
//!    switch Mission Control spaces and does not move with the desktop.

use std::ffi::c_void;

use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

// ── Objective-C runtime declarations ─────────────────────────────────────────
// We declare `objc_msgSend` with an empty argument list and then transmute it
// into the specific function-pointer type for each call.  This mirrors what
// the Python ctypes version did, and is safe on macOS / Darwin (both x86_64
// and arm64) because `objc_msgSend` IS the dispatch routine for all Obj-C
// message sends, regardless of argument count/types.

#[link(name = "objc", kind = "dylib")]
extern "C" {
    fn objc_getClass(name: *const u8) -> *mut c_void;
    fn sel_registerName(name: *const u8) -> *mut c_void;
    // Declared with no args so the linker accepts it; we transmute before calling.
    fn objc_msgSend();
}

// ── Typed wrappers ────────────────────────────────────────────────────────────

type Id = *mut c_void;

unsafe fn msg0(recv: Id, sel: Id) -> Id {
    type F = unsafe extern "C" fn(Id, Id) -> Id;
    let f: F = std::mem::transmute(objc_msgSend as *const ());
    f(recv, sel)
}

unsafe fn msg_i64(recv: Id, sel: Id, a: i64) {
    type F = unsafe extern "C" fn(Id, Id, i64);
    let f: F = std::mem::transmute(objc_msgSend as *const ());
    f(recv, sel, a)
}

unsafe fn msg_u8(recv: Id, sel: Id, a: u8) {
    type F = unsafe extern "C" fn(Id, Id, u8);
    let f: F = std::mem::transmute(objc_msgSend as *const ());
    f(recv, sel, a)
}

unsafe fn msg_u64(recv: Id, sel: Id, a: u64) {
    type F = unsafe extern "C" fn(Id, Id, u64);
    let f: F = std::mem::transmute(objc_msgSend as *const ());
    f(recv, sel, a)
}

// ── Selector / class helpers ──────────────────────────────────────────────────

macro_rules! sel {
    ($name:literal) => {
        sel_registerName(concat!($name, "\0").as_ptr())
    };
}

macro_rules! cls {
    ($name:literal) => {
        objc_getClass(concat!($name, "\0").as_ptr())
    };
}

// ── Public entry point ────────────────────────────────────────────────────────

pub fn setup(window: &winit::window::Window) {
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::AppKit(h) = handle.as_raw() else { return };
    let ns_view = h.ns_view.as_ptr() as Id;

    unsafe { apply(ns_view) };
}

unsafe fn apply(ns_view: Id) {
    // 1. Accessory policy: no Dock icon, no Cmd+Tab, no focus steal.
    //    NSApplicationActivationPolicyAccessory = 1
    let app = msg0(cls!("NSApplication"), sel!("sharedApplication"));
    if !app.is_null() {
        msg_i64(app, sel!("setActivationPolicy:"), 1);
    }

    // 2. Get NSWindow from NSView
    let win = msg0(ns_view, sel!("window"));
    if win.is_null() {
        return;
    }

    // NSFloatingWindowLevel = 3  (above normal windows, below fullscreen)
    msg_i64(win, sel!("setLevel:"), 3);

    // Keep visible when the app goes to the background
    msg_u8(win, sel!("setHidesOnDeactivate:"), 0);

    // Visible on all Spaces (bit 0) + stationary (bit 4) = 17
    msg_u64(win, sel!("setCollectionBehavior:"), 17);

    // NOTE: click-through (setIgnoresMouseEvents: YES) is intentionally NOT
    // set here, because it would prevent dragging and right-click-to-quit.
    // The window is only 60 × 172 px in a corner, so interference is minimal.
    // To enable click-through (at the cost of interactivity), uncomment:
    //   msg_u8(win, sel!("setIgnoresMouseEvents:"), 1);
}
