//! Feeds the volume and brightness indicators (qml/layouts/osd): the default output's volume,
//! mute state and kind, and the screen backlight, kept current by background threads so the
//! indicators react the moment a volume or brightness key (or anything else) changes them. Same pattern as `ThemeManager.version()`: QML polls a cheap
//! counter and reads the values when it moves.
//!
//! The thread listens to `pactl subscribe` (PipeWire's pulse server, which also reports every
//! WirePlumber change). If `pactl` is not installed it polls instead.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        type OsdFeed = super::OsdFeedRust;

        /// Starts the watcher thread (once per process, further calls do nothing).
        #[qinvokable]
        fn start(self: &OsdFeed);

        /// 0 until the first reading, then goes up whenever level, mute or output changes.
        #[qinvokable]
        fn version(self: &OsdFeed) -> i32;

        /// Volume 0-100.
        #[qinvokable]
        fn level(self: &OsdFeed) -> i32;

        #[qinvokable]
        fn muted(self: &OsdFeed) -> bool;

        /// "speaker", "headphones", "bluetooth", "hdmi" or "usb".
        #[qinvokable]
        fn kind(self: &OsdFeed) -> QString;

        /// Like `version`, for the screen backlight (0 until the first reading).
        #[qinvokable]
        #[cxx_name = "brightnessVersion"]
        fn brightness_version(self: &OsdFeed) -> i32;

        /// Backlight 0-100, or -1 when the device has none.
        #[qinvokable]
        fn brightness(self: &OsdFeed) -> i32;
    }
}

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Mutex, mpsc};
use std::thread;
use std::time::Duration;

use cxx_qt_lib::QString;

use crate::volume::{self, Output};

#[derive(Default)]
pub struct OsdFeedRust;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Snap {
    level: i32,
    muted: bool,
    kind: Output,
}

static STATE: Mutex<Option<Snap>> = Mutex::new(None);
static VERSION: AtomicI32 = AtomicI32::new(0);
static STARTED: AtomicBool = AtomicBool::new(false);
static BRIGHTNESS: AtomicI32 = AtomicI32::new(-1);
static BRIGHTNESS_VERSION: AtomicI32 = AtomicI32::new(0);

fn snapshot() -> Snap {
    let v = volume::read();
    Snap { level: v.level, muted: v.muted, kind: volume::read_output() }
}

fn publish(snap: Snap) {
    let mut state = STATE.lock().unwrap();
    if *state != Some(snap) {
        *state = Some(snap);
        VERSION.fetch_add(1, Ordering::Release);
    }
}

fn current() -> Snap {
    STATE.lock().unwrap().unwrap_or(Snap { level: 0, muted: false, kind: Output::Speaker })
}

/// Sink and server events of `pactl subscribe` (not streams, sources or cards).
fn relevant(line: &str) -> bool {
    line.contains(" sink #") || line.contains(" on server")
}

/// Listens to `pactl subscribe`; returns false when it cannot be started.
fn watch_events() -> bool {
    let Ok(mut child) = Command::new("pactl")
        .arg("subscribe")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let Some(stdout) = child.stdout.take() else { return false };
    let (tx, rx) = mpsc::channel::<()>();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if relevant(&line) && tx.send(()).is_err() {
                break;
            }
        }
    });
    loop {
        // A change, or every 5 s as a safety net (a missed event must not stick).
        let _ = rx.recv_timeout(Duration::from_secs(5));
        // Holding a volume key sends a burst of events: handle them as one.
        thread::sleep(Duration::from_millis(30));
        while rx.try_recv().is_ok() {}
        publish(snapshot());
        if matches!(child.try_wait(), Ok(Some(_)) | Err(_)) {
            return true;
        }
    }
}

/// The backlight device, like `althyn-hotkey`: the first one with readable brightness files.
/// `ALTHYN_BACKLIGHT_DIR` names one explicitly (testing, unusual hardware).
fn backlight_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("ALTHYN_BACKLIGHT_DIR") {
        return Some(dir.into());
    }
    let mut dirs: Vec<PathBuf> = std::fs::read_dir("/sys/class/backlight").ok()?.flatten().map(|e| e.path()).collect();
    dirs.sort();
    dirs.into_iter().find(|d| d.join("max_brightness").is_file() && d.join("brightness").is_file())
}

fn read_brightness(dir: &Path) -> Option<i32> {
    let num = |name: &str| std::fs::read_to_string(dir.join(name)).ok()?.trim().parse::<f64>().ok();
    let (cur, max) = (num("brightness")?, num("max_brightness")?);
    (max > 0.0).then(|| ((cur * 100.0 / max).round() as i32).clamp(0, 100))
}

/// The backlight is two tiny sysfs files, cheap enough to poll many times a second.
fn run_brightness() {
    let mut dir: Option<PathBuf> = None;
    let mut last = -2;
    loop {
        if dir.is_none() {
            dir = backlight_dir();
        }
        let now = dir.as_deref().and_then(read_brightness).unwrap_or(-1);
        if now < 0 {
            dir = None;
        }
        if now != last {
            last = now;
            BRIGHTNESS.store(now, Ordering::Release);
            BRIGHTNESS_VERSION.fetch_add(1, Ordering::Release);
        }
        thread::sleep(Duration::from_millis(if dir.is_some() { 100 } else { 5000 }));
    }
}

fn run() {
    publish(snapshot());
    loop {
        if !watch_events() {
            // No pactl: poll for a while, then try again.
            for _ in 0..75 {
                thread::sleep(Duration::from_millis(400));
                publish(snapshot());
            }
        } else {
            thread::sleep(Duration::from_secs(2));
        }
    }
}

impl qobject::OsdFeed {
    pub fn start(&self) {
        if !STARTED.swap(true, Ordering::AcqRel) {
            thread::spawn(run);
            thread::spawn(run_brightness);
        }
    }

    pub fn version(&self) -> i32 {
        VERSION.load(Ordering::Acquire)
    }

    pub fn level(&self) -> i32 {
        current().level
    }

    pub fn muted(&self) -> bool {
        current().muted
    }

    pub fn kind(&self) -> QString {
        QString::from(current().kind.name())
    }

    pub fn brightness_version(&self) -> i32 {
        BRIGHTNESS_VERSION.load(Ordering::Acquire)
    }

    pub fn brightness(&self) -> i32 {
        BRIGHTNESS.load(Ordering::Acquire)
    }
}
