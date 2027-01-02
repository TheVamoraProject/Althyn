//! Client for the VamoraSys daemon (`vamorasysd`, D-Bus `service.vamora.sys`).
//!
//! `get("appearance.theme")` answers from an in-memory copy that the daemon keeps
//! current with its `Changed` signal, so nothing spawns `vamorasys` on a timer.
//! If the daemon isn't running it falls back to the CLI, exactly like before.
//! This file only needs `zbus` + std so the compositor can `#[path]`-include it.

use std::collections::HashMap;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

const NAME: &str = "service.vamora.sys";
const PATH: &str = "/service/vamora/sys";

type Cache = Arc<Mutex<Option<HashMap<String, String>>>>;

struct Client {
    cache: Cache,
    #[allow(dead_code)] // the compositor includes this file but never polls it
    version: Arc<AtomicU64>,
}

static CLIENT: OnceLock<Client> = OnceLock::new();

type Listener = Arc<dyn Fn() + Send + Sync + 'static>;
static LISTENERS: OnceLock<Mutex<Vec<Listener>>> = OnceLock::new();

fn listeners() -> &'static Mutex<Vec<Listener>> {
    LISTENERS.get_or_init(|| Mutex::new(Vec::new()))
}

/// Call every registered listener without holding the registry lock, so a
/// listener may call back into `sys::get` / `sys::on_change`.
fn notify_listeners() {
    let snapshot: Vec<Listener> = listeners().lock().unwrap().clone();
    for listener in snapshot {
        listener();
    }
}

fn client() -> &'static Client {
    CLIENT.get_or_init(|| {
        let cache: Cache = Arc::new(Mutex::new(None));
        let version = Arc::new(AtomicU64::new(0));
        // Fill the cache once up front so the first reads don't fall back to the CLI.
        if let Ok(conn) = zbus::blocking::Connection::session() {
            fetch_all(&conn, &cache);
        }
        let (c, v) = (cache.clone(), version.clone());
        std::thread::Builder::new().name("vamorasys-client".into()).spawn(move || listen(c, v)).ok();
        Client { cache, version }
    })
}

fn fetch_all(conn: &zbus::blocking::Connection, cache: &Cache) -> bool {
    let reply = conn.call_method(Some(NAME), PATH, Some(NAME), "GetAll", &());
    match reply.and_then(|m| m.body().deserialize::<HashMap<String, String>>()) {
        Ok(map) => {
            *cache.lock().unwrap() = Some(map);
            true
        }
        Err(_) => false,
    }
}

fn listen(cache: Cache, version: Arc<AtomicU64>) {
    loop {
        let Ok(conn) = zbus::blocking::Connection::session() else {
            std::thread::sleep(Duration::from_secs(5));
            continue;
        };
        // Watchdog: if the daemon goes away, drop the cache so reads use the CLI again.
        {
            let (conn, cache, version) = (conn.clone(), cache.clone(), version.clone());
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(20));
                let alive = conn
                    .call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "NameHasOwner", &(NAME,))
                    .and_then(|m| m.body().deserialize::<bool>())
                    .unwrap_or(false);
                if !alive {
                    *cache.lock().unwrap() = None;
                } else if cache.lock().unwrap().is_none() && fetch_all(&conn, &cache) {
                    version.fetch_add(1, Ordering::Relaxed);
                    notify_listeners();
                }
            });
        }
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface(NAME).ok()
            .and_then(|b| b.member("Changed").ok())
            .map(|b| b.build());
        let Some(rule) = rule else { return };
        let Ok(iter) = zbus::blocking::MessageIterator::for_match_rule(rule, &conn, Some(32)) else {
            std::thread::sleep(Duration::from_secs(5));
            continue;
        };
        if fetch_all(&conn, &cache) {
            version.fetch_add(1, Ordering::Relaxed);
            notify_listeners();
        }
        for msg in iter.flatten() {
            let Ok((key, value)) = msg.body().deserialize::<(String, String)>() else { continue };
            if key == "*" {
                fetch_all(&conn, &cache);
            } else if let Some(map) = cache.lock().unwrap().as_mut() {
                if value.is_empty() {
                    map.remove(&key);
                } else {
                    map.insert(key, value);
                }
            }
            version.fetch_add(1, Ordering::Relaxed);
            notify_listeners();
        }
        std::thread::sleep(Duration::from_secs(5));
    }
}

fn cli(args: &[&str]) -> Option<String> {
    let out = Command::new("vamorasys").args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Effective value of "table.key" (e.g. "appearance.panel_style"), or None when unset.
/// "device.form_factor" is answered the same way.
pub fn get(key: &str) -> Option<String> {
    if let Some(map) = client().cache.lock().unwrap().as_ref() {
        return map.get(key).cloned();
    }
    if key == "device.form_factor" {
        return cli(&["device", "get", "form_factor"]).and_then(|s| s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).last());
    }
    cli(&["settings", "get", key])
}

/// Counter that goes up every time the daemon reports a change. Poll this (it is free)
/// instead of re-reading settings, and only reload when it moved.
#[allow(dead_code)] // used by the shell apps, not by the compositor that includes this file
pub fn version() -> u64 {
    client().version.load(Ordering::Relaxed)
}

/// Calls `callback` (from the D-Bus listener thread) the moment the daemon
/// reports a settings change — no polling delay. The cache is already updated
/// when it runs, so `get` sees the new values. Returns after registering; the
/// callback lives for the rest of the process.
pub fn on_change(callback: impl Fn() + Send + Sync + 'static) {
    let _ = client(); // make sure the D-Bus listener is running
    listeners().lock().unwrap().push(Arc::new(callback));
}
