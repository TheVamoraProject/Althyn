#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, busy)]
        #[qproperty(bool, scanning)]
        #[qproperty(bool, touching)]
        type Auth = super::AuthRust;

        #[qinvokable]
        fn submit(self: Pin<&mut Auth>, password: &QString);

        #[qinvokable]
        #[cxx_name = "scanFace"]
        fn scan_face(self: Pin<&mut Auth>);

        #[qinvokable]
        #[cxx_name = "scanFinger"]
        fn scan_finger(self: Pin<&mut Auth>);

        #[qinvokable]
        #[cxx_name = "hasFace"]
        fn has_face(self: &Auth) -> bool;

        #[qinvokable]
        #[cxx_name = "hasFinger"]
        fn has_finger(self: &Auth) -> bool;

        #[qinvokable]
        fn desk(self: &Auth) -> bool;

        #[qinvokable]
        fn avatar(self: &Auth) -> QString;

        #[qinvokable]
        fn user(self: &Auth) -> QString;

        #[qinvokable]
        /// The desktop wallpaper as "url\ntint\nshade" for this screen shape.
        #[qinvokable]
        fn wallpaper(self: &Auth, portrait: bool) -> QString;

        #[qinvokable]
        fn accent(self: &Auth) -> QString;

        #[qinvokable]
        fn dark(self: &Auth) -> bool;

        /// `homescreen.grid` as "COLSxROWS".
        #[qinvokable]
        fn grid(self: &Auth) -> QString;

        /// While held, face and fingerprint neither start nor unlock.
        #[qinvokable]
        #[cxx_name = "setHeld"]
        fn set_held(self: &Auth, held: bool);

        #[qsignal]
        fn failed(self: Pin<&mut Auth>);
    }

    impl cxx_qt::Threading for Auth {}
}

use core::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;

static HELD: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
pub struct AuthRust {
    busy: bool,
    scanning: bool,
    touching: bool,
}

unsafe extern "C" {
    fn _exit(status: i32) -> !;
}

/// A real keyboard (has EV_REP, unlike power/volume buttons) or a mouse/touchpad.
fn has_peripheral(devices: &str) -> bool {
    devices.split("\n\n").any(|block| {
        let handlers = block.lines().find_map(|l| l.strip_prefix("H: Handlers=")).unwrap_or("");
        let events = block
            .lines()
            .find_map(|l| l.strip_prefix("B: EV="))
            .and_then(|v| u64::from_str_radix(v.trim(), 16).ok())
            .unwrap_or(0);
        let has = |p: &str| handlers.split_whitespace().any(|h| h.starts_with(p));
        (has("kbd") && events & (1 << 20) != 0) || has("mouse")
    })
}

/// Asked once: the form factor doesn't change while locked.
fn is_mobile() -> bool {
    static MOBILE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *MOBILE.get_or_init(|| {
        std::process::Command::new("vamorasys")
            .args(["device", "get", "form_factor"])
            .output()
            .is_ok_and(|o| {
                let form = String::from_utf8_lossy(&o.stdout);
                let form = form.trim();
                form.ends_with("phone") || form.ends_with("tablet") || form == "watch"
            })
    })
}

impl qobject::Auth {
    pub fn desk(&self) -> bool {
        !is_mobile()
            || std::fs::read_to_string("/proc/bus/input/devices").is_ok_and(|d| has_peripheral(&d))
    }

    pub fn submit(mut self: Pin<&mut Self>, password: &QString) {
        if self.rust().busy {
            return;
        }
        self.as_mut().set_busy(true);
        let password = password.to_string();
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            if crate::pam::check(&password) {
                // Not `exit`: tearing Qt down from this thread could crash,
                // and a crash keeps the session locked.
                // SAFETY: ends the process, nothing needs flushing.
                unsafe { _exit(42) }
            }
            let _ = thread.queue(|mut auth| {
                auth.as_mut().set_busy(false);
                auth.as_mut().failed();
            });
        });
    }

    pub fn scan_face(mut self: Pin<&mut Self>) {
        if self.rust().scanning || HELD.load(Ordering::SeqCst) || !crate::pam::has_face() {
            return;
        }
        self.as_mut().set_scanning(true);
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            // a scan already running when the editor opened is ignored
            if crate::pam::check_face() && !HELD.load(Ordering::SeqCst) {
                // SAFETY: as in `submit`.
                unsafe { _exit(42) }
            }
            let _ = thread.queue(|mut auth| auth.as_mut().set_scanning(false));
        });
    }

    pub fn scan_finger(mut self: Pin<&mut Self>) {
        if self.rust().touching || HELD.load(Ordering::SeqCst) || !crate::pam::has_finger() {
            return;
        }
        self.as_mut().set_touching(true);
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            if crate::pam::check_finger() && !HELD.load(Ordering::SeqCst) {
                // SAFETY: as in `submit`.
                unsafe { _exit(42) }
            }
            let _ = thread.queue(|mut auth| auth.as_mut().set_touching(false));
        });
    }

    pub fn has_face(&self) -> bool {
        crate::pam::has_face()
    }

    pub fn has_finger(&self) -> bool {
        crate::pam::has_finger()
    }

    /// `~/.face`, `~/.face.icon` or the AccountsService picture; empty if none.
    pub fn avatar(&self) -> QString {
        let home = std::env::var("HOME").unwrap_or_default();
        [
            format!("{home}/.face"),
            format!("{home}/.face.icon"),
            format!("/var/lib/AccountsService/icons/{}", crate::pam::user()),
        ]
        .iter()
        .find(|path| std::fs::File::open(path).is_ok_and(|f| f.metadata().is_ok_and(|m| m.is_file())))
        .map(|path| QString::from(format!("file://{path}").as_str()))
        .unwrap_or_default()
    }

    pub fn user(&self) -> QString {
        QString::from(crate::pam::full_name().as_str())
    }

    pub fn wallpaper(&self, portrait: bool) -> QString {
        const FALLBACK: &str = "file:///etc/VamoraSys/wallpapers/background.jpg";
        if let Ok(path) = std::env::var("VAMORA_WALLPAPER") {
            return QString::from(format!("file://{path}").as_str());
        }
        // Same choice as the desktop: the remembered one, else the install default.
        let home = std::env::var("HOME").unwrap_or_default();
        let id = std::fs::read_to_string(format!("{home}/.VamoraSys/althyn/wp/current"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                let out = std::process::Command::new("althyn-wp").arg("default").output().ok()?;
                out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
            })
            .unwrap_or_else(|| "lock-sky".into());
        let out = std::process::Command::new("althyn-wp")
            .args(["preview", &id, if self.dark() { "dark" } else { "light" }, &self.accent().to_string()])
            .arg(if portrait { "1" } else { "0" })
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim_end().to_string())
            .filter(|s| !s.is_empty() && !s.starts_with('\n'));
        QString::from(out.as_deref().unwrap_or(FALLBACK))
    }

    pub fn dark(&self) -> bool {
        // the daemon's cached copy (CLI fallback), so asking often is cheap
        althyn_common::sys::get("appearance.theme").is_some_and(|t| t.trim().eq_ignore_ascii_case("dark"))
    }

    pub fn grid(&self) -> QString {
        let grid = althyn_common::shell::setting("homescreen.grid");
        QString::from(if grid.is_empty() { "4x6" } else { grid.as_str() })
    }

    pub fn set_held(&self, held: bool) {
        HELD.store(held, Ordering::SeqCst);
    }

    pub fn accent(&self) -> QString {
        let value = std::process::Command::new("vamorasys")
            .args(["settings", "get", "appearance.accent_color"])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|v| v.len() == 7 && v.starts_with('#'));
        QString::from(value.as_deref().unwrap_or("#2563eb"))
    }
}

#[cfg(test)]
mod tests {
    use super::has_peripheral;

    #[test]
    fn power_buttons_are_not_a_keyboard() {
        assert!(!has_peripheral("H: Handlers=kbd event0\nB: EV=3\n\nH: Handlers=event2\nB: EV=b\n"));
        assert!(has_peripheral("H: Handlers=sysrq kbd event3 leds\nB: EV=120013\n"));
        assert!(has_peripheral("H: Handlers=mouse0 event5\nB: EV=17\n"));
    }
}
