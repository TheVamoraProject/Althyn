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

        /// Sets the volume (0-100); also unmutes. Used when the indicator is dragged.
        #[qinvokable]
        #[cxx_name = "setVolume"]
        fn set_volume(self: &OsdFeed, level: i32);

        /// Sets the backlight (1-100).
        #[qinvokable]
        #[cxx_name = "setBrightness"]
        fn set_brightness(self: &OsdFeed, level: i32);

        #[qinvokable]
        #[cxx_name = "toggleMute"]
        fn toggle_mute(self: &OsdFeed);
    }
}

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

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

/// `kind` may be passed in when it was read a moment ago: finding out the output kind costs two
/// extra processes, and holding a volume key sends events many times a second.
///
/// A reading that fails keeps the last good value: the indicator must not flash to a made-up
/// "100 %" or a speaker icon because one `wpctl` / `pactl` call timed out.
fn snapshot(kind: Option<Output>) -> Snap {
    let prev = *STATE.lock().unwrap();
    let (level, muted) = match volume::try_read() {
        Some(v) => (v.level, v.muted),
        None => prev.map_or((100, false), |p| (p.level, p.muted)),
    };
    let kind = kind
        .or_else(volume::try_read_output)
        .or(prev.map(|p| p.kind))
        .unwrap_or(Output::Speaker);
    Snap { level, muted, kind }
}

/// Runs `althyn-hotkey <args>` in the background (the same helper the hardware keys use).
fn hotkey(args: &[&str]) {
    let args: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
    thread::spawn(move || {
        let _ = Command::new("althyn-hotkey")
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    });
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
    let mut kind: Option<(Instant, Output)> = None;
    let mut settle = false;
    loop {
        // A change, or every 5 s as a safety net (a missed event must not stick). After a
        // burst of events, one more full reading follows once things have settled.
        let event = rx.recv_timeout(Duration::from_millis(if settle { 450 } else { 5000 })).is_ok();
        // Holding a volume key sends a burst of events: handle them as one.
        thread::sleep(Duration::from_millis(30));
        while rx.try_recv().is_ok() {}
        let recent = kind.filter(|(at, _)| at.elapsed() < Duration::from_millis(400));
        let snap = snapshot(recent.map(|(_, k)| k));
        if recent.is_none() {
            kind = Some((Instant::now(), snap.kind));
        }
        settle = event && recent.is_some();
        publish(snap);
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
    publish(snapshot(None));
    loop {
        if !watch_events() {
            // No pactl: poll for a while, then try again.
            for _ in 0..75 {
                thread::sleep(Duration::from_millis(400));
                publish(snapshot(None));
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

    pub fn set_volume(&self, level: i32) {
        hotkey(&["volume-set", &level.clamp(0, 100).to_string()]);
    }

    pub fn set_brightness(&self, level: i32) {
        hotkey(&["brightness-set", &level.clamp(1, 100).to_string()]);
    }

    pub fn toggle_mute(&self) {
        hotkey(&["volume-mute"]);
    }
}
