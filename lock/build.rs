use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    println!("cargo:rustc-link-lib=pam");
    CxxQtBuilder::new_qml_module(QmlModule::new("lib.vamora.althyn.lock"))
        .file("src/auth.rs")
        .qrc("src/qml/qml.qrc")
        .build();
}
