use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl, QFont, QString};

mod accounts;
mod apps;
mod controls;
mod interconnect;
mod sysinfo_bridge;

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
        engine.load(&QUrl::from("qrc:/main.qml"));
    }

    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
