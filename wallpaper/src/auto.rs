//! Follows VamoraSys (`appearance.theme`, `appearance.accent_color`) unless the
//! user pinned a mode/accent with `--mode` / `--accent` / `ctl mode|accent`.

use crate::{backend::qobject::WpBackend, config, shell};
use core::pin::Pin;
use cxx_qt::CxxQtThread;
use cxx_qt_lib::QString;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::{thread, time::Duration};

static MODE: Mutex<Option<bool>> = Mutex::new(None);
static ACCENT: Mutex<Option<String>> = Mutex::new(None);
static RESET: AtomicBool = AtomicBool::new(false);

pub fn mode_override() -> Option<bool> {
    *MODE.lock().unwrap()
}
pub fn accent_override() -> Option<String> {
    ACCENT.lock().unwrap().clone()
}
pub fn set_mode(v: Option<bool>) {
    *MODE.lock().unwrap() = v;
    if v.is_none() {
        RESET.store(true, Ordering::SeqCst);
    }
}
pub fn set_accent(v: Option<String>) {
    *ACCENT.lock().unwrap() = v.clone();
    if v.is_none() {
        RESET.store(true, Ordering::SeqCst);
    }
}

pub fn spawn(qt: CxxQtThread<WpBackend>) {
    thread::spawn(move || {
        let mut last_dark: Option<bool> = None;
        let mut last_accent = String::new();
        loop {
            if RESET.swap(false, Ordering::SeqCst) {
                last_dark = None;
                last_accent.clear();
            }
            if mode_override().is_none() {
                let t = shell::theme();
                if !t.is_empty() {
                    let d = !t.eq_ignore_ascii_case("light");
                    if last_dark != Some(d) {
                        last_dark = Some(d);
                        if qt.queue(move |mut q: Pin<&mut WpBackend>| q.as_mut().set_dark(d)).is_err() {
                            return;
                        }
                    }
                }
            }
            if accent_override().is_none() {
                let a = shell::accent();
                if config::parse_hex(&a).is_some() && a != last_accent {
                    last_accent = a.clone();
                    let sent = qt.queue(move |mut q: Pin<&mut WpBackend>| {
                        q.as_mut().set_accent(QString::from(a.as_str()))
                    });
                    if sent.is_err() {
                        return;
                    }
                }
            }
            thread::sleep(Duration::from_secs(3));
        }
    });
}
