use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl, QFont, QString};
mod dockmodel;
mod theme;
mod device;
use althyn_common::wltoplevel;
mod x11docktype;
mod x11maximize;

const DOCK_TITLE: &str = "Vamora Dock";

fn main() {
    let run_x11 = althyn_common::session::init();

    let mut app = QGuiApplication::new();

    // Instrument Sans is the default font for every Text in the app.
    if let Some(app) = app.as_mut() {
        let mut font = QFont::default();
        font.set_family(&QString::from("Instrument Sans"));
        app.set_application_font(&font);
    }
    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/layouts/dock/dock.qml"));
    }

    // X11 only (--run-x11): tag ourselves as an EWMH dock and keep the native
    // dock window above maximized apps. QML still controls autohide, so this
    // does NOT make the dock permanently visible; it only prevents the hidden
    // reveal strip / revealed dock from getting buried by a maximized window.
    // On Wayland the layer-shell properties in dock.qml do this job.
    if run_x11 {
        x11docktype::mark_as_dock(DOCK_TITLE);
    }

    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
