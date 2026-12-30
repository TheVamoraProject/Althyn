use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(QmlModule::new("lib.vamora.althyn.wp"))
        .file("src/backend.rs")
        .qrc("src/qml/qml.qrc")
        .build();
}
