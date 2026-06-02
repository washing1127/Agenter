//! Windows-specific window enhancements.
//!
//! Sets extended window styles so that:
//!   • WS_EX_NOACTIVATE  – clicking the window does not activate it (no focus steal)
//!   • WS_EX_TRANSPARENT – mouse clicks pass through (click-through)
//!   • HWND_TOPMOST      – already set by winit's AlwaysOnTop, confirmed here

pub fn setup(window: &winit::window::Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, SetWindowLongW, GWL_EXSTYLE,
        WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
    };

    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
    let hwnd = HWND(h.hwnd.get() as isize);

    unsafe {
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
        SetWindowLongW(
            hwnd,
            GWL_EXSTYLE,
            ex_style | WS_EX_NOACTIVATE.0 as i32 | WS_EX_TRANSPARENT.0 as i32,
        );
    }
}
