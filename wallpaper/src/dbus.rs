//! D-Bus interface of the wallpaper service, in the same style as Althyn's other services
//! (`service.vamora.althyn.statusbar` ...). Everything is also available over the unix socket (`ctl`).
//!
//! ```text
//! busctl --user call service.vamora.althyn.wallpaper /service/vamora/althyn/wallpaper \
//!        service.vamora.althyn.wallpaper SetState s lock
//! ```
//! Methods: SetState(s) SetPage(i) Event(s,d,d) EventPx(s,d,d) SetTilt(d,d) SetHinge(d) SetMode(s)
//! SetAccent(s) SetParam(s,s) SetShade(d,d) SetLive(b) SetWallpaper(s) Snapshot() -> s.
//! `Event` takes coordinates 0..1, `EventPx` screen pixels. `Snapshot` is the path of an image of
//! what the wallpaper currently looks like (a frame of the baked loop, or the image itself), "" if none.

use crate::{backend::{self, qobject::WpBackend}, ipc};
use cxx_qt::CxxQtThread;
use std::sync::Mutex;

pub const NAME: &str = "service.vamora.althyn.wallpaper";
pub const PATH: &str = "/service/vamora/althyn/wallpaper";

struct Service {
    qt: Mutex<CxxQtThread<WpBackend>>,
}

impl Service {
    fn run(&self, line: String) -> zbus::fdo::Result<()> {
        if line.contains('\n') {
            return Err(zbus::fdo::Error::InvalidArgs("newline in argument".into()));
        }
        let reply = ipc::handle(&line, &self.qt.lock().unwrap());
        if reply.starts_with("ok") { Ok(()) } else { Err(zbus::fdo::Error::Failed(reply)) }
    }
}

#[zbus::interface(name = "service.vamora.althyn.wallpaper")]
impl Service {
    /// aod | lock | notif | home | <anything a scene understands>
    fn set_state(&self, state: String) -> zbus::fdo::Result<()> { self.run(format!("state {state}")) }
    fn set_page(&self, page: i32) -> zbus::fdo::Result<()> { self.run(format!("page {page}")) }
    /// touch | app-click | folder-open | folder-close | ...; x, y in 0..1
    fn event(&self, name: String, x: f64, y: f64) -> zbus::fdo::Result<()> { self.run(format!("event {name} {x} {y}")) }
    /// like Event, with x, y in screen pixels
    fn event_px(&self, name: String, x: f64, y: f64) -> zbus::fdo::Result<()> { self.run(format!("eventpx {name} {x} {y}")) }
    fn set_tilt(&self, x: f64, y: f64) -> zbus::fdo::Result<()> { self.run(format!("tilt {x} {y}")) }
    fn set_hinge(&self, degrees: f64) -> zbus::fdo::Result<()> { self.run(format!("hinge {degrees}")) }
    /// dark | light | auto
    fn set_mode(&self, mode: String) -> zbus::fdo::Result<()> { self.run(format!("mode {mode}")) }
    /// "#rrggbb" or auto
    fn set_accent(&self, color: String) -> zbus::fdo::Result<()> { self.run(format!("accent {color}")) }
    fn set_param(&self, id: String, value: String) -> zbus::fdo::Result<()> { self.run(format!("param {id} {value}")) }
    fn set_shade(&self, accent: f64, dark_black: f64) -> zbus::fdo::Result<()> { self.run(format!("shade {accent} {dark_black}")) }
    fn set_live(&self, on: bool) -> zbus::fdo::Result<()> { self.run(format!("live {}", if on { "on" } else { "off" })) }
    /// a path, a `.awp`, or an installed wallpaper id
    fn set_wallpaper(&self, path: String) -> zbus::fdo::Result<()> { self.run(format!("set {path}")) }
    fn snapshot(&self) -> String { backend::snapshot() }
}

pub fn spawn(qt: CxxQtThread<WpBackend>) {
    let _ = std::thread::Builder::new().name("wp-dbus".into()).spawn(move || {
        let conn = zbus::blocking::connection::Builder::session()
            .and_then(|b| b.name(NAME))
            .and_then(|b| b.serve_at(PATH, Service { qt: Mutex::new(qt) }))
            .and_then(|b| b.build());
        match conn {
            Ok(_conn) => loop {
                std::thread::sleep(std::time::Duration::from_secs(3600)); // keeps the connection alive
            },
            Err(e) => eprintln!("althyn-wp: D-Bus service not available ({e}); the unix socket still works"),
        }
    });
}
