use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    let builder = CxxQtBuilder::new_qml_module(QmlModule::new("lib.vamora.althyn"))
        .qt_module("Network")
        .file("src/cxxqt_object.rs")
        .file("src/userinfo.rs")
        .file("src/osd.rs")
        .file("src/notifications.rs")
        .file("src/applist.rs")
        .file("src/theme.rs")
        .file("src/device.rs")
        .file("src/tiles.rs")
        .file("src/tray.rs")
        .file("src/menuapi.rs")
        .file("src/x11maximize.rs")
        .file("src/x11luma.rs")
        .qrc("src/qml/qml.qrc")
        .qrc("src/qml/assets.qrc");
    // SAFETY: only adds one C++ file and include paths to the Qt build.
    let builder = unsafe {
        builder
            .cc_builder(|cc| {
                // blur API glue (needs Qt's private QPA header for the Wayland surface; optional)
                cc.file("src/blur_glue.cpp");
                for dir in qt_private_includes() { cc.include(dir); }
            })
    };
    builder.build();
}

/// Qt's private QtGui headers (`<include>/QtGui/<version>`), when installed.
fn qt_private_includes() -> Vec<String> {
    let qmake = std::env::var("QMAKE").unwrap_or_else(|_| "qmake6".into());
    let query = |what: &str| {
        std::process::Command::new(&qmake)
            .args(["-query", what])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let (Some(headers), Some(version)) = (query("QT_INSTALL_HEADERS"), query("QT_VERSION")) else { return Vec::new() };
    let dir = format!("{headers}/QtGui/{version}");
    if std::path::Path::new(&dir).exists() { vec![dir.clone(), format!("{dir}/QtGui")] } else { Vec::new() }
}
