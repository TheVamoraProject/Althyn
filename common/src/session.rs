//! Session type shared by the shells: `--run-x11` means X11 (Openbox), no flag
//! means the Wayland session.

/// Call first thing in `main()`. On Wayland Qt must load the layer-shell
/// integration before the application object exists, so the QML
/// `LayerShell.Window.*` properties take effect. Returns true on X11.
pub fn init() -> bool {
    let run_x11 = std::env::args().skip(1).any(|arg| arg == "--run-x11");
    if !run_x11 && std::env::var_os("QT_WAYLAND_SHELL_INTEGRATION").is_none() {
        // SAFETY: called before any threads exist.
        unsafe { std::env::set_var("QT_WAYLAND_SHELL_INTEGRATION", "layer-shell") };
    }
    run_x11
}

/// Whether X11 calls make sense: XWayland can exist while Qt is a native Wayland client.
pub fn use_x11() -> bool {
    let qt_platform = std::env::var("QT_QPA_PLATFORM").unwrap_or_default().to_lowercase();
    if qt_platform == "wayland" || qt_platform.starts_with("wayland-") {
        return false;
    }
    if qt_platform == "xcb" {
        return std::env::var_os("DISPLAY").is_some();
    }
    if std::env::var("XDG_SESSION_TYPE").unwrap_or_default().eq_ignore_ascii_case("wayland") {
        return false;
    }
    std::env::var_os("DISPLAY").is_some()
}
