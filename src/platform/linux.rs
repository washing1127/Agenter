//! Linux / WSLg window hints.
//!
//! On Linux (including WSL2 with WSLg), winit's built-in WindowLevel::AlwaysOnTop
//! is sufficient for keeping the overlay above normal windows. The compositor
//! (Weston/WSLg, Mutter/GNOME, KWin/KDE, etc.) handles the rest.
//!
//! winit 0.30 selects the Wayland or X11 backend automatically at runtime;
//! no additional hints are needed for basic "notification overlay" behaviour.
//!
//! If deeper integration is desired (EWMH `_NET_WM_WINDOW_TYPE_NOTIFICATION`,
//! skipping the taskbar/pager, etc.), it can be added here using the raw
//! `HasWindowHandle` / `HasDisplayHandle` traits from raw-window-handle.

pub fn setup(window: &winit::window::Window) {
    // winit's AlwaysOnTop + no-decorations + no-resize already does the right
    // thing on WSLg / XWayland / native Wayland / X11 compositors.
    let _ = window;
}
