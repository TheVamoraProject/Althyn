#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type ErrorActions = super::ErrorActionsRust;

        /// `appearance.theme` — anything but "light" is dark. Read once.
        #[qinvokable]
        #[cxx_name = "isDark"]
        fn is_dark(self: &ErrorActions) -> bool;

        /// `--title`, or the default heading.
        #[qinvokable]
        fn title(self: &ErrorActions) -> QString;

        /// `--message`, or the default text.
        #[qinvokable]
        fn message(self: &ErrorActions) -> QString;

        /// Starts vamora-settings. Returns false when it can't be started.
        #[qinvokable]
        #[cxx_name = "openSettings"]
        fn open_settings(self: Pin<&mut ErrorActions>) -> bool;

        /// True while the Settings window started by openSettings() is open.
        #[qinvokable]
        #[cxx_name = "settingsRunning"]
        fn settings_running(self: Pin<&mut ErrorActions>) -> bool;

        /// Ends the current session.
        #[cxx_name = "logOut"]
        #[qinvokable]
        fn log_out(self: &ErrorActions);
    }
}

use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use std::env;
use std::process::{Child, Command, Stdio};

const DEFAULT_TITLE: &str = "Something went wrong";
const DEFAULT_MESSAGE: &str =
    "Althyn ran into a problem and can't continue. Open Settings to check things, or log out and try again.";

#[derive(Default)]
pub struct ErrorActionsRust {
    settings: Option<Child>,
}

/// Value after `--name` or `--name=value`.
fn arg(name: &str) -> Option<String> {
    let mut args = env::args().skip(1);
    let eq = format!("{name}=");
    while let Some(a) = args.next() {
        if a == name {
            return args.next();
        }
        if let Some(v) = a.strip_prefix(&eq) {
            return Some(v.to_string());
        }
    }
    None
}

impl qobject::ErrorActions {
    pub fn is_dark(&self) -> bool {
        althyn_common::sys::get("appearance.theme")
            .is_none_or(|t| !t.trim().eq_ignore_ascii_case("light"))
    }

    pub fn title(&self) -> QString {
        QString::from(arg("--title").filter(|s| !s.trim().is_empty()).unwrap_or_else(|| DEFAULT_TITLE.into()).as_str())
    }

    pub fn message(&self) -> QString {
        QString::from(arg("--message").filter(|s| !s.trim().is_empty()).unwrap_or_else(|| DEFAULT_MESSAGE.into()).as_str())
    }

    pub fn open_settings(mut self: Pin<&mut Self>) -> bool {
        if self.as_mut().settings_running() {
            return true;
        }
        match Command::new("vamora-settings")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => {
                self.as_mut().rust_mut().settings = Some(child);
                true
            }
            Err(e) => {
                eprintln!("althyn-error: can't start vamora-settings: {e}");
                false
            }
        }
    }

    pub fn settings_running(mut self: Pin<&mut Self>) -> bool {
        let mut rust = self.as_mut().rust_mut();
        match rust.settings.as_mut() {
            Some(child) => match child.try_wait() {
                Ok(None) => true,
                _ => {
                    rust.settings = None;
                    false
                }
            },
            None => false,
        }
    }

    pub fn log_out(&self) {
        let session = env::var("XDG_SESSION_ID").unwrap_or_default();
        if !session.is_empty() && run("loginctl", &["terminate-session", &session]) {
            return;
        }
        for (program, args) in [
            ("gnome-session-quit", &["--logout", "--no-prompt"][..]),
            ("xfce4-session-logout", &["--logout"][..]),
            ("openbox", &["--exit"][..]),
        ] {
            if run(program, args) {
                return;
            }
        }
        eprintln!("althyn-error: no usable log out command was found");
    }
}

fn run(program: &str, args: &[&str]) -> bool {
    Command::new(program).args(args).status().map(|s| s.success()).unwrap_or(false)
}
