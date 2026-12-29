use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl, QFont, QString};
mod applist;
mod cxxqt_object;
mod device;
mod network;
mod menuapi;
mod notifications;
mod osd;
mod power;
mod volume;
mod waydroid;
use althyn_common::wltoplevel;
mod x11maximize;
mod x11key;
mod x11luma;
mod theme;
mod tiles;
mod tray;
mod traybus;
mod userinfo;
mod x11strut;

// Must match the `title:` set on the root Window in statusbar.qml, or the strut
// lookup in x11strut.rs never finds the window.
const STATUSBAR_TITLE: &str = "Vamora StatusBar";

fn main() {
    // Only Openbox (X11) needs the EWMH strut poked in manually; on Wayland
    // the bar is a layer-shell surface that reserves its own space.
    let run_x11 = althyn_common::session::init();

    traybus::start();

    let mut app = QGuiApplication::new();

    // Instrument Sans is the default font for every Text in the app.
    if let Some(app) = app.as_mut() {
        let mut font = QFont::default();
        font.set_family(&QString::from("Instrument Sans"));
        app.set_application_font(&font);
    }
    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/layouts/statusbar/statusbar.qml"));
    }

    if run_x11 {
        x11strut::reserve_top_strut(STATUSBAR_TITLE, althyn_common::shell::statusbar_size());
        x11key::watch();
    }

    if let Some(app) = app.as_mut() {
        app.exec();
    }
}