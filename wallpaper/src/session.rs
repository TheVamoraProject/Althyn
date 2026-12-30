//! Which display server we talk to, decided before Qt starts.
//!
//! * Wayland (labwc, sway, river, Hyprland, wayfire, niri, Plasma ...): the wallpaper is a
//!   wlr-layer-shell *background* surface (Qt's layer-shell integration, `org.kde.layershell`).
//! * X11 (Openbox, i3, bspwm, xfwm4, fluxbox ...): a frameless window marked
//!   `_NET_WM_WINDOW_TYPE_DESKTOP` (see x11desktop.rs). `--x11` forces it, e.g. under XWayland.

/// Call first thing in `main()` (before any thread). Returns true when running on X11.
pub fn init() -> bool {
    let force_x11 = std::env::args().skip(1).any(|a| a == "--x11" || a == "--run-x11");
    let wayland = !force_x11 && std::env::var_os("WAYLAND_DISPLAY").is_some();
    // SAFETY: called before any threads exist.
    unsafe {
        if force_x11 {
            if std::env::var_os("QT_QPA_PLATFORM").is_none() {
                std::env::set_var("QT_QPA_PLATFORM", "xcb");
            }
        } else if wayland && std::env::var_os("QT_WAYLAND_SHELL_INTEGRATION").is_none() {
            // must be set before the application object exists
            std::env::set_var("QT_WAYLAND_SHELL_INTEGRATION", "layer-shell");
        }
    }
    !wayland && std::env::var_os("DISPLAY").is_some()
}
