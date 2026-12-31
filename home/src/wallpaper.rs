//! Tells the wallpaper service (althyn-wp, `service.vamora.althyn.wallpaper`) what the homescreen is
//! doing, so a dynamic wallpaper can react: the shell state, page changes and app taps.
//!
//! Fire-and-forget on a worker thread: the UI never waits for D-Bus, and when no wallpaper service is
//! running (a still-image wallpaper) the calls are dropped and not retried for a few seconds.

use std::sync::{OnceLock, mpsc};
use std::time::{Duration, Instant};

const NAME: &str = "service.vamora.althyn.wallpaper";
const PATH: &str = "/service/vamora/althyn/wallpaper";

enum Msg {
    State(String),
    Page(i32),
    EventPx(String, f64, f64),
}

fn sender() -> &'static mpsc::Sender<Msg> {
    static TX: OnceLock<mpsc::Sender<Msg>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Msg>();
        let _ = std::thread::Builder::new().name("wallpaper-link".into()).spawn(move || worker(rx));
        tx
    })
}

macro_rules! call {
    ($conn:expr, $method:expr, $body:expr) => {
        $conn.call_method(Some(NAME), PATH, Some(NAME), $method, $body).is_ok()
    };
}

fn worker(rx: mpsc::Receiver<Msg>) {
    let mut conn: Option<zbus::blocking::Connection> = None;
    let mut quiet_until = Instant::now();
    let (mut state, mut page): (Option<String>, Option<i32>) = (None, None);
    let mut down = false;
    for msg in rx {
        // remember the latest state/page so a wallpaper service that starts later catches up
        match &msg {
            Msg::State(s) => state = Some(s.clone()),
            Msg::Page(p) => page = Some(*p),
            Msg::EventPx(..) => {}
        }
        if Instant::now() < quiet_until {
            continue;
        }
        if conn.is_none() {
            conn = zbus::blocking::Connection::session().ok();
        }
        let Some(c) = &conn else {
            quiet_until = Instant::now() + Duration::from_secs(5);
            continue;
        };
        if down {
            if let Some(s) = &state { call!(c, "SetState", &(s.as_str(),)); }
            if let Some(p) = page { call!(c, "SetPage", &(p,)); }
        }
        let ok = match msg {
            Msg::State(s) => call!(c, "SetState", &(s.as_str(),)),
            Msg::Page(p) => call!(c, "SetPage", &(p,)),
            Msg::EventPx(n, x, y) => call!(c, "EventPx", &(n.as_str(), x, y)),
        };
        down = !ok;
        if !ok {
            quiet_until = Instant::now() + Duration::from_secs(5);
        }
    }
}

/// The shell state the wallpaper should show: "home" for the homescreen.
pub fn state(s: &str) {
    let _ = sender().send(Msg::State(s.to_string()));
}

pub fn page(p: i32) {
    let _ = sender().send(Msg::Page(p));
}

/// An app was tapped at (x, y) in screen pixels.
pub fn app_click(x: f64, y: f64) {
    let _ = sender().send(Msg::EventPx("app-click".into(), x, y));
}

/// Path of an image of what the wallpaper looks like now, if the service is running and has one.
pub fn snapshot(conn: &mut Option<zbus::blocking::Connection>) -> Option<String> {
    if conn.is_none() {
        *conn = zbus::blocking::Connection::session().ok();
    }
    let reply = conn.as_ref()?.call_method(Some(NAME), PATH, Some(NAME), "Snapshot", &()).ok()?;
    let path: String = reply.body().deserialize().ok()?;
    (!path.is_empty()).then_some(path)
}
