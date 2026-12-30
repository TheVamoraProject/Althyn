use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl, QFont, QString};
mod applist;
mod wallpaper;
mod wallluma;
mod x11below;

const HOMESCREEN_TITLE: &str = "Vamora Homescreen";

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
        engine.load(&QUrl::from("qrc:/layouts/homescreen/window.qml"));
    }

    // let a dynamic wallpaper (althyn-wp) know the homescreen is showing; ignored when there is none
    wallpaper::state("home");

    // X11 only (--run-x11): explicitly pin below other windows so we don't
    // end up on top of the statusbar/other panels depending on launch order.
    // On Wayland the bottom layer in window.qml does this job.
    if run_x11 {
        x11below::keep_below(HOMESCREEN_TITLE);
    }

    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
