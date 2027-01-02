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

        /// Re-reads appearance.theme from vamorasys and returns whether
        /// dark mode is currently active.
        ///
        /// Not exposed as a #[qproperty] — see the git history / prior
        /// notes if curious, but reading a qproperty back from QML
        /// wasn't working in this project, while #[qinvokable] calls
        /// returning a value work reliably. Every window's ThemeManager
        /// instance shares the same underlying poll state (see the
        /// module-level statics below), so "theme changed" is only ever
        /// logged once total, not once per window.
        #[qinvokable]
        fn refresh(self: Pin<&mut ThemeManager>) -> bool;

        /// `appearance.panel_style`: "normal" (solid), "blur" or "tint"
        /// (blurred wallpaper, tinted dark/light). Cached for a few seconds.
        #[qinvokable]
        #[cxx_name = "panelStyle"]
        fn panel_style(self: &ThemeManager) -> QString;

        /// `appearance.accent_color` as "#rrggbb" (cached like `panelStyle`).
        #[qinvokable]
        #[cxx_name = "accentColor"]
        fn accent_color(self: &ThemeManager) -> QString;

        /// Can this session blur what is behind a window (see `setBlurBehind`)?
        /// Wayland: the compositor offers a blur protocol. X11: a compositing
        /// manager runs and `ALTHYN_X11_BLUR=1` says it honours the blur hint.
        #[cxx_name = "blurSupported"]
        #[qinvokable]
        fn blur_supported(self: &ThemeManager, window: QString) -> bool;

        /// Background blur API: ask the compositor to blur what is behind the QML
        /// window with this `objectName`. `rects` is "x,y,w,h;x,y,w,h;..." in window
        /// pixels (several strips make a rounded shape); empty removes the blur.
        /// Same call on Wayland (org_kde_kwin_blur / ext-background-effect) and X11
        /// (`_KDE_NET_WM_BLUR_BEHIND_REGION`). Returns whether a request was sent.
        #[cxx_name = "setBlurBehind"]
        #[qinvokable]
        fn set_blur_behind(self: &ThemeManager, window: QString, rects: QString) -> bool;

        /// Goes up every time the VamoraSys daemon reports a change (free to call).
        /// ThemeWatcher.qml uses this only as a slow fallback; the normal path is
        /// the `settingsChanged` signal pushed from the daemon.
        #[qinvokable]
        fn version(self: &ThemeManager) -> i32;

        /// `icons.corner_radius` in percent (1-100, 100 = full circle).
        #[qinvokable]
        #[cxx_name = "iconCornerPct"]
        fn icon_corner_pct(self: &ThemeManager) -> f64;

        /// `accessibility.reduce_motion`: limit animations and transitions.
        #[qinvokable]
        #[cxx_name = "reduceMotion"]
        fn reduce_motion(self: &ThemeManager) -> bool;

        /// `accessibility.high_contrast`: raise contrast of text and borders.
        #[qinvokable]
        #[cxx_name = "highContrast"]
        fn high_contrast(self: &ThemeManager) -> bool;

        /// `accessibility.large_text`: interface text scale factor (1.0 or 1.15).
        #[qinvokable]
        #[cxx_name = "textScale"]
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
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default)]
pub struct ThemeManagerRust {
    watching: bool,
}

static PANEL_STYLE: std::sync::Mutex<Option<(std::time::Instant, u64, String, String)>> = std::sync::Mutex::new(None);

fn setting(key: &str) -> String {
    althyn_common::shell::setting(key).to_lowercase()
}

/// (style, accent) from VamoraSys, re-read at most every 4 seconds.
fn panel_settings() -> (String, String) {
    let mut cache = PANEL_STYLE.lock().unwrap();
    let version = althyn_common::sys::version();
    if cache.as_ref().is_none_or(|(at, v, ..)| *v != version || at.elapsed().as_secs() >= 4) {
        let style = setting("appearance.panel_style");
        let style = if matches!(style.as_str(), "normal" | "blur" | "tint" | "accent") { style } else { "tint".into() };
        let accent = setting("appearance.accent_color");
        let hex = accent.strip_prefix('#').is_some_and(|h| matches!(h.len(), 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit()));
        *cache = Some((std::time::Instant::now(), version, style, if hex { accent } else { "#2563eb".into() }));
    }
    let (_, _, style, accent) = cache.as_ref().unwrap();
    (style.clone(), accent.clone())
}

// Shared across every window's ThemeManager instance (they all live in the
// same process). `LAST_DARK` is the last known-good value, used both to
// only log on an actual change and as the answer while `vamorasys` is
// known to be missing. `VAMORASYS_MISSING` is a one-way latch: once we've
// confirmed the binary genuinely isn't on PATH, we stop spawning a shell
// for it every 5 seconds and just keep returning the last value until the
// app is restarted.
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

static LAST_DARK: AtomicBool = AtomicBool::new(true);
static VAMORASYS_MISSING: AtomicBool = AtomicBool::new(false);

impl qobject::ThemeManager {
    pub fn panel_style(&self) -> cxx_qt_lib::QString {
        cxx_qt_lib::QString::from(panel_settings().0.as_str())
    }

    pub fn blur_supported(&self, window: cxx_qt_lib::QString) -> bool {
        let ok = self.blur_supported_inner(&window);
        if std::env::var_os("ALTHYN_BLUR_DEBUG").is_some() {
            eprintln!("[blur] {} supported={ok}", window.to_string());
        }
        ok
    }

    fn blur_supported_inner(&self, window: &cxx_qt_lib::QString) -> bool {
        match native_window(&window.to_string()) {
            Native::Wayland { display, .. } => althyn_common::blur::wayland_supported(display),
            Native::X11(_) => {
                std::env::var("ALTHYN_X11_BLUR").is_ok_and(|v| v == "1") && althyn_common::blur::x11_compositing()
            }
            Native::None => false,
        }
    }

    pub fn set_blur_behind(&self, window: cxx_qt_lib::QString, rects: cxx_qt_lib::QString) -> bool {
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

    pub fn version(&self) -> i32 {
        (althyn_common::sys::version() & 0x7fff_ffff) as i32
    }

    pub fn icon_corner_pct(&self) -> f64 {
        setting("icons.corner_radius")
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map_or(25.0, |v| v.clamp(1.0, 100.0))
    }

    pub fn accent_color(&self) -> cxx_qt_lib::QString {
        cxx_qt_lib::QString::from(panel_settings().1.as_str())
    }

    pub fn reduce_motion(&self) -> bool {
        althyn_common::a11y::reduce_motion()
    }

    pub fn high_contrast(&self) -> bool {
        althyn_common::a11y::high_contrast()
    }

    pub fn text_scale(&self) -> f64 {
        althyn_common::a11y::text_scale()
    }

    pub fn refresh(self: Pin<&mut Self>) -> bool {
        if VAMORASYS_MISSING.load(Ordering::Relaxed) {
            return LAST_DARK.load(Ordering::Relaxed);
        }

        match read_theme() {
            Some(dark) => {
                let previous = LAST_DARK.swap(dark, Ordering::Relaxed);
                if previous != dark {
                    eprintln!(
                        "[althyn-bar] theme changed -> {}",
                        if dark { "dark" } else { "light" }
                    );
                }
                dark
            }
            None => {
                VAMORASYS_MISSING.store(true, Ordering::Relaxed);
                eprintln!(
                    "[althyn-bar] vamorasys not found on PATH — keeping current theme until restart"
                );
                LAST_DARK.load(Ordering::Relaxed)
            }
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

/// Reads the logged-in user's theme preference exactly the way a normal
/// (non-root) shell session would (never with sudo — that reports the
/// system default, not this user's override).
///
/// Returns `None` specifically when `vamorasys` isn't installed / isn't on
/// PATH, so the caller can stop polling for the rest of this session.
/// Any other failure (bad config, transient error, etc.) falls back to the
/// last known value instead of giving up permanently.
fn read_theme() -> Option<bool> {
    // Served by the VamoraSys daemon (falls back to the CLI); an unreadable value
    // keeps the last known theme rather than giving up.
    Some(match althyn_common::sys::get("appearance.theme") {
        Some(theme) => theme.trim().eq_ignore_ascii_case("dark"),
        None => LAST_DARK.load(Ordering::Relaxed),
    })
}
