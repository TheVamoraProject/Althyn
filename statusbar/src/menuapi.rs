#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        type MenuApi = super::MenuApiRust;

        /// Next start-menu request from another app, e.g. "open center", or "".
        /// The first call also publishes the D-Bus service.
        #[qinvokable]
        fn take(self: &MenuApi) -> QString;

        /// Next status-bar request from another app: "color #rrggbb", "reset", or "".
        #[qinvokable]
        #[cxx_name = "takeBar"]
        fn take_bar(self: &MenuApi) -> QString;
    }
}

use cxx_qt_lib::QString;
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

#[derive(Default)]
pub struct MenuApiRust;

const NAME: &str = "service.vamora.althyn.startmenu";
const PATH: &str = "/service/vamora/althyn/startmenu";

static QUEUE: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static BAR_QUEUE: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static SERVICE: OnceLock<Option<zbus::blocking::Connection>> = OnceLock::new();

fn push(request: String) {
    let mut queue = QUEUE.lock().unwrap();
    if queue.len() < 16 {
        queue.push_back(request);
    }
}

/// Same as `Toggle("popup")` over D-Bus; used by the X11 key watcher.
pub fn request_toggle() {
    push("toggle popup".into());
}

fn mode(m: &str) -> &str {
    match m {
        "center" | "maximized" => m,
        _ => "popup",
    }
}

struct Service;

/// `busctl --user call service.vamora.althyn.startmenu /service/vamora/althyn/startmenu
///  service.vamora.althyn.startmenu Open s center`
#[zbus::interface(name = "service.vamora.althyn.startmenu")]
impl Service {
    /// mode: "popup" (under the Vamora button), "center" or "maximized".
    fn open(&self, mode_name: String) {
        push(format!("open {}", mode(&mode_name)));
    }

    fn toggle(&self, mode_name: String) {
        push(format!("toggle {}", mode(&mode_name)));
    }

    fn close(&self) {
        push("close".into());
    }
}

struct BarService;

/// Lets apps paint the status bar to match their own header:
/// `busctl --user call service.vamora.althyn.statusbar /service/vamora/althyn/statusbar
///  service.vamora.althyn.statusbar SetColor s "#1e1e2e"`
/// Text and icons flip between light and dark automatically. `Reset` hands the
/// bar back to the shell (it also resets when the colour is "" or "reset").
#[zbus::interface(name = "service.vamora.althyn.statusbar")]
impl BarService {
    fn set_color(&self, color: String) {
        let c = color.trim().to_string();
        let ok = c.starts_with('#') && matches!(c.len(), 4 | 7 | 9) && c[1..].chars().all(|x| x.is_ascii_hexdigit());
        let mut q = BAR_QUEUE.lock().unwrap();
        if q.len() < 16 {
            q.push_back(if ok { format!("color {}", c) } else { "reset".into() });
        }
    }

    /// Full-screen panels from other programs (the power menu) can't draw under
    /// the bar, so they tell it to show the panel glass behind itself.
    fn set_panel(&self, open: bool) {
        let mut q = BAR_QUEUE.lock().unwrap();
        if q.len() < 16 {
            q.push_back(if open { "panel 1".into() } else { "panel 0".into() });
        }
    }

    fn reset(&self) {
        let mut q = BAR_QUEUE.lock().unwrap();
        if q.len() < 16 {
            q.push_back("reset".into());
        }
    }
}

fn ensure_service() {
    SERVICE.get_or_init(|| {
        zbus::blocking::connection::Builder::session().ok()?
            .name(NAME).ok()?
            .serve_at(PATH, Service).ok()?
            .serve_at("/service/vamora/althyn/statusbar", BarService).ok()?
            .build().ok()
            .map(|c| { let _ = c.request_name("service.vamora.althyn.statusbar"); c })
    });
}

impl qobject::MenuApi {
    pub fn take(&self) -> QString {
        ensure_service();
        QString::from(QUEUE.lock().unwrap().pop_front().unwrap_or_default().as_str())
    }

    pub fn take_bar(&self) -> QString {
        ensure_service();
        QString::from(BAR_QUEUE.lock().unwrap().pop_front().unwrap_or_default().as_str())
    }
}
