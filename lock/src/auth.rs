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
        fn avatar(self: &Auth) -> QString;

        #[qinvokable]
        fn user(self: &Auth) -> QString;

        #[qinvokable]
        fn wallpaper(self: &Auth) -> QString;

        #[qinvokable]
        fn accent(self: &Auth) -> QString;

        #[qsignal]
        fn failed(self: Pin<&mut Auth>);
    }

    impl cxx_qt::Threading for Auth {}
}

use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;

#[derive(Default)]
pub struct AuthRust {
    busy: bool,
    scanning: bool,
    touching: bool,
}

unsafe extern "C" {
    fn _exit(status: i32) -> !;
}

impl qobject::Auth {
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
        if self.rust().scanning || !crate::pam::has_face() {
            return;
        }
        self.as_mut().set_scanning(true);
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            if crate::pam::check_face() {
                // SAFETY: as in `submit`.
                unsafe { _exit(42) }
            }
            let _ = thread.queue(|mut auth| auth.as_mut().set_scanning(false));
        });
    }

    pub fn scan_finger(mut self: Pin<&mut Self>) {
        if self.rust().touching || !crate::pam::has_finger() {
            return;
        }
        self.as_mut().set_touching(true);
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            if crate::pam::check_finger() {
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

    pub fn wallpaper(&self) -> QString {
        let path = std::env::var("VAMORA_WALLPAPER")
            .unwrap_or_else(|_| "/etc/VamoraSys/wallpapers/background.jpg".into());
        QString::from(format!("file://{path}").as_str())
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
