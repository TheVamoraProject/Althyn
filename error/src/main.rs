//! althyn-error: a plain full-screen error page with two buttons
//! (Open settings, Log out). Follows `appearance.theme` (dark by default).
//!
//!   althyn-error [--title "text"] [--message "text"]
//!
//! Any other argument (e.g. --run-x11) is ignored, so it can be started the
//! same way as the other Althyn programs.

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};

mod actions;

fn main() {
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();

    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/ErrorScreen.qml"));
    }

    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
