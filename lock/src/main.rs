//! Althyn lock screen. Only the compositor should start it: it locks the
//! session, shows this app's surfaces and unlocks on exit status 42.

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};

mod auth;
mod pam;
mod status;

fn main() {
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/lock/lock.qml"));
    }
    if let Some(app) = app.as_mut() {
        app.exec();
    }
    // Leaving the event loop is never an unlock.
    std::process::exit(1);
}
