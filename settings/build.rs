use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    // libpam: confirm the signed-in user's password before account changes.
    println!("cargo:rustc-link-lib=pam");
    CxxQtBuilder::new_qml_module(QmlModule::new("dev.vamoraos.SysInfo"))
        .file("src/sysinfo_bridge.rs")
        .qrc("src/qml/qml.qrc")
        .qrc("src/qml/assets.qrc")
        .build();
}
