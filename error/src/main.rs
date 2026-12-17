//! althyn-error: a plain full-screen error page with two buttons
//! (Open settings, Log out). Follows `appearance.theme` (dark by default).
//!
//!   althyn-error [--title "text"] [--message "text"]
//!
//! Any other argument (e.g. --run-x11) is ignored, so it can be started the
//! same way as the other Althyn programs.

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl, QFont, QString};

mod actions;

fn main() {
    let mut app = QGuiApplication::new();

    // Instrument Sans is the default font for every Text in the app.
    if let Some(app) = app.as_mut() {
        let mut font = QFont::default();
        font.set_family(&QString::from("Instrument Sans"));
        app.set_application_font(&font);
    }
    let mut engine = QQmlApplicationEngine::new();

    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/ErrorScreen.qml"));
    }

    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
