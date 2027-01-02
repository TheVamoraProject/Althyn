#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        type ThemeManager = super::ThemeManagerRust;

        /// Reads vamorasys once when the overlay starts. There is
        /// intentionally no polling timer.
        #[qinvokable]
        fn refresh(self: Pin<&mut ThemeManager>) -> bool;

        /// `appearance.panel_style`: "normal", "blur", "tint" or "accent".
        #[cxx_name = "panelStyle"]
        #[qinvokable]
        fn panel_style(self: &ThemeManager) -> QString;

        /// `appearance.accent_color` as "#rrggbb".
        #[cxx_name = "accentColor"]
        #[qinvokable]
        fn accent_color(self: &ThemeManager) -> QString;

        /// `accessibility.reduce_motion`: limit animations and transitions.
        #[cxx_name = "reduceMotion"]
        #[qinvokable]
        fn reduce_motion(self: &ThemeManager) -> bool;

        /// `accessibility.large_text`: interface text scale factor (1.0 or 1.15).
        #[cxx_name = "textScale"]
        #[qinvokable]
        fn text_scale(self: &ThemeManager) -> f64;
    }
}

use core::pin::Pin;
use cxx_qt_lib::QString;

#[derive(Default)]
pub struct ThemeManagerRust;

impl qobject::ThemeManager {
    pub fn refresh(self: Pin<&mut Self>) -> bool {
        read_is_dark()
    }

    pub fn panel_style(&self) -> QString {
        let s = setting("appearance.panel_style");
        QString::from(if matches!(s.as_str(), "normal" | "blur" | "tint" | "accent") { s.as_str() } else { "tint" })
    }

    pub fn accent_color(&self) -> QString {
        let a = setting("appearance.accent_color");
        let ok = a.strip_prefix('#').is_some_and(|h| matches!(h.len(), 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit()));
        QString::from(if ok { a.as_str() } else { "#2563eb" })
    }

    pub fn reduce_motion(&self) -> bool {
        althyn_common::a11y::reduce_motion()
    }

    pub fn text_scale(&self) -> f64 {
        althyn_common::a11y::text_scale()
    }
}

/// Reads the current user's VamoraSys theme through a login shell, matching
/// the same source used by the Vamora installer. It is called exactly once
/// from QML at startup and intentionally defaults to dark.
fn read_is_dark() -> bool {
    althyn_common::sys::get("appearance.theme").is_none_or(|t| t.trim().eq_ignore_ascii_case("dark"))
}

fn setting(key: &str) -> String {
    althyn_common::shell::setting(key).to_lowercase()
}
