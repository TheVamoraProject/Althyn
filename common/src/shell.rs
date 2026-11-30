//! Small VamoraSys reads and shell actions shared by the Althyn programs.

use std::process::{Command, Stdio};

/// `vamorasys settings get <key>` (trimmed), or "" when unset or unavailable.
pub fn setting(key: &str) -> String {
    Command::new("vamorasys").args(["settings", "get", key]).output().ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// A whole-number setting, or `default` when unset or not a number.
pub fn setting_int(key: &str, default: i32) -> i32 {
    setting(key).parse().unwrap_or(default)
}

/// Asks VamoraSys (never reads /etc/VamoraSys/device.vmf directly). Never run via sudo.
pub fn form_factor() -> String {
    Command::new("sh").arg("-lc").arg("vamorasys device get form_factor").output().ok()
        .filter(|o| o.status.success())
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout).lines().map(|l| l.trim().to_lowercase()).filter(|l| !l.is_empty()).last()
        })
        .unwrap_or_else(|| "desktop".into())
}

pub fn is_touch_form() -> bool {
    matches!(form_factor().as_str(), "phone" | "flip-phone" | "foldable-phone" | "tablet" | "foldable-tablet")
}

/// `statusbar.size` in px (VamoraSys enforces the 29 px minimum, there is no maximum).
pub fn statusbar_size() -> i32 {
    setting_int("statusbar.size", 30).max(29)
}

/// Opens the start menu through the bar's D-Bus API (`runner/althyn-startmenu`).
pub fn open_start_menu(mode: &str) {
    let mode = mode.to_owned();
    std::thread::spawn(move || {
        let _ = Command::new("althyn-startmenu").args(["open", &mode]).stdin(Stdio::null()).status();
    });
}
