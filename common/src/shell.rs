//! Small VamoraSys reads and shell actions shared by the Althyn programs.

use std::process::{Command, Stdio};

/// `vamorasys settings get <key>` (trimmed), or "" when unset or unavailable.
pub fn setting(key: &str) -> String {
    crate::sys::get(key).unwrap_or_default()
}

/// A whole-number setting, or `default` when unset or not a number.
pub fn setting_int(key: &str, default: i32) -> i32 {
    setting(key).parse().unwrap_or(default)
}

/// Asks VamoraSys (never reads /etc/VamoraSys/device.vmf directly). Never run via sudo.
pub fn form_factor() -> String {
    crate::sys::get("device.form_factor").map(|f| f.to_lowercase()).filter(|f| !f.is_empty()).unwrap_or_else(|| "desktop".into())
}

pub fn is_touch_form() -> bool {
    matches!(form_factor().as_str(), "phone" | "flip-phone" | "foldable-phone" | "tablet" | "foldable-tablet")
}

/// `statusbar.size` in px (VamoraSys enforces the 29 px minimum, there is no maximum).
pub fn statusbar_size() -> i32 {
    // Phones get a slightly taller default for the notch / camera cut-out.
    let default = if matches!(form_factor().as_str(), "phone" | "flip-phone" | "foldable-phone") { 40 } else { 30 };
    setting_int("statusbar.size", default).max(29)
}

/// Opens the start menu through the bar's D-Bus API (`runner/althyn-startmenu`).
pub fn open_start_menu(mode: &str) {
    let mode = mode.to_owned();
    std::thread::spawn(move || {
        let _ = Command::new("althyn-startmenu").args(["open", &mode]).stdin(Stdio::null()).status();
    });
}
