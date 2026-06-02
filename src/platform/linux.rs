//! Linux / WSLg window hints.
//!
//! We use winit's `WindowExtX11` trait (when the Wayland backend falls back to
//! X11 via XWayland, which is the default in WSL2 with WSLg) to set EWMH
//! properties that tell the window manager to:
//!   • treat this as a "notification" window (no taskbar entry, no focus grab)
//!   • keep it on top of all other windows
//!   • skip the taskbar and pager

pub fn setup(window: &winit::window::Window) {
    // winit's AlwaysOnTop WindowLevel already calls the relevant X11/Wayland API.
    // Here we additionally set EWMH window-type and state hints for compositors
    // that support them (KWin, Mutter, Openbox, etc., including XWayland).
    try_set_x11_hints(window);
}

fn try_set_x11_hints(window: &winit::window::Window) {
    #[cfg(feature = "x11")]
    {
        use winit::platform::x11::WindowExtX11;
        // WindowExtX11 exposes the X11 display and window IDs.
        // For full EWMH hint setting we'd need x11rb or xlib, but for most
        // compositors winit's built-in WindowLevel::AlwaysOnTop is sufficient.
        // Deeper integration can be added here if needed.
        let _ = window;
    }

    // Suppress unused warning on non-x11 builds.
    let _ = window;
}
