use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};

mod devices;
mod files_bridge;
mod fsops;
mod theme_bridge;
mod thumbs;

fn main() {
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();

    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/main.qml"));
    }

    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
