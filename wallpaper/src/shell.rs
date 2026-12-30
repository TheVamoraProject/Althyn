//! Where dark/light mode and the accent colour come from.
//! VamoraSys when present (`vamorasys settings get <key>`), otherwise the desktop's colour scheme.

use std::process::Command;

fn run(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd).args(args).output().ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// `vamorasys settings get <key>` (trimmed), or "" when unset or unavailable.
pub fn setting(key: &str) -> String {
    run("vamorasys", &["settings", "get", key])
}

/// "dark" / "light" or "" when unknown: VamoraSys first, then GNOME/GTK-style `color-scheme`.
pub fn theme() -> String {
    let t = setting("appearance.theme");
    if !t.is_empty() {
        return t;
    }
    let cs = run("gsettings", &["get", "org.gnome.desktop.interface", "color-scheme"]);
    if cs.contains("dark") {
        "dark".into()
    } else if !cs.is_empty() {
        "light".into()
    } else {
        String::new()
    }
}

pub fn accent() -> String {
    setting("appearance.accent_color")
}
