//! Platform-specific window setup.
//!
//! Called once after the window is created and shown so that each platform
//! can apply the exact APIs needed for:
//!   • always-on-top  (handled by winit's WindowLevel::AlwaysOnTop)
//!   • no focus steal (accessory policy / EWMH / WS_EX_NOACTIVATE)
//!   • click-through  (setIgnoresMouseEvents / WS_EX_TRANSPARENT / X shape)

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "windows")]
mod windows;

/// Apply all platform-specific enhancements to `window`.
pub fn setup(window: &winit::window::Window) {
    #[cfg(target_os = "macos")]
    macos::setup(window);

    #[cfg(target_os = "linux")]
    linux::setup(window);

    #[cfg(target_os = "windows")]
    windows::setup(window);
}
