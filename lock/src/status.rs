//! What the status icons show. Read on a thread, since `nmcli` and friends can
//! take a second; the status bar's own readers are reused.

#[allow(dead_code)]
#[path = "../../statusbar/src/network.rs"]
mod network;
#[allow(dead_code)]
#[path = "../../statusbar/src/power.rs"]
mod power;
#[allow(dead_code)]
#[path = "../../statusbar/src/volume.rs"]
mod volume;

use std::sync::{Mutex, Once};
use std::time::Duration;

static LINE: Mutex<String> = Mutex::new(String::new());
static NOTIFICATIONS: Mutex<String> = Mutex::new(String::new());

/// The compositor's history, as the notification centre reads it.
fn history(conn: &zbus::blocking::Connection) -> Option<String> {
    conn.call_method(
        Some("org.freedesktop.Notifications"),
        "/service/vamora/althyn/notifications",
        Some("service.vamora.althyn.notifications"),
        "List",
        &(),
    )
    .ok()?
    .body()
    .deserialize()
    .ok()
}

/// When the screen was locked (Unix seconds): the compositor writes this file
/// then, and it outlives the lock app being restarted on screen off.
pub fn locked_at() -> f64 {
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    std::fs::metadata(std::path::Path::new(&dir).join("vamora-locked"))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0.0, |d| d.as_secs() as f64)
}

/// Asks the compositor to open this one after unlocking; 0 takes it back.
pub fn open_after_unlock(id: u32) {
    std::thread::spawn(move || {
        if let Ok(conn) = zbus::blocking::Connection::session() {
            let _ = conn.call_method(
                Some("org.freedesktop.Notifications"),
                "/service/vamora/althyn/notifications",
                Some("service.vamora.althyn.notifications"),
                "Open",
                &id,
            );
        }
    });
}

/// JSON array, newest first; empty until the first read.
pub fn notifications() -> String {
    start();
    NOTIFICATIONS.lock().unwrap().clone()
}

fn read() -> String {
    let net = network::read();
    let bat = power::read();
    let vol = volume::read();
    let inset = match althyn_common::shell::setting_int("statusbar.corner_padding", 0) {
        0 if althyn_common::shell::form_factor().ends_with("phone")
            || althyn_common::shell::form_factor().ends_with("tablet") => 16,
        n => n.clamp(0, 64),
    };
    [
        i32::from(net.wifi_on),
        net.wifi_bars,
        i32::from(net.bluetooth_on),
        i32::from(bat.present),
        bat.percent,
        i32::from(bat.charging),
        power::effective_type(power::battery_type()),
        vol.level,
        i32::from(vol.muted),
        althyn_common::shell::statusbar_size(),
        inset.max(8),
    ]
    .map(|n| n.to_string())
    .join(" ")
}

fn start() {
    static START: Once = Once::new();
    START.call_once(|| {
        std::thread::spawn(|| {
            let bus = zbus::blocking::Connection::session().ok();
            loop {
                if let Some(list) = bus.as_ref().and_then(history) {
                    *NOTIFICATIONS.lock().unwrap() = list;
                }
                let line = read();
                *LINE.lock().unwrap() = line;
                std::thread::sleep(Duration::from_secs(1));
            }
        });
    });
}

/// Space-separated numbers in the order of `read`; empty until the first read.
pub fn line() -> String {
    start();
    LINE.lock().unwrap().clone()
}
