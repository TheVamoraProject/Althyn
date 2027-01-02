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

        /// Can this session blur what is behind a window (see `setBlurBehind`)?
        /// Wayland: the compositor offers a blur protocol. X11: a compositing
        /// manager runs and `ALTHYN_X11_BLUR=1` says it honours the blur hint.
        #[cxx_name = "blurSupported"]
        #[qinvokable]
        fn blur_supported(self: &ThemeManager, window: QString) -> bool;

        /// Background blur API: ask the compositor to blur what is behind the QML
        /// window with this `objectName`. `rects` is "x,y,w,h;x,y,w,h;..." in window
        /// pixels; empty removes the blur.
        #[cxx_name = "setBlurBehind"]
        #[qinvokable]
        fn set_blur_behind(self: &ThemeManager, window: QString, rects: QString) -> bool;

        /// `accessibility.reduce_motion`: limit animations and transitions.
        #[cxx_name = "reduceMotion"]
        #[qinvokable]
        fn reduce_motion(self: &ThemeManager) -> bool;

        /// `accessibility.large_text`: interface text scale factor (1.0 or 1.15).
        #[cxx_name = "textScale"]
        #[qinvokable]
        fn text_scale(self: &ThemeManager) -> f64;
        /// Emitted on the GUI thread the moment VamoraSys reports a setting change.
        #[qsignal]
        #[cxx_name = "settingsChanged"]
        fn settings_changed(self: Pin<&mut ThemeManager>);

        /// Starts pushing settingsChanged(); call once from QML onCompleted.
        #[qinvokable]
        #[cxx_name = "watchSettings"]
        fn watch_settings(self: Pin<&mut ThemeManager>);

    }

    impl cxx_qt::Threading for ThemeManager {}
}

use cxx_qt::{CxxQtType, Threading};
use core::pin::Pin;
use cxx_qt_lib::QString;

#[derive(Default)]
pub struct ThemeManagerRust {
    watching: bool,
}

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

    pub fn blur_supported(&self, window: QString) -> bool {
        let ok = self.blur_supported_inner(&window);
        if std::env::var_os("ALTHYN_BLUR_DEBUG").is_some() {
            eprintln!("[blur] {} supported={ok}", window.to_string());
        }
        ok
    }

    fn blur_supported_inner(&self, window: &QString) -> bool {
        match native_window(&window.to_string()) {
            Native::Wayland { display, .. } => althyn_common::blur::wayland_supported(display),
            Native::X11(_) => {
                std::env::var("ALTHYN_X11_BLUR").is_ok_and(|v| v == "1") && althyn_common::blur::x11_compositing()
            }
            Native::None => false,
        }
    }

    pub fn set_blur_behind(&self, window: QString, rects: QString) -> bool {
        let rects: Vec<althyn_common::blur::Rect> = rects
            .to_string()
            .split(';')
            .filter_map(|r| {
                let v: Vec<i32> = r.split(',').filter_map(|n| n.trim().parse().ok()).collect();
                (v.len() == 4 && v[2] > 0 && v[3] > 0).then(|| (v[0], v[1], v[2], v[3]))
            })
            .collect();
        match native_window(&window.to_string()) {
            Native::Wayland { display, surface } => althyn_common::blur::wayland_set(display, surface, &rects),
            Native::X11(id) => althyn_common::blur::x11_set(id, &rects),
            Native::None => false,
        }
    }

    pub fn reduce_motion(&self) -> bool {
        althyn_common::a11y::reduce_motion()
    }

    pub fn text_scale(&self) -> f64 {
        althyn_common::a11y::text_scale()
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

enum Native {
    Wayland { display: *mut std::ffi::c_void, surface: *mut std::ffi::c_void },
    X11(u32),
    None,
}

unsafe extern "C" {
    fn althyn_native_window(
        name: *const std::ffi::c_char,
        display: *mut *mut std::ffi::c_void,
        surface: *mut *mut std::ffi::c_void,
        xid: *mut u32,
    ) -> i32;
}

/// The native handles of the QML window whose `objectName` is `name` (GUI thread only).
fn native_window(name: &str) -> Native {
    let Ok(name) = std::ffi::CString::new(name) else { return Native::None };
    let (mut display, mut surface, mut xid) = (std::ptr::null_mut(), std::ptr::null_mut(), 0u32);
    // SAFETY: plain out-parameters; the glue only reads Qt state on the calling (GUI) thread.
    match unsafe { althyn_native_window(name.as_ptr(), &mut display, &mut surface, &mut xid) } {
        1 => Native::Wayland { display, surface },
        2 => Native::X11(xid),
        _ => Native::None,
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
