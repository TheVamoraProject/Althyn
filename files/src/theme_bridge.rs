/// Appearance values for Files, read from VamoraSys the same way Settings
/// does: `vamorasys settings get appearance.theme` / `appearance.accent_color`.
/// Both return "error: ..." on failure so QML can fall back to its defaults.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "dev_vamoraos_files_theme"]
        type VamoraTheme = super::VamoraThemeRust;

        /// Runs: vamorasys settings get appearance.theme
        #[cxx_name = "getAppearanceTheme"]
        #[qinvokable]
        fn get_appearance_theme(self: &VamoraTheme) -> QString;

        /// Runs: vamorasys settings get appearance.accent_color
        #[cxx_name = "getAccentColor"]
        #[qinvokable]
        fn get_accent_color(self: &VamoraTheme) -> QString;

        /// Emitted on the GUI thread the moment VamoraSys reports a change.
        #[qsignal]
        #[cxx_name = "settingsChanged"]
        fn settings_changed(self: Pin<&mut VamoraTheme>);

        /// Starts pushing settingsChanged(); call once from QML onCompleted.
        #[qinvokable]
        #[cxx_name = "watchSettings"]
        fn watch_settings(self: Pin<&mut VamoraTheme>);
    }

    impl cxx_qt::Threading for VamoraTheme {}
}

use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;

#[derive(Default)]
pub struct VamoraThemeRust {
    watching: bool,
}

fn vamorasys_get(key: &str) -> Result<String, String> {
    match std::process::Command::new("vamorasys")
        .args(["settings", "get", key])
        .output()
    {
        Ok(out) if out.status.success() => {
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
        }
        Ok(out) => {
            let detail = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(if detail.is_empty() {
                "vamorasys settings get failed".to_string()
            } else {
                detail
            })
        }
        Err(e) => Err(e.to_string()),
    }
}

fn is_hex_color(value: &str) -> bool {
    match value.strip_prefix('#') {
        Some(hex) => (hex.len() == 3 || hex.len() == 6) && hex.chars().all(|c| c.is_ascii_hexdigit()),
        None => false,
    }
}

impl qobject::VamoraTheme {
    pub fn get_appearance_theme(&self) -> QString {
        if let Some(v) = althyn_common::sys::get("appearance.theme") {
            let v = v.trim().to_lowercase();
            if v == "dark" || v == "light" {
                return QString::from(v.as_str());
            }
        }
        match vamorasys_get("appearance.theme") {
            Ok(v) => {
                let v = v.to_lowercase();
                if v == "dark" || v == "light" {
                    QString::from(v.as_str())
                } else {
                    QString::from("error: invalid appearance.theme value")
                }
            }
            Err(e) => QString::from(format!("error: {e}").as_str()),
        }
    }

    pub fn get_accent_color(&self) -> QString {
        if let Some(v) = althyn_common::sys::get("appearance.accent_color") {
            let v = v.trim().to_string();
            if is_hex_color(&v) {
                return QString::from(v.as_str());
            }
        }
        match vamorasys_get("appearance.accent_color") {
            Ok(v) if is_hex_color(&v) => QString::from(v.as_str()),
            Ok(_) => QString::from("error: invalid appearance.accent_color value"),
            Err(e) => QString::from(format!("error: {e}").as_str()),
        }
    }

    pub fn watch_settings(mut self: Pin<&mut Self>) {
        if self.rust().watching {
            return;
        }
        self.as_mut().rust_mut().watching = true;
        let qt = self.qt_thread();
        althyn_common::sys::on_change(move || {
            let _ = qt.queue(|mut obj| {
                obj.as_mut().settings_changed();
            });
        });
    }
}
